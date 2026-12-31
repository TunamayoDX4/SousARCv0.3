use super::*;
use sousarc_layout::Layout;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::fs;

// The Rust test harness prints the Debug representation of returned
// errors. Discard fixture and subprocess errors before that boundary.
#[derive(Debug)]
pub(super) struct TestFailure;

impl<E: Into<anyhow::Error>> From<E> for TestFailure {
  fn from(_: E) -> Self {
    Self
  }
}

pub(super) const AUTHORITY: &str = r#"
[authority]
listen = "127.0.0.1:9443"
cert = "tls/authority.pem"
key = "tls/authority.key"
client_ca = "tls/client-ca.pem"
[storage]
driver = "fjall"
[auth]
public_origin = "https://localhost:8443"
rp_id = "localhost"
"#;

pub(super) const CONTENT: &str = r#"
[content]
listen = "127.0.0.1:8443"
cert = "tls/web.pem"
key = "tls/web.key"
authority_url = "https://localhost:9443"
authority_ca = "tls/authority-ca.pem"
client_cert = "tls/client.pem"
client_key = "tls/client.key"
"#;

fn unsafe_env_names() -> String {
  let database = AUTHORITY.replace(
    "driver = \"fjall\"",
    "driver = 'postgresql'\nurl_env = 'postgresql://user:private-db@example.invalid/db'",
  );
  format!(
    r#"{database}
email_delivery_enabled = true
smtp_host = "localhost"
smtp_port = 1025
smtp_tls = false
mail_from = "sender@example.test"
smtp_username_env = "https://private-user.invalid"
smtp_password_env = "private-password\u001B[31m"

[images.storages."https://user:private-storage@example.invalid"]
kind = "s3"
endpoint = "https://example.invalid"
region = "local"
bucket = "images"
access_key_env = "-----BEGIN PRIVATE KEY-----private-access"
secret_key_env = "postgresql://user:private-db@example.invalid/db"
"#
  )
}

fn assert_env_warnings(report: &Report) {
  assert_eq!(report.failures, 0);
  let output = report.lines().join("\n");
  for secret in ["private-", "://", "-----BEGIN", "\x1b"] {
    assert!(!output.contains(secret));
  }
  for key in [
    "storage.url_env",
    "auth.smtp_username_env",
    "auth.smtp_password_env",
    "images.storages.*.access_key_env",
    "images.storages.*.secret_key_env",
  ] {
    assert!(report.lines().iter().any(|line| {
      line.starts_with("警告")
        && line.contains(key)
        && line.contains("環境変数名")
    }));
  }
}

