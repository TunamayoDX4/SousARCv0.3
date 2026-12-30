use super::*;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use sousarc_transport::relative;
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

#[tokio::test]
async fn handles_use_the_db_directory_directly() {
  let dir = tempfile::tempdir().unwrap();
  let layout = Layout::new(dir.path(), Role::Content);
  let logger = crate::logging_tests::capture().0;
  let opened =
    sousarc_fjall::open_observed(&layout.db(), &logger)
      .await
      .unwrap();
  let handles = external::HandleStore::new(opened.store);
  assert!(layout.db().is_dir());
  assert!(fs::read_dir(layout.db()).unwrap().next().is_some());
  assert!(!layout.db().join("handles").exists());
  assert!(!layout.config_dir().join("content-data").exists());
  drop(handles);
  opened
    .shutdown
    .close(Duration::from_secs(5))
    .await
    .unwrap();
  assert!(sousarc_fjall::open(&layout.db()).is_ok());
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
    format!(
      "{CONTENT}\n[logging.rolling]\ninterval_seconds = 0"
    ),
    format!("{CONTENT}\n[logging.rolling]\nmax_files = -1"),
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
    let actual = FileConfig::read_with_inspection(&file)
      .err()
      .unwrap()
      .to_string();
    assert_eq!(
      server::run(&layout, None).await,
      ExitCode::FAILURE
    );
    assert!(actual == expected);
    assert!(!actual.contains(file.to_str().unwrap()));
    assert!(!layout.db().exists());
  }
}

#[cfg(target_os = "linux")]
mod service {
  use super::*;
  use sousarc_logging::{
    Code, Event, Level, Operation, Outcome, Record, Service,
    Stage, writer::Writer,
  };
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;
  use std::{os::unix::fs::PermissionsExt, process::Command};

