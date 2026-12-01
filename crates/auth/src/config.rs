use anyhow::{Context, Result, bail, ensure};
use lettre::{
  Address, AsyncSmtpTransport, AsyncTransport, Message,
  Tokio1Executor, message::header::ContentType,
  transport::smtp::authentication::Credentials,
};
use serde::Deserialize;
use std::{net::IpAddr, time::Duration};
use url::Url;
use webauthn_rs::{Webauthn, WebauthnBuilder};

#[derive(Clone, Deserialize)]
pub struct AuthConfig {
  pub public_origin: String,
  pub rp_id: String,
  #[serde(default)]
  pub email_delivery_enabled: bool,
  pub smtp_host: Option<String>,
  pub smtp_port: Option<u16>,
  pub smtp_tls: Option<bool>,
  pub mail_from: Option<String>,
  pub smtp_username_env: Option<String>,
  pub smtp_password_env: Option<String>,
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

    let mailer = self
      .email_delivery_enabled
      .then(|| self.build_mailer())
      .transpose()?;
    Ok((self.public_origin, webauthn, mailer))
  }

  fn build_mailer(&self) -> Result<Mailer> {
    let host = self
      .smtp_host
      .as_deref()
      .context("missing auth.smtp_host")?;
    let port =
      self.smtp_port.context("missing auth.smtp_port")?;
    let tls = self.smtp_tls.context("missing auth.smtp_tls")?;
    let from = self
      .mail_from
      .as_deref()
      .context("missing auth.mail_from")?;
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
    let mut smtp = if tls {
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
    match (&self.smtp_username_env, &self.smtp_password_env) {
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
    let from = normalize_email(from)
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
