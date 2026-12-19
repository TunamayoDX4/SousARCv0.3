use super::*;
use sousarc_layout::Layout;
use std::fs;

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

#[test]
fn config_checks_original_without_repairing_or_exposing_values()
-> Result<()> {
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
    assert!(!report.lines.join("\n").contains("private-value"));
    assert!(
      run(&Check::Config {
        path: path.clone(),
        role: None
      })
      .is_err()
    );
    assert_eq!(fs::read_to_string(&path)?, text);
  }
  Ok(())
}

#[test]
fn config_checks_both_original_files_and_can_select_one()
-> Result<()> {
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
  assert_eq!(fs::read_to_string(c.config())?, "[content]\n");
  Ok(())
}

#[cfg(unix)]
mod signed {
  use super::*;
  use crate::permissions::Policy;
  use sousarc_layout::{Paths, signature};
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
      .unwrap()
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
      ] {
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
  -> Result<()> {
    let expected = sousarc_ssdf::SCHEMA_VERSION;
    for (a, c, web, success) in [
      (Some(expected), Some(expected), Some(expected), true),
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
      assert_eq!(
        fs::read_to_string(database.join("marker"))?,
        "existing data"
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
      "authority",
      &info(Role::Authority, false, None),
    );
    schema_version(
      &mut report,
      "content",
      &info(Role::Content, false, Some(expected)),
    );
    schema_version(
      &mut report,
      "web",
      &info(Role::Content, true, Some(expected + 1)),
    );
    assert_eq!(report.failures, 2);
    assert!(report.lines[0].contains("不明"));
    assert!(report.lines[1].contains("一致"));
    assert!(report.lines[2].contains("不一致"));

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
  fn startup_checks_tls_limits_paths_and_keeps_storage_unchanged()
  -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("deployment");
    fs::create_dir(&root)?;
    let expected = Some(sousarc_ssdf::SCHEMA_VERSION);
    prepare(
      &root,
      &[(Role::Authority, expected), (Role::Content, expected)]
        .into(),
      expected,
    )?;
    let cert_dir = dir.path().join("certs");
    crate::certs::generate(&cert_dir)?;
    let policy = Policy::new(false, &Role::ALL)?;
    let a = Layout::new(&root, Role::Authority);
    let c = Layout::new(&root, Role::Content);
    for (layout, names) in [
      (
        &a,
        &["authority.pem", "authority.key", "client-ca.pem"][..],
      ),
      (
        &c,
        &[
          "web.pem",
          "web.key",
          "authority-ca.pem",
          "client.pem",
          "client.key",
        ][..],
      ),
    ] {
      for name in names {
        let dest = layout.tls().join(name);
        fs::copy(cert_dir.join(name), &dest)?;
        policy.apply(&root, &dest)?;
      }
    }
    let check = Check::Startup { dest: root.clone() };
    let additional = a.images().join(".storages");
    let authority = format!(
      "{AUTHORITY}\n[images.storages.archive]\nkind = \"filesystem\"\n"
    );
    fs::write(a.config(), &authority)?;
    let draft = root.join("authority-server.toml");
    fs::write(&draft, "invalid draft")?;
    run(&check)?;
    assert_eq!(fs::read_to_string(&draft)?, "invalid draft");
    fs::remove_file(draft)?;
    assert!(!additional.exists());
    assert_eq!(fs::read_dir(a.db())?.count(), 0);
    assert_eq!(fs::read_dir(c.db())?.count(), 0);
    fs::write(&additional, "unexpected file")?;
    assert!(run(&check).is_err());
    assert_eq!(
      fs::read_to_string(&additional)?,
      "unexpected file"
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
      "SOUSARC_XTASK_TEST_{}",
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
    run(&check)?;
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
      report.lines.iter().any(|line| line.contains("中継"))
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
    assert_eq!(
      fs::read_to_string(c.tls().join("authority-ca.pem"))?,
      "private-value"
    );
    fs::remove_file(c.tls().join("authority-ca.pem"))?;
    assert!(run(&check).is_err());
    assert!(!additional.exists());
    assert_eq!(fs::read_dir(a.db())?.count(), 0);
    assert_eq!(fs::read_dir(c.db())?.count(), 0);
    Ok(())
  }
}
