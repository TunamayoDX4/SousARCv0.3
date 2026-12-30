use super::{Preview, Settings, UNITS};
use anyhow::{Result, ensure};
use sousarc_startup::{StartupError, io_cause};
use std::{
  fs,
  os::unix::fs::MetadataExt,
  path::PathBuf,
  process::{Command, Stdio},
  thread,
  time::{Duration, Instant},
};

const UNIT_QUERY: &str = "systemd ユーザーユニットの照会";

pub(super) enum StateMatch {
  Exact,
  StoppedWithFailure,
}

pub(super) struct Unit {
  loaded: bool,
  pub(super) state: String,
  directory: PathBuf,
  exec_start: String,
  environment_files: String,
  pid: u32,
}

pub(super) fn safe_state(state: &str) -> &str {
  match state {
    "active" | "activating" | "deactivating" | "failed"
    | "inactive" | "maintenance" | "reloading"
    | "refreshing" => state,
    _ => "不明",
  }
}

fn log_guidance(name: &str) -> &'static str {
  match name {
    "sousarc-v3-preview-authority.service" => {
      "authority の application.log・error.log"
    }
    "sousarc-v3-preview-content.service" => {
      "content の application.log・error.log"
    }
    _ => "各役割の application.log・error.log",
  }
}

pub(super) fn unit_failure(
  stage: &'static str,
  name: &str,
  cause: impl Into<String>,
  repair: &str,
) -> StartupError {
  StartupError::new(
    stage,
    cause,
    format!(
      "{repair} サービスのログは `{}` で確認できます。",
      log_guidance(name)
    ),
  )
  .with_target(name)
}

fn systemd_command(
  command: &mut Command,
  program: &str,
  stage: &'static str,
  name: &str,
  state: &str,
) -> Result<()> {
  let failure = |cause: String| {
    unit_failure(
      stage,
      name,
      format!(
        "{program} の実行に失敗しました（操作前の状態 {state}）。{cause}"
      ),
      "ユーザーセッションとユニットの状態を確認してください。",
    )
  };
  let status = command
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .status()
    .map_err(|error| failure(io_cause(&error)))?;
  if !status.success() {
    return Err(
      failure(format!("終了ステータスは {status} です。"))
        .into(),
    );
  }
  Ok(())
}

pub(super) fn state_failure(
  stage: &'static str,
  units: &[Unit; 2],
  expected: [bool; 2],
  cause: &str,
  repair: &str,
) -> StartupError {
  let mut states = Vec::new();
  let mut logs = Vec::new();
  for ((name, unit), active) in
    UNITS.into_iter().zip(units).zip(expected)
  {
    let wanted = if active { "active" } else { "inactive" };
    if unit.state != wanted {
      states.push(format!(
        "{name}（状態 {}、期待 {wanted}）",
        safe_state(&unit.state)
      ));
      logs.push(format!("`{}`", log_guidance(name)));
    }
  }
  StartupError::new(
    stage,
    cause,
    format!(
      "{repair} サービスのログは {} で確認できます。",
      logs.join(" または ")
    ),
  )
  .with_target(states.join("、"))
}

