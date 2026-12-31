//! 認証 API の転送失敗を、URL や認証情報を含まない分類だけで伝える。
use axum::{http::HeaderValue, response::Response};
use rustls::{AlertDescription as Alert, Error as TlsError};
use sousarc_logging::{Code, Stage};
use std::{error::Error, io};

const HEADER: &str = "x-sousarc-upstream-error";

pub(super) fn attach_failure_header(
  response: &mut Response,
  error: &reqwest::Error,
) {
  let label = request_failure(error).label;
  response
    .headers_mut()
    .insert(HEADER, HeaderValue::from_static(label));
}

pub(super) struct Failure {
  pub stage: Stage,
  pub code: Code,
  label: &'static str,
}

pub(super) fn request_failure(
  error: &reqwest::Error,
) -> Failure {
  if error.is_timeout() {
    let (stage, code) = if error.is_connect() {
      (Stage::Tcp, Code::ConnectTimeout)
    } else {
      (Stage::Receive, Code::ClientTimeout)
    };
    return Failure {
      stage,
      code,
      label: "timeout",
    };
  }
  if error.is_builder() {
    return Failure {
      stage: Stage::Prepare,
      code: Code::InvalidResponse,
      label: "transport",
    };
  }
  classify(error, error.is_connect())
}

pub(super) fn classify(
  mut cause: &(dyn Error + 'static),
  connecting: bool,
) -> Failure {
  use rustls::CertificateError as Cert;
  let (stage, code, label) = loop {
    if let Some(tls) = cause.downcast_ref::<TlsError>() {
      break match tls {
        TlsError::InvalidCertificate(cert) => {
          let code = match cert {
            Cert::NotValidForName
            | Cert::NotValidForNameContext { .. } => {
              Code::TlsServerNameMismatch
            }
            Cert::Expired | Cert::ExpiredContext { .. } => {
              Code::TlsExpired
            }
            Cert::NotValidYet
            | Cert::NotValidYetContext { .. } => {
              Code::TlsNotYetValid
            }
            Cert::UnknownIssuer => Code::TlsUnknownIssuer,
            Cert::InvalidPurpose
            | Cert::InvalidPurposeContext { .. } => {
              Code::TlsWrongUsage
            }
            _ => Code::TlsError,
          };
          (Stage::ServerCertificate, code, "server_certificate")
        }
        TlsError::AlertReceived(
          Alert::CertificateRequired
          | Alert::BadCertificate
          | Alert::UnsupportedCertificate
          | Alert::CertificateRevoked
          | Alert::CertificateExpired
          | Alert::CertificateUnknown
          | Alert::UnknownCA,
        ) => {
          (Stage::Tls, Code::TlsRejected, "client_certificate")
        }
        TlsError::AlertReceived(_) => {
          (Stage::Tls, Code::TlsRejected, "tls")
        }
        _ => (Stage::Tls, Code::TlsError, "tls"),
      };
    }
    if let Some(error) = cause.downcast_ref::<io::Error>() {
      if error.kind() == io::ErrorKind::ConnectionRefused {
        break (Stage::Tcp, Code::ConnectRefused, "refused");
      }
      // io::Error::source() skips the nested rustls::Error itself.
      if let Some(inner) = error.get_ref() {
        cause = inner;
        continue;
      }
    }
    // hyper-util has no public DNS error type. Match only its fixed label.
    if connecting && cause.to_string() == "dns error" {
      break (Stage::Dns, Code::DnsFailure, "dns");
    }
    let Some(next) = cause.source() else {
      break if connecting {
        (Stage::Unknown, Code::ConnectFailed, "connect")
      } else {
        (Stage::Receive, Code::UpstreamTransport, "transport")
      };
    };
    cause = next;
  };
  Failure { stage, code, label }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{proxy, tests::test_upstream};
  use axum::{
    Router,
    body::{Body, to_bytes},
    extract::Request,
    http::StatusCode,
    routing::get,
  };
  use reqwest::dns::{Name, Resolve, Resolving};
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;
  use std::{sync::Arc, time::Duration};
  use tokio::net::TcpListener;

  struct NoDns;
  impl Resolve for NoDns {
    fn resolve(&self, _: Name) -> Resolving {
      Box::pin(async { Err("private DNS details".into()) })
    }
  }

  #[tokio::test]
  async fn dns_failure_only_exposes_a_fixed_auth_header() {
    let mut state =
      test_upstream("127.0.0.1:1".parse().unwrap());
    state.origin = "https://private.invalid".into();
    state.client = reqwest::Client::builder()
      .no_proxy()
      .dns_resolver(Arc::new(NoDns))
      .build()
      .unwrap();
    for (path, expected) in [
      ("/api/v1/auth/me?secret=query", Some("dns")),
      ("/api/v1/auth/options", Some("dns")),
      ("/api/v1/pages", None),
    ] {
      let request = Request::builder()
        .uri(path)
        .header("cookie", "secret=cookie")
        .header(HEADER, "spoofed")
        .body(Body::empty())
        .unwrap();
      let (logger, sink) = crate::logging_tests::capture();
      let response = logger
        .root()
        .unwrap()
        .scope(proxy(state.clone(), request))
        .await;
      let rows = sink.rows();
      let send = rows
        .iter()
        .find(|row| {
          row.event == sousarc_logging::Event::UpstreamRequest
        })
        .unwrap();
      assert_eq!(send.code, Some(Code::DnsFailure));
      assert_eq!(send.stage, Some(Stage::Dns));
      assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
      assert_eq!(
        response
          .headers()
          .get(HEADER)
          .map(|h| h.to_str().unwrap()),
        expected
      );
      assert_eq!(
        to_bytes(response.into_body(), 100).await.unwrap(),
        r#"{"error":"unavailable"}"#
      );
    }
  }

  #[test]
  fn distinguishes_local_verification_and_remote_rejection() {
    for (error, expected) in [
      (
        TlsError::InvalidCertificate(
          rustls::CertificateError::UnknownIssuer,
        ),
        "server_certificate",
      ),
      (
        TlsError::AlertReceived(Alert::UnknownCA),
        "client_certificate",
      ),
      (TlsError::AlertReceived(Alert::HandshakeFailure), "tls"),
    ] {
      let wrapped =
        io::Error::new(io::ErrorKind::InvalidData, error);
      assert_eq!(classify(&wrapped, true).label, expected);
    }
    assert_eq!(
      classify(&io::Error::other("secret"), true).label,
      "connect"
    );
    assert_eq!(
      classify(&io::Error::other("secret"), false).label,
      "transport"
    );
  }

  #[test]
  fn certificate_diagnostics_use_only_typed_evidence() {
    use rustls::CertificateError as Cert;
    for (cert, expected) in [
      (Cert::NotValidForName, Code::TlsServerNameMismatch),
      (Cert::Expired, Code::TlsExpired),
      (Cert::NotValidYet, Code::TlsNotYetValid),
      (Cert::InvalidPurpose, Code::TlsWrongUsage),
      (Cert::UnknownIssuer, Code::TlsUnknownIssuer),
    ] {
      let error = TlsError::InvalidCertificate(cert);
      let failure = classify(&error, true);
      assert_eq!(failure.code, expected);
      assert_eq!(failure.stage, Stage::ServerCertificate);
    }
    let error =
      TlsError::AlertReceived(Alert::CertificateRequired);
    assert!(classify(&error, true).code == Code::TlsRejected);
  }

  #[tokio::test]
  async fn refused_connection_is_not_an_http_status() {
    let listener =
      TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let state = test_upstream(listener.local_addr().unwrap());
    drop(listener);
    let (logger, sink) = crate::logging_tests::capture();
    let request = Request::get("/api/v1/auth/options")
      .body(Body::empty())
      .unwrap();
    let response = logger
      .root()
      .unwrap()
      .scope(proxy(state, request))
      .await;
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    assert!(response.headers()[HEADER] == "refused");
    let rows = sink.rows();
    let send = rows
      .iter()
      .find(|row| {
        row.event == sousarc_logging::Event::UpstreamRequest
      })
      .unwrap();
    assert_eq!(send.code, Some(Code::ConnectRefused));
    assert_eq!(send.stage, Some(Stage::Tcp));
    assert_eq!(send.status, None);
  }

  #[tokio::test]
  async fn timeout_and_upstream_responses_are_distinct() {
    let listener =
      TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let state = test_upstream(listener.local_addr().unwrap());
    let request = || {
      Request::builder()
        .uri("/api/v1/auth/me")
        .body(Body::empty())
        .unwrap()
    };
    let mut slow = state.clone();
    slow.client = reqwest::Client::builder()
      .no_proxy()
      .timeout(Duration::from_millis(100))
      .build()
      .unwrap();
    let (logger, sink) = crate::logging_tests::capture();
    let response = logger
      .root()
      .unwrap()
      .scope(proxy(slow, request()))
      .await;
    let rows = sink.rows();
    let send = rows
      .iter()
      .find(|row| {
        row.event == sousarc_logging::Event::UpstreamRequest
      })
      .unwrap();
    assert_eq!(send.code, Some(Code::ClientTimeout));
    assert_eq!(send.stage, Some(Stage::Receive));
    assert_eq!(response.headers()[HEADER], "timeout");

    let app = Router::new().route(
      "/api/v1/auth/me",
      get(|| async {
        (
          StatusCode::SERVICE_UNAVAILABLE,
          [(HEADER, "dns")],
          r#"{"error":"unavailable"}"#,
        )
      }),
    );
    let server = tokio::spawn(async move {
      axum::serve(listener, app).await.unwrap()
    });
    let response = proxy(state, request()).await;
    assert_eq!(
      response.status(),
      StatusCode::SERVICE_UNAVAILABLE
    );
    assert!(!response.headers().contains_key(HEADER));
    assert_eq!(
      to_bytes(response.into_body(), 100).await.unwrap(),
      r#"{"error":"unavailable"}"#
    );
    server.abort();
  }
}
