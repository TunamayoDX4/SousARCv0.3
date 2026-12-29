use serde::de::DeserializeOwned;
use serde_path_to_error::{Path as SerdePath, Segment};
use sousarc_startup::{StartupError, io_cause};
use std::{fs, io, path::Path};

pub fn settings<T: DeserializeOwned>(
  file: &Path,
) -> Result<T, StartupError> {
  let input = fs::read_to_string(file).map_err(|error| {
    let repair = match error.kind() {
      io::ErrorKind::InvalidData => "設定ファイルを UTF-8 で保存してください。",
      io::ErrorKind::PermissionDenied => "起動ユーザーに設定ファイルの読み取り権限を付けてください。",
      _ => "配備ルートの etc/sousarc 内に設定ファイルがあることを確認してください。ルートは --sousarc-root-dir または SOUSARC_ROOT_DIR で指定できます。",
    };
    StartupError::new(
      "設定ファイルの読み取り",
      format!("設定ファイルを読めません。{}", io_cause(&error)),
      repair,
    ).with_config(file)
  })?;
  decode(file, &input)
}

pub fn decode<T: DeserializeOwned>(
  file: &Path,
  input: &str,
) -> Result<T, StartupError> {
  let deserializer = toml::de::Deserializer::parse(input).map_err(|error| {
    // Parser and Serde messages can include values. Match known diagnostics,
    // but never forward their text or an excerpt of the input.
    let message = error.message();
    let (cause, repair) = if message.starts_with("duplicate key")
      || message.starts_with("duplicate table") {
      ("同じ TOML の項目またはテーブルが複数回定義されています。", "該当項目を一か所にまとめてください。")
    } else if message.starts_with("invalid basic string")
      || message.starts_with("invalid literal string") {
      ("TOML の文字列を読み取れません。", "引用符が対になっているか、二重引用符内のエスケープが正しいか確認してください。")
    } else {
      ("TOML の構文を読み取れません。", "示された位置の前後で、項目名と値の間の =、引用符、括弧を確認してください。")
    };
    located(StartupError::new("TOML の解析", cause, repair).with_config(file), input, &error)
  })?;
  serde_path_to_error::deserialize(deserializer).map_err(|error| {
    let inner = error.inner();
    let message = inner.message();
    let parent = map_path(error.path());
    let missing = message.strip_prefix("missing field `").and_then(|tail| tail.split('`').next());
    let explicit = message.strip_prefix("invalid setting ");
    let candidate = if let Some(field) = missing {
      if parent.is_empty() { field.to_owned() } else { format!("{parent}.{field}") }
    } else if let Some(setting) = explicit {
      // Conditional SMTP decoding occurs after Serde finishes the auth table.
      setting.to_owned()
    } else if parent == "storage" {
      // Internally tagged enums can report a field failure against the table.
      match message.rsplit_once(", expected ").map(|(_, expected)| expected) {
        Some("variant identifier" | "`postgresql` or `fjall`") => "storage.driver",
        Some("path string") => "storage.path",
        Some("a string") => "storage.url_env",
        _ => &parent,
      }.to_owned()
    } else {
      parent.clone()
    };
    let setting = hint(&candidate).map(|repair| (candidate.as_str(), repair))
      .or_else(|| known_parent_hint(&parent));
    let cause = if missing.is_some() {
      "必須の設定項目がありません。"
    } else if message.starts_with("unknown variant ") {
      "対応していない選択肢です。"
    } else if message.starts_with("unknown field ") {
      "このテーブルに指定できない項目があります。"
    } else if message.starts_with("invalid type:") || explicit.is_some() {
      "設定値の型または範囲が正しくありません。"
    } else {
      "設定値の形式または範囲が正しくありません。"
    };
    let repair = setting.map(|(_, repair)| repair).unwrap_or(
      "該当箇所の項目名、値の型、必須項目を設定例と照合してください。"
    );
    let mut diagnostic = StartupError::new("設定項目の読み取り", cause, repair).with_config(file);
    if let Some((key, _)) = setting {
      diagnostic = diagnostic.with_setting(key);
    }
    // Some errors have only the table's span rather than a value's span.
    if missing.is_none() && explicit.is_none()
      && (candidate == parent || candidate == "storage.driver")
    {
      diagnostic = located(diagnostic, input, inner);
    }
    diagnostic
  })
}

