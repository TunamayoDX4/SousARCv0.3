//! Shared diagnostics for startup failures. Text passed to this type is
//! intended for the terminal and service journal.
use std::{
  fmt,
  io::{self, Write},
  net::SocketAddr,
  path::{Path, PathBuf},
  process::ExitCode,
};

#[derive(Debug)]
pub struct StartupError {
  stage: &'static str,
  location: Option<Box<StartupLocation>>,
  cause: String,
  repair: String,
  note: Option<String>,
}

// Keep optional location details out of every Result's inline size.
#[derive(Debug, Default)]
struct StartupLocation {
  config: Option<PathBuf>,
  position: Option<(usize, usize)>,
  setting: Option<String>,
  target: Option<String>,
}

impl StartupError {
  pub fn new(
    stage: &'static str,
    cause: impl Into<String>,
    repair: impl Into<String>,
  ) -> Self {
    Self {
      stage,
      location: None,
      cause: cause.into(),
      repair: repair.into(),
      note: None,
    }
  }

  fn location_mut(&mut self) -> &mut StartupLocation {
    self.location.get_or_insert_default()
  }

  pub fn with_config(mut self, path: &Path) -> Self {
    self.location_mut().config = Some(path.to_owned());
    self
  }

  pub fn with_setting(
    mut self,
    setting: impl Into<String>,
  ) -> Self {
    self.location_mut().setting = Some(setting.into());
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
    target: impl fmt::Display,
  ) -> Self {
    self.location_mut().target =
      Some(escape(&target.to_string()));
    self
  }

  pub fn with_note(mut self, note: impl Into<String>) -> Self {
    self.note = Some(note.into());
    self
  }

  pub fn report(&self, program: &str) -> ExitCode {
    let _ = writeln!(
      io::stderr().lock(),
      "{program} の起動に失敗しました。\n{self}"
    );
    ExitCode::FAILURE
  }

  pub fn warn(&self, program: &str) {
    let _ = writeln!(
      io::stderr().lock(),
      "{program} の起動時の警告\n{self}"
    );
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
      write!(
        f,
        "設定ファイル　{}",
        escape(&path.to_string_lossy())
      )?;
      if let Some((line, column)) = self.position {
        write!(f, "（{line}行、{column}列）")?;
      }
      writeln!(f)?;
    }
    if let Some(setting) = &self.setting {
      writeln!(f, "設定項目　{}", escape(setting))?;
    }
    if let Some(target) = &self.target {
      writeln!(f, "対象　{target}")?;
    }
    Ok(())
  }
}

impl std::error::Error for StartupError {}

fn escape(value: &str) -> String {
  let mut safe = String::new();
  for ch in value.chars() {
    if ch.is_control() {
      safe.extend(ch.escape_debug());
    } else {
      safe.push(ch);
    }
  }
  safe
}

/// Describe an I/O failure without forwarding an arbitrary error message.
pub fn io_cause(error: &io::Error) -> String {
  use io::ErrorKind::*;
  let kind = match error.kind() {
    NotFound => "ファイルやディレクトリが見つかりません",
    PermissionDenied => "アクセス権限がありません",
    AlreadyExists => "同名のファイルやディレクトリが存在します",
    NotADirectory => "パスの途中にディレクトリ以外があります",
    IsADirectory => {
      "ファイルの代わりにディレクトリが指定されています"
    }
    AddrInUse => {
      "別のプロセスがアドレスまたはポートを使用中です"
    }
    AddrNotAvailable => {
      "このホストでは指定のアドレスを使用できません"
    }
    InvalidData => "入力データの形式が正しくありません",
    StorageFull => "保存先の空き容量がありません",
    ReadOnlyFilesystem => "ファイルシステムが読み取り専用です",
    _ => "入出力処理に失敗しました",
  };
  match error.raw_os_error() {
    Some(code) => format!("{kind}（OS エラー {code}）"),
    None => kind.to_owned(),
  }
}

pub fn bind_failure(
  config: &Path,
  setting: &'static str,
  address: SocketAddr,
  error: &io::Error,
) -> StartupError {
  let repair = match error.kind() {
    io::ErrorKind::AddrInUse => {
      "そのポートを使用中のプロセスを確認するか、listen に空いているポートを指定してください。"
    }
    io::ErrorKind::AddrNotAvailable => {
      "このホストに割り当てられている IP アドレスとポートを指定してください。開発環境では 127.0.0.1 を使えます。"
    }
    io::ErrorKind::PermissionDenied => {
      "実行ユーザーに待受が許可されたポートを指定してください。開発環境では 8443 などを使えます。"
    }
    _ => {
      "listen の IP アドレスとポート、実行ユーザーの権限を確認してください。"
    }
  };
  let diagnostic =
    StartupError::new("HTTPS 待受", io_cause(error), repair)
      .with_config(config)
      .with_setting(setting)
      .with_target(address);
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
  StartupError::new(
    "実行環境の初期化",
    format!(
      "非同期ランタイムを開始できません。{}",
      io_cause(error)
    ),
    "実行ユーザーのスレッド上限とシステムの空きメモリーを確認してください。",
  )
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn diagnostic_without_location_has_no_blank_lines() {
    let error = StartupError::new("起動", "失敗", "再試行");
    assert_eq!(
      error.to_string(),
      "工程　起動\n原因　失敗\n修正　再試行"
    );
  }

  #[test]
  fn location_details_can_be_added_by_different_callers() {
    let error = StartupError::new("設定", "不正", "再確認")
      .with_target("host\tname")
      .with_setting("key\rname")
      .with_position(3, 10);
    let error = error
      .with_config(Path::new("a\nb.toml"))
      .with_note("再起動が必要");
    assert_eq!(
      error.to_string(),
      "工程　設定\n\
       設定ファイル　a\\nb.toml（3行、10列）\n\
       設定項目　key\\rname\n\
       対象　host\\tname\n\
       原因　不正\n\
       修正　再確認\n\
       補足　再起動が必要"
    );
  }
}
