use std::{fs, process::Command};

#[test]
fn invalid_worker_threads_reports_a_safe_repair_once() {
  for value in ["0", "fixture-runtime-value"] {
    let output =
      Command::new(env!("CARGO_BIN_EXE_sousarc-content"))
        .env("TOKIO_WORKER_THREADS", value)
        .args(["--config", "unused.toml"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(
      stderr
        .matches("sousarc-content の起動に失敗しました。")
        .count(),
      1
    );
    assert!(stderr.contains("設定項目　TOKIO_WORKER_THREADS"));
    assert!(stderr.contains("修正　1 以上の整数"));
    assert!(!stderr.contains(value));
  }
}

#[test]
fn invalid_authority_url_reports_a_safe_repair_once() {
  let dir = tempfile::tempdir().unwrap();
  let config = dir.path().join("content.toml");
  for authority_url in [
    "https://fixture-user:fixture-password@fixture.invalid:bad-port",
    "https://fixture-user:fixture-password@fixture.invalid",
  ] {
    fs::write(
      &config,
      format!(
        r#"[content]
listen = "127.0.0.1:0"
cert = "web.pem"
key = "web.key"
authority_url = "{authority_url}"
authority_ca = "authority-ca.pem"
client_cert = "client.pem"
client_key = "client.key"
ui_dir = "web"
"#
      ),
    )
    .unwrap();
    let output =
      Command::new(env!("CARGO_BIN_EXE_sousarc-content"))
        .env("TOKIO_WORKER_THREADS", "1")
        .arg("--config")
        .arg(&config)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(
      stderr
        .matches("sousarc-content の起動に失敗しました。")
        .count(),
      1
    );
    assert!(stderr.contains(&format!(
      "設定ファイル　{}",
      config.display()
    )));
    assert!(stderr.contains("設定項目　content.authority_url"));
    assert!(
      stderr.contains("修正　https://authority.example:8443")
    );
    for secret in
      ["fixture-user", "fixture-password", "fixture.invalid"]
    {
      assert!(!stderr.contains(secret));
    }
  }
}