fn map_path(path: &SerdePath) -> String {
  path
    .iter()
    .filter_map(|segment| match segment {
      Segment::Map { key } => Some(key.as_str()),
      _ => None,
    })
    .collect::<Vec<_>>()
    .join(".")
}

fn located(
  mut diagnostic: StartupError,
  input: &str,
  error: &toml::de::Error,
) -> StartupError {
  if let Some(span) = error.span() {
    let mut offset = span.start.min(input.len());
    while !input.is_char_boundary(offset) {
      offset -= 1;
    }
    let prefix = &input[..offset];
    let line =
      prefix.bytes().filter(|&byte| byte == b'\n').count() + 1;
    let column = prefix
      .rsplit('\n')
      .next()
      .unwrap_or_default()
      .chars()
      .count()
      + 1;
    diagnostic = diagnostic.with_position(line, column);
  }
  diagnostic
}

// A map key can contain arbitrary operator-provided text. Emit only
// setting names from the same allowlist used for ordinary diagnostics.
fn known_parent_hint(
  mut key: &str,
) -> Option<(&str, &'static str)> {
  loop {
    if let Some(repair) = hint(key) {
      return Some((key, repair));
    }
    key = key.rsplit_once('.')?.0;
  }
}

// These are help strings for project settings, not a second source of
// validation rules. The real configuration types still decide what is valid.
fn hint(key: &str) -> Option<&'static str> {
  Some(match key {
    "authority" | "content" | "auth" | "storage" | "images" => {
      "設定例に沿って、この名前のテーブルと必須項目を記述してください。"
    }
    "authority.listen" => {
      "IP アドレスとポートを文字列で指定してください。例 listen = \"127.0.0.1:9443\"。"
    }
    "content.listen" => {
      "IP アドレスとポートを文字列で指定してください。例 listen = \"127.0.0.1:8443\"。"
    }
    "authority.cert"
    | "authority.key"
    | "authority.client_ca"
    | "content.cert"
    | "content.key"
    | "content.authority_ca"
    | "content.client_cert"
    | "content.client_key" => {
      "対応する PEM ファイルのパスを文字列で指定してください。相対パスは設定ファイルのディレクトリが基準です。"
    }
    "content.public_url" => {
      "公開先を HTTPS URL で指定してください。例 public_url = \"https://example.test/sousarcv3\"。直下ではキーを省略できます。"
    }
    "content.authority_url" => {
      "権威サーバーの HTTPS オリジンを指定してください。例 authority_url = \"https://localhost:9443\"。"
    }
    "content.ui_dir" => {
      "ui_dir を削除してください。配備ルートの usr/share/sousarc/frontend を使います。"
    }
    "content.handle_store" => {
      "handle_store を削除してください。配備ルートの var/lib/sousarc/content/db を使います。"
    }
    "authority.search_dictionary"
    | "content.search_dictionary" => {
      "usr/share/sousarc/dictionaries 内に展開した辞書のディレクトリ名を指定してください。例 search_dictionary = \"lindera-ipadic\"。"
    }
    "authority.max_document_bytes" => {
      "バイト数を正の整数で指定してください。例 max_document_bytes = 134217728。"
    }
    "images.storages" => {
      "画像ストレージの保存先名、kind と保存方式ごとの項目を設定例と照合してください。"
    }
    "images.max_upload_bytes" => {
      "バイト数を正の整数で指定してください。例 max_upload_bytes = 33554432。"
    }
    "authority.max_relation_hops" => {
      "1〜4294967295 の整数を指定してください。例 max_relation_hops = 8。"
    }
    "authority.batch_export_enabled" => {
      "文書の一括取得の有効・無効を真偽値で指定してください。例 batch_export_enabled = false。"
    }
    "authority.session_idle_seconds" => {
      "無操作期限を秒単位の正の整数で指定してください。例 session_idle_seconds = 86400。"
    }
    "authority.session_max_idle_seconds" => {
      "無操作期限の上限を秒単位の正の整数で指定してください。例 session_max_idle_seconds = 604800。"
    }
    "storage.driver" => {
      "driver = \"fjall\" または driver = \"postgresql\" を指定してください。"
    }
    "storage.path" => {
      "path を削除してください。配備ルートの var/lib/sousarc/authority/db を使います。"
    }
    "storage.url_env" => {
      "接続 URL を格納する環境変数の名前を指定してください。例 url_env = \"SOUSARC_DATABASE_URL\"。"
    }
    "auth.public_path" => {
      "配置パスを末尾のスラッシュなしで指定してください。例 public_path = \"/sousarcv3\"。直下ではキーを省略してください。"
    }
    "auth.public_origin" => {
      "ブラウザーからアクセスする HTTPS オリジンを指定してください。例 public_origin = \"https://localhost:8443\"。"
    }
    "auth.rp_id" => {
      "公開オリジンに対応する WebAuthn のホスト名を指定してください。例 rp_id = \"localhost\"。"
    }
    "auth.api_verifier" | "auth.api_verifier.enabled" => {
      "[auth.api_verifier] の enabled に \"http\" と \"mcp\" から選んだ配列を指定してください。例 enabled = [\"http\", \"mcp\"]。"
    }
    "auth.email_delivery_enabled" => {
      "メール配送の有効・無効を真偽値で指定してください。例 email_delivery_enabled = false。"
    }
    "auth.smtp_host" => {
      "SMTP サーバーのホスト名を文字列で指定してください。例 smtp_host = \"smtp.example.test\"。"
    }
    "auth.smtp_port" => {
      "SMTP のポートを 1〜65535 の整数で指定してください。例 smtp_port = 587。"
    }
    "auth.smtp_tls" => {
      "TLS の有効・無効を真偽値で指定してください。例 smtp_tls = true。"
    }
    "auth.mail_from" => {
      "送信元メールアドレスを指定してください。例 mail_from = \"sousarc@example.test\"。"
    }
    "auth.smtp_username_env" | "auth.smtp_password_env" => {
      "SMTP 認証に使うユーザー名とパスワードの環境変数名を組で指定してください。"
    }
    _ => return None,
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde::Deserialize;
  use std::net::SocketAddr;

  #[derive(Debug, Deserialize)]
  struct Config {
    authority: Authority,
  }

  #[derive(Debug, Deserialize)]
  struct Authority {
    listen: SocketAddr,
  }

  #[test]
  fn shows_field_and_position_without_value() {
    let file = Path::new("sousarc.toml");
    let input =
      "# 日本語\n[authority]\nlisten = \"private-value\"";
    let error =
      decode::<Config>(file, input).unwrap_err().to_string();
    assert!(
      error.contains("sousarc.toml（3行、10列）"),
      "{error}"
    );
    assert!(
      error.contains("設定項目　authority.listen"),
      "{error}"
    );
    assert!(
      error.contains("listen = \"127.0.0.1:9443\""),
      "{error}"
    );
    assert!(!error.contains("private-value"), "{error}");

    let error = decode::<Config>(file, "[authority]")
      .unwrap_err()
      .to_string();
    assert!(error.contains("必須"));
    assert!(error.contains("authority.listen"));

    let config = decode::<Config>(
      file,
      "[authority]\nlisten = \"127.0.0.1:9443\"",
    )
    .unwrap();
    assert_eq!(config.authority.listen.port(), 9443);
  }

  #[test]
  fn syntax_diagnostic_omits_input_line() {
    let error = decode::<Config>(
      Path::new("sousarc.toml"),
      "[authority]\nlisten = \"private-value\n",
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("TOML の解析"));
    assert!(error.contains("2行"));
    assert!(error.contains("引用符"));
    assert!(!error.contains("private-value"));
  }
}
