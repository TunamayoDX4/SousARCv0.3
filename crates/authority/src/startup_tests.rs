use crate::config::PreparedConfig;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

fn startup(error: Failure) -> StartupError {
  match error {
    Failure::Startup(error) => error,
    Failure::Code(_) => panic!("unexpected diagnostic code"),
    Failure::ReportedTimeout => panic!("unexpected timeout"),
  }
}

fn load(
  layout: &Layout,
  command: &Command,
) -> Result<PreparedConfig, StartupError> {
  let config = match command {
    Command::Serve => AuthorityFile::read(layout)?,
    _ => AuthorityFile::read_for_maintenance(layout)?,
  };
  PreparedConfig::prepare(layout, config)
}
use super::*;
use std::{fs, process::Command as ProcessCommand};

struct TestConfig {
  _dir: tempfile::TempDir,
  layout: Layout,
}

impl TestConfig {
  fn from_toml(text: &str) -> Self {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path(), Role::Authority);
    fs::create_dir_all(layout.config_dir()).unwrap();
    fs::create_dir_all(layout.db()).unwrap();
    fs::create_dir_all(layout.log()).unwrap();
    #[cfg(unix)]
    {
      for dir in [layout.data(), layout.log()] {
        fs::set_permissions(
          dir,
          fs::Permissions::from_mode(0o700),
        )
        .unwrap();
      }
      fs::set_permissions(
        layout.db(),
        fs::Permissions::from_mode(0o700),
      )
      .unwrap();
    }
    fs::create_dir_all(layout.images()).unwrap();
    fs::write(layout.config(), text).unwrap();
    Self { _dir: dir, layout }
  }
}

fn settings(
  authority: &str,
  storage: &str,
  auth: &str,
) -> String {
  format!(
    r#"
[authority]
listen = "127.0.0.1:0"
cert = "cert.pem"
key = "key.pem"
client_ca = "client-ca.pem"
{authority}
[storage]
{storage}
[auth]
public_origin = "https://localhost:8443"
rp_id = "localhost"
{auth}
"#
  )
}

const FJALL: &str = "driver = \"fjall\"";

async fn assert_failure(
  config: &TestConfig,
  setting: &str,
  cause: &str,
) {
  for command in [
    Command::Serve,
    Command::Reindex {
      owner: Some("user".into()),
      owner_file: false,
    },
    Command::SeedSprites {
      owner: Some("user".into()),
      owner_file: false,
      fresh_keys: false,
    },
  ] {
    let error =
      run(command, config.layout.clone()).await.unwrap_err();
    let diagnostic = startup(error).to_string();
    assert!(diagnostic.contains("工程　"));
    assert!(diagnostic.contains("修正　"));
    assert!(
      !diagnostic
        .contains(config.layout.root().to_str().unwrap())
    );
    assert!(
      !diagnostic
        .contains(config.layout.config().to_str().unwrap())
    );
    assert!(
      diagnostic.contains(&format!("設定項目　{setting}"))
    );
    assert!(diagnostic.contains(cause));
    assert!(!diagnostic.contains("private-value"));
    assert!(
      !diagnostic
        .contains("SOUSARC_AUTHORITY_TEST_DATABASE_URL_")
    );
    assert!(
      fs::read_dir(config.layout.db())
        .unwrap()
        .next()
        .is_none()
    );
  }
}

#[tokio::test]
async fn invalid_logging_precedes_service_and_maintenance_storage()
 {
  let config = TestConfig::from_toml(&format!(
    "{}\n[logging]\naudit_days = 209",
    settings("", FJALL, "")
  ));
  assert_failure(&config, "logging", "合計以上").await;
  let config = TestConfig::from_toml(&format!(
    "{}\n[logging.rolling]\ninterval_seconds = 0",
    settings("", FJALL, "")
  ));
  assert_failure(
    &config,
    "logging.rolling.interval_seconds",
    "秒",
  )
  .await;
}

#[tokio::test]
async fn validates_browsing_limits_before_opening_storage() {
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
    (
      "max_document_bytes = 0",
      "authority.max_document_bytes",
      "文書の展開上限がゼロです",
    ),
  ] {
    let config =
      TestConfig::from_toml(&settings(value, FJALL, ""));
    assert_failure(&config, key, cause).await;
  }
}

