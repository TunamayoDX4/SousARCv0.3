use super::*;
use sousarc_logging::{Record, Timestamp, storage::Opened};
use sousarc_store::Batch;
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use std::{
  io::Write,
  net::{TcpListener, TcpStream},
  path::Path,
  process::Stdio,
  time::Duration,
};
use tokio::time::{sleep, timeout};

fn records(layout: &Layout, file: &str) -> Vec<Record> {
  let bytes = fs::read(layout.log().join(file)).unwrap();
  assert!(!bytes.windows(7).any(|v| v == b"private"));
  bytes
    .split_inclusive(|b| *b == b'\n')
    .map(|line| {
      let row = Record::from_line(line).unwrap();
      row.check_source(Service::Authority, file).unwrap();
      row
    })
    .collect()
}

fn setup(storage: &str) -> TestConfig {
  TestConfig::from_toml(&format!(
    "{}\n[logging]\nlevel = 'TRACE'\nconnection_level = 'TRACE'\ndb_level = 'TRACE'",
    settings("", storage, "")
  ))
}

async fn maintenance(storage: &str, online: bool) {
  let config = TestConfig::from_toml(&format!(
    "{}\n[logging]\nlevel = 'WARN'\ndb_level = 'TRACE'",
    settings("", storage, "")
  ));
  let layout = &config.layout;
  let writer = Writer::open(
    Service::Authority,
    AuthorityFile::read(layout).unwrap().logging,
    &layout.log(),
    &layout.data(),
  )
  .unwrap();
  let Opened {
    store, shutdown, ..
  } = load(layout, &Command::Serve)
    .unwrap()
    .storage
    .open_observed(&layout.config(), &writer.logger())
    .await
    .unwrap();
  let mut batch = Batch::default();
  batch.writes.push(("auth/account/private-user".into(), Some(serde_json::json!({
    "user":{"key":uuid::Uuid::now_v7(),"id":"private-user","display_name":"private-name"},
    "generation":0,"credentials":[],"recovery":[],"email":null
  }).to_string().into_bytes())));
  assert!(store.commit(batch).await.unwrap());
  let cmd = Command::Reindex {
    owner: Some("private-user".into()),
    owner_file: false,
  };
  let result = run(cmd, layout.clone()).await;
  if online {
    assert!(result.is_ok());
  } else {
    assert!(matches!(result, Err(Failure::Startup(_))));
  }
  drop(store);
  shutdown.close(WRITER_BUDGET).await.unwrap();
  writer.shutdown(WRITER_BUDGET).await.unwrap();
  let rows = records(layout, "application.log");
  let jobs = rows
    .iter()
    .filter(|row| {
      row.event == Event::JobRun
        && row.operation == Some(Operation::AdminReindex)
    })
    .collect::<Vec<_>>();
  check_job(
    layout,
    &jobs,
    if online {
      Outcome::Success
    } else {
      Outcome::Failure
    },
  );
  let db = records(layout, "db.log");
  assert!(db.iter().any(|r| r.event == Event::DbOpen
    && r.trace_id == jobs[0].trace_id));
}

fn check_job(
  layout: &Layout,
  jobs: &[&Record],
  outcome: Outcome,
) {
  assert_eq!(jobs.len(), 2);
  let start = jobs
    .iter()
    .find(|row| row.stage == Some(Stage::Start))
    .unwrap();
  let stop = jobs
    .iter()
    .find(|row| row.stage == Some(Stage::Stop))
    .unwrap();
  assert_eq!(start.trace_id, stop.trace_id);
  assert_ne!(start.log_event_id, stop.log_event_id);
  assert_eq!(start.level, Level::Info);
  assert_eq!(start.outcome, None);
  assert_eq!(stop.outcome, Some(outcome));
  let errors = records(layout, "error.log");
  let summaries = errors
    .iter()
    .filter(|row| {
      row.event == Event::JobRun
        && row.trace_id == start.trace_id
    })
    .collect::<Vec<_>>();
  if outcome == Outcome::Success {
    assert_eq!(stop.level, Level::Info);
    assert!(summaries.is_empty());
  } else {
    assert_eq!(stop.level, Level::Error);
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].log_event_id, stop.log_event_id);
  }
}

