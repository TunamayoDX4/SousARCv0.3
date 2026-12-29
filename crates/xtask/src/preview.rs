mod settings;
mod systemd;

use crate::{
  PreviewAction, RollbackFailed, distribution, lock,
};
use anyhow::Result;
use settings::{Settings, check_managed_file};
use sousarc_layout::{DEFAULT_ROOT, absolute_root};
use sousarc_startup::{StartupError, io_cause};
use std::{
  env, fs, io,
  path::{Path, PathBuf},
  process::{Command, ExitStatus, Stdio},
  thread,
  time::{Duration, Instant},
};
use systemd::{
  StateMatch, Unit, safe_state, state_failure, unit_failure,
};

const UNITS: [&str; 2] = [
  "sousarc-v3-preview-authority.service",
  "sousarc-v3-preview-content.service",
];
const PREFLIGHT: &str = "プレビューの事前確認";
const ARTIFACT_REPAIR: &str = "対象ディレクトリのアクセス権限と空き容量を確認してください。";

struct Preview {
  workspace: PathBuf,
  root: PathBuf,
}

pub(crate) fn execute(
  workspace: &Path,
  action: PreviewAction,
) -> Result<()> {
  let workspace = workspace.canonicalize().map_err(|error| {
    StartupError::new(
      "ワークスペースの確認",
      io_cause(&error),
      "SousARC の worktree が存在し、実行ユーザーがアクセスできることを確認してください。",
    )
    .with_target(crate::display::path(workspace))
  })?;
  let requested = env::var_os("SOUSARC_ROOT_DIR")
    .map(PathBuf::from)
    .unwrap_or_else(|| workspace.join(DEFAULT_ROOT));
  let root_failure = || {
    StartupError::new(
    PREFLIGHT,
    "開発用の配置ルートを解決できません。",
    "SOUSARC_ROOT_DIR に実体のある開発用ルートを指定してください。システムルート、リンク、.. は使用できません。UTF-8 のパスを指定してください。",
  ).with_setting("SOUSARC_ROOT_DIR").with_target(crate::display::path(&requested))
  };
  let root =
    absolute_root(&requested).map_err(|_| root_failure())?;
  if root.parent().is_none()
    || root
      .to_str()
      .is_none_or(|path| path.contains(['\n', '\r']))
  {
    return Err(root_failure().into());
  }
  let preview = Preview { workspace, root };
  let home = PathBuf::from(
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
  );
  let fallback_lock_dir = home.join(".cache/sousarc");
  if matches!(action, PreviewAction::Status) {
    return preview.status();
  }

  let runtime = env::var_os("XDG_RUNTIME_DIR");
  let lock_path = runtime
    .as_deref()
    .map(Path::new)
    .unwrap_or(&fallback_lock_dir)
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
      let settings = preview.check_paths()?;
      preview.check_unit_environments(&units, &settings)?;
      preview.verify_artifacts()?;
      let origin = preview.probe_origin(&settings).ok();
      let result = (|| -> Result<()> {
        if matches!(action, PreviewAction::Restart) {
          preview.stop_all()?;
        }
        preview.start_selected([true, true], &settings)?;
        preview.wait_for_state([true, true])?;
        if let Some(origin) = origin {
          preview.check_https(origin)?;
        } else {
          preview.observe_processes([true, true])?;
          eprintln!(
            "起動直後のプロセスを確認しました。HTTPS 応答は未確認です。公開 CA、curl、固定ポートが必要です。"
          );
        }
        Ok(())
      })();
      if let Err(error) = result {
        return report_failure(
          error,
          preview.restore_state(previous, &settings),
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
    StartupError::new(stage, cause, repair).with_target(crate::display::path(path))
  })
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
    .with_target(crate::display::path(path))
}