#[tokio::test]
async fn identifies_conditional_smtp_errors_in_toml() {
  let mail = "smtp_host = \"localhost\"\nsmtp_tls = false\nmail_from = \"user@example.test\"";
  let config = TestConfig::from_toml(&settings(
    "",
    FJALL,
    &format!(
      "email_delivery_enabled = true\nsmtp_port = \"private-value\"\n{mail}",
    ),
  ));
  assert_failure(&config, "auth.smtp_port", "型").await;
  let config = TestConfig::from_toml(&settings(
    "",
    FJALL,
    &format!("email_delivery_enabled = true\n{mail}",),
  ));
  assert_failure(&config, "auth.smtp_port", "必須").await;
  let config = TestConfig::from_toml(&settings(
    "",
    &format!(
      "driver = \"postgresql\"\nurl_env = \"SOUSARC_AUTHORITY_TEST_DATABASE_URL_{}\"",
      uuid::Uuid::now_v7()
    ),
    &format!(
      "email_delivery_enabled = false\nsmtp_port = \"private-value\"\n{mail}",
    ),
  ));
  assert_failure(
    &config,
    "storage.url_env",
    "環境変数が設定されていません",
  )
  .await;
}

#[tokio::test]
async fn legacy_storage_paths_are_rejected_before_opening_any_db()
 {
  for path in [
    "\"private-value\"",
    "123",
    "{ old = \"private-value\" }",
  ] {
    let config = TestConfig::from_toml(&settings(
      "",
      &format!("{FJALL}\npath = {path}"),
      "",
    ));
    assert_failure(&config, "storage.path", "移行").await;
    assert!(
      !config
        .layout
        .config_dir()
        .join("private-value")
        .exists()
    );
  }
}

#[tokio::test]
async fn invalid_dictionary_and_image_paths_precede_db_opening()
{
  let config = TestConfig::from_toml(&settings(
    "search_dictionary = \"../private-value\"",
    FJALL,
    "",
  ));
  assert_failure(
    &config,
    "authority.search_dictionary",
    "辞書の指定が不正",
  )
  .await;

  let config = TestConfig::from_toml(&format!(
    "{}\n[images.storages.local]\nkind = \"filesystem\"\nroot = \"private-value\"",
    settings("", FJALL, ""),
  ));
  assert_failure(&config, "images", "画像の保存先").await;
  assert!(
    !config
      .layout
      .config_dir()
      .join("private-value")
      .exists()
  );
}

#[tokio::test]
async fn invalid_origin_does_not_initialize_the_database() {
  let config =
    TestConfig::from_toml(&settings("", FJALL, "").replace(
      "https://localhost:8443",
      "http://private-value",
    ));
  let diagnostic = startup(
    run(Command::Serve, config.layout.clone())
      .await
      .unwrap_err(),
  )
  .to_string();
  assert!(diagnostic.contains("auth.public_origin"));
  assert!(!diagnostic.contains("private-value"));
  assert!(
    !diagnostic
      .contains(config.layout.root().to_str().unwrap())
  );
  assert!(
    fs::read_dir(config.layout.db())
      .unwrap()
      .next()
      .is_none()
  );
}

#[tokio::test]
async fn tls_and_dictionary_use_their_deployed_directories() {
  let config = TestConfig::from_toml(&settings("", FJALL, ""));
  let error = startup(
    run(Command::Serve, config.layout.clone())
      .await
      .unwrap_err(),
  )
  .to_string();
  assert!(error.contains("工程　TLS の構成"));
  assert!(error.contains("設定項目　authority.client_ca"));
  assert!(
    error.contains("修正　") && error.contains("読み取り権限")
  );
  assert!(
    !error.contains(config.layout.root().to_str().unwrap())
  );
  assert!(!error.contains("client-ca.pem"));
  assert!(
    fs::read_dir(config.layout.db())
      .unwrap()
      .next()
      .is_none()
  );

  let config = TestConfig::from_toml(&settings(
    "search_dictionary = \"ipadic\"",
    FJALL,
    "",
  ));
  let error = startup(
    run(
      Command::Reindex {
        owner: Some("user".into()),
        owner_file: false,
      },
      config.layout.clone(),
    )
    .await
    .unwrap_err(),
  )
  .to_string();
  assert!(error.contains("工程　Lindera 辞書の初期化"));
  assert!(
    error.contains("設定項目　authority.search_dictionary")
  );
  assert!(
    error.contains("修正　") && error.contains("dictionaries")
  );
  assert!(
    !error.contains(config.layout.root().to_str().unwrap())
  );
  assert!(!error.contains("ipadic"));
  assert!(
    fs::read_dir(config.layout.db())
      .unwrap()
      .next()
      .is_none()
  );
}

