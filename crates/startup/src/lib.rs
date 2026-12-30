//! Fixed startup diagnostics shared by servers, maintenance and preflight checks.
mod diagnostic;
mod panic;
mod settings;
pub use panic::{catch_startup_panic, install_panic_hook};
pub use settings::setting_hint;

use sousarc_log_schema::Code;
use std::{
  fmt,
  io::{self, Write},
  net::SocketAddr,
  path::Path,
  process::ExitCode,
};

#[derive(Debug)]
pub struct StartupError {
  stage: &'static str,
  location: Option<Box<StartupLocation>>,
  code: Code,
  cause: &'static str,
  repair: &'static str,
  note: Option<&'static str>,
}

// Keep optional location details out of every Result's inline size.
#[derive(Debug, Default)]
struct StartupLocation {
  config: Option<&'static str>,
  position: Option<(usize, usize)>,
  setting: Option<&'static str>,
  target: bool,
}

impl StartupError {
  /// Legacy callers supply diagnostic candidates. Only fixed catalog
  /// entries are retained. Unknown inputs use the stage's shared code.
  pub fn new(
    stage: &'static str,
    cause: impl Into<String>,
    repair: impl Into<String>,
  ) -> Self {
    let (stage, code) = diagnostic::phase(stage);
    let (cause, repair) =
      diagnostic::message(code, &cause.into(), &repair.into());
    Self {
      stage,
      code,
      location: None,
      cause,
      repair,
      note: None,
    }
  }

  pub fn code(&self) -> Code {
    self.code
  }

  fn location_mut(&mut self) -> &mut StartupLocation {
    self.location.get_or_insert_default()
  }

  pub fn with_config(mut self, path: &Path) -> Self {
    self.location_mut().config =
      Some(match path.file_name().and_then(|n| n.to_str()) {
        Some("authority-server.toml") => {
          "authority-server.toml"
        }
        Some("content-server.toml") => "content-server.toml",
        _ => "（非表示）",
      });
    self
  }

  pub fn with_setting(
    mut self,
    setting: impl Into<String>,
  ) -> Self {
    let setting = setting.into();
    if let Some((label, hint)) = setting_hint(&setting) {
      if self.repair == self.code.remedy() {
        self.repair = hint;
      }
      self.location_mut().setting = Some(label);
    } else if let Some(label) =
      settings::combined_setting(&setting)
    {
      self.location_mut().setting = Some(label);
    }
    self
  }

  pub fn with_position(
    mut self,
    line: usize,
    column: usize,
  ) -> Self {
    self.location_mut().position = Some((line, column));
    self
  }

  pub fn with_target(
    mut self,
    _target: impl fmt::Display,
  ) -> Self {
    self.location_mut().target = true;
    self
  }

  pub fn with_note(mut self, note: impl Into<String>) -> Self {
    const NOTES: &[&str] = &[
      "辞書配信は権威サーバーに中継します。",
      "権威サーバーのポートを変更する場合は、content.authority_url のポートも合わせてください。",
      "公開ポートも変更する場合は、auth.public_origin と、指定していれば content.public_url を合わせてください。",
      "プレビューを操作前の状態に復元しました。",
      "操作前の稼働状況に戻しました。停止中のユニットに systemd の失敗記録が残っています。",
      "成果物の復元に失敗しました。バックアップを確認してください。",
    ];
    let note = note.into();
    const ROLLBACK_FAILED: &str =
      "プレビューを操作前の状態に復元できませんでした。";
    self.note = if note.starts_with(ROLLBACK_FAILED) {
      Some(ROLLBACK_FAILED)
    } else {
      NOTES
        .iter()
        .copied()
        .find(|&candidate| candidate == note)
    };
    self
  }

  #[expect(
    clippy::disallowed_methods,
    reason = "Only the allowlisted program label and safe StartupError"
  )]
  pub fn report(&self, program: &str) -> ExitCode {
    let program = program_label(program);
    let _ = writeln!(
      io::stderr().lock(),
      "{program} の起動に失敗しました。\n{self}"
    );
    ExitCode::FAILURE
  }

  #[expect(
    clippy::disallowed_methods,
    reason = "Only the allowlisted program label and safe StartupError"
  )]
  pub fn warn(&self, program: &str) {
    let program = program_label(program);
    let _ = writeln!(
      io::stderr().lock(),
      "{program} の起動時の警告\n{self}"
    );
  }
}

fn program_label(program: &str) -> &'static str {
  match program {
    "sousarc-authority-server" => "sousarc-authority-server",
    "sousarc-content-server" => "sousarc-content-server",
    "cargo xtask preview" => "cargo xtask preview",
    _ => "SousARC",
  }
}

impl fmt::Display for StartupError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    writeln!(f, "工程　{}", self.stage)?;
    if let Some(location) = &self.location {
      write!(f, "{location}")?;
    }
    writeln!(f, "原因　{}", self.cause)?;
    write!(f, "修正　{}", self.repair)?;
    if let Some(note) = &self.note {
      write!(f, "\n補足　{note}")?;
    }
    Ok(())
  }
}

