//! TOML の読み込みと、公開リスナー・サーバー間接続の証明書設定。
pub mod query;

mod accept;
mod runtime;
mod settings;
mod tls;

pub use accept::{ObservedTls, TlsPeer};
pub use runtime::startup_runtime;
pub use settings::{decode, settings};
pub use tls::{
  TlsFile, client_tls, server_tls, verify_client_certificate,
  verify_server_certificate,
};

use std::path::{Path, PathBuf};

/// 文書本体の展開後上限。既存設定で値を省略した場合に使う。
pub fn default_document_limit() -> usize {
  128 * 1024 * 1024
}

/// 本文、最大1 MiBの概要Markdown、タイトルや要求IDなどのための余裕。
pub fn document_request_limit(
  max_document_bytes: usize,
) -> usize {
  max_document_bytes.saturating_add(1024 * 1024 + 128 * 1024)
}

pub fn relative(file: &Path, value: &Path) -> PathBuf {
  file
    .parent()
    .unwrap_or_else(|| Path::new("."))
    .join(value)
}

/// Validate the URI used by an S3 client without constructing the client.
/// Returns whether plain HTTP is permitted for this endpoint.
pub fn s3_endpoint(
  endpoint: &str,
) -> Result<bool, &'static str> {
  use std::net::IpAddr;

  if endpoint.contains(['?', '#', '\\']) {
    return Err("invalid image storage S3 endpoint");
  }
  let uri: axum::http::Uri = endpoint
    .parse()
    .map_err(|_| "invalid image storage S3 endpoint")?;
  let authority = uri
    .authority()
    .ok_or("image storage S3 endpoint requires a host")?;
  if authority.as_str().contains('@') {
    return Err(
      "image storage S3 endpoint contains credentials",
    );
  }
  let host = authority.host();
  if host.is_empty() {
    return Err("image storage S3 endpoint requires a host");
  }
  if authority.as_str() != host
    && authority.port_u16().is_none()
  {
    return Err(
      "image storage S3 endpoint has an invalid port",
    );
  }
  let address =
    host.trim_start_matches('[').trim_end_matches(']');
  match uri.scheme_str() {
    Some("https") => Ok(false),
    Some("http")
      if host.eq_ignore_ascii_case("localhost")
        || address
          .parse::<IpAddr>()
          .is_ok_and(|ip| ip.is_loopback()) =>
    {
      Ok(true)
    }
    Some("http") => Err(
      "HTTP image storage S3 endpoint requires a loopback host",
    ),
    _ => Err(
      "image storage S3 endpoint requires HTTPS or loopback HTTP",
    ),
  }
}

pub mod observation;