#[tokio::test]
async fn protected_owner_works_without_echoing_the_account() {
  let config = TestConfig::from_toml(&format!(
    "{}\n[logging]\nlevel = 'ERROR'\ndb_level = 'ERROR'",
    settings("", FJALL, "")
  ));
  let layout = &config.layout;
  let admin = layout.data().join("log-admin");
  fs::create_dir(&admin).unwrap();
  fs::set_permissions(
    &admin,
    fs::Permissions::from_mode(0o700),
  )
  .unwrap();
  let owner = admin.join("owner");
  fs::write(&owner, b"private-user\n").unwrap();
  fs::set_permissions(
    &owner,
    fs::Permissions::from_mode(0o600),
  )
  .unwrap();
  let store = sousarc_fjall::open(&layout.db()).unwrap();
  let mut batch = Batch::default();
  batch.writes.push(("auth/account/private-user".into(), Some(serde_json::json!({
    "user":{"key":uuid::Uuid::now_v7(),"id":"private-user","display_name":"private-name"},
    "generation":0,"credentials":[],"recovery":[],"email":null
  }).to_string().into_bytes())));
  assert!(store.commit(batch).await.unwrap());
  drop(store);
  let seed = || Command::SeedSprites {
    owner: None,
    owner_file: true,
    fresh_keys: false,
  };
  run(seed(), layout.clone()).await.unwrap();
  run(seed(), layout.clone()).await.unwrap();
  fs::set_permissions(
    &owner,
    fs::Permissions::from_mode(0o640),
  )
  .unwrap();
  assert!(run(seed(), layout.clone()).await.is_err());
  let rows = records(layout, "application.log");
  let jobs = rows
    .iter()
    .filter(|row| {
      row.event == Event::JobRun
        && row.operation == Some(Operation::AdminSeed)
    })
    .collect::<Vec<_>>();
  assert_eq!(jobs.len(), 6);
  let mut traces = std::collections::HashSet::new();
  for (pair, outcome) in jobs.as_chunks::<2>().0.iter().zip([
    Outcome::Success,
    Outcome::Success,
    Outcome::Failure,
  ]) {
    assert!(traces.insert(pair[0].trace_id));
    check_job(layout, pair, outcome);
  }
  assert!(
    records(layout, "db.log")
      .iter()
      .all(|row| row.level == Level::Error)
  );
}

#[tokio::test]
async fn maintenance_handoff_keeps_db_lock_separate() {
  maintenance(FJALL, false).await;
}

#[tokio::test]
#[ignore = "requires a disposable PostgreSQL database in SOUSARC_TEST_POSTGRES_URL"]
async fn maintenance_handoff_postgres() {
  maintenance("driver = 'postgresql'\nurl_env = 'SOUSARC_TEST_POSTGRES_URL'", true).await;
}

#[tokio::test]
async fn writer_exclusion_precedes_database_and_audit() {
  let config = setup(FJALL);
  let layout = &config.layout;
  let writer = Writer::open(
    Service::Authority,
    AuthorityFile::read(layout).unwrap().logging,
    &layout.log(),
    &layout.data(),
  )
  .unwrap();
  for command in
    [Command::Serve, Command::AuditLookup, Command::AuditKeys]
  {
    assert!(matches!(
      run(command, layout.clone()).await,
      Err(Failure::Code(Code::LogIo))
    ));
  }
  assert!(!layout.log_keys().unwrap().exists());
  assert_eq!(fs::read_dir(layout.db()).unwrap().count(), 0);
  writer.shutdown(WRITER_BUDGET).await.unwrap();
}