impl fmt::Display for StartupLocation {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    if let Some(path) = &self.config {
      write!(f, "設定ファイル　{path}")?;
      if let Some((line, column)) = self.position {
        write!(f, "（{line}行、{column}列）")?;
      }
      writeln!(f)?;
    }
    if let Some(setting) = &self.setting {
      writeln!(f, "設定項目　{setting}")?;
    }
    if self.target {
      writeln!(f, "対象　（非表示）")?;
    }
    Ok(())
  }
}

impl std::error::Error for StartupError {}

/// Describe an I/O failure without forwarding an arbitrary error message.
pub fn io_cause(error: &io::Error) -> String {
  diagnostic::io_reason(error.kind()).to_owned()
}

pub fn bind_failure(
  config: &Path,
  setting: &'static str,
  _address: SocketAddr,
  error: &io::Error,
) -> StartupError {
  let repair = match error.kind() {
    io::ErrorKind::AddrInUse => {
      "そのポートを使用中のプロセスを確認するか、listen に空いているポートを指定してください。"
    }
    io::ErrorKind::AddrNotAvailable => {
      "このホストに割り当てられている IP アドレスとポートを指定してください。"
    }
    io::ErrorKind::PermissionDenied => {
      "実行ユーザーに待受が許可されたポートを指定してください。"
    }
    _ => {
      "listen の IP アドレスとポート、実行ユーザーの権限を確認してください。"
    }
  };
  let mut diagnostic =
    StartupError::new("HTTPS 待受", "", repair)
      .with_config(config)
      .with_setting(setting);
  diagnostic.cause = diagnostic::io_reason(error.kind());
  if error.kind() == io::ErrorKind::AddrInUse {
    diagnostic.code = Code::StartupAddressInUse;
  }
  match (error.kind(), setting) {
    (io::ErrorKind::AddrInUse, "authority.listen") => diagnostic.with_note(
      "権威サーバーのポートを変更する場合は、content.authority_url のポートも合わせてください。",
    ),
    (io::ErrorKind::AddrInUse, "content.listen") => diagnostic.with_note(
      "公開ポートも変更する場合は、auth.public_origin と、指定していれば content.public_url を合わせてください。",
    ),
    _ => diagnostic,
  }
}

pub fn runtime_failure(error: &io::Error) -> StartupError {
  let mut diagnostic = StartupError::new(
    "実行環境の初期化",
    "",
    "実行ユーザーのスレッド上限とシステムの空きメモリーを確認してください。",
  );
  diagnostic.cause = diagnostic::io_reason(error.kind());
  diagnostic
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn untrusted_input_is_discarded_before_display_or_debug() {
    struct Target;
    impl fmt::Display for Target {
      fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result {
        panic!("the target must never be formatted");
      }
    }
    let error = StartupError::new(
      "private-stage",
      "private-cause",
      "private-repair",
    )
    .with_target(Target)
    .with_setting("private-key")
    .with_config(Path::new("private-root/private.toml"))
    .with_position(3, 10)
    .with_note("private-note");
    assert_eq!(error.code(), Code::StartupInvalid);
    assert_eq!(program_label("private-program"), "SousARC");
    assert!(
      error.to_string()
        == "工程　起動
設定ファイル　（非表示）（3行、10列）
対象　（非表示）
原因　配備検証または起動条件に不一致
修正　対象の役割、署名、配置の一貫性を検査"
    );
    assert!(!format!("{error:?}").contains("private"));
  }

  #[test]
  fn known_prefixes_do_not_retain_untrusted_suffixes() {
    let error = StartupError::new(
      "systemd ユーザーユニットの起動",
      "systemctl の実行に失敗しました。private-cause",
      "ユーザーセッションとユニット private-repair",
    )
    .with_note("プレビューを操作前の状態に復元できませんでした。private-note");
    let text = error.to_string();
    assert!(text.contains("systemctl の実行に失敗しました。"));
    assert!(text.contains("復元できませんでした。"));
    assert!(!text.contains("private-"));
    assert!(!format!("{error:?}").contains("private-"));
  }

  #[test]
  fn bind_failure_has_no_address_or_io_text() {
    let io =
      io::Error::new(io::ErrorKind::AddrInUse, "private-cause");
    let error = bind_failure(
      Path::new("private-root/authority-server.toml"),
      "authority.listen",
      "192.0.2.7:12678".parse().unwrap(),
      &io,
    );
    assert_eq!(error.code(), Code::StartupAddressInUse);
    let text = error.to_string();
    assert!(text.contains("工程　HTTPS 待受"));
    assert!(text.contains("設定項目　authority.listen"));
    assert!(text.contains("修正　"));
    for forbidden in ["192.0.2.7", "12678", "private"] {
      assert!(!text.contains(forbidden));
    }
  }
}
