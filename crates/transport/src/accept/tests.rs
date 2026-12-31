use super::*;
use crate::client_tls;
use axum::{Extension, Router, routing::get};
use rustls::{
  ClientConfig, RootCertStore, pki_types::ServerName,
};
use sousarc_logging::{
  Category, EmitFailure, LoggingSettings, Prepared, Record,
  Sink,
};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use std::{
  path::Path, process::Command, sync::Mutex, time::Duration,
};
use tokio::{
  io::{AsyncReadExt, AsyncWriteExt},
  net::TcpStream,
};
use tokio_rustls::TlsConnector;

#[derive(Default)]
struct Capture(Mutex<Vec<Record>>);

impl Sink for Capture {
  fn try_submit(
    &self,
    item: Prepared,
  ) -> Result<(), EmitFailure> {
    let mut rows = self.0.lock().unwrap();
    for line in
      std::iter::once(item.full()).chain(item.summary())
    {
      assert!(
        !line.windows(7).any(|bytes| bytes == b"private")
      );
      rows.push(Record::from_line(line).unwrap());
    }
    Ok(())
  }
}

fn capture(role: Service) -> (Logger, Arc<Capture>) {
  let sink = Arc::new(Capture::default());
  let mut settings = LoggingSettings::for_service(role);
  settings.level = Level::Trace;
  settings.connection_level = Level::Trace;
  (Logger::new(role, settings, sink.clone()).unwrap(), sink)
}