impl Preview {
  fn unit(index: usize) -> Result<Unit> {
    let name = UNITS[index];
    let failure = |cause| {
      unit_failure(
        UNIT_QUERY,
        name,
        cause,
        "起動ユーザーでログインし、systemctl --user status でユーザーマネージャーを確認してください。",
      )
    };
    let (status, stdout) = sousarc_installer::child::capture(
      sousarc_installer::child::systemd("systemctl").args([
        "--user",
        "show",
        "--all",
        "-p",
        "LoadState",
        "-p",
        "ActiveState",
        "-p",
        "WorkingDirectory",
        "-p",
        "ExecStart",
        "-p",
        "EnvironmentFiles",
        "-p",
        "MainPID",
        "--",
        name,
      ]),
      64 * 1024,
    )
    .map_err(|error| {
      failure(format!(
        "systemctl を実行できません。{}",
        io_cause(&error)
      ))
    })?;
    if !status.success() {
      return Err(
        failure(format!(
          "systemctl の照会が失敗しました（{}）。",
          status
        ))
        .into(),
      );
    }
    let properties =
      String::from_utf8(stdout).map_err(|_| {
        failure(
          "systemctl の応答を UTF-8 として読み取れません。"
            .to_owned(),
        )
      })?;
    let property = |name| {
      let mut values = properties
        .lines()
        .filter_map(|line| line.split_once('='))
        .filter(|(key, _)| *key == name)
        .map(|(_, value)| value);
      // systemctl show --all may omit the empty EnvironmentFiles array.
      // The driver-specific comparison below still requires it for PostgreSQL.
      let value = values
        .next()
        .or_else(|| (name == "EnvironmentFiles").then_some(""))
        .ok_or_else(|| {
          failure(format!(
            "systemctl の応答に {name} 項目がありません。"
          ))
        })?;
      if values.next().is_some() {
        return Err(failure(format!(
          "systemctl の応答に {name} 項目が複数あります。"
        )));
      }
      Ok(value)
    };
    let loaded = match property("LoadState")? {
      "loaded" => true,
      "not-found" => false,
      state => {
        let state = match state {
          "bad-setting" | "error" | "masked" | "merged"
          | "stub" => state,
          _ => "不明",
        };
        return Err(
          failure(format!(
            "ユニットを読み込めません（LoadState={state}）。"
          ))
          .into(),
        );
      }
    };
    let state = property("ActiveState")?.to_owned();
    if !loaded {
      return Ok(Unit {
        loaded,
        state,
        directory: PathBuf::new(),
        exec_start: String::new(),
        environment_files: String::new(),
        pid: 0,
      });
    }
    Ok(Unit {
      loaded,
      state,
      directory: PathBuf::from(property("WorkingDirectory")?),
      exec_start: property("ExecStart")?.to_owned(),
      environment_files: property("EnvironmentFiles")?
        .to_owned(),
      pid: property("MainPID")?.parse().map_err(|_| {
        failure(
          "systemctl の MainPID を整数として読み取れません。"
            .to_owned(),
        )
      })?,
    })
  }

  fn local_unit(&self, index: usize) -> Result<Unit> {
    let unit = Self::unit(index)?;
    if unit.loaded {
      let failure = |cause| {
        unit_failure(
          UNIT_QUERY,
          UNITS[index],
          format!(
            "{cause}（状態 {}）",
            safe_state(&unit.state)
          ),
          "ユニットを起動した worktree と配備ルートを確認し、対応する cargo xtask preview stop を実行してください。",
        )
      };
      let directory =
        unit.directory.canonicalize().map_err(|error| {
          failure(format!(
            "ユニットの作業ディレクトリを解決できません。{}",
            io_cause(&error)
          ))
        })?;
      if directory != self.workspace {
        return Err(
          failure(
            "ユニットは別の worktree に属しています。"
              .to_owned(),
          )
          .into(),
        );
      }
      let binary = &self.binaries()[index];
      let prefix = format!(
        "{{ path={} ; argv[]={}",
        binary.display(),
        binary.display()
      );
      let args = if index == 0 {
        format!(" serve {}", self.root_arg())
      } else {
        format!(" {}", self.root_arg())
      };
      // systemctl show prints the executable and the complete argv
      // joined by spaces, then execution status fields. Check the
      // whole command prefix, including the explicit deployment root.
      let expected =
        format!("{prefix}{args} ; ignore_errors=no ; ");
      if !unit.exec_start.starts_with(&expected)
        || unit.exec_start.matches("{ path=").count() != 1
      {
        return Err(failure(
          "ユニットの実行パスまたは配備ルートが一致しません。".to_owned(),
        ).into());
      }
    }
    Ok(unit)
  }

  pub(super) fn states(&self) -> Result<[Unit; 2]> {
    let units = [self.local_unit(0)?, self.local_unit(1)?];
    for (name, unit) in UNITS.into_iter().zip(&units) {
      if !matches!(
        unit.state.as_str(),
        "active" | "inactive" | "failed"
      ) {
        return Err(unit_failure(
          UNIT_QUERY,
          name,
          format!("安定した状態にありません（状態 {}）。", safe_state(&unit.state)),
          "サービスの状態が落ち着いてから再実行してください。",
        ).into());
      }
    }
    Ok(units)
  }

