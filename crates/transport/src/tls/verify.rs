use super::{
  TlsFile, certs, client_verifier, provider, server_verifier,
};
use rustls::{
  client::danger::ServerCertVerifier,
  pki_types::{ServerName, UnixTime},
};
use sousarc_startup::StartupError;

const STAGE: &str = "TLS 証明書の検証";

/// 原典の証明書チェーンと接続先の DNS 名または IP アドレスを
/// 名前解決や接続を行わずに検証する。IPv6 は角括弧を外して渡す。
pub fn verify_server_certificate(
  ca: TlsFile<'_>,
  cert: TlsFile<'_>,
  host: &str,
) -> Result<(), StartupError> {
  verify_at(ca, cert, Peer::Server(host), UnixTime::now())
}

/// 原典が受け取るクライアント証明書チェーンを接続せずに検証する。
pub fn verify_client_certificate(
  ca: TlsFile<'_>,
  cert: TlsFile<'_>,
) -> Result<(), StartupError> {
  verify_at(ca, cert, Peer::Client, UnixTime::now())
}

enum Peer<'a> {
  Server(&'a str),
  Client,
}

fn verify_at(
  ca: TlsFile<'_>,
  cert: TlsFile<'_>,
  peer: Peer<'_>,
  now: UnixTime,
) -> Result<(), StartupError> {
  let chain = certs(cert)?;
  let (leaf, intermediates) =
    chain.split_first().expect("certs rejects empty chains");
  let result = match peer {
    Peer::Server(host) => {
      let name = ServerName::try_from(host).map_err(|_| {
        StartupError::new(
          STAGE,
          "接続先のホスト名を TLS の検証に使用できません。",
          "接続先 URL に有効な DNS 名または IP アドレスを指定してください。",
        ).with_setting("content.authority_url")
      })?;
      server_verifier(ca, provider())?
        .verify_server_cert(
          leaf,
          intermediates,
          &name,
          &[],
          now,
        )
        .map(|_| ())
    }
    Peer::Client => client_verifier(ca, provider())?
      .verify_client_cert(leaf, intermediates, now)
      .map(|_| ()),
  };
  result.map_err(|error| {
    verification_failure(error, ca.setting, cert.setting, peer)
  })
}

// rustls errors can contain both the requested name and the certificate's SANs.
fn verification_failure(
  error: rustls::Error,
  ca: &str,
  cert: &str,
  peer: Peer<'_>,
) -> StartupError {
  use rustls::{
    CertificateError::*, Error::InvalidCertificate,
  };

  match error {
    InvalidCertificate(NotValidForName | NotValidForNameContext { .. }) => {
      StartupError::new(
        STAGE,
        "接続先のホスト名または IP アドレスが原典証明書と一致しません。",
        "証明書の SAN に含まれる名前または IP アドレスを指定してください。名前を使う場合は、コンテンツサーバーでその名前を解決できるか確認してください。",
      ).with_setting(format!("content.authority_url、{cert}"))
    }
    InvalidCertificate(UnknownIssuer) => {
      StartupError::new(
        STAGE,
        "証明書の発行元を指定した CA までたどれません。",
        "発行元に合う CA 証明書を指定し、相手の証明書に必要な中間証明書が続いているか確認してください。",
      ).with_setting(format!("{ca}、{cert}"))
    }
    InvalidCertificate(BadSignature) => {
      StartupError::new(
        STAGE,
        "指定した CA で証明書チェーンの署名を検証できません。",
        "同名の別の CA を使っていないか確認し、発行時の CA 証明書と中間証明書を指定してください。",
      ).with_setting(format!("{ca}、{cert}"))
    }
    InvalidCertificate(BadEncoding) => {
      StartupError::new(
        STAGE,
        "証明書の形式が正しくありません。",
        "発行元から取得した証明書と中間証明書が破損していないか確認してください。",
      ).with_setting(cert)
    }
    InvalidCertificate(Expired | ExpiredContext { .. }) => {
      StartupError::new(
        STAGE,
        "証明書の有効期限が切れています。",
        "システム時刻を確認し、期限切れの証明書を更新してください。",
      ).with_setting(cert)
    }
    InvalidCertificate(NotValidYet | NotValidYetContext { .. }) => {
      StartupError::new(
        STAGE,
        "証明書の有効期間の開始前です。",
        "システム時刻を確認し、現在有効な証明書を指定してください。",
      ).with_setting(cert)
    }
    InvalidCertificate(InvalidPurpose | InvalidPurposeContext { .. }) => {
      let purpose = match peer {
        Peer::Server(_) => "サーバー",
        Peer::Client => "クライアント",
      };
      StartupError::new(
        STAGE,
        format!("証明書の用途が{purpose}認証に対応していません。"),
        format!("{purpose}認証に使える証明書を指定してください。"),
      ).with_setting(cert)
    }
    _ => StartupError::new(
      STAGE,
      "証明書チェーンを検証できません。",
      "証明書の形式と順序、中間証明書、信頼する CA を確認してください。",
    ).with_setting(format!("{ca}、{cert}")),
  }
}

#[cfg(test)]
mod tests;