#[tokio::test]
async fn database_uses_layout_directly_for_default_and_example_settings()
 {
  for input in [
    settings("", FJALL, ""),
    include_str!("../../../examples/local.toml").to_owned(),
  ] {
    let config = TestConfig::from_toml(&input);
    let prepared =
      load(&config.layout, &Command::Serve).unwrap();
    assert!(
      matches!(&prepared.storage, config::Database::Fjall(path) if path == &config.layout.db())
    );
    assert!(
      fs::read_dir(config.layout.db())
        .unwrap()
        .next()
        .is_none()
    );
    let opened = prepared
      .storage
      .open_observed(
        &config.layout.config(),
        &crate::test_support::logger(std::sync::Arc::default()),
      )
      .await
      .unwrap();
    assert!(
      fs::read_dir(config.layout.db())
        .unwrap()
        .next()
        .is_some()
    );
    opened.shutdown.close(WRITER_BUDGET).await.unwrap();
    assert!(
      !config.layout.config_dir().join("resources").exists()
    );
  }
}

#[test]
fn invalid_runtime_setting_exits_with_a_safe_diagnostic() {
  // Run the actual shared runtime initializer in a child test process:
  // environment mutation in a multithreaded test runner is unsafe.
  const CHILD: &str =
    "SOUSARC_AUTHORITY_RUNTIME_DIAGNOSTIC_CHILD";
  if std::env::var_os(CHILD).is_some() {
    let error = sousarc_transport::startup_runtime()
      .expect_err("invalid runtime setting");
    let _ = Failure::from(error).report();
    std::process::exit(1);
  }
  let result = ProcessCommand::new(std::env::current_exe().unwrap())
    .args(["--exact", "startup_tests::invalid_runtime_setting_exits_with_a_safe_diagnostic", "--nocapture"])
    .env(CHILD, "1")
    .env("TOKIO_WORKER_THREADS", "private-value")
    .output()
    .unwrap();
  let stderr = String::from_utf8(result.stderr).unwrap();
  assert_eq!(result.status.code(), Some(1));
  assert_eq!(
    stderr.matches("の起動に失敗しました。").count(),
    1
  );
  assert!(stderr.contains("設定項目　TOKIO_WORKER_THREADS"));
  assert!(stderr.contains("工程　実行環境の初期化"));
  assert!(stderr.contains("修正　1 以上の整数"));
  assert!(!stderr.contains("private-value"));
}

#[tokio::test]
async fn static_validation_precedes_environment_and_image_io() {
  let input = format!(
    "{}\n[images.storages.archive]\nkind = \"filesystem\"\n[images.storages.invalid]\nkind = \"filesystem\"\nroot = \"private-value\"",
    settings(
      "",
      "driver = \"postgresql\"\nurl_env = \"SOUSARC_AUTHORITY_TEST_DATABASE_URL_PRIVATE\"",
      "",
    )
  );
  let config = TestConfig::from_toml(&input);
  let expected = sousarc_config::validate(
    Role::Authority,
    &config.layout.config(),
    &input,
  )
  .unwrap_err()
  .to_string();
  let actual = startup(
    run(Command::Serve, config.layout.clone())
      .await
      .unwrap_err(),
  )
  .to_string();
  assert!(actual == expected);
  assert!(actual.contains("画像の保存先"));
  assert!(!actual.contains("private-value"));
  assert!(
    fs::read_dir(config.layout.images())
      .unwrap()
      .next()
      .is_none()
  );
  assert!(
    fs::read_dir(config.layout.db())
      .unwrap()
      .next()
      .is_none()
  );
}

#[test]
fn service_only_settings_can_be_repaired_while_maintenance_remains_available()
 {
  let defaults = settings("", FJALL, "");
  for input in [
    defaults.replace(
      "https://localhost:8443",
      "https://localhost:8443/",
    ),
    defaults.replace("cert.pem", ""),
  ] {
    let config = TestConfig::from_toml(&input);
    let layout = &config.layout;
    let diagnostic = sousarc_config::validate(
      Role::Authority,
      &layout.config(),
      &input,
    )
    .unwrap_err();
    let Err(error) = load(layout, &Command::Serve) else {
      panic!("invalid serving configuration")
    };
    assert!(error.to_string() == diagnostic.to_string());
    for command in [
      Command::Reindex {
        owner: Some("user".into()),
        owner_file: false,
      },
      Command::SeedSprites {
        owner: Some("user".into()),
        owner_file: false,
        fresh_keys: false,
      },
    ] {
      load(layout, &command).unwrap();
    }
    assert_eq!(fs::read_dir(layout.db()).unwrap().count(), 0);
  }
}

#[cfg(target_os = "linux")]
mod integration;
