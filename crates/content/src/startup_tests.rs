use super::*;
use std::fs;
use tower::ServiceExt;

const CONTENT: &str = r#"[content]
listen = "127.0.0.1:0"
cert = "tls/web.pem"
key = "tls/web.key"
authority_url = "https://localhost:9443"
authority_ca = "tls/authority-ca.pem"
client_cert = "tls/client.pem"
client_key = "tls/client.key"
"#;

#[test]
fn invalid_authority_url_reports_a_safe_repair() {
  let dir = tempfile::tempdir().unwrap();
  let layout = Layout::new(dir.path(), Role::Content);
  let file = layout.config();
  fs::create_dir_all(layout.config_dir()).unwrap();
  for authority_url in [
    "https://fixture-user:fixture-password@fixture.invalid:bad-port",
    "https://fixture-user:fixture-password@fixture.invalid",
  ] {
    fs::write(
      &file,
      CONTENT.replace("https://localhost:9443", authority_url),
    )
    .unwrap();
    let error = FileConfig::read(&file).err().unwrap();
    let diagnostic = error.to_string();
    assert!(
      diagnostic.contains("工程　権威サーバーの接続先確認")
    );
    assert!(!diagnostic.contains(file.to_str().unwrap()));
    assert!(
      !diagnostic.contains(layout.root().to_str().unwrap())
    );
    assert!(
      diagnostic.contains("設定項目　content.authority_url")
    );
    assert!(diagnostic.contains("修正　HTTPS のホスト"));
    for secret in
      ["fixture-user", "fixture-password", "fixture.invalid"]
    {
      assert!(!diagnostic.contains(secret));
    }
  }
}

#[test]
fn legacy_paths_are_rejected_without_echoing_values() {
  let dir = tempfile::tempdir().unwrap();
  let layout = Layout::new(dir.path(), Role::Content);
  let file = layout.config();
  fs::create_dir_all(layout.config_dir()).unwrap();
  for (key, destination) in [
    ("ui_dir", "usr/share/sousarc/frontend"),
    ("handle_store", "var/lib/sousarc/content/db"),
  ] {
    for value in [
      "\"fixture-private-path\"",
      "[\"fixture-private-path\"]",
      "{ secret = \"fixture-private-path\" }",
    ] {
      fs::write(&file, format!("{CONTENT}{key} = {value}\n"))
        .unwrap();
      let diagnostic =
        FileConfig::read(&file).err().unwrap().to_string();
      assert!(
        diagnostic
          .contains(&format!("設定項目　content.{key}"))
      );
      assert!(diagnostic.contains(&format!("{key} を削除")));
      assert!(diagnostic.contains(destination));
      assert!(!diagnostic.contains("fixture-private-path"));
    }
  }
  fs::write(&file, CONTENT).unwrap();
  assert!(FileConfig::read(&file).is_ok());
}

#[test]
fn tls_paths_are_relative_to_the_deployed_config() {
  let dir = tempfile::tempdir().unwrap();
  let layout = Layout::new(dir.path(), Role::Content);
  let file = layout.config();
  fs::create_dir_all(layout.config_dir()).unwrap();
  fs::write(&file, CONTENT).unwrap();
  let config = FileConfig::read(&file).unwrap();
  assert_eq!(
    relative(&file, &config.content.key),
    layout.tls().join("web.key")
  );
  let explicit = dir.path().join("operator.key");
  assert_eq!(relative(&file, &explicit), explicit);
}

#[test]
fn handles_use_the_db_directory_directly() {
  let dir = tempfile::tempdir().unwrap();
  let layout = Layout::new(dir.path(), Role::Content);
  let handles = open_handles(&layout).unwrap();
  assert!(layout.db().is_dir());
  assert!(fs::read_dir(layout.db()).unwrap().next().is_some());
  assert!(!layout.db().join("handles").exists());
  assert!(!layout.config_dir().join("content-data").exists());
  drop(handles);
  assert!(open_handles(&layout).is_ok());
}

