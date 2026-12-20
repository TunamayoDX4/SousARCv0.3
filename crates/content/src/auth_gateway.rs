//! 認証 API の転送失敗を、URL や認証情報を含まない分類だけで伝える。
use axum::{http::HeaderValue, response::Response};
use rustls::{AlertDescription as Alert, Error as TlsError};
use std::{error::Error, io};

const HEADER: &str = "x-sousarc-upstream-error";

pub(super) fn diagnose(
  response: &mut Response,
  error: &reqwest::Error,
) {
  let reason = if error.is_timeout() {
    "timeout"
  } else {
    classify(error, error.is_connect())
  };
  response
    .headers_mut()
    .insert(HEADER, HeaderValue::from_static(reason));
}

fn classify(
  mut cause: &(dyn Error + 'static),
  connecting: bool,
) -> &'static str {
  loop {
    if let Some(tls) = cause.downcast_ref::<TlsError>() {
      return match tls {
        TlsError::InvalidCertificate(_) => "server_certificate",
        TlsError::AlertReceived(
          Alert::CertificateRequired
          | Alert::BadCertificate
          | Alert::UnsupportedCertificate
          | Alert::CertificateRevoked
          | Alert::CertificateExpired
          | Alert::CertificateUnknown
          | Alert::UnknownCA,
        ) => "client_certificate",
        _ => "tls",
      };
    }
    if let Some(error) = cause.downcast_ref::<io::Error>() {
      if error.kind() == io::ErrorKind::ConnectionRefused {
        return "refused";
      }
      // io::Error::source() は内包する rustls::Error 自体を飛ばす。
      if let Some(inner) = error.get_ref() {
        cause = inner;
        continue;
      }
    }
    // hyper-util の DNS 失敗には公開の判定 API がない。
    // 固定ラベルだけを照合し、OS のローカライズされた文言は使わない。
    if connecting && cause.to_string() == "dns error" {
      return "dns";
    }
    let Some(next) = cause.source() else {
      return if connecting { "connect" } else { "transport" };
    };
    cause = next;
  }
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
      let response = proxy(state.clone(), request).await;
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
      assert_eq!(classify(&wrapped, true), expected);
    }
    assert_eq!(
      classify(&io::Error::other("secret"), true),
      "connect"
    );
    assert_eq!(
      classify(&io::Error::other("secret"), false),
      "transport"
    );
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
    let response = proxy(slow, request()).await;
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
