//! Script-free pages shared by the OAuth authority and the public proxy.
pub mod problem;

use axum::{
  http::{HeaderValue, header},
  response::{Html, IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

impl problem::Problem<'_> {
  /// Keep the protocol status, response extensions (including audit
  /// decisions), and any existing Vary fields on either representation.
  pub fn present(&self, html: bool, response: &mut Response) {
    debug_assert!(response.status() == self.status);
    if html {
      let (parts, body) = self.render().into_parts();
      *response.body_mut() = body;
      let headers = response.headers_mut();
      headers.remove(header::CONTENT_LENGTH);
      headers.insert(
        header::CONTENT_TYPE,
        parts.headers[header::CONTENT_TYPE].clone(),
      );
    }
    response
      .headers_mut()
      .append(header::VARY, HeaderValue::from_static("Accept"));
  }
}

const CSP: &str = "default-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'";
// Browsers normalize CRLF before hashing a style element.
static STYLE: LazyLock<String> = LazyLock::new(|| {
  include_str!("page.css").replace("\r\n", "\n")
});
static HTML_CSP: LazyLock<HeaderValue> = LazyLock::new(|| {
  let hash = STANDARD.encode(Sha256::digest(STYLE.as_bytes()));
  HeaderValue::from_str(&format!(
    "{CSP}; style-src 'sha256-{hash}'; style-src-attr 'none'"
  ))
  .expect("static CSP with base64 digest")
});

/// Apply after selecting the representation, including on local proxy errors.
pub fn protect(response: &mut Response) {
  let headers = response.headers_mut();
  let html = headers
    .get(header::CONTENT_TYPE)
    .is_some_and(|v| v == "text/html; charset=utf-8");
  headers.insert(
    header::CONTENT_SECURITY_POLICY,
    if html {
      HTML_CSP.clone()
    } else {
      HeaderValue::from_static(CSP)
    },
  );
  for (name, value) in [
    (header::CACHE_CONTROL, "no-store"),
    (header::PRAGMA, "no-cache"),
    (header::REFERRER_POLICY, "no-referrer"),
    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
  ] {
    headers.insert(name, HeaderValue::from_static(value));
  }
}

/// Escape values for text or quoted attributes in the page templates.
pub fn escape(text: &str) -> String {
  text
    .replace('&', "&amp;")
    .replace('<', "&lt;")
    .replace('>', "&gt;")
    .replace('"', "&quot;")
    .replace('\'', "&#39;")
}

pub enum Screen<'a> {
  Login,
  Consent,
  /// Only pass the raw, verified callback after consuming the consent.
  Allowed(&'a str),
  Denied(&'a str),
  Error(&'static str),
}

/// Body is template HTML. Escape every interpolated value at its source.
pub fn page(
  screen: Screen<'_>,
  title: &'static str,
  body: &str,
) -> Response {
  let (label, icon) = match screen {
    Screen::Login => {
      ("ログインの確認", "M10 5H4v14h6m4-12 5 5-5 5M8 12h11")
    }
    Screen::Consent => (
      "アクセスの確認",
      "M9 5H5v16h14V5h-4M9 3h6v4H9zM8 14l3 3 5-6",
    ),
    Screen::Allowed(_) => {
      ("連携先に戻る", "m5 12 4.5 4.5L19 7")
    }
    Screen::Denied(_) => {
      ("連携先に戻る", "M12 3a9 9 0 1 0 .01 0M8 12h8")
    }
    Screen::Error(stage) => (
      stage,
      "M10.4 4.5 2.9 18a2 2 0 0 0 1.7 3h14.8a2 2 0 0 0 1.7-3L13.6 4.5a1.85 1.85 0 0 0-3.2 0ZM12 10v4m0 3h.01",
    ),
  };
  let (class, meta) = match screen {
    // Without strict-origin browsers may send Origin: null on form POSTs.
    Screen::Login | Screen::Consent => (
      "panel",
      "<meta name=referrer content=strict-origin>".into(),
    ),
    Screen::Allowed(url) | Screen::Denied(url) => (
      "panel",
      format!(
        r#"<meta http-equiv="refresh" content="0;url={}">"#,
        escape(url)
      ),
    ),
    Screen::Error(_) => ("panel error", String::new()),
  };
  let style = STYLE.as_str();
  let header = include_str!("header.html");
  Html(format!(r#"<!doctype html>
<html lang="ja"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">{meta}
<title>{title} · SousARC</title><style>{style}</style></head>
<body>{header}<main class="wrap"><section class="{class}" aria-labelledby="title">
<div class="step"><span class="mark"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="{icon}"/></svg></span>{label}</div>
<h1 id="title">{title}</h1>{body}</section></main></body></html>"#)).into_response()
}
