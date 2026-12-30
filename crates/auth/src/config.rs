use crate::observation::Work;
use anyhow::Result;
use lettre::{
  Address, AsyncSmtpTransport, AsyncTransport, Message,
  Tokio1Executor, message::header::ContentType,
  transport::smtp::authentication::Credentials,
};
use serde::Deserialize;
use sousarc_config::{SmtpConfig, smtp_failure};
pub(crate) use sousarc_config::{
  VerifierProtocol, normalize_email,
};
use sousarc_logging::{Code, Operation, Stage};
use sousarc_startup::StartupError;
use std::{
  env,
  ops::{Deref, DerefMut},
  time::Duration,
};
use webauthn_rs::{Webauthn, WebauthnBuilder};

#[derive(Clone, Deserialize)]
#[serde(transparent)]
pub struct AuthConfig(sousarc_config::AuthConfig);

impl From<sousarc_config::AuthConfig> for AuthConfig {
  fn from(config: sousarc_config::AuthConfig) -> Self {
    Self(config)
  }
}

impl Deref for AuthConfig {
  type Target = sousarc_config::AuthConfig;

  fn deref(&self) -> &Self::Target {
    &self.0
  }
}

impl DerefMut for AuthConfig {
  fn deref_mut(&mut self) -> &mut Self::Target {
    &mut self.0
  }
}

impl AuthConfig {
  pub(crate) fn build(
    self,
  ) -> Result<
    (sousarc_config::PublicUrl, Webauthn, Option<Mailer>),
    StartupError,
  > {
    let public_url = self.0.public_url()?;
    let webauthn = WebauthnBuilder::new(&self.0.rp_id, public_url.origin_url())
      .and_then(|builder| builder.rp_name("SousARC").build())
      .map_err(|_| StartupError::new(
        "WebAuthn の初期化",
        "WebAuthn の認証構成を生成できません。",
        "公開オリジンとそれに対応する RP ID を確認してください。",
      ).with_setting("auth.rp_id / auth.public_origin"))?;
    let mailer = self.0.smtp.map(build_smtp).transpose()?;
    Ok((public_url, webauthn, mailer))
  }
}

fn build_smtp(
  config: SmtpConfig,
) -> Result<Mailer, StartupError> {
  let (from, loopback) = config.validate()?;
  let host = config.smtp_host.as_str();
  let port = config.smtp_port;
  let mut smtp = if config.smtp_tls {
    let builder = if port == 465 {
      AsyncSmtpTransport::<Tokio1Executor>::relay(host)
    } else {
      AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)
    };
    builder.map_err(|_| smtp_failure(
        "auth.smtp_tls / auth.smtp_host / auth.smtp_port",
        "SMTP の TLS 構成を生成できません。",
        "証明書に対応する SMTP ホスト名、起動環境の信頼済み証明書、サーバーの TLS 方式を確認してください。ポート 465 では TLS、その他のポートでは STARTTLS を使います。",
      ))?
  } else {
    AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(
      loopback.expect("validated loopback").to_string(),
    )
  };
  match (config.smtp_username_env, config.smtp_password_env) {
    (None, None) => {}
    (Some(username_env), Some(password_env)) => {
      let username = smtp_credential(
        "auth.smtp_username_env",
        &username_env,
      )?;
      let password = smtp_credential(
        "auth.smtp_password_env",
        &password_env,
      )?;
      smtp =
        smtp.credentials(Credentials::new(username, password));
    }
    _ => unreachable!("validated SMTP credentials"),
  }
  let from = from.parse::<Address>().map_err(|_| smtp_failure(
        "auth.mail_from",
        "送信元メールアドレスの形式が正しくありません。",
        "送信元をメールアドレスとして指定してください。例 mail_from = \"sousarc@example.test\"。",
      ))?;
  let transport = smtp
    .port(port)
    .timeout(Some(Duration::from_secs(10)))
    .build();
  Ok(Mailer { transport, from })
}

fn smtp_credential(
  setting: &'static str,
  name: &str,
) -> Result<String, StartupError> {
  let cause = match env::var(name) {
    Ok(value) if value.is_empty() => {
      "SMTP 認証の環境変数が空です。"
    }
    Ok(value) => return Ok(value),
    Err(env::VarError::NotPresent) => {
      "SMTP 認証の環境変数が設定されていません。"
    }
    Err(env::VarError::NotUnicode(_)) => {
      "SMTP 認証の環境変数の値が有効な Unicode 文字列ではありません。"
    }
  };
  Err(smtp_failure(
    setting,
    cause,
    "環境変数名を確認し、起動プロセスの環境で対応する認証情報を設定してください。",
  ))
}

pub(crate) struct Mailer {
  transport: AsyncSmtpTransport<Tokio1Executor>,
  from: Address,
}

impl Mailer {
  pub async fn send(
    &self,
    to: &str,
    public_base: &str,
    flow_id: &str,
    token: &str,
  ) -> Result<()> {
    let mut work = Work::start(Operation::Mail, Stage::Prepare);
    let message =
      match self.message(to, public_base, flow_id, token) {
        Ok(message) => message,
        Err(error) => {
          work.failed(Code::SmtpFailed);
          return Err(error);
        }
      };
    work.stage(Stage::Send);
    match tokio::time::timeout(
      Duration::from_secs(15),
      self.transport.send(message),
    )
    .await
    {
      Ok(Ok(_)) => {
        work.success();
        Ok(())
      }
      Ok(Err(error)) => {
        work.failed(Code::SmtpFailed);
        Err(error.into())
      }
      Err(error) => {
        work.unknown(Code::ClientTimeout);
        Err(error.into())
      }
    }
  }

  fn message(
    &self,
    to: &str,
    public_base: &str,
    flow_id: &str,
    token: &str,
  ) -> Result<Message> {
    let link = format!(
      "{public_base}/#auth=email&flow_id={flow_id}&email_token={token}"
    );
    let message = Message::builder()
            .from(self.from.clone().into())
            .to(to.parse::<Address>()?.into())
            .subject("SousARC メール確認")
            .header(ContentType::TEXT_PLAIN)
            .body(format!("SousARC メール確認\r\n{link}\r\n\r\n確認値\r\n{token}\r\n"))?;
    Ok(message)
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