#[tokio::test]
async fn view_uses_the_live_originals_without_opening_storage()
{
  let config = setup(FJALL);
  let layout = &config.layout;
  let writer = Writer::open(
    Service::Authority,
    AuthorityFile::read(layout).unwrap().logging,
    &layout.log(),
    &layout.data(),
  )
  .unwrap();
  let ctx = writer.logger().root().unwrap();
  let _ = ctx
    .event(Event::ServiceStart, Level::Info)
    .stage(Stage::Ready)
    .emit()
    .unwrap();
  let view = config._dir.path().join("view");
  fs::create_dir(&view).unwrap();
  fs::set_permissions(&view, fs::Permissions::from_mode(0o700))
    .unwrap();
  let grant = view.join("grant.json");
  let now = Timestamp::now().unwrap().millis();
  let stamp =
    |delta| Timestamp::from_millis(now + delta).unwrap();
  fs::write(&grant,serde_json::to_vec(&serde_json::json!({
    "version":1,"revision":1,"audit":false,"start":stamp(-10000),"end":stamp(60000),"expires":stamp(120000),
    "inputs":[{"service":"authority","files":["application.log"]}],"fields":"all"
  })).unwrap()).unwrap();
  fs::set_permissions(
    &grant,
    fs::Permissions::from_mode(0o400),
  )
  .unwrap();
  let command = Command::ViewLogs {
    view_root: view.clone(),
  };
  let published =
    view.join("var/log/sousarc/authority/application.log");
  let watch = async {
    loop {
      if fs::metadata(&published)
        .is_ok_and(|meta| meta.len() > 0)
      {
        break;
      }
      sleep(Duration::from_millis(20)).await;
    }
    fs::remove_file(&grant).unwrap();
  };
  let (result, ()) = timeout(Duration::from_secs(6), async {
    tokio::join!(run(command, layout.clone()), watch)
  })
  .await
  .unwrap();
  assert!(matches!(
    result,
    Err(Failure::Code(Code::AuditLookupDenied))
  ));
  assert!(!published.exists());
  assert!(!layout.log_keys().unwrap().exists());
  assert_eq!(fs::read_dir(layout.db()).unwrap().count(), 0);
  writer.shutdown(WRITER_BUDGET).await.unwrap();
}

fn certificates(dir: &Path) {
  for (name, profile) in [
    ("client-ca", "basicConstraints=critical,CA:TRUE"),
    ("cert", "subjectAltName=DNS:localhost"),
    ("client", "extendedKeyUsage=clientAuth"),
  ] {
    let mut openssl = ProcessCommand::new("openssl");
    openssl.current_dir(dir).args([
      "req",
      "-x509",
      "-newkey",
      "ed25519",
      "-nodes",
      "-days",
      "1",
      "-subj",
      &format!("/CN=private-{name}"),
      "-addext",
      profile,
      "-keyout",
      &format!("{name}.key"),
      "-out",
      &format!("{name}.pem"),
    ]);
    if name != "client-ca" {
      openssl.args([
        "-CA",
        "client-ca.pem",
        "-CAkey",
        "client-ca.key",
        "-addext",
        "basicConstraints=CA:FALSE",
      ]);
    }
    assert!(openssl.output().unwrap().status.success());
  }
  fs::rename(dir.join("cert.key"), dir.join("key.pem"))
    .unwrap();
}

fn request(
  dir: &Path,
  address: &str,
  request: &str,
  verified: bool,
) -> Vec<u8> {
  let mut tls = ProcessCommand::new("openssl");
  tls.current_dir(dir).args([
    "s_client",
    "-quiet",
    "-connect",
    address,
    "-CAfile",
    "client-ca.pem",
    "-verify_return_error",
    "-verify_hostname",
    "localhost",
  ]);
  if verified {
    tls.args(["-cert", "client.pem", "-key", "client.key"]);
  }
  let mut child = tls
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .unwrap();
  let _ = child
    .stdin
    .take()
    .unwrap()
    .write_all(request.as_bytes());
  let result = child.wait_with_output().unwrap();
  if verified {
    assert!(result.status.success());
  }
  result.stdout
}

#[test]
fn mtls_header_trust_recovery_and_ordered_shutdown() {
  // Isolate termination signals and the process-global logger from the
  // other tests. Only this temporary instance listens on loopback.
  const TEST: &str = "startup_tests::integration::mtls_header_trust_recovery_and_ordered_shutdown";
  const CHILD: &str = "SOUSARC_AUTHORITY_LOCAL_TLS_CHILD";
  let Some(signal) = std::env::var_os(CHILD) else {
    for signal in ["-TERM", "-INT"] {
      let result =
        ProcessCommand::new(std::env::current_exe().unwrap())
          .args(["--exact", TEST])
          .env(CHILD, signal)
          .env("RUST_LOG", "trace")
          .output()
          .unwrap();
      assert!(result.status.success());
    }
    return;
  };

  sousarc_startup::install_panic_hook();
  let runtime = sousarc_transport::startup_runtime().unwrap();
  let signal = if signal == "-TERM" { "-TERM" } else { "-INT" };
  runtime.block_on(exercise_server(signal));
}

