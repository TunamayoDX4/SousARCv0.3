use std::{fs, path::PathBuf, process::Command};
use uuid::Uuid;

struct TestConfig(PathBuf);

impl TestConfig {
  fn write(text: &str) -> Self {
    let dir = std::env::temp_dir()
      .join(format!("sousarc-authority-{}", Uuid::now_v7()));
    fs::create_dir(&dir).unwrap();
    let config = Self(dir.join("test.toml"));
    fs::write(&config.0, text).unwrap();
    config
  }
}

impl Drop for TestConfig {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(self.0.parent().unwrap());
  }
}

fn settings(authority: &str, auth: &str) -> String {
  format!(
    r#"
[authority]
listen = "127.0.0.1:0"
cert = "cert.pem"
key = "key.pem"
client_ca = "client-ca.pem"
{authority}
[storage]
driver = "postgresql"
url_env = "SOUSARC_AUTHORITY_TEST_DATABASE_URL"
[auth]
public_origin = "https://localhost:8443"
rp_id = "localhost"
{auth}
"#
  )
}

fn assert_failure(
  config: &TestConfig,
  args: &[&str],
  setting: &str,
  cause: &str,
) {
  let result =
    Command::new(env!("CARGO_BIN_EXE_sousarc-authority"))
      .args(args)
      .arg("--config")
      .arg(&config.0)
      .env_remove("SOUSARC_AUTHORITY_TEST_DATABASE_URL")
      .output()
      .unwrap();
  let stderr = String::from_utf8(result.stderr).unwrap();
  assert_eq!(result.status.code(), Some(1), "{stderr}");
  assert!(result.stdout.is_empty());
  assert_eq!(
    stderr.matches("の起動に失敗しました。").count(),
    1,
    "{stderr}"
  );
  assert!(
    stderr.contains(&format!(
      "設定ファイル　{}",
      config.0.display()
    )),
    "{stderr}"
  );
  assert!(
    stderr.contains(&format!("設定項目　{setting}")),
    "{stderr}"
  );
  assert!(stderr.contains(cause), "{stderr}");
  assert!(!stderr.contains("private-value"), "{stderr}");
  assert!(
    !stderr.contains("SOUSARC_AUTHORITY_TEST_DATABASE_URL"),
    "{stderr}"
  );
}

#[test]
fn validates_browsing_limits_before_opening_storage() {
  for (value, key, cause) in [
    (
      "session_idle_seconds = 0",
      "authority.session_idle_seconds",
      "範囲",
    ),
    (
      "session_max_idle_seconds = \"private-value\"",
      "authority.session_max_idle_seconds",
      "型",
    ),
    (
      "session_idle_seconds = 2\nsession_max_idle_seconds = 1",
      "authority.session_idle_seconds / authority.session_max_idle_seconds",
      "無操作期限が上限を超えています",
    ),
    (
      "session_max_idle_seconds = 1",
      "authority.session_idle_seconds / authority.session_max_idle_seconds",
      "無操作期限が上限を超えています",
    ),
  ] {
    let config = TestConfig::write(&settings(value, ""));
    assert_failure(&config, &["serve"], key, cause);
    assert_failure(
      &config,
      &["reindex", "--owner", "user"],
      key,
      cause,
    );
  }
}

#[test]
fn identifies_conditional_smtp_errors_in_toml() {
  let mail = "smtp_host = \"localhost\"\nsmtp_tls = false\nmail_from = \"user@example.test\"";
  let config = TestConfig::write(&settings(
    "",
    &format!(
      "email_delivery_enabled = true\nsmtp_port = \"private-value\"\n{mail}",
    ),
  ));
  assert_failure(&config, &["serve"], "auth.smtp_port", "型");
  let config = TestConfig::write(&settings(
    "",
    &format!("email_delivery_enabled = true\n{mail}",),
  ));
  assert_failure(&config, &["serve"], "auth.smtp_port", "必須");
  let config = TestConfig::write(&settings(
    "",
    &format!(
      "email_delivery_enabled = false\nsmtp_port = \"private-value\"\n{mail}",
    ),
  ));
  assert_failure(
    &config,
    &["serve"],
    "storage.url_env",
    "環境変数が設定されていません",
  );
}

#[test]
fn invalid_runtime_setting_exits_with_a_safe_diagnostic() {
  let result =
    Command::new(env!("CARGO_BIN_EXE_sousarc-authority"))
      .arg("serve")
      .env("TOKIO_WORKER_THREADS", "private-value")
      .output()
      .unwrap();
  let stderr = String::from_utf8(result.stderr).unwrap();
  assert_eq!(result.status.code(), Some(1), "{stderr}");
  assert_eq!(
    stderr.matches("の起動に失敗しました。").count(),
    1,
    "{stderr}"
  );
  assert!(
    stderr.contains("設定項目　TOKIO_WORKER_THREADS"),
    "{stderr}"
  );
  assert!(stderr.contains("正の整数"), "{stderr}");
  assert!(!stderr.contains("private-value"), "{stderr}");
}
