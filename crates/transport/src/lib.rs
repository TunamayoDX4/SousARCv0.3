//! TOML の読み込みと、公開リスナー・サーバー間接続の証明書設定。
pub mod query;

use anyhow::{Context, Result, ensure};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer},
  server::WebPkiClientVerifier,
};
use serde::de::DeserializeOwned;
use std::{
  fs,
  io::BufReader,
  path::{Path, PathBuf},
  sync::Arc,
};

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

pub fn settings<T: DeserializeOwned>(file: &Path) -> Result<T> {
  let input = fs::read_to_string(file).with_context(|| {
    format!("設定ファイルを開けません: {}", file.display())
  })?;
  // TOML のエラー表示には設定値が含まれ得るため、行位置と診断だけを伝える。
  toml::from_str(&input).map_err(|err: toml::de::Error| {
    anyhow::anyhow!(
      "TOML 設定エラー (byte {:?}): {}",
      err.span(),
      err.message()
    )
  })
}
pub fn relative(file: &Path, value: &Path) -> PathBuf {
  file
    .parent()
    .unwrap_or_else(|| Path::new("."))
    .join(value)
}
fn certs(file: &Path) -> Result<Vec<CertificateDer<'static>>> {
  let mut reader =
    BufReader::new(fs::File::open(file).with_context(
      || format!("証明書を開けません: {}", file.display()),
    )?);
  let chain = rustls_pemfile::certs(&mut reader)
    .collect::<std::io::Result<Vec<_>>>()?;
  ensure!(
    !chain.is_empty(),
    "証明書が空です: {}",
    file.display()
  );
  Ok(chain)
}
fn key(file: &Path) -> Result<PrivateKeyDer<'static>> {
  rustls_pemfile::private_key(&mut BufReader::new(
    fs::File::open(file).with_context(|| {
      format!("鍵ファイルを開けません: {}", file.display())
    })?,
  ))?
  .context("PEM秘密鍵が必要です")
}
fn roots(file: &Path) -> Result<RootCertStore> {
  let mut roots = RootCertStore::empty();
  for cert in certs(file)? {
    roots.add(cert)?;
  }
  Ok(roots)
}
pub fn server_tls(
  cert: &Path,
  private_key: &Path,
  client_ca: Option<&Path>,
) -> Result<ServerConfig> {
  let provider =
    Arc::new(rustls::crypto::ring::default_provider());
  let builder =
    ServerConfig::builder_with_provider(provider.clone())
      .with_protocol_versions(&[&rustls::version::TLS13])?;
  let auth = match client_ca {
    Some(ca) => builder.with_client_cert_verifier(
      WebPkiClientVerifier::builder_with_provider(
        Arc::new(roots(ca)?),
        provider,
      )
      .build()?,
    ),
    None => builder.with_no_client_auth(),
  };
  Ok(auth.with_single_cert(certs(cert)?, key(private_key)?)?)
}
pub fn client_tls(
  ca: &Path,
  cert: &Path,
  private_key: &Path,
) -> Result<ClientConfig> {
  Ok(
    ClientConfig::builder_with_provider(Arc::new(
      rustls::crypto::ring::default_provider(),
    ))
    .with_protocol_versions(&[&rustls::version::TLS13])?
    .with_root_certificates(roots(ca)?)
    .with_client_auth_cert(certs(cert)?, key(private_key)?)?,
  )
}
