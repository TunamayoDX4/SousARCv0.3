use anyhow::{Context, Result, bail, ensure};
use lettre::{
  Address, AsyncSmtpTransport, AsyncTransport, Message,
  Tokio1Executor, message::header::ContentType,
  transport::smtp::authentication::Credentials,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{net::IpAddr, time::Duration};
use url::Url;
use webauthn_rs::{Webauthn, WebauthnBuilder};

#[derive(Clone, Deserialize)]
#[serde(try_from = "AuthConfigInput")]
pub struct AuthConfig {
  pub public_origin: String,
  pub rp_id: String,
  pub(crate) verifier_protocols: Vec<VerifierProtocol>,
  smtp: Option<SmtpConfig>,
}

#[derive(
  Clone, Copy, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub(crate) enum VerifierProtocol {
  Http,
  Mcp,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ApiVerifierConfig {
  enabled: Vec<VerifierProtocol>,
}

impl Default for ApiVerifierConfig {
  fn default() -> Self {
    Self {
      enabled: vec![
        VerifierProtocol::Http,
        VerifierProtocol::Mcp,
      ],
    }
  }
}

#[derive(Deserialize)]
struct AuthConfigInput {
  public_origin: String,
  rp_id: String,
  #[serde(default)]
  email_delivery_enabled: bool,
  #[serde(default)]
  api_verifier: ApiVerifierConfig,
  // 配送が有効なときだけ SMTP 項目の型を検査する。
  #[serde(flatten)]
  smtp: Map<String, Value>,
}

#[derive(Clone, Deserialize)]
struct SmtpConfig {
  smtp_host: String,
  smtp_port: u16,
  smtp_tls: bool,
  mail_from: String,
  smtp_username_env: Option<String>,
  smtp_password_env: Option<String>,
}

impl TryFrom<AuthConfigInput> for AuthConfig {
  type Error = serde_json::Error;

  fn try_from(
    input: AuthConfigInput,
  ) -> Result<Self, Self::Error> {
    let smtp = input
      .email_delivery_enabled
      .then(|| {
        serde_json::from_value(Value::Object(input.smtp))
      })
      .transpose()?;
    let mut verifier_protocols = Vec::new();
    for protocol in input.api_verifier.enabled {
      if !verifier_protocols.contains(&protocol) {
        verifier_protocols.push(protocol);
      }
    }
    Ok(Self {
      public_origin: input.public_origin,
      rp_id: input.rp_id,
      verifier_protocols,
      smtp,
    })
  }
}

impl AuthConfig {
  pub(crate) fn build(
    self,
  ) -> Result<(String, Webauthn, Option<Mailer>)> {
    let origin = Url::parse(&self.public_origin)
      .context("auth.public_origin")?;
    ensure!(
      origin.scheme() == "https"
        && origin.origin().ascii_serialization()
          == self.public_origin
        && origin.host_str().is_some(),
      "auth.public_origin must be a canonical HTTPS origin"
    );
    ensure!(
      !self.rp_id.is_empty()
        && self
          .rp_id
          .bytes()
          .all(|byte| byte.is_ascii_lowercase()
            || byte.is_ascii_digit()
            || matches!(byte, b'.' | b'-')),
      "invalid auth.rp_id"
    );
    let webauthn = WebauthnBuilder::new(&self.rp_id, &origin)?
      .rp_name("SousARC")
      .build()?;

    let mailer =
      self.smtp.map(SmtpConfig::build).transpose()?;
    Ok((self.public_origin, webauthn, mailer))
  }
}

impl SmtpConfig {
  fn build(self) -> Result<Mailer> {
    let host = self.smtp_host.as_str();
    let port = self.smtp_port;
    ensure!(port != 0, "invalid auth.smtp_port");
    let host_ip = host.parse::<IpAddr>().ok();
    if host_ip.is_none() {
      ensure!(
        matches!(url::Host::parse(host), Ok(url::Host::Domain(domain)) if !domain.is_empty())
          && host
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric()
              || matches!(byte, b'.' | b'-')),
        "invalid auth.smtp_host"
      );
    }
    let mut smtp = if self.smtp_tls {
      if port == 465 {
        AsyncSmtpTransport::<Tokio1Executor>::relay(host)?
      } else {
        AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(
          host,
        )?
      }
    } else {
      let loopback = if host.eq_ignore_ascii_case("localhost") {
        IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)
      } else {
        host_ip
          .filter(IpAddr::is_loopback)
          .context("plaintext SMTP requires loopback")?
      };
      AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(
        loopback.to_string(),
      )
    };
    match (self.smtp_username_env, self.smtp_password_env) {
      (None, None) => {}
      (Some(username_env), Some(password_env)) => {
        let username = std::env::var(username_env)
          .context("SMTP username env")?;
        let password = std::env::var(password_env)
          .context("SMTP password env")?;
        ensure!(
          !username.is_empty() && !password.is_empty(),
          "empty SMTP credential"
        );
        smtp = smtp
          .credentials(Credentials::new(username, password));
      }
      _ => bail!(
        "both SMTP credential environment variables must be configured"
      ),
    }
    let from = normalize_email(&self.mail_from)
      .context("invalid auth.mail_from")?
      .parse()?;
    let transport = smtp
      .port(port)
      .timeout(Some(Duration::from_secs(10)))
      .build();
    Ok(Mailer { transport, from })
  }
}

pub(crate) fn normalize_email(input: &str) -> Option<String> {
  if input.len() > 254
    || !input.is_ascii()
    || input.bytes().any(|byte| byte.is_ascii_control())
  {
    return None;
  }
  let (local, domain) = input.rsplit_once('@')?;
  let canonical =
    format!("{local}@{}", domain.to_ascii_lowercase());
  canonical.parse::<Address>().ok()?;
  Some(canonical)
}

pub(crate) struct Mailer {
  transport: AsyncSmtpTransport<Tokio1Executor>,
  from: Address,
}

impl Mailer {
  pub async fn send(
    &self,
    to: &str,
    origin: &str,
    flow_id: &str,
    token: &str,
  ) -> Result<()> {
    let link = format!(
      "{origin}/#auth=email&flow_id={flow_id}&email_token={token}"
    );
    let message = Message::builder()
            .from(self.from.clone().into())
            .to(to.parse::<Address>()?.into())
            .subject("SousARC メール確認")
            .header(ContentType::TEXT_PLAIN)
            .body(format!("SousARC メール確認\r\n{link}\r\n\r\n確認値\r\n{token}\r\n"))?;
    tokio::time::timeout(
      Duration::from_secs(15),
      self.transport.send(message),
    )
    .await??;
    Ok(())
  }
}

pub(crate) fn email_hint(email: &str) -> String {
  let (local, domain) = email
    .rsplit_once('@')
    .expect("stored email is validated");
  let first: String = local.chars().take(3).collect();
  let suffix = domain
    .rsplit('.')
    .next()
    .expect("email contains a domain");
  format!("{first}******@******.{suffix}")
}