fn report_failure(
  error: anyhow::Error,
  restore: Result<StateMatch>,
) -> Result<()> {
  let rollback_failed = error.is::<RollbackFailed>();
  let diagnostic = error.downcast::<StartupError>().unwrap_or_else(|_| {
    StartupError::new(
      "プレビューの起動・更新",
      "起動・更新処理で原因を特定できないエラーが発生しました。",
      "ユニットの状態とサービスのログを確認してください。",
    )
  });
  match restore {
    Ok(_) if rollback_failed => Err(anyhow::Error::new(
      diagnostic.with_note("成果物の復元に失敗しました。バックアップを確認してください。")
    ).context(RollbackFailed)),
    Ok(state) => Err(
      diagnostic.with_note(match state {
        StateMatch::Exact => "プレビューを操作前の状態に復元しました。",
        StateMatch::StoppedWithFailure => "操作前の稼働状況に戻しました。停止中のユニットに systemd の失敗記録が残っています。",
      }).into(),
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
  fn probe_origin<'a>(
    &self,
    settings: &'a Settings,
  ) -> Result<&'a str> {
    let origin = settings.https_origin.as_deref().ok_or_else(|| {
      StartupError::new(
        PREFLIGHT,
        "待受ポートが動的なため、更新後の HTTPS 応答を確認できません。",
        "preview deploy には Content の固定ポートを指定してください。",
      ).with_setting("content.listen")
    })?;
    let ca = self.ca();
    check_managed_file(&ca).map_err(|cause| {
      StartupError::new(
        PREFLIGHT,
        cause,
        "プレビューの公開 HTTPS 証明書に対応する CA を配置してください。初回構築では cargo xtask dev-build で開発用証明書が生成されます。",
      ).with_target(crate::display::path(&ca))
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
    Ok(origin)
  }

  fn deploy(
    &self,
    units: &[Unit; 2],
    previous: [bool; 2],
  ) -> Result<()> {
    let settings = self.check_paths()?;
    self.check_unit_environments(units, &settings)?;
    self.check_running_binaries(units)?;
    self.probe_origin(&settings)?;
    let pending = crate::delivery::prepare_preview(&self.workspace, &self.root)
      .map_err(|error| StartupError::new(
        "プレビュー成果物の配備準備",
        classified(&error, "既存の開発用配備の検査、ビルドまたは署名に失敗しました。"),
        "cargo xtask verify --dest DIR の結果、Cargo と npm のビルド出力を確認してください。",
      ).with_target(crate::display::path(&self.root)))?;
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
    let settings = self.check_paths()?;
    self.check_unit_environments(&units, &settings)?;
    self.check_running_binaries(&units)?;
    let origin = self.probe_origin(&settings)?;
    let backup = self.backup(&pending)?;
    println!(
      "Previous preview artifacts: {}",
      crate::display::path(&backup)
    );

    if let Err(error) = self.stop_all() {
      return report_failure(
        error,
        self.restore_state(previous, &settings),
      );
    }
    let mut stop_failed = false;
    let result = pending.install(|| {
      let check = self
        .start_selected([true, true], &settings)
        .and_then(|()| self.check_https(origin));
      if check.is_err() {
        stop_failed = self.stop_all().is_err();
      }
      check
    });
    if let Err(error) = result {
      let restore = if error.is::<RollbackFailed>() {
        Err(artifact_failure(
          "プレビュー成果物の復元",
          &backup,
          "旧成果物を自動で復元できませんでした。バックアップを確認してください。",
        ).into())
      } else {
        (if stop_failed { self.stop_all() } else { Ok(()) })
          .and_then(|()| {
            self.restore_state(previous, &settings)
          })
      };
      let error = if error.is::<StartupError>() {
        error
      } else {
        let diagnostic = artifact_failure(
          "プレビュー成果物のインストール",
          &self.root,
          classified(
            &error,
            "成果物の配置または検証に失敗しました。",
          ),
        );
        if error.is::<RollbackFailed>() {
          anyhow::Error::new(diagnostic).context(RollbackFailed)
        } else {
          diagnostic.into()
        }
      };
      return report_failure(error, restore);
    }
    println!("Preview HTTPS is ready at {origin}/");
    Ok(())
  }

  fn backup(
    &self,
    pending: &distribution::Pending,
  ) -> Result<PathBuf> {
    const STAGE: &str = "プレビュー成果物のバックアップ";
    let dest =
      self.workspace.join("target/xtask/preview-backups");
    sousarc_layout::check_path(&dest).map_err(|error| {
      artifact_failure(
        STAGE,
        &dest,
        classified(
          &error,
          "バックアップの経路を確認できません。",
        ),
      )
    })?;
    fs::create_dir_all(&dest).map_err(|error| {
      artifact_failure(STAGE, &dest, io_cause(&error))
    })?;
    let backup = tempfile::Builder::new()
      .prefix("previous-")
      .tempdir_in(&dest)
      .map_err(|error| {
        artifact_failure(STAGE, &dest, io_cause(&error))
      })?;
    pending.save_previous(backup.path()).map_err(|error| {
      artifact_failure(
        STAGE,
        backup.path(),
        classified(&error, "旧成果物を退避できません。"),
      )
    })?;
    Ok(backup.keep())
  }

  fn check_https(&self, origin: &str) -> Result<()> {
    const STAGE: &str = "プレビューの HTTPS 確認";
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
      let current = self.states()?;
      if current.iter().any(|unit| unit.state == "failed") {
        return Err(
          state_failure(
            STAGE,
            &current,
            [true, true],
            "HTTPS の確認中にサービスが異常終了しました。",
            "設定とサービスのログを確認してください。",
          )
          .into(),
        );
      }
      let response = self.response_code(origin, "/");
      let api = self.response_code(origin, "/api/v1/auth/me");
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

  fn response_code(
    &self,
    origin: &str,
    path: &str,
  ) -> Result<u16, String> {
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
        "--cacert",
      ])
      .arg(self.ca())
      .arg(format!("{origin}{path}"))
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