#[tokio::test]
async fn static_routes_expose_only_index_and_frontend_assets() {
  let dir = tempfile::tempdir().unwrap();
  let layout = Layout::new(dir.path(), Role::Content);
  let frontend = layout.frontend();
  fs::create_dir_all(frontend.join("assets/nested")).unwrap();
  fs::create_dir_all(layout.assets()).unwrap();
  fs::write(frontend.join("index.html"), "page").unwrap();
  fs::write(frontend.join("assets/app.js"), "script").unwrap();
  fs::write(frontend.join("assets/app.css"), "style").unwrap();
  fs::write(frontend.join("assets/nested/part.wasm"), "wasm")
    .unwrap();
  fs::write(frontend.join("private.txt"), "private").unwrap();
  fs::write(layout.assets().join("shared.txt"), "shared")
    .unwrap();

  fs::create_dir_all(layout.config_dir()).unwrap();
  let State(mut up) =
    tests::test_upstream("127.0.0.1:0".parse().unwrap());
  for (setting, path) in [
    ("", ""),
    ("https://example.test/", ""),
    ("https://example.test/sousarcv3", "/sousarcv3"),
    ("https://example.test/sousarcv3/", "/sousarcv3"),
    (
      "https://example.test:8443/apps/Arc_1.~/",
      "/apps/Arc_1.~",
    ),
  ] {
    let mut input = CONTENT.to_owned();
    if !setting.is_empty() {
      input.push_str(&format!("public_url = \"{setting}\""));
    }
    fs::write(layout.config(), input).unwrap();
    let (_, inspected) =
      FileConfig::read_with_inspection(&layout.config())
        .unwrap();
    up.public_path = inspected
      .public_url
      .as_ref()
      .map_or("", PublicUrl::path)
      .into();
    assert_static_routes(router(&layout, up.clone()), path)
      .await;
  }
}

async fn assert_static_routes(app: Router, path: &str) {
  let get = |uri: &str| {
    app
      .clone()
      .oneshot(Request::get(uri).body(Body::empty()).unwrap())
  };
  for (uri, expected) in [
    ("/", "page"),
    ("/?read=some%2Fpage", "page"),
    ("/assets/app.js", "script"),
    ("/assets/app.css", "style"),
    ("/assets/nested/part.wasm", "wasm"),
  ] {
    let response = get(&format!("{path}{uri}")).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
      response.headers()[header::CONTENT_SECURITY_POLICY],
      SECURITY_POLICY
    );
    assert_eq!(
      response.headers()[header::X_CONTENT_TYPE_OPTIONS],
      "nosniff"
    );
    assert_eq!(
      to_bytes(response.into_body(), 1024).await.unwrap(),
      expected
    );
    if !path.is_empty() {
      assert_eq!(
        get(uri).await.unwrap().status(),
        StatusCode::NOT_FOUND
      );
    }
  }
  for uri in [
    "/index.html",
    "/private.txt",
    "/assets/shared.txt",
    "/assets/missing.js",
    "/assets/nested",
    "/assets/nested/",
    "/assets/../private.txt",
    "/assets/%2e%2e/private.txt",
  ] {
    let response = get(&format!("{path}{uri}")).await.unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert!(!response.headers().contains_key(header::LOCATION));
  }
}

#[tokio::test]
async fn invalid_settings_fail_before_tls_or_database() {
  let dir = tempfile::tempdir().unwrap();
  let layout = Layout::new(dir.path(), Role::Content);
  fs::create_dir_all(layout.config_dir()).unwrap();
  let file = layout.config();
  for input in [
    format!(
      "{CONTENT}\n[logging.authority]\nkey_rotation_days = 30"
    ),
    format!("{CONTENT}\n[logging]\nsegment_mib = 0"),
    format!("{CONTENT}\n[authority]\nmax_document_bytes = 0"),
    format!("{CONTENT}\n[images]\nmax_upload_bytes = 0"),
    format!(
      "{CONTENT}public_url = \"https://example.test/a%2Fb\""
    ),
  ] {
    fs::write(&file, &input).unwrap();
    let expected =
      sousarc_config::validate(Role::Content, &file, &input)
        .unwrap_err()
        .to_string();
    let actual = run(&layout).await.unwrap_err().to_string();
    assert_eq!(actual, expected);
    assert!(!actual.contains(file.to_str().unwrap()));
    assert!(!layout.db().exists());
  }
}
