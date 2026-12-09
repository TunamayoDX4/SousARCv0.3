use anyhow::Result;
use lettre::{
  Address, AsyncSmtpTransport, AsyncTransport, Message,
  Tokio1Executor, message::header::ContentType,
  transport::smtp::authentication::Credentials,
};
use serde::{Deserialize, Serialize, de};
use serde_json::{Map, Value};
use serde_path_to_error::Segment;
use sousarc_startup::StartupError;
use std::{env, net::IpAddr, time::Duration};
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
        serde_path_to_error::deserialize(Value::Object(
          input.smtp,
        ))
        .map_err(smtp_decode_error)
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

fn smtp_decode_error(
  error: serde_path_to_error::Error<serde_json::Error>,
) -> serde_json::Error {
  match error.inner().to_string().as_str() {
    "missing field `smtp_host`" => {
      return de::Error::missing_field("smtp_host");
    }
    "missing field `smtp_port`" => {
      return de::Error::missing_field("smtp_port");
    }
    "missing field `smtp_tls`" => {
      return de::Error::missing_field("smtp_tls");
    }
    "missing field `mail_from`" => {
      return de::Error::missing_field("mail_from");
    }
    _ => {}
  }
  match error.path().iter().next() {
    Some(Segment::Map { key })
      if matches!(
        key.as_str(),
        "smtp_host"
          | "smtp_port"
          | "smtp_tls"
          | "mail_from"
          | "smtp_username_env"
          | "smtp_password_env"
      ) =>
    {
      de::Error::custom(format_args!(
        "invalid setting auth.{key}"
      ))
    }
    _ => de::Error::custom("invalid setting auth"),
  }
}

impl AuthConfig {
  pub(crate) fn build(
    self,
  ) -> Result<(String, Webauthn, Option<Mailer>), StartupError>
  {
    let invalid_origin = || {
      webauthn_failure(
        "auth.public_origin",
        "公開オリジンが正規形式の HTTPS オリジンではありません。",
        "ブラウザーでアクセスする HTTPS オリジンを、パスや末尾のスラッシュを付けずに指定してください。例 public_origin = \"https://localhost:8443\"。",
      )
    };
    let origin = Url::parse(&self.public_origin)
      .map_err(|_| invalid_origin())?;
    if origin.scheme() != "https"
      || origin.origin().ascii_serialization()
        != self.public_origin
      || origin.host_str().is_none()
    {
      return Err(invalid_origin());
    }
    if self.rp_id.is_empty()
      || !self.rp_id.bytes().all(|byte| {
        byte.is_ascii_lowercase()
          || byte.is_ascii_digit()
          || matches!(byte, b'.' | b'-')
      })
    {
      return Err(webauthn_failure(
        "auth.rp_id",
        "RP ID の形式が正しくありません。",
        "小文字の英数字、ドット、ハイフンでホスト名を指定してください。例 rp_id = \"localhost\"。",
      ));
    }
    let webauthn = WebauthnBuilder::new(&self.rp_id, &origin)
      .map_err(|_| {
        if origin.domain().is_none() {
          webauthn_failure(
            "auth.public_origin",
            "WebAuthn の公開オリジンに IP アドレスが指定されています。",
            "公開オリジンにはホスト名を使い、対応する rp_id を指定してください。開発時の例は public_origin = \"https://localhost:8443\"、rp_id = \"localhost\" です。",
          )
        } else {
          webauthn_failure(
            "auth.rp_id / auth.public_origin",
            "RP ID が公開オリジンのホスト名に対応していません。",
            "rp_id に公開オリジンのホスト名または対応する親ドメインを指定してください。例 public_origin = \"https://app.example.test\"、rp_id = \"example.test\"。",
          )
        }
      })?
      .rp_name("SousARC")
      .build()
      .map_err(|_| webauthn_failure(
        "auth.rp_id / auth.public_origin",
        "WebAuthn の認証構成を生成できません。",
        "公開オリジンとそれに対応する RP ID を確認してください。",
      ))?;

    let mailer =
      self.smtp.map(SmtpConfig::build).transpose()?;
    Ok((self.public_origin, webauthn, mailer))
  }
}

