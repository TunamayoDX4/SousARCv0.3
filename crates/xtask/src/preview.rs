use crate::{PreviewAction, RollbackFailed, build, lock};
use anyhow::{Result, ensure};
use serde::Deserialize;
use sousarc_startup::{StartupError, io_cause};
use std::{
  env, fs, io,
  os::unix::fs::MetadataExt,
  path::{Path, PathBuf},
  process::{Command, ExitStatus, Stdio},
  thread,
  time::{Duration, Instant},
};

const UNITS: [&str; 2] = [
  "sousarc-v3-preview-authority.service",
  "sousarc-v3-preview-content.service",
];
const PREFLIGHT: &str = "プレビューの事前確認";
const UNIT_QUERY: &str = "systemd ユーザーユニットの照会";
const ARTIFACT_REPAIR: &str = "対象ディレクトリのアクセス権限と空き容量を確認してください。";
const WEB_REPAIR: &str = "SousARC の worktree で cargo xtask build web を実行して Web 成果物を作成してください。";

#[derive(Deserialize)]
struct Config {
  content: Content,
}

#[derive(Deserialize)]
struct Content {
  ui_dir: PathBuf,
}

struct Unit {
  loaded: bool,
  state: String,
  directory: PathBuf,
  pid: u32,
}

struct Preview {
  root: PathBuf,
  settings: PathBuf,
}

pub(crate) fn execute(
  root: &Path,
  action: PreviewAction,
) -> Result<()> {
  let settings = PathBuf::from(
    env::var_os("HOME")
      .filter(|value| !value.is_empty())
      .ok_or_else(|| {
        StartupError::new(
          "ユーザー環境の確認",
          "ホームディレクトリの環境変数が未設定または空です。",
          "プレビューを起動するユーザーでログインし、HOME にそのユーザーのホームディレクトリを指定してください。",
        )
        .with_setting("HOME")
      })?,
  )
  .join(".config/sousarc-v3");
  let preview = Preview {
    root: root.canonicalize().map_err(|error| {
      StartupError::new(
        "ワークスペースの確認",
        io_cause(&error),
        "SousARC の worktree が存在し、実行ユーザーがアクセスできることを確認してください。",
      )
      .with_target(root.display())
    })?,
    settings,
  };
  if matches!(action, PreviewAction::Status) {
    return preview.status();
  }

  let runtime = env::var_os("XDG_RUNTIME_DIR");
  let lock_path = runtime
    .as_deref()
    .map(Path::new)
    .unwrap_or(&preview.settings)
    .join("sousarc-v3-preview.lock");
  let _lock = acquire_lock(&lock_path, "プレビューのロック")
    .map_err(|error| match runtime {
      Some(_) => error.with_setting("XDG_RUNTIME_DIR"),
      None => error,
    })?;
  let units = preview.states()?;
  let previous =
    units.each_ref().map(|unit| unit.state == "active");
  match action {
    PreviewAction::Start | PreviewAction::Restart => {
      preview.check_paths()?;
      let result = (|| -> Result<()> {
        if matches!(action, PreviewAction::Restart) {
          preview.stop_all()?;
        }
        preview.start_selected([true, true])?;
        preview.wait_for_state([true, true])
      })();
      if let Err(error) = result {
        return report_failure(
          error,
          preview.restore_state(previous),
        );
      }
      Ok(())
    }
    PreviewAction::Stop => preview.stop_all(),
    PreviewAction::Deploy => preview.deploy(&units, previous),
    PreviewAction::Status => unreachable!(),
  }
}

pub(crate) fn acquire_lock(
  path: &Path,
  stage: &'static str,
) -> Result<fs::File, StartupError> {
  lock(path).map_err(|error| {
    let io_error = error.downcast_ref::<io::Error>().or_else(|| {
      match error.downcast_ref::<fs::TryLockError>() {
        Some(fs::TryLockError::Error(error)) => Some(error),
        _ => None,
      }
    });
    let (cause, repair) = match io_error {
      Some(error) => (
        io_cause(error),
        "ロックの親ディレクトリを実行ユーザーが作成・書き込みできることを確認してください。",
      ),
      None => (
        "別の xtask がロックを保持しています。".to_owned(),
        "実行中の xtask の完了を待ってから再実行してください。",
      ),
    };
    StartupError::new(stage, cause, repair).with_target(path.display())
  })
}