  fn deployment() -> (tempfile::TempDir, Layout) {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path(), Role::Content);
    for path in [
      layout.tls(),
      layout.frontend(),
      layout.log(),
      layout.data(),
    ] {
      fs::create_dir_all(&path).unwrap();
      fs::set_permissions(
        &path,
        fs::Permissions::from_mode(0o700),
      )
      .unwrap();
    }
    fs::write(layout.frontend().join("index.html"), "page")
      .unwrap();
    fs::write(layout.config(), format!("{CONTENT}\n[logging]\nlevel = \"TRACE\"\ndb_level = \"TRACE\"\nconnection_level = \"TRACE\"\n")).unwrap();
    for (name, profile) in [
      ("authority-ca", "basicConstraints=critical,CA:TRUE"),
      ("web", "subjectAltName=DNS:localhost"),
      ("client", "extendedKeyUsage=clientAuth"),
    ] {
      let mut openssl = Command::new("openssl");
      openssl.current_dir(layout.tls()).args([
        "req",
        "-x509",
        "-newkey",
        "ed25519",
        "-nodes",
        "-days",
        "1",
        "-subj",
        "/CN=PRIVATE_CANARY_k13",
        "-addext",
        profile,
        "-keyout",
        &format!("{name}.key"),
        "-out",
        &format!("{name}.pem"),
      ]);
      if name != "authority-ca" {
        openssl.args([
          "-CA",
          "authority-ca.pem",
          "-CAkey",
          "authority-ca.key",
          "-addext",
          "basicConstraints=CA:FALSE",
        ]);
      }
      assert!(openssl.output().unwrap().status.success());
    }
    (dir, layout)
  }

  async fn run(
    layout: &Layout,
    stop: impl std::future::Future<Output = ()>,
  ) -> Result<(), Code> {
    let (config, inspection) =
      FileConfig::read_with_inspection(&layout.config())
        .unwrap();
    let writer = Writer::open(
      Service::Content,
      config.logging,
      &layout.log(),
      &layout.data(),
    )
    .unwrap();
    assert!(
      Writer::open(
        Service::Content,
        config.logging,
        &layout.log(),
        &layout.data()
      )
      .is_err()
    );
    let result = server::serve(
      layout,
      config,
      inspection,
      &writer.logger(),
      Ok(stop),
    )
    .await;
    writer.shutdown(Duration::from_secs(5)).await.unwrap();
    result
  }

  fn records(layout: &Layout, file: &str) -> Vec<Record> {
    let bytes = fs::read(layout.log().join(file)).unwrap();
    assert!(
      !bytes
        .windows(18)
        .any(|value| value == b"PRIVATE_CANARY_k13")
    );
    bytes
      .split_inclusive(|byte| *byte == b'\n')
      .map(|line| {
        let row =
          Record::from_line(line).expect("invalid log line");
        row
          .check_source(Service::Content, file)
          .expect("unexpected file");
        row
      })
      .collect()
  }

  #[tokio::test]
  async fn real_writer_and_db_drain_in_order() {
    let (_dir, layout) = deployment();
    run(&layout, std::future::ready(())).await.unwrap();
    let app = records(&layout, "application.log");
    let db = records(&layout, "db.log");
    let ready = app
      .iter()
      .find(|r| r.operation == Some(Operation::Db))
      .unwrap();
    let open =
      db.iter().find(|r| r.event == Event::DbOpen).unwrap();
    assert_eq!(
      ready.refs.as_ref().unwrap()[0].log_event_id,
      open.log_event_id
    );
    let close = db.last().unwrap();
    assert_eq!(close.event, Event::DbClose);
    assert_eq!(close.outcome, Some(Outcome::Success));
    let stop = app.last().unwrap();
    assert_eq!(stop.event, Event::ServiceStop);
    assert_eq!(stop.outcome, Some(Outcome::Success));
    assert_eq!(
      stop.refs.as_ref().unwrap()[0].log_event_id,
      close.log_event_id
    );
    assert_eq!(
      app
        .iter()
        .filter(|r| r.event == Event::ServiceStart
          && r.stage == Some(Stage::Ready))
        .count(),
      1
    );
    assert_eq!(
      app
        .iter()
        .filter(|r| r.event == Event::ServiceStop)
        .count(),
      1
    );
    for file in [
      "conn_authority.log",
      "error.log",
      "user_security_ops.log",
      "user_important_ops.log",
    ] {
      assert!(records(&layout, file).is_empty());
    }
    assert!(sousarc_fjall::open(&layout.db()).is_ok());
  }

  #[tokio::test]
  async fn shutdown_signals_drain_the_running_service() {
    const CHILD: &str = "SOUSARC_CONTENT_SIGNAL_TEST";
    if let Some(signal) = std::env::var_os(CHILD) {
      assert!(signal == "-INT" || signal == "-TERM");
      let (_dir, layout) = deployment();
      let stop = server::signals().unwrap();
      let trigger = async move {
        // Only this isolated test process receives the signal.
        tokio::task::yield_now().await;
        assert!(
          Command::new("kill")
            .arg(signal)
            .arg(std::process::id().to_string())
            .output()
            .unwrap()
            .status
            .success()
        );
        stop.await;
      };
      tokio::time::timeout(
        Duration::from_secs(5),
        run(&layout, trigger),
      )
      .await
      .unwrap()
      .unwrap();
      let app = records(&layout, "application.log");
      assert_eq!(app.last().unwrap().event, Event::ServiceStop);
      assert_eq!(
        app.last().unwrap().outcome,
        Some(Outcome::Success)
      );
      assert_eq!(
        records(&layout, "db.log").last().unwrap().event,
        Event::DbClose
      );
      return;
    }
    for signal in ["-INT", "-TERM"] {
      let output = Command::new(std::env::current_exe().unwrap())
        .env(CHILD, signal)
        .args(["--exact", "startup_tests::service::shutdown_signals_drain_the_running_service"])
        .output().unwrap();
      assert!(output.status.success());
      assert!(output.stderr.is_empty());
      assert!(
        output.stdout.windows(8).any(|b| b == b"1 passed")
      );
    }
  }

  #[tokio::test]
  async fn startup_tls_failure_is_reported_once_and_projected()
  {
    let (_dir, layout) = deployment();
    fs::remove_file(layout.tls().join("web.pem")).unwrap();
    assert_eq!(
      run(&layout, std::future::ready(())).await,
      Err(Code::StartupTls)
    );
    let app = records(&layout, "application.log");
    let errors = records(&layout, "error.log");
    assert_eq!(errors.len(), 1);
    let failed = app.last().unwrap();
    assert_eq!(failed.event, Event::ServiceStart);
    assert_eq!(failed.operation, Some(Operation::PublicTls));
    assert_eq!(failed.level, Level::Error);
    assert_eq!(errors[0].log_event_id, failed.log_event_id);
    assert!(!layout.db().exists());
  }

  #[tokio::test]
  async fn tls_name_failure_stops_before_http_and_preserves_the_auth_header()
   {
    use sousarc_logging::{Logger, LoggingSettings};
    use sousarc_transport::{ObservedTls, TlsFile};
    let (_dir, layout) = deployment();
    let (config, _) =
      FileConfig::read_with_inspection(&layout.config())
        .unwrap();
    let (logger, sink) = crate::logging_tests::capture();
    let (_, peer_sink) = crate::logging_tests::capture();
    let file = |path| TlsFile {
      setting: "authority.cert",
      path,
    };
    let tls = ObservedTls::new(
      Logger::new(
        Service::Authority,
        LoggingSettings::for_service(Service::Authority),
        peer_sink.clone(),
      )
      .unwrap(),
      file(&layout.tls().join("web.pem")),
      file(&layout.tls().join("web.key")),
      Some(file(&layout.tls().join("authority-ca.pem"))),
    )
    .unwrap();
    let listener =
      std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let server =
      tls.wrap(axum_server::from_tcp(listener).unwrap());
    let task = tokio::spawn(
      server.serve(Router::new().into_make_service()),
    );
    let State(mut up) = tests::test_upstream(address);
    up.origin = format!("https://{address}");
    up.client = server::client(&layout, &config).unwrap();
    let app = sousarc_transport::observation::wrap(
      router(&layout, up),
      logger,
      "",
    );
    let reply = app
      .oneshot(
        Request::get("/api/v1/auth/options")
          .body(Body::empty())
          .unwrap(),
      )
      .await
      .unwrap();
    assert_eq!(reply.status(), StatusCode::BAD_GATEWAY);
    assert!(
      reply.headers()["x-sousarc-upstream-error"]
        == "server_certificate"
    );
    let rows = sink.rows();
    let send = rows
      .iter()
      .find(|r| r.event == Event::UpstreamRequest)
      .unwrap();
    assert_eq!(send.code, Some(Code::TlsServerNameMismatch));
    assert_eq!(send.stage, Some(Stage::ServerCertificate));
    let http = rows
      .iter()
      .find(|r| r.event == Event::HttpResponse)
      .unwrap();
    assert_eq!(
      http.refs.as_ref().unwrap()[0].log_event_id,
      send.log_event_id
    );
    assert!(
      peer_sink
        .rows()
        .iter()
        .all(|r| r.event != Event::HttpResponse
          && r.trace_id != send.trace_id)
    );
    task.abort();
  }
}