fn webauthn_failure(
  setting: &'static str,
  cause: &'static str,
  repair: &'static str,
) -> StartupError {
  StartupError::new("WebAuthn の初期化", cause, repair)
    .with_setting(setting)
}

impl SmtpConfig {
  fn build(self) -> Result<Mailer, StartupError> {
    let host = self.smtp_host.as_str();
    let port = self.smtp_port;
    if port == 0 {
      return Err(smtp_failure(
        "auth.smtp_port",
        "SMTP のポートがゼロです。",
        "ポートを 1〜65535 の整数で指定してください。例 smtp_port = 587。",
      ));
    }
    let host_ip = host.parse::<IpAddr>().ok();
    if host_ip.is_none()
      && (!matches!(url::Host::parse(host), Ok(url::Host::Domain(domain)) if !domain.is_empty())
        || !host.bytes().all(|byte| {
          byte.is_ascii_alphanumeric()
            || matches!(byte, b'.' | b'-')
        }))
    {
      return Err(smtp_failure(
        "auth.smtp_host",
        "SMTP ホストの形式が正しくありません。",
        "ホスト名または IP アドレスを指定してください。例 smtp_host = \"smtp.example.test\"。",
      ));
    }
    let mut smtp = if self.smtp_tls {
      let builder = if port == 465 {
        AsyncSmtpTransport::<Tokio1Executor>::relay(host)
      } else {
        AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(
          host,
        )
      };
      builder.map_err(|_| smtp_failure(
        "auth.smtp_tls / auth.smtp_host / auth.smtp_port",
        "SMTP の TLS 構成を生成できません。",
        "証明書に対応する SMTP ホスト名、起動環境の信頼済み証明書、サーバーの TLS 方式を確認してください。ポート 465 では TLS、その他のポートでは STARTTLS を使います。",
      ))?
    } else {
      let loopback = if host.eq_ignore_ascii_case("localhost") {
        IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)
      } else {
        host_ip
          .filter(IpAddr::is_loopback)
          .ok_or_else(|| smtp_failure(
            "auth.smtp_tls / auth.smtp_host",
            "TLS を無効にした SMTP ではループバックが必要です。",
            "外部 SMTP サーバーでは smtp_tls = true を指定してください。同じホスト内の開発用 SMTP には localhost などを指定できます。",
          ))?
      };
      AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(
        loopback.to_string(),
      )
    };
    match (self.smtp_username_env, self.smtp_password_env) {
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
        smtp = smtp
          .credentials(Credentials::new(username, password));
      }
      _ => {
        return Err(smtp_failure(
          "auth.smtp_username_env / auth.smtp_password_env",
          "SMTP 認証の環境変数名が片方だけ指定されています。",
          "ユーザー名とパスワードの環境変数名を組で指定してください。SMTP 認証が不要な場合は両項目を省略してください。",
        ));
      }
    }
    let from = normalize_email(&self.mail_from)
      .and_then(|email| email.parse().ok())
      .ok_or_else(|| smtp_failure(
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
}

fn smtp_credential(
  setting: &'static str,
  name: &str,
) -> Result<String, StartupError> {
  let cause = if name.is_empty() || name.contains(['=', '\0']) {
    "SMTP 認証に使う環境変数の名前が無効です。"
  } else {
    match env::var(name) {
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
    }
  };
  Err(smtp_failure(
    setting,
    cause,
    "環境変数名を確認し、起動プロセスの環境で対応する認証情報を設定してください。",
  ))
}

fn smtp_failure(
  setting: &'static str,
  cause: &'static str,
  repair: &'static str,
) -> StartupError {
  StartupError::new("SMTP の初期化", cause, repair)
    .with_setting(setting)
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