  pub(super) fn status(&self) -> Result<()> {
    use sousarc_installer::diagnostic::{
      PreviewState, Progress,
    };
    let mut all_active = true;
    for index in 0..UNITS.len() {
      let unit = self.local_unit(index)?;
      let state = match (unit.loaded, unit.state.as_str()) {
        (false, _) => PreviewState::Missing,
        (_, "active") => PreviewState::Active,
        (_, "inactive") => PreviewState::Inactive,
        (_, "failed") => PreviewState::Failed,
        (
          _,
          "activating" | "deactivating" | "reloading"
          | "maintenance" | "refreshing",
        ) => PreviewState::Transition,
        _ => PreviewState::Unknown,
      };
      Progress::PreviewStatus(
        sousarc_layout::Role::ALL[index],
        state,
      )
      .send()?;
      all_active &= unit.loaded && unit.state == "active";
    }
    ensure!(
      all_active,
      "Both preview services are not active in this worktree and deployment root"
    );
    Ok(())
  }

  fn check_unit_environment(
    &self,
    index: usize,
    unit: &Unit,
    settings: &Settings,
  ) -> Result<()> {
    let expected = if index == 0 && settings.postgres {
      format!("{} (ignore_errors=no)", self.database_env_glob())
    } else {
      String::new()
    };
    if unit.loaded && unit.environment_files != expected {
      return Err(unit_failure(
        UNIT_QUERY,
        UNITS[index],
        "環境ファイルの設定が現在の配備ルートまたは DB 種別と一致しません。",
        "cargo xtask preview stop で既存ユニットを停止し、設定を確認してから再実行してください。",
      ).into());
    }
    Ok(())
  }

  pub(super) fn check_unit_environments(
    &self,
    units: &[Unit; 2],
    settings: &Settings,
  ) -> Result<()> {
    for (index, unit) in units.iter().enumerate() {
      self.check_unit_environment(index, unit, settings)?;
    }
    Ok(())
  }

  fn start(
    &self,
    index: usize,
    settings: &Settings,
  ) -> Result<()> {
    let unit = self.local_unit(index)?;
    self.check_unit_environment(index, &unit, settings)?;
    if unit.state == "active" {
      return Ok(());
    }
    let name = UNITS[index];
    let state = safe_state(&unit.state);
    if unit.loaded {
      return systemd_command(
        sousarc_installer::child::systemd("systemctl")
          .args(["--user", "start", "--", name]),
        "systemctl",
        "systemd ユーザーユニットの起動",
        name,
        state,
      );
    }
    let mut command =
      sousarc_installer::child::systemd("systemd-run");
    command
      .args([
        "--user",
        "--property=Type=exec",
        "--expand-environment=no",
        "--unit",
      ])
      .arg(name)
      .arg("--working-directory")
      .arg(&self.workspace);
    if index == 0 && settings.postgres {
      command.arg(format!(
        "--property=EnvironmentFile={}",
        self.database_env_glob()
      ));
    }
    command.arg("--").arg(&self.binaries()[index]);
    if index == 0 {
      command.arg("serve");
    }
    command.arg(self.root_arg());
    systemd_command(
      &mut command,
      "systemd-run",
      "systemd ユーザーユニットの登録と起動",
      name,
      state,
    )
  }

  fn stop(&self, index: usize) -> Result<()> {
    let unit = self.local_unit(index)?;
    if unit.loaded && unit.state != "inactive" {
      let name = UNITS[index];
      systemd_command(
        sousarc_installer::child::systemd("systemctl")
          .args(["--user", "stop", "--", name]),
        "systemctl",
        "systemd ユーザーユニットの停止",
        name,
        safe_state(&unit.state),
      )?;
    }
    Ok(())
  }

  pub(super) fn start_selected(
    &self,
    active: [bool; 2],
    settings: &Settings,
  ) -> Result<()> {
    for (index, start) in active.into_iter().enumerate() {
      if start {
        self.start(index, settings)?;
      }
    }
    Ok(())
  }

  pub(super) fn stop_all(&self) -> Result<()> {
    let content = self.stop(1);
    let authority = self.stop(0);
    content.and(authority)
  }

