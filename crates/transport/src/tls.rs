use rustls::{
  ClientConfig, InconsistentKeys, RootCertStore, ServerConfig,
  client::WebPkiServerVerifier,
  crypto::CryptoProvider,
  pki_types::{CertificateDer, PrivateKeyDer},
  server::{WebPkiClientVerifier, danger::ClientCertVerifier},
};
use sousarc_startup::{StartupError, io_cause};
use std::{
  fs::File,
  io::{self, BufReader},
  path::Path,
  sync::Arc,
};

mod verify;
pub use verify::{
  verify_client_certificate, verify_server_certificate,
};

#[derive(Clone, Copy)]
pub struct TlsFile<'a> {
  pub setting: &'static str,
  pub path: &'a Path,
}

impl TlsFile<'_> {
  fn diagnostic(
    self,
    cause: impl Into<String>,
    repair: &'static str,
  ) -> StartupError {
    StartupError::new("TLS の構成", cause, repair)
      .with_setting(self.setting)
      .with_target(self.path.display())
  }

  fn open(self) -> Result<BufReader<File>, StartupError> {
    File::open(self.path).map(BufReader::new).map_err(|error| {
      self.diagnostic(
        format!("PEM ファイルを開けません。{}", io_cause(&error)),
        "設定ファイルからの相対パスと、起動ユーザーの読み取り権限を確認してください。",
      )
    })
  }
}

fn certs(
  file: TlsFile<'_>,
) -> Result<Vec<CertificateDer<'static>>, StartupError> {
  let mut reader = file.open()?;
  let certificates = rustls_pemfile::certs(&mut reader)
    .collect::<io::Result<Vec<_>>>()
    .map_err(|error| file.diagnostic(
      format!("証明書の PEM を読み取れません。{}", io_cause(&error)),
      "BEGIN CERTIFICATE ブロックを含む PEM ファイルを指定してください。",
    ))?;
  if certificates.is_empty() {
    return Err(file.diagnostic(
      "PEM ファイルに証明書がありません。",
      "BEGIN CERTIFICATE ブロックを含む PEM ファイルを指定してください。",
    ));
  }
  Ok(certificates)
}

fn key(
  file: TlsFile<'_>,
) -> Result<PrivateKeyDer<'static>, StartupError> {
  let mut reader = file.open()?;
  let repair = "証明書と組になる、PEM 形式の暗号化されていない秘密鍵を指定してください。";
  rustls_pemfile::private_key(&mut reader)
    .map_err(|error| {
      file.diagnostic(
        format!(
          "秘密鍵の PEM を読み取れません。{}",
          io_cause(&error)
        ),
        repair,
      )
    })?
    .ok_or_else(|| {
      file.diagnostic(
        "PEM ファイルに読み込める秘密鍵がありません。",
        repair,
      )
    })
}

fn roots(
  file: TlsFile<'_>,
) -> Result<RootCertStore, StartupError> {
  let mut roots = RootCertStore::empty();
  for cert in certs(file)? {
    roots.add(cert).map_err(|_| file.diagnostic(
      "信頼する CA の証明書を登録できません。",
      "通信相手の証明書を検証できる、正しい PEM 形式の CA 証明書を指定してください。",
    ))?;
  }
  Ok(roots)
}

fn identity_failure(
  error: rustls::Error,
  cert: TlsFile<'_>,
  key: TlsFile<'_>,
) -> StartupError {
  let cause = match error {
    rustls::Error::InconsistentKeys(
      InconsistentKeys::KeyMismatch,
    ) => "証明書と秘密鍵が一致しません。",
    rustls::Error::InvalidCertificate(_) => {
      "証明書チェーンを読み取れません。"
    }
    _ => "証明書と秘密鍵で TLS を構成できません。",
  };
  StartupError::new(
    "TLS の構成",
    cause,
    "同じ鍵ペアの証明書と秘密鍵を指定し、証明書チェーンと PEM 形式を確認してください。",
  )
    .with_setting(format!("{}、{}", cert.setting, key.setting))
    .with_target(format!("{}、{}", cert.path.display(), key.path.display()))
}

fn protocol_failure(_: rustls::Error) -> StartupError {
  StartupError::new(
    "TLS の構成",
    "TLS 1.3 を初期化できません。",
    "利用している環境に対応する SousARC のビルドを確認してください。",
  )
}

// Share the same trust stores and verification policy with the offline checks.
fn provider() -> Arc<CryptoProvider> {
  Arc::new(rustls::crypto::ring::default_provider())
}

fn client_verifier(
  ca: TlsFile<'_>,
  provider: Arc<CryptoProvider>,
) -> Result<Arc<dyn ClientCertVerifier>, StartupError> {
  WebPkiClientVerifier::builder_with_provider(Arc::new(roots(ca)?), provider)
    .build()
    .map_err(|_| ca.diagnostic(
      "クライアント証明書を検証する CA を構成できません。",
      "クライアント証明書を発行した PEM 形式の CA 証明書を指定してください。",
    ))
}

fn server_verifier(
  ca: TlsFile<'_>,
  provider: Arc<CryptoProvider>,
) -> Result<Arc<WebPkiServerVerifier>, StartupError> {
  WebPkiServerVerifier::builder_with_provider(Arc::new(roots(ca)?), provider)
    .build()
    .map_err(|_| ca.diagnostic(
      "サーバー証明書を検証する CA を構成できません。",
      "サーバー証明書を発行した PEM 形式の CA 証明書を指定してください。",
    ))
}

pub fn server_tls(
  cert: TlsFile<'_>,
  private_key: TlsFile<'_>,
  client_ca: Option<TlsFile<'_>>,
) -> Result<ServerConfig, StartupError> {
  let provider = provider();
  let builder =
    ServerConfig::builder_with_provider(provider.clone())
      .with_protocol_versions(&[&rustls::version::TLS13])
      .map_err(protocol_failure)?;
  let auth = match client_ca {
    Some(ca) => builder.with_client_cert_verifier(
      client_verifier(ca, provider)?,
    ),
    None => builder.with_no_client_auth(),
  };
  auth
    .with_single_cert(certs(cert)?, key(private_key)?)
    .map_err(|error| identity_failure(error, cert, private_key))
}

pub fn client_tls(
  ca: TlsFile<'_>,
  cert: TlsFile<'_>,
  private_key: TlsFile<'_>,
) -> Result<ClientConfig, StartupError> {
  let provider = provider();
  ClientConfig::builder_with_provider(provider.clone())
    .with_protocol_versions(&[&rustls::version::TLS13])
    .map_err(protocol_failure)?
    .with_webpki_verifier(server_verifier(ca, provider)?)
    .with_client_auth_cert(certs(cert)?, key(private_key)?)
    .map_err(|error| identity_failure(error, cert, private_key))
}