async fn exercise_server(signal: &str) {
  let config = setup(FJALL);
  let layout = &config.layout;
  let address = TcpListener::bind("127.0.0.1:0")
    .unwrap()
    .local_addr()
    .unwrap()
    .to_string();
  let original = fs::read_to_string(layout.config()).unwrap();
  fs::write(
    layout.config(),
    original.replace("127.0.0.1:0", &address),
  )
  .unwrap();
  let dir = layout.config_dir();
  certificates(&dir);
  let server =
    tokio::spawn(run(Command::Serve, layout.clone()));
  timeout(Duration::from_secs(5), async {
    while TcpStream::connect(&address).is_err() {
      assert!(!server.is_finished());
      sleep(Duration::from_millis(10)).await;
    }
  })
  .await
  .unwrap();
  let path = "/internal/external/rest/principal";
  let trace = "1234567890abcdef1234567890abcdef";
  let header = format!(
    "x-sousarc-trace-id: {trace}\r\nx-sousarc-parent-span-id: 1234567890abcdef\r\n"
  );
  let head = |headers: &str| {
    format!(
      "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n{headers}\r\n"
    )
  };
  assert!(
    request(&dir, &address, &head(&header), false).is_empty()
  );
  for headers in [
    &header[..],
    &format!("{header}{header}"),
    "x-sousarc-trace-id: private\r\n",
    "",
  ] {
    let response =
      request(&dir, &address, &head(headers), true);
    assert!(response.starts_with(b"HTTP/1.1 401"));
  }
  for op in ["start", "email"] {
    let response = request(
      &dir,
      &address,
      &format!(
        "POST /api/v1/auth/recovery/{op} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n{header}Content-Type: application/json\r\nContent-Length: 2\r\n\r\n{{}}"
      ),
      true,
    );
    assert!(!response.is_empty());
    assert!(
      !response.windows(12).any(|v| v == b"x-request-id")
    );
  }
  assert!(
    ProcessCommand::new("kill")
      .args([signal, &std::process::id().to_string()])
      .output()
      .unwrap()
      .status
      .success()
  );
  timeout(Duration::from_secs(6), server)
    .await
    .unwrap()
    .unwrap()
    .unwrap();
  let app = records(layout, "application.log");
  let http = app
    .iter()
    .filter(|r| r.event == Event::HttpResponse)
    .collect::<Vec<_>>();
  assert_eq!(http.len(), 4);
  assert_eq!(http[0].trace_id.as_str(), trace);
  assert!(http[0].parent_span_id.is_some());
  assert!(
    http[1..].iter().all(|r| r.trace_id.as_str() != trace
      && r.parent_span_id.is_none())
  );
  assert_eq!(
    app
      .iter()
      .filter(|r| r.event == Event::ServiceStop)
      .count(),
    1
  );
  let security = records(layout, "user_security_ops.log");
  assert_eq!(
    security
      .iter()
      .filter(
        |r| r.operation == Some(Operation::ExternalAuthorize)
      )
      .count(),
    4
  );
  for op in [Operation::RecoveryStart, Operation::RecoveryEmail]
  {
    let rows = security
      .iter()
      .filter(|r| r.operation == Some(op))
      .collect::<Vec<_>>();
    assert_eq!(rows.len(), 1);
    let id = rows[0].trace_id;
    assert!(
      id.as_str() != trace && rows[0].parent_span_id.is_none()
    );
    assert!(!app.iter().any(|row| row.trace_id == id));
    assert!(
      !records(layout, "db.log")
        .iter()
        .any(|row| row.trace_id == id)
    );
  }
  let connections = records(layout, "conn_content.log");
  assert!(
    connections
      .iter()
      .any(|r| r.event == Event::ConnectionTls
        && r.outcome == Some(Outcome::Failure))
  );
  assert!(
    records(layout, "db.log")
      .iter()
      .any(|r| r.event == Event::DbClose
        && r.outcome == Some(Outcome::Success))
  );
}