  pub(super) fn restore_state(
    &self,
    active: [bool; 2],
    settings: &Settings,
  ) -> Result<StateMatch> {
    for index in (0..UNITS.len()).rev() {
      if !active[index] {
        self.stop(index)?;
      }
    }
    self.start_selected(active, settings)?;
    self.wait_for_state(active)?;
    if active.contains(&true) {
      self.observe_processes(active)?;
    }
    self.wait_for_state(active)
  }

  /// Type=exec can report active before the services bind their listeners.
  /// Observe the same processes for a short interval when no HTTPS probe
  /// is possible. This is not an application readiness guarantee.
  pub(super) fn observe_processes(
    &self,
    active: [bool; 2],
  ) -> Result<()> {
    let first = self.states()?;
    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
      let units = self.states()?;
      for (((name, unit), original), wanted) in
        UNITS.into_iter().zip(&units).zip(&first).zip(active)
      {
        if wanted
          && (unit.state != "active"
            || unit.pid == 0
            || unit.pid != original.pid)
        {
          return Err(unit_failure(
            "プレビューの起動直後の確認",
            name,
            format!("起動したプロセスが停止または交代しました（状態 {}）。",safe_state(&unit.state)),
            "サービスの設定と待受ポートを確認してください。",
          ).into());
        }
      }
      self.check_running_binaries(&units)?;
      if Instant::now() >= deadline {
        return Ok(());
      }
      thread::sleep(Duration::from_millis(100));
    }
  }

  pub(super) fn wait_for_state(
    &self,
    active: [bool; 2],
  ) -> Result<StateMatch> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
      let units = [self.local_unit(0)?, self.local_unit(1)?];
      if units
        .iter()
        .zip(active)
        .any(|(unit, wanted)| wanted && unit.state == "failed")
      {
        return Err(
          state_failure(
            "プレビューの起動・停止待ち",
            &units,
            active,
            "サービスが起動直後に異常終了しました。",
            "設定と待受ポートを確認してください。",
          )
          .into(),
        );
      }
      let ready =
        units.iter().zip(active).all(|(unit, active)| {
          if active {
            unit.state == "active"
          } else {
            // systemctl stop can retain a failed transient unit. Keep its
            // failure record and require the absence of a main process.
            unit.pid == 0
              && matches!(
                unit.state.as_str(),
                "inactive" | "failed"
              )
          }
        });
      if ready {
        match self.check_running_binaries(&units) {
          Ok(()) => {
            return Ok(
              if units.iter().any(|unit| unit.state == "failed")
              {
                StateMatch::StoppedWithFailure
              } else {
                StateMatch::Exact
              },
            );
          }
          Err(error) if Instant::now() >= deadline => {
            return Err(error);
          }
          Err(_) => {}
        }
      } else if Instant::now() >= deadline {
        return Err(state_failure(
          "プレビューの起動・停止待ち",
          &units,
          active,
          "5 秒以内にサービスが指定の状態に達しませんでした。",
          "ユニットの起動・停止が失敗した原因を確認してから再実行してください。",
        ).into());
      }
      thread::sleep(Duration::from_millis(100));
    }
  }

  pub(super) fn check_running_binaries(
    &self,
    units: &[Unit; 2],
  ) -> Result<()> {
    for ((name, unit), binary) in
      UNITS.into_iter().zip(units).zip(self.binaries())
    {
      if unit.state == "active" {
        let failure = |cause| {
          unit_failure(
            "プレビュー実行ファイルの確認",
            name,
            cause,
            "意図した worktree と配備ルートの実行ファイルを確認し、cargo xtask preview restart を実行してください。",
          )
        };
        let running = fs::metadata(format!("/proc/{}/exe", unit.pid)).map_err(|error| {
          failure(format!("稼働中の実行ファイルを確認できません（状態 active）。{}", io_cause(&error)))
        })?;
        let expected = fs::metadata(&binary).map_err(|error| {
          failure(format!("ディスク上の実行ファイルを確認できません（{name} は状態 active）。{}", io_cause(&error)))
            .with_target(crate::display::path(&binary))
        })?;
        if running.dev() != expected.dev()
          || running.ino() != expected.ino()
        {
          return Err(failure(format!(
            "稼働中の実行ファイルがディスク上の成果物と一致しません（{name} は状態 active）。"
          )).with_target(crate::display::path(&binary)).into());
        }
      }
    }
    Ok(())
  }
}