fn check_file(path: &Path) -> Result<(), String> {
  let metadata =
    path.metadata().map_err(|error| io_cause(&error))?;
  if metadata.is_file() {
    Ok(())
  } else {
    Err("通常のファイルが必要です。".to_owned())
  }
}

fn safe_state(state: &str) -> &str {
  match state {
    "active" | "activating" | "deactivating" | "failed"
    | "inactive" | "maintenance" | "reloading"
    | "refreshing" => state,
    _ => "不明",
  }
}

fn journal(name: &str) -> String {
  format!("journalctl --user -u {name} -n 80 --no-pager")
}

fn unit_failure(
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
      journal(name)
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

fn classified(error: &anyhow::Error, fallback: &str) -> String {
  error
    .downcast_ref::<io::Error>()
    .map_or_else(|| fallback.to_owned(), io_cause)
}

fn artifact_failure(
  stage: &'static str,
  path: &Path,
  cause: impl Into<String>,
) -> StartupError {
  StartupError::new(stage, cause, ARTIFACT_REPAIR)
    .with_target(path.display())
}

fn report_failure(
  error: anyhow::Error,
  restore: Result<()>,
) -> Result<()> {
  let diagnostic = error.downcast::<StartupError>().unwrap_or_else(|_| {
    StartupError::new(
      "プレビューの起動・更新",
      "起動・更新処理で原因を特定できないエラーが発生しました。",
      "ユニットの状態とサービスのログを確認してください。",
    )
  });
  match restore {
    Ok(()) => Err(
      diagnostic
        .with_note("プレビューを操作前の状態に復元しました。")
        .into(),
    ),
    Err(restore) => {
      let detail = restore
        .downcast_ref::<StartupError>()
        .map(|error| {
          error
            .to_string()
            .lines()
            .collect::<Vec<_>>()
            .join(" / ")
        })
        .unwrap_or_else(|| {
          "復元の詳細を取得できませんでした。".to_owned()
        });
      Err(anyhow::Error::new(diagnostic.with_note(format!(
        "プレビューを操作前の状態に復元できませんでした。{detail}"
      ))).context(RollbackFailed))
    }
  }
}

fn state_failure(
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
      logs.push(format!("`{}`", journal(name)));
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

fn curl_failure(status: ExitStatus) -> String {
  let cause = match status.code() {
    Some(5 | 6) => "名前解決に失敗しました",
    Some(7) => "HTTPS の待受に接続できません",
    Some(28) => "HTTPS の応答がタイムアウトしました",
    Some(35) => "TLS 接続を確立できません",
    Some(60) => "サーバー証明書を検証できません",
    Some(77) => "CA ファイルを読み取れません",
    _ => "HTTPS の応答を取得できません",
  };
  format!("{cause}（curl: {status}）")
}

fn probe_result(result: Result<u16, String>) -> String {
  match result {
    Ok(status) => format!("HTTP {status}"),
    Err(cause) => cause,
  }
}

impl Preview {
  fn config(&self) -> PathBuf {
    self.settings.join("local-postgres.toml")
  }

  fn bin_dir(&self) -> PathBuf {
    self.root.join("target/debug")
  }

  fn binaries(&self) -> [PathBuf; 2] {
    build::SERVERS.map(|name| self.bin_dir().join(name))
  }

  fn dist(&self) -> PathBuf {
    self.root.join("web/dist")
  }

  fn ca(&self) -> PathBuf {
    self.root.join("examples/certs/public-ca.pem")
  }

  fn check_paths(&self) -> Result<()> {
    for path in self.binaries() {
      check_file(&path).map_err(|cause| {
        StartupError::new(
          PREFLIGHT,
          cause,
          "SousARC の worktree で cargo xtask build servers を実行して debug バイナリを作成してください。",
        )
        .with_target(path.display())
      })?;
    }
    let config_file = self.config();
    check_file(&config_file).map_err(|cause| {
      StartupError::new(
        PREFLIGHT,
        cause,
        "プレビュー用の local-postgres.toml をユーザーの設定ディレクトリに用意してください。",
      )
      .with_config(&config_file)
    })?;
    let database_env = self.settings.join("database.env");
    check_file(&database_env).map_err(|cause| {
      StartupError::new(
        PREFLIGHT,
        cause,
        "起動ユーザーが読み取れる database.env を用意し、PostgreSQL 接続用の環境変数を設定してください。",
      )
      .with_target(database_env.display())
    })?;
    let dist = self.dist();
    let web_failure = |cause| {
      StartupError::new(PREFLIGHT, cause, WEB_REPAIR)
        .with_target(dist.display())
    };
    let metadata = dist
      .symlink_metadata()
      .map_err(|error| web_failure(io_cause(&error)))?;
    if !metadata.is_dir() {
      return Err(
        web_failure(
          "Web 成果物には実体のディレクトリが必要です。"
            .to_owned(),
        )
        .into(),
      );
    }
    let config: Config =
      sousarc_transport::settings(&config_file)?;
    let ui = sousarc_transport::relative(
      &config_file,
      &config.content.ui_dir,
    );
    let ui_failure = |cause| {
      StartupError::new(
        PREFLIGHT,
        cause,
        "content.ui_dir に対象の web/dist を指定してください。相対パスは設定ファイルのディレクトリが基準です。",
      )
      .with_config(&config_file)
      .with_setting("content.ui_dir")
      .with_target(dist.display())
    };
    let ui = ui.canonicalize().map_err(|error| {
      ui_failure(format!(
        "設定された UI パスを解決できません。{}",
        io_cause(&error)
      ))
    })?;
    let expected = dist
      .canonicalize()
      .map_err(|error| web_failure(io_cause(&error)))?;
    if ui != expected {
      return Err(ui_failure(
        "設定された UI パスがこの worktree の Web 成果物を指していません。".to_owned(),
      ).into());
    }
    build::check_dist(&dist).map_err(|error| {
      web_failure(classified(&error, "index.html、JavaScript、WASM のいずれかが不足しています。")).into()
    })
  }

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
    let output = Command::new("systemctl")
      .args([
        "--user",
        "show",
        "-p",
        "LoadState",
        "-p",
        "ActiveState",
        "-p",
        "WorkingDirectory",
        "-p",
        "MainPID",
        "--",
        name,
      ])
      .output()
      .map_err(|error| {
        failure(format!(
          "systemctl を実行できません。{}",
          io_cause(&error)
        ))
      })?;
    if !output.status.success() {
      return Err(
        failure(format!(
          "systemctl の照会が失敗しました（{}）。",
          output.status
        ))
        .into(),
      );
    }
    let properties =
      String::from_utf8(output.stdout).map_err(|_| {
        failure(
          "systemctl の応答を UTF-8 として読み取れません。"
            .to_owned(),
        )
      })?;
    let property = |name| {
      properties
        .lines()
        .filter_map(|line| line.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value)
        .ok_or_else(|| {
          failure(format!(
            "systemctl の応答に {name} 項目がありません。"
          ))
        })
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
    Ok(Unit {
      loaded,
      state: property("ActiveState")?.to_owned(),
      directory: PathBuf::from(property("WorkingDirectory")?),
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
          "ユニットを起動した worktree を確認し、その worktree で cargo xtask preview stop を実行してください。",
        )
      };
      let directory =
        unit.directory.canonicalize().map_err(|error| {
          failure(format!(
            "ユニットの作業ディレクトリを解決できません。{}",
            io_cause(&error)
          ))
        })?;
      if directory != self.root {
        return Err(
          failure(
            "ユニットは別の worktree に属しています。"
              .to_owned(),
          )
          .into(),
        );
      }
    }
    Ok(unit)
  }

  fn states(&self) -> Result<[Unit; 2]> {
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

  fn status(&self) -> Result<()> {
    let mut all_active = true;
    for (index, name) in UNITS.into_iter().enumerate() {
      let unit = Self::unit(index)?;
      println!(
        "{name}: {} ({})",
        unit.state,
        unit.directory.display()
      );
      all_active &= unit.state == "active"
        && unit
          .directory
          .canonicalize()
          .is_ok_and(|path| path == self.root);
    }
    ensure!(
      all_active,
      "Both preview services are not active in this worktree"
    );
    Ok(())
  }

  fn start(&self, index: usize) -> Result<()> {
    let unit = self.local_unit(index)?;
    if unit.state == "active" {
      return Ok(());
    }
    let name = UNITS[index];
    let state = safe_state(&unit.state);
    if unit.loaded {
      return systemd_command(
        Command::new("systemctl")
          .args(["--user", "start", "--", name]),
        "systemctl",
        "systemd ユーザーユニットの起動",
        name,
        state,
      );
    }
    let mut command = Command::new("systemd-run");
    command
      .args([
        "--user",
        "--property=Type=exec",
        "--expand-environment=no",
        "--unit",
      ])
      .arg(name)
      .arg("--working-directory")
      .arg(&self.root)
      .arg("--");
    let binary = self.bin_dir().join(build::SERVERS[index]);
    if index == 0 {
      command
        .args([
          "/bin/bash",
          "-c",
          r#"source "$1" && exec "$2" serve --config "$3""#,
          "sousarc-authority",
        ])
        .arg(self.settings.join("database.env"))
        .arg(binary)
        .arg(self.config());
    } else {
      command.arg(binary).arg("--config").arg(self.config());
    }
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
        Command::new("systemctl")
          .args(["--user", "stop", "--", name]),
        "systemctl",
        "systemd ユーザーユニットの停止",
        name,
        safe_state(&unit.state),
      )?;
    }
    Ok(())
  }

  fn start_selected(&self, active: [bool; 2]) -> Result<()> {
    for (index, start) in active.into_iter().enumerate() {
      if start {
        self.start(index)?;
      }
    }
    Ok(())
  }

  fn stop_all(&self) -> Result<()> {
    self.stop(1)?;
    self.stop(0)
  }

  fn restore_state(&self, active: [bool; 2]) -> Result<()> {
    for index in (0..UNITS.len()).rev() {
      if !active[index] {
        self.stop(index)?;
      }
    }
    self.start_selected(active)?;
    self.wait_for_state(active)
  }

  fn wait_for_state(&self, active: [bool; 2]) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
      let units = [self.local_unit(0)?, self.local_unit(1)?];
      let ready =
        units.iter().zip(active).all(|(unit, active)| {
          if active {
            unit.state == "active"
          } else {
            unit.state == "inactive"
          }
        });
      if ready {
        match self.check_running_binaries(&units) {
          Ok(()) => return Ok(()),
          Err(error) if Instant::now() >= deadline => {
            return Err(error);
          }
          Err(_) => {}
        }
      }
      if Instant::now() >= deadline {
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

  fn check_running_binaries(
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
            "意図した worktree と debug バイナリを確認し、cargo xtask preview restart を実行してください。",
          )
        };
        let running = fs::metadata(format!("/proc/{}/exe", unit.pid)).map_err(|error| {
          failure(format!("稼働中の実行ファイルを確認できません（状態 active）。{}", io_cause(&error)))
        })?;
        let expected = fs::metadata(&binary).map_err(|error| {
          failure(format!("ディスク上の実行ファイルを確認できません（{name} は状態 active）。{}", io_cause(&error)))
            .with_target(binary.display())
        })?;
        if running.dev() != expected.dev()
          || running.ino() != expected.ino()
        {
          return Err(failure(format!(
            "稼働中の実行ファイルがディスク上の成果物と一致しません（{name} は状態 active）。"
          )).with_target(binary.display()).into());
        }
      }
    }
    Ok(())
  }

  fn deploy(
    &self,
    units: &[Unit; 2],
    previous: [bool; 2],
  ) -> Result<()> {
    self.check_paths()?;
    self.check_running_binaries(units)?;
    let ca = self.ca();
    check_file(&ca).map_err(|cause| {
      StartupError::new(
        PREFLIGHT,
        cause,
        "プレビューの公開 HTTPS 証明書に対応する CA を配置してください。初回構築では cargo xtask dev-certs examples/certs を使えます。",
      ).with_target(ca.display())
    })?;
    let curl_error = |cause| {
      StartupError::new(
      PREFLIGHT,
      cause,
      "curl をインストールし、起動ユーザーの PATH で実行できるようにしてください。",
    ).with_target("curl")
    };
    let status = Command::new("curl")
      .arg("--version")
      .stdout(Stdio::null())
      .stderr(Stdio::null())
      .status()
      .map_err(|error| curl_error(io_cause(&error)))?;
    if !status.success() {
      return Err(
        curl_error(format!(
          "バージョン確認が失敗しました（{status}）。"
        ))
        .into(),
      );
    }
    let binaries = build::servers(&self.root, false, true).map_err(|error| {
      StartupError::new(
        "プレビュー用サーバーのビルド",
        classified(&error, "Cargo が2本のサーバー実行ファイルを用意できませんでした。"),
        "Cargo のビルド出力を確認し、依存関係やコンパイルエラーを修正してください。",
      ).with_target("cargo")
    })?;
    let web = build::web(&self.root).map_err(|error| {
      StartupError::new(
        "プレビュー用 Web クライアントのビルド",
        classified(&error, "npm による Web 成果物の作成を完了できませんでした。"),
        "npm のビルド出力、依存関係、Web 成果物を確認してください。",
      ).with_target("npm")
    })?;
    let bin_stage = self.stage_binaries(&binaries)?;
    let units = self.states()?;
    for ((name, unit), active) in
      UNITS.into_iter().zip(&units).zip(previous)
    {
      if (unit.state == "active") != active {
        return Err(unit_failure(
          "ビルド後のプレビュー状態確認",
          name,
          format!("ビルド中にサービスの稼働状態が変わりました（状態 {}）。", safe_state(&unit.state)),
          "ユニットの状態を確認してから cargo xtask preview deploy を再実行してください。",
        ).into());
      }
    }
    self.check_paths()?;
    self.check_running_binaries(&units)?;
    let backup = self.backup()?;
    println!(
      "Previous preview artifacts: {}",
      backup.display()
    );

    if let Err(error) = self.stop_all() {
      return report_failure(
        error,
        self.restore_state(previous),
      );
    }
    let result = self
      .install(bin_stage.path(), &web.path().join("dist"))
      .and_then(|()| self.start_selected([true, true]))
      .and_then(|()| self.check_https());
    if let Err(error) = result {
      return report_failure(
        error,
        self.rollback(&backup, previous),
      );
    }
    println!(
      "Preview HTTPS is ready at https://localhost:8443/"
    );
    Ok(())
  }

  fn backup(&self) -> Result<PathBuf> {
    const STAGE: &str = "プレビュー成果物のバックアップ";
    let dest = self.root.join("target/xtask/preview-backups");
    fs::create_dir_all(&dest).map_err(|error| {
      artifact_failure(STAGE, &dest, io_cause(&error))
    })?;
    let backup = tempfile::Builder::new()
      .prefix("previous-")
      .tempdir_in(&dest)
      .map_err(|error| {
        artifact_failure(STAGE, &dest, io_cause(&error))
      })?;
    let bin = backup.path().join("bin");
    fs::create_dir(&bin).map_err(|error| {
      artifact_failure(STAGE, &bin, io_cause(&error))
    })?;
    for (name, source) in
      build::SERVERS.into_iter().zip(self.binaries())
    {
      fs::copy(&source, bin.join(name)).map_err(|error| {
        artifact_failure(
          STAGE,
          &source,
          format!(
            "サーバー実行ファイルをバックアップできません。{}",
            io_cause(&error)
          ),
        )
      })?;
    }
    let dist = self.dist();
    build::copy_tree(&dist, &backup.path().join("web/dist")).map_err(|error| {
      artifact_failure(STAGE, &dist, classified(&error, "Web 成果物に通常のファイルやディレクトリ以外が含まれています。"))
    })?;
    Ok(backup.keep())
  }

  fn stage_binaries(
    &self,
    sources: &[PathBuf; 2],
  ) -> Result<tempfile::TempDir> {
    const STAGE: &str = "サーバー成果物の配置準備";
    let bin_dir = self.bin_dir();
    let stage = build::stage_in(&bin_dir).map_err(|error| {
      artifact_failure(
        STAGE,
        &bin_dir,
        classified(&error, "仮ディレクトリを作成できません。"),
      )
    })?;
    for (name, source) in
      build::SERVERS.into_iter().zip(sources)
    {
      let dest = stage.path().join(name);
      fs::copy(source, &dest).map_err(|error| {
        artifact_failure(
          STAGE,
          &dest,
          format!(
            "サーバー実行ファイルをコピーできません。{}",
            io_cause(&error)
          ),
        )
      })?;
    }
    Ok(stage)
  }

  fn install(&self, bin: &Path, web: &Path) -> Result<()> {
    const STAGE: &str = "プレビュー成果物のインストール";
    for (name, dest) in
      build::SERVERS.into_iter().zip(self.binaries())
    {
      fs::rename(bin.join(name), &dest).map_err(|error| {
        artifact_failure(STAGE, &dest, io_cause(&error))
      })?;
    }
    let dist = self.dist();
    build::replace_dist(web, &dist).map_err(|error| {
      let fallback = if error.is::<RollbackFailed>() {
        "新しい Web 成果物を配置できず、退避した Web 成果物も戻せませんでした。"
      } else {
        "既存の Web 成果物が実体のディレクトリではありません。"
      };
      let diagnostic = artifact_failure(STAGE, &dist, classified(&error, fallback));
      if error.is::<RollbackFailed>() {
        anyhow::Error::new(diagnostic).context(RollbackFailed)
      } else {
        diagnostic.into()
      }
    })
  }

  fn rollback(
    &self,
    backup: &Path,
    previous: [bool; 2],
  ) -> Result<()> {
    self.stop_all()?;
    let bin = self.stage_binaries(
      &build::SERVERS.map(|name| backup.join("bin").join(name)),
    )?;
    let web_dir = self.root.join("web");
    let web = build::stage_in(&web_dir).map_err(|error| {
      artifact_failure(
        "Web 成果物の復元準備",
        &web_dir,
        classified(&error, "仮ディレクトリを作成できません。"),
      )
    })?;
    let dist = web.path().join("dist");
    let previous_dist = backup.join("web/dist");
    build::copy_tree(&previous_dist, &dist).map_err(|error| {
      artifact_failure("Web 成果物の復元準備", &previous_dist, classified(&error, "バックアップに通常のファイルやディレクトリ以外が含まれています。"))
    })?;
    self.install(bin.path(), &dist)?;
    self.start_selected(previous)?;
    self.wait_for_state(previous)
  }

  fn check_https(&self) -> Result<()> {
    const STAGE: &str = "デプロイ後の HTTPS 確認";
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
      let response = self.response_code("/");
      let api = self.response_code("/api/v1/auth/me");
      match (response, api) {
        (Ok(200), Ok(401)) => {
          let units = self.states()?;
          if units.iter().any(|unit| unit.state != "active") {
            return Err(state_failure(
              STAGE,
              &units,
              [true, true],
              "HTTPS は応答しましたが、稼働していないプレビューユニットがあります。",
              "サービスが停止した原因を確認してから再実行してください。",
            ).into());
          }
          return self.check_running_binaries(&units);
        }
        (ui, api) if Instant::now() >= deadline => {
          return Err(unit_failure(
            STAGE,
            UNITS[1],
            format!(
              "期待する応答が揃いませんでした。UI は 200 に対して {}、認証 API は 401 に対して {}。",
              probe_result(ui),
              probe_result(api),
            ),
            "HTTPS の待受、公開 CA、認証 API の稼働状態を確認してください。",
          ).into());
        }
        _ => thread::sleep(Duration::from_millis(250)),
      }
    }
  }

  fn response_code(&self, path: &str) -> Result<u16, String> {
    let output = Command::new("curl")
      .args([
        "-q",
        "--silent",
        "--show-error",
        "--noproxy",
        "*",
        "--max-time",
        "2",
        "--output",
        "/dev/null",
        "--write-out",
        "%{http_code}",
        "--ipv4",
        "--cacert",
      ])
      .arg(self.ca())
      .arg(format!("https://localhost:8443{path}"))
      .output()
      .map_err(|error| {
        format!("curl を実行できません。{}", io_cause(&error))
      })?;
    if !output.status.success() {
      return Err(curl_failure(output.status));
    }
    std::str::from_utf8(&output.stdout)
      .ok()
      .and_then(|text| text.trim().parse::<u16>().ok())
      .filter(|status| (100..=599).contains(status))
      .ok_or_else(|| {
        "curl の応答から HTTP ステータスを取得できません。"
          .to_owned()
      })
  }
}