// Generate a throwaway CA and two leaves in an isolated directory. The
// existing offline fixtures have fixed dates and no private keys.
fn identities() -> tempfile::TempDir {
  let dir = tempfile::tempdir().unwrap();
  for (name, profile) in [
    ("ca", "basicConstraints=critical,CA:TRUE"),
    ("server", "subjectAltName=DNS:private.test"),
    ("client", "extendedKeyUsage=clientAuth"),
  ] {
    let mut openssl = Command::new("openssl");
    openssl.current_dir(dir.path()).args([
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
    if name != "ca" {
      openssl.args([
        "-CA",
        "ca.pem",
        "-CAkey",
        "ca.key",
        "-addext",
        "basicConstraints=CA:FALSE",
      ]);
    }
    assert!(openssl.output().unwrap().status.success());
  }
  dir
}

fn file(path: &Path) -> TlsFile<'_> {
  TlsFile {
    setting: "authority.cert",
    path,
  }
}

fn acceptor(logger: Logger, dir: &Path) -> ObservedTls {
  let ca = dir.join("ca.pem");
  ObservedTls::new(
    logger.clone(),
    file(&dir.join("server.pem")),
    file(&dir.join("server.key")),
    (logger.service() == Service::Authority).then(|| file(&ca)),
  )
  .unwrap()
}

fn connector(dir: &Path, identity: bool) -> TlsConnector {
  let ca = dir.join("ca.pem");
  let config = if identity {
    client_tls(
      file(&ca),
      file(&dir.join("client.pem")),
      file(&dir.join("client.key")),
    )
    .unwrap()
  } else {
    let mut roots = RootCertStore::empty();
    roots
      .add(crate::tls::certs(file(&ca)).unwrap().remove(0))
      .unwrap();
    ClientConfig::builder_with_provider(crate::tls::provider())
      .with_protocol_versions(&[&rustls::version::TLS13])
      .unwrap()
      .with_root_certificates(roots)
      .with_no_client_auth()
  };
  TlsConnector::from(Arc::new(config))
}

#[tokio::test]
async fn both_listeners_preserve_the_observed_peer_and_id_on_keep_alive()
 {
  let identities = identities();
  let dir = identities.path();
  for (role, peer, category) in [
    (Service::Authority, true, Category::ConnContent),
    (Service::Content, false, Category::Application),
  ] {
    let (logger, capture) = capture(role);
    let tls = acceptor(logger, dir);
    let listener =
      std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = axum_server::Handle::new();
    let server = tls.wrap(
      axum_server::from_tcp(listener)
        .unwrap()
        .handle(handle.clone()),
    );
    let received = Arc::new(Mutex::new(Vec::new()));
    let calls = received.clone();
    let app = Router::new().route(
      "/",
      get(
        move |Extension(peer): Extension<TlsPeer>,
              Extension(id): Extension<Connection>| {
          calls
            .lock()
            .unwrap()
            .push((peer.is_verified_content(), id.id()));
          async { "ok" }
        },
      ),
    );
    let task =
      tokio::spawn(server.serve(app.into_make_service()));
    let client = connector(dir, role == Service::Authority);
    let name = ServerName::try_from("private.test").unwrap();
    let mut stream = client
      .connect(name, TcpStream::connect(addr).await.unwrap())
      .await
      .unwrap();
    stream.write_all(b"GET / HTTP/1.1\r\nHost: private.test\r\n\r\nGET / HTTP/1.1\r\nHost: private.test\r\nConnection: close\r\n\r\n").await.unwrap();
    let mut response = Vec::new();
    tokio::time::timeout(
      Duration::from_secs(5),
      stream.read_to_end(&mut response),
    )
    .await
    .unwrap()
    .unwrap();
    handle.graceful_shutdown(Some(Duration::from_secs(1)));
    task.await.unwrap().unwrap();
    let rows = capture.0.lock().unwrap();
    let id = rows[0].connection_id.unwrap();
    assert_eq!(
      *received.lock().unwrap(),
      [(peer, id), (peer, id)]
    );
    assert_eq!(
      rows
        .iter()
        .map(|row| row.stage.unwrap())
        .collect::<Vec<_>>(),
      [Stage::Tcp, Stage::Tls, Stage::Http, Stage::Close]
    );
    for row in rows.iter() {
      assert_eq!(row.category, category);
      assert_eq!(row.trace_id, rows[0].trace_id);
      assert_eq!(row.connection_id, Some(id));
      assert!(row.duration_ms.is_some());
    }
    assert_eq!(
      rows[3].event,
      if role == Service::Authority {
        Event::ConnectionClose
      } else {
        Event::ClientTls
      }
    );
  }
}

#[tokio::test]
async fn missing_client_certificate_is_rejected_and_counted_once()
 {
  let identities = identities();
  let dir = identities.path();
  let (logger, capture) = capture(Service::Authority);
  let tls = acceptor(logger.clone(), dir);
  let (client, server) = tokio::io::duplex(8192);
  let connector = connector(dir, false);
  let name = ServerName::try_from("private.test").unwrap();
  let (_, result) = tokio::join!(
    connector.connect(name, client),
    tls.accept(server, ())
  );
  let error = result.err().unwrap();
  accept_failure(&logger, &error);
  let rows = capture.0.lock().unwrap();
  assert_eq!(rows.len(), 3);
  assert_eq!(rows[1].stage, Some(Stage::ClientCertificate));
  assert_eq!(rows[1].code, Some(Code::TlsClientCertificate));
  assert_eq!(rows[1].outcome, Some(Outcome::Failure));
  assert_eq!(rows[1].level, Level::Error);
  assert_eq!(rows[2], rows[1].summary().unwrap());
}

#[tokio::test]
async fn cancellation_timeout_and_early_errors_are_distinct() {
  let identities = identities();
  let (logger, capture) = capture(Service::Content);
  let mut tls = acceptor(logger.clone(), identities.path());
  tls.inner =
    tls.inner.handshake_timeout(Duration::from_millis(5));
  let (_client, server) = tokio::io::duplex(8192);
  drop(tls.accept(server, ()));
  let (_client, server) = tokio::io::duplex(8192);
  let error = tls.accept(server, ()).await.err().unwrap();
  accept_failure(&logger, &error);
  accept_failure(
    &logger,
    &io::Error::other("private-accept-error"),
  );
  let rows = capture.0.lock().unwrap();
  assert_eq!(rows.len(), 6);
  assert_eq!(rows[1].stage, Some(Stage::Cancelled));
  assert_eq!(rows[1].outcome, Some(Outcome::Unknown));
  assert_eq!(rows[3].stage, Some(Stage::Tls));
  assert_eq!(rows[3].code, Some(Code::ConnectTimeout));
  assert_ne!(rows[1].connection_id, rows[3].connection_id);
  assert_eq!(rows[4].stage, Some(Stage::Unknown));
  assert_eq!(rows[4].connection_id, None);
  assert_eq!(rows[5], rows[4].summary().unwrap());
}

#[test]
fn roles_require_the_correct_verifier_and_error_codes_use_only_types()
 {
  let file = file(Path::new("private.pem"));
  for (role, ca) in [
    (Service::Authority, None),
    (Service::Content, Some(file)),
  ] {
    let error =
      ObservedTls::new(capture(role).0, file, file, ca)
        .err()
        .unwrap();
    assert_eq!(error.code(), Code::StartupTls);
    assert!(!error.to_string().contains("private"));
  }
  for (err, code) in [
    (rustls::CertificateError::Expired, Code::TlsExpired),
    (
      rustls::CertificateError::UnknownIssuer,
      Code::TlsUnknownIssuer,
    ),
    (
      rustls::CertificateError::NotValidYet,
      Code::TlsNotYetValid,
    ),
    (
      rustls::CertificateError::InvalidPurpose,
      Code::TlsWrongUsage,
    ),
  ] {
    let error =
      io::Error::other(rustls::Error::InvalidCertificate(err));
    assert!(
      classify(&error) == (Stage::ClientCertificate, code)
    );
  }
  let alert = io::Error::other(rustls::Error::AlertReceived(
    rustls::AlertDescription::UnknownCA,
  ));
  assert_eq!(classify(&alert), (Stage::Tls, Code::TlsRejected));
  assert_eq!(
    classify(&io::Error::other("certificate expired")),
    (Stage::Tls, Code::TlsError)
  );
}