#[test]
fn report_formats_only_classified_problems_and_warnings()
-> Result<(), TestFailure> {
  let mut report = Report::default();
  report.check(Label::ReadConfig(Role::Authority), Ok(()));
  for error in [
    anyhow::anyhow!("private-cause\nprivate-path"),
    std::io::Error::new(
      std::io::ErrorKind::PermissionDenied,
      "private-io",
    )
    .into(),
  ] {
    assert!(
      report
        .check::<()>(
          Label::ReadConfig(Role::Content),
          Err(Problem::classify(error)),
        )
        .is_none()
    );
  }
  report.unchecked(Detail::StoredSchema);
  report.warn(Detail::DictionaryRelay);
  assert_eq!(report.failures(), 2);
  assert!(
    report.lines()
      == [
        "正常  authority の設定読込",
        "失敗  content の設定読込\n対象の配置・設定と読取権限を確認してください。",
        "失敗  content の設定読込\nアクセス権限がありません",
        "未確認  既存 DB・保存済み文書のスキーマ版",
        "警告  content.search_dictionary の IPADIC ミラーを読み込めません。権威サーバーへ中継します。",
      ]
  );
  let display = report.to_string();
  assert!(display == "検証失敗 2 項目
　正常  authority の設定読込
　失敗  content の設定読込
　対象の配置・設定と読取権限を確認してください。
　失敗  content の設定読込
　アクセス権限がありません
　未確認  既存 DB・保存済み文書のスキーマ版
　警告  content.search_dictionary の IPADIC ミラーを読み込めません。権威サーバーへ中継します。");
  assert!(format!("{report:?}") == display);
  let mut warnings = Vec::new();
  report.write_warnings_to(&mut warnings)?;
  assert!(warnings == "警告  content.search_dictionary の IPADIC ミラーを読み込めません。権威サーバーへ中継します。\n".as_bytes());
  Ok(())
}

#[test]
fn environment_groups_known_keys_and_hides_unknown_settings()
-> Result<(), TestFailure> {
  let mut config = sousarc_config::validate(
    Role::Authority,
    Path::new("authority-server.toml"),
    &unsafe_env_names(),
  )?;
  config
    .environment
    .get_mut("postgresql://user:private-db@example.invalid/db")
    .expect("shared database and S3 fixture")
    .insert("private-key\nprivate-value");
  let mut report = Report::default();
  environment(&mut report, Role::Authority, &config, true);
  assert_env_warnings(&report);
  let lines = report.lines();
  assert!(lines.iter().any(|line| {
    line == "警告  authority images.storages.*.secret_key_env、設定項目（非表示）、storage.url_env 環境変数名を確認してください。"
  }));
  let mut warnings = Vec::new();
  report.write_warnings_to(&mut warnings)?;
  assert!(
    !String::from_utf8_lossy(&warnings).contains("private-")
  );
  assert!(!report.to_string().contains("private-"));
  Ok(())
}

#[test]
fn config_warns_for_hidden_names_without_checking_the_process()
-> Result<(), TestFailure> {
  let dir = tempfile::tempdir()?;
  let path = dir.path().join("authority-server.toml");
  let text = unsafe_env_names();
  fs::write(&path, &text)?;
  let report = inspect(&Check::Config {
    path: path.clone(),
    role: None,
  })?;
  assert_env_warnings(&report);
  assert!(
    !report.lines().join("\n").contains("現在のプロセス")
  );
  report.finish()?;
  assert!(fs::read_to_string(path)? == text);
  Ok(())
}

#[test]
fn config_path_stays_hidden_in_both_load_and_validation_errors()
-> Result<(), TestFailure> {
  let dir = tempfile::tempdir()?;
  let root = dir
    .path()
    .join("-----BEGIN PRIVATE KEY-----private-path");
  let path = root.join("authority-server.toml");
  let check = Check::Config {
    path: path.clone(),
    role: None,
  };
  let error =
    inspect(&check).expect_err("missing config must fail");
  assert!(!format!("{error:#}").contains("private-path"));
  fs::create_dir_all(root)?;
  fs::write(path, AUTHORITY.replace("tls/authority.key", ""))?;
  let report = inspect(&check)?;
  let output = report.lines().join("\n");
  assert_eq!(report.failures, 1);
  assert!(output.contains("authority.key"));
  assert!(!output.contains("private-path"));
  Ok(())
}

#[cfg(unix)]
#[test]
fn normalized_url_in_config_path_is_still_hidden()
-> Result<(), TestFailure> {
  let dir = tempfile::tempdir()?;
  let root = dir
    .path()
    .join("https://user:private-path@example.invalid");
  fs::create_dir_all(&root)?;
  let path = root.join("authority-server.toml");
  fs::write(&path, "[authority")?;
  let report = inspect(&Check::Config { path, role: None })?;
  assert_eq!(report.failures, 1);
  let output = report.lines().join("\n");
  assert!(!output.contains("private-path"));
  Ok(())
}

#[test]
fn config_checks_original_without_repairing_or_exposing_values()
-> Result<(), TestFailure> {
  let dir = tempfile::tempdir()?;
  let path = dir.path().join("authority-server.toml");
  fs::write(&path, AUTHORITY)?;
  run(&Check::Config {
    path: path.clone(),
    role: None,
  })?;
  for text in [
    AUTHORITY.replace("key = \"tls/authority.key\"\n", ""),
    AUTHORITY.replace("127.0.0.1:9443", "private-value"),
    format!("{AUTHORITY}\nprivate = \"private-value"),
  ] {
    fs::write(&path, &text)?;
    let mut report = Report::default();
    let sources = settings::existing(&path, None)?;
    assert!(
      validate_source(&mut report, &sources[0]).is_none()
    );
    assert_eq!(report.failures, 1);
    assert!(
      !report.lines().join("\n").contains("private-value")
    );
    assert!(
      run(&Check::Config {
        path: path.clone(),
        role: None
      })
      .is_err()
    );
    assert!(fs::read_to_string(&path)? == text);
  }
  Ok(())
}

#[test]
fn config_checks_both_original_files_and_can_select_one()
-> Result<(), TestFailure> {
  let dir = tempfile::tempdir()?;
  let a = Layout::new(dir.path(), Role::Authority);
  let c = Layout::new(dir.path(), Role::Content);
  fs::create_dir_all(a.config_dir())?;
  fs::create_dir_all(c.config_dir())?;
  fs::write(a.config(), AUTHORITY)?;
  fs::write(c.config(), CONTENT)?;
  let check = |role| {
    run(&Check::Config {
      path: dir.path().to_owned(),
      role,
    })
  };
  check(None)?;
  fs::write(c.config(), "[content]\n")?;
  check(Some(Role::Authority))?;
  assert!(check(Some(Role::Content)).is_err());
  assert!(check(None).is_err());
  assert!(fs::read_to_string(c.config())? == "[content]\n");
  Ok(())
}

#[test]
fn config_compares_normalized_public_urls_without_rewriting_them()
-> Result<(), TestFailure> {
  let dir = tempfile::tempdir()?;
  let a = dir.path().join("authority-server.toml");
  let c = dir.path().join("content-server.toml");
  let inspect_pair = |role| {
    inspect(&Check::Config {
      path: dir.path().to_owned(),
      role,
    })
  };
  let authority =
    AUTHORITY.replace("localhost:8443", "localhost");
  for (path, url, mismatch) in [
    ("", "", None),
    ("", "https://LOCALHOST:443/", None),
    ("/apps/Arc", "https://LOCALHOST:443/apps/Arc/", None),
    ("/apps/Arc", "https://localhost/apps/Arc", None),
    ("/apps/Arc", "", Some("auth.public_path")),
    (
      "",
      "https://localhost/apps/Arc",
      Some("auth.public_path"),
    ),
    (
      "/apps/Arc",
      "https://localhost/apps/arc",
      Some("auth.public_path"),
    ),
    (
      "/apps/Arc",
      "https://other.test/apps/Arc",
      Some("auth.public_origin"),
    ),
    (
      "/apps/Arc",
      "https://localhost:8443/apps/Arc",
      Some("auth.public_origin"),
    ),
  ] {
    let mut auth = authority.clone();
    if !path.is_empty() {
      auth.push_str(&format!("public_path = {path:?}\n"));
    }
    let mut content = CONTENT.to_owned();
    if !url.is_empty() {
      content.push_str(&format!("public_url = {url:?}\n"));
    }
    fs::write(&a, &auth)?;
    fs::write(&c, &content)?;
    let report = inspect_pair(None)?;
    let output = report.lines().join("\n");
    assert_eq!(
      report.failures,
      usize::from(mismatch.is_some())
    );
    assert!(output.contains("content.public_url"));
    assert!(!output.contains("://"));
    if let Some(key) = mismatch {
      assert!(
        output.contains("不一致") && output.contains(key)
      );
    }
    assert!(fs::read_to_string(&a)? == auth);
    assert!(fs::read_to_string(&c)? == content);
  }
  for role in Role::ALL {
    let report = inspect_pair(Some(role))?;
    assert_eq!(report.failures, 0);
    assert!(report.lines().iter().any(|line| {
      line.starts_with("未確認")
        && line.contains("content.public_url")
        && line.contains("auth.public_path")
    }));
  }
  // The authority must use the canonical origin even for the default port.
  fs::write(&a, AUTHORITY.replace(":8443", ":443"))?;
  let report = inspect_pair(None)?;
  assert_eq!(report.failures, 1);
  assert!(
    report.lines().join("\n").contains("auth.public_origin")
  );
  Ok(())
}

#[cfg(unix)]
mod signed {
  use super::*;
  use crate::permissions::Policy;
  use sousarc_layout::{Paths, signature};
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;
  use std::collections::BTreeMap;

  fn info(
    role: Role,
    web: bool,
    version: Option<u8>,
  ) -> BuildInfo {
    let json = serde_json::json!({
      "schema_version": if version.is_some() { 2 } else { 1 },
      "ssdf_schema_version": version,
      "component": role,
      "version": "0.3.0", "built_at": "2026-01-01T00:00:00Z",
      "git": {"commit": "0".repeat(40), "dirty": false},
      "environment": {"os":"linux","arch":"x86_64","rustc":"test","cargo":"test","target":"host"},
      "build": {"command":"deploy","mode":"deployment","target": if web {"web"} else {role.name()},"release":false,"destination":"test"},
      "paths": Paths::for_role(role),
    });
    BuildInfo::decode(json.to_string().as_bytes(), role)
      .unwrap_or_else(|_| panic!("invalid build fixture"))
  }

  fn prepare(
    root: &Path,
    versions: &BTreeMap<Role, Option<u8>>,
    web_version: Option<u8>,
  ) -> Result<()> {
    let missing = root.join("missing");
    let roles: Vec<_> = versions.keys().copied().collect();
    signature::stage_keys(&missing, root, &roles)?;
    let policy = Policy::new(false, &roles)?;
    for (&role, &version) in versions {
      let layout = Layout::new(root, role);
      for dir in [
        layout.bin(),
        layout.info(),
        layout.config_dir(),
        layout.tls(),
        layout.db(),
        layout.connect_keys().join("private"),
        layout.connect_keys().join("public"),
        layout.log(),
        layout.cache(),
        layout.dictionaries(),
      ]
      .into_iter()
      .chain(layout.logging_directories())
      {
        fs::create_dir_all(dir)?;
      }
      let bytes =
        serde_json::to_vec_pretty(&info(role, false, version))?;
      fs::write(layout.build_info(), &bytes)?;
      // A signed file with embedded build metadata is enough for inspection;
      // the test would fail if this were ever executed as a server.
      fs::write(layout.executable(), bytes)?;
      match role {
        Role::Authority => {
          fs::create_dir_all(layout.images())?;
          fs::write(layout.config(), AUTHORITY)?;
        }
        Role::Content => {
          fs::write(layout.config(), CONTENT)?;
          fs::create_dir_all(layout.frontend().join("assets"))?;
          fs::write(
            layout.frontend().join("index.html"),
            b"test",
          )?;
          fs::write(
            layout.frontend().join("assets/test.wasm"),
            b"test",
          )?;
          fs::write(
            layout.frontend().join("assets/test.js"),
            b"test",
          )?;
          fs::write(
            layout.web_info(),
            serde_json::to_vec_pretty(&info(
              role,
              true,
              web_version,
            ))?,
          )?;
          for child in ["images", "fonts", "sounds"] {
            fs::create_dir_all(layout.assets().join(child))?;
          }
        }
      }
      signature::sign(&missing, root, role)?;
    }
    fn apply_tree(
      root: &Path,
      dir: &Path,
      policy: &Policy,
    ) -> Result<()> {
      for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
          apply_tree(root, &entry.path(), policy)?;
        }
        policy.apply(root, &entry.path())?;
      }
      Ok(())
    }
    apply_tree(root, root, &policy)
  }

  #[test]
  fn ssdf_checks_signed_server_and_web_versions_without_opening_db()
  -> Result<(), TestFailure> {
    let expected = sousarc_ssdf::SCHEMA_VERSION;
    for (a, c, web, success) in [
      (Some(expected), Some(expected), Some(expected), true),
      (
        Some(expected),
        Some(expected),
        Some(expected - 1),
        false,
      ),
      (None, Some(expected), Some(expected + 1), false),
      (
        Some(expected + 1),
        Some(expected + 1),
        Some(expected + 1),
        false,
      ),
    ] {
      let dir = tempfile::tempdir()?;
      prepare(
        dir.path(),
        &[(Role::Authority, a), (Role::Content, c)].into(),
        web,
      )?;
      let database =
        Layout::new(dir.path(), Role::Authority).db();
      fs::write(database.join("marker"), "existing data")?;
      assert_eq!(
        run(&Check::Ssdf {
          dest: dir.path().to_owned()
        })
        .is_ok(),
        success
      );
      assert!(
        fs::read_to_string(database.join("marker"))?
          == "existing data"
      );
      let content = Layout::new(dir.path(), Role::Content);
      fs::write(content.web_info(), b"tampered")?;
      assert!(
        run(&Check::Ssdf {
          dest: dir.path().to_owned()
        })
        .is_err()
      );
    }
    let mut report = Report::default();
    schema_version(
      &mut report,
      Component::Service(Role::Authority),
      &info(Role::Authority, false, None),
    );
    schema_version(
      &mut report,
      Component::Service(Role::Content),
      &info(Role::Content, false, Some(expected)),
    );
    schema_version(
      &mut report,
      Component::Web,
      &info(Role::Content, true, Some(expected + 1)),
    );
    assert_eq!(report.failures, 2);
    assert!(report.lines()[0].contains("不明"));
    assert!(report.lines()[1].contains("一致"));
    assert!(report.lines()[2].contains("不一致"));

    let dir = tempfile::tempdir()?;
    prepare(
      dir.path(),
      &[(Role::Authority, Some(expected))].into(),
      None,
    )?;
    run(&Check::Ssdf {
      dest: dir.path().to_owned(),
    })?;
    Ok(())
  }

  #[test]
  fn startup_checks_the_configured_name_before_connecting()
  -> Result<(), TestFailure> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let version = Some(sousarc_ssdf::SCHEMA_VERSION);
    prepare(
      root,
      &Role::ALL.map(|role| (role, version)).into(),
      version,
    )?;
    crate::certs::stage_internal(root, "origin.example.test")?;
    crate::certs::stage_https(root, "localhost")?;
    let policy = Policy::new(false, &Role::ALL)?;
    for role in Role::ALL {
      for entry in fs::read_dir(Layout::new(root, role).tls())?
      {
        policy.apply(root, &entry?.path())?;
      }
    }
    let check = Check::Startup {
      dest: root.to_owned(),
    };
    let config = Layout::new(root, Role::Content).config();
    // Matching loopback ports are not sufficient for TLS.
    let report = inspect(&check)?;
    let output = report.lines().join("\n");
    assert_eq!(report.failures, 1);
    assert!(output.contains("失敗  原典サーバー証明書"));
    assert!(
      !output.contains("localhost")
        && output.contains("ホスト名")
    );
    assert!(output.contains("正常  クライアント証明書"));
    assert!(
      !output.contains("://") && !output.contains("-----BEGIN")
    );

    // With a DNS destination the actual peer may be on a different host.
    for (host, status) in [
      ("origin.example.test", "正常"),
      ("relay.invalid", "警告"),
    ] {
      fs::write(&config, CONTENT.replace("localhost", host))?;
      let report = inspect(&check)?;
      let output = report.lines().join("\n");
      assert_eq!(report.failures, 0);
      assert!(
        output
          .contains(&format!("{status}  原典サーバー証明書"))
      );
      assert!(output.contains("別ホスト"));
    }
    Ok(())
  }

  fn prepare_local_tls(
    root: &Path,
    roles: &[Role],
    cert_dir: &Path,
  ) -> Result<Policy> {
    fs::create_dir(root)?;
    let expected = Some(sousarc_ssdf::SCHEMA_VERSION);
    prepare(
      root,
      &roles.iter().map(|&role| (role, expected)).collect(),
      expected,
    )?;
    let policy = Policy::new(false, roles)?;
    for &role in roles {
      let path = Layout::new(root, role).config();
      let config = sousarc_config::validate(
        role,
        &path,
        &fs::read_to_string(&path)?,
      )?;
      for (_, dest) in config.tls {
        fs::copy(
          cert_dir.join(dest.file_name().unwrap()),
          &dest,
        )?;
        policy.apply(root, &dest)?;
      }
    }
    Ok(policy)
  }

  #[test]
  fn startup_skips_peer_checks_for_single_service_deployments()
  -> Result<(), TestFailure> {
    let dir = tempfile::tempdir()?;
    let cert_dir = dir.path().join("certs");
    crate::certs::generate(&cert_dir)?;
    for role in Role::ALL {
      let root = dir.path().join(role.name());
      prepare_local_tls(&root, &[role], &cert_dir)?;
      let report = inspect(&Check::Startup { dest: root })?;
      assert_eq!(report.failures, 0);
      assert!(report.lines().iter().any(|line| {
        line.starts_with("未確認")
          && line.contains("content.public_url")
      }));
      assert!(
        report
          .lines()
          .iter()
          .any(|line| line.starts_with("未確認")
            && line.contains("内部 TLS 証明書"))
      );
    }
    Ok(())
  }

  #[test]
  fn startup_and_preview_check_public_urls_independently_of_listeners()
  -> Result<(), TestFailure> {
    let dir = tempfile::tempdir()?;
    let cert_dir = dir.path().join("certs");
    crate::certs::generate(&cert_dir)?;
    let root = dir.path().join("deployment");
    prepare_local_tls(&root, &Role::ALL, &cert_dir)?;
    let a = Layout::new(&root, Role::Authority).config();
    let c = Layout::new(&root, Role::Content).config();
    let authority = format!(
      "{}public_path = '/apps/arc'\n",
      AUTHORITY.replace("localhost:8443", "localhost")
    );
    fs::write(&a, &authority)?;
    for (url, failures) in [
      ("https://LOCALHOST:443/apps/arc/", 0),
      ("https://localhost/arc", 1),
      ("https://other.test/apps/arc", 1),
      ("https://localhost:8443/apps/arc", 1),
    ] {
      let content = format!("{CONTENT}public_url = {url:?}\n");
      fs::write(&c, &content)?;
      let report =
        inspect(&Check::Startup { dest: root.clone() })?;
      assert_eq!(report.failures, failures);
      assert!(
        report
          .lines()
          .iter()
          .any(|line| line.starts_with("未確認")
            && line.contains("直接接続設定"))
      );
      #[cfg(target_os = "linux")]
      {
        let preview = preview_preflight(
          &root,
          sousarc_config::validate(
            Role::Authority,
            &a,
            &authority,
          )?,
          sousarc_config::validate(
            Role::Content,
            &c,
            &content,
          )?,
        )?;
        assert_eq!(preview.failures, failures);
        assert_eq!(
          preview
            .lines()
            .join("\n")
            .contains("content.public_url"),
          failures != 0
        );
      }
    }
    Ok(())
  }

  #[test]
  fn startup_checks_both_trust_stores()
  -> Result<(), TestFailure> {
    let dir = tempfile::tempdir()?;
    let cert_dir = dir.path().join("certs");
    crate::certs::generate(&cert_dir)?;
    let root = dir.path().join("deployment");
    prepare_local_tls(&root, &Role::ALL, &cert_dir)?;
    let a = Layout::new(&root, Role::Authority);
    let c = Layout::new(&root, Role::Content);
    let check = Check::Startup { dest: root.clone() };
    for (ca, label) in [
      (c.tls().join("authority-ca.pem"), "原典サーバー証明書"),
      (a.tls().join("client-ca.pem"), "クライアント証明書"),
    ] {
      let original = fs::read(&ca)?;
      fs::write(
        &ca,
        fs::read(cert_dir.join("public-ca.pem"))?,
      )?;
      let report = inspect(&check)?;
      let output = report.lines().join("\n");
      assert_eq!(report.failures, 1);
      assert!(output.contains(&format!("失敗  {label}")));
      assert!(output.contains("CA"));
      fs::write(ca, original)?;
    }
    Ok(())
  }

  #[test]
  fn startup_checks_tls_limits_paths_and_keeps_storage_unchanged()
  -> Result<(), TestFailure> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("deployment");
    let cert_dir = dir.path().join("certs");
    crate::certs::generate(&cert_dir)?;
    let policy =
      prepare_local_tls(&root, &Role::ALL, &cert_dir)?;
    let a = Layout::new(&root, Role::Authority);
    let c = Layout::new(&root, Role::Content);
    let check = Check::Startup { dest: root.clone() };
    let additional = a.images().join(".storages");
    let authority = format!(
      "{AUTHORITY}\n[images.storages.archive]\nkind = \"filesystem\"\n"
    );
    fs::write(a.config(), &authority)?;
    let draft = root.join("authority-server.toml");
    fs::write(&draft, "invalid draft")?;
    run(&check)?;
    assert!(fs::read_to_string(&draft)? == "invalid draft");
    fs::remove_file(draft)?;
    assert!(!additional.exists());
    assert_eq!(fs::read_dir(a.db())?.count(), 0);
    assert_eq!(fs::read_dir(c.db())?.count(), 0);
    fs::write(&additional, "unexpected file")?;
    assert!(run(&check).is_err());
    assert!(
      fs::read_to_string(&additional)? == "unexpected file"
    );
    fs::remove_file(&additional)?;
    fs::create_dir_all(&additional)?;
    policy.apply(&root, &additional)?;
    let archive = additional.join("storage-archive");
    fs::write(&archive, "unexpected file")?;
    assert!(run(&check).is_err());
    fs::remove_file(&archive)?;
    fs::create_dir(&archive)?;
    policy.apply(&root, &archive)?;
    run(&check)?;
    fs::remove_dir_all(&additional)?;

    // A server's service manager may provide credentials that the xtask
    // process does not inherit. A missing variable alone is not a failure.
    let absent = format!(
      "SOUSARC_XTASK_TEST.接続-{}",
      uuid::Uuid::now_v7().simple()
    );
    assert!(std::env::var_os(&absent).is_none());
    fs::write(
      a.config(),
      authority.replace(
        "driver = \"fjall\"",
        &format!(
          "driver = \"postgresql\"\nurl_env = \"{absent}\""
        ),
      ),
    )?;
    let report = inspect(&check)?;
    assert!(report.lines().iter().any(|line| {
      line.starts_with("未確認")
        && !line.contains(&absent)
        && line.contains("未設定")
    }));
    assert!(
      !report
        .lines()
        .iter()
        .any(|line| line.starts_with("警告"))
    );
    report.finish()?;
    fs::write(a.config(), unsafe_env_names())?;
    let report = inspect(&check)?;
    assert_env_warnings(&report);
    assert!(report.lines().iter().any(|line| {
      line.starts_with("未確認")
        && line.contains("storage.url_env")
        && !line.contains("private-value")
        && line.contains("未設定")
    }));
    report.finish()?;
    fs::write(
      a.config(),
      authority.replace(
        "[authority]",
        "[authority]\nsearch_dictionary = \"missing\"",
      ),
    )?;
    assert!(run(&check).is_err());
    fs::write(a.config(), &authority)?;

    fs::write(
      c.config(),
      CONTENT.replace(
        "[content]",
        "[content]\nsearch_dictionary = \"not-installed\"",
      ),
    )?;
    let report = inspect(&check)?;
    assert_eq!(report.failures, 0);
    assert!(
      report.lines().iter().any(|line| line.contains("中継"))
    );
    fs::write(
      c.config(),
      CONTENT.replace(
        "[content]",
        "[content]\nsearch_dictionary = \"../outside\"",
      ),
    )?;
    assert!(run(&check).is_err());

    fs::write(
      c.config(),
      format!("{CONTENT}\n[authority]\nmax_relation_hops=1"),
    )?;
    assert!(run(&check).is_err());
    fs::write(
      c.config(),
      CONTENT.replace("localhost:9443", "localhost:9444"),
    )?;
    assert!(run(&check).is_err());
    fs::write(
      c.config(),
      CONTENT.replace("127.0.0.1:8443", "0.0.0.0:9443"),
    )?;
    assert!(run(&check).is_err());
    fs::write(
      c.config(),
      CONTENT.replace(
        "localhost:9443",
        "authority.example.test:443",
      ),
    )?;
    run(&check)?;
    fs::copy(
      c.tls().join("web.key"),
      a.tls().join("authority.key"),
    )?;
    assert!(run(&check).is_err());
    fs::copy(
      cert_dir.join("authority.key"),
      a.tls().join("authority.key"),
    )?;
    fs::write(
      c.tls().join("authority-ca.pem"),
      "private-value",
    )?;
    assert!(run(&check).is_err());
    assert!(
      fs::read_to_string(c.tls().join("authority-ca.pem"))?
        == "private-value"
    );
    fs::remove_file(c.tls().join("authority-ca.pem"))?;
    assert!(run(&check).is_err());
    assert!(!additional.exists());
    assert_eq!(fs::read_dir(a.db())?.count(), 0);
    assert_eq!(fs::read_dir(c.db())?.count(), 0);
    Ok(())
  }
}
