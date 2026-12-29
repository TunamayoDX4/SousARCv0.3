use serde::{Deserialize, Serialize, de};
use serde_json::{Map, Value};
use serde_path_to_error::Segment;
use sousarc_startup::StartupError;
use std::net::IpAddr;
use url::Url;

#[derive(Clone, Deserialize)]
#[serde(try_from = "AuthConfigInput")]
pub struct AuthConfig {
  pub public_origin: String,
  pub public_path: Option<String>,
  pub rp_id: String,
  pub verifier_protocols: Vec<VerifierProtocol>,
  pub smtp: Option<SmtpConfig>,
}

#[derive(
  Clone, Copy, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum VerifierProtocol {
  Http,
  Mcp,
}

impl VerifierProtocol {
  pub const DEFAULT_ORDER: [Self; 2] = [Self::Http, Self::Mcp];
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ApiVerifierConfig {
  enabled: Vec<VerifierProtocol>,
}

impl Default for ApiVerifierConfig {
  fn default() -> Self {
    Self {
      enabled: VerifierProtocol::DEFAULT_ORDER.to_vec(),
    }
  }
}

#[derive(Deserialize)]
struct AuthConfigInput {
  public_origin: String,
  public_path: Option<String>,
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
pub struct SmtpConfig {
  pub smtp_host: String,
  pub smtp_port: u16,
  pub smtp_tls: bool,
  pub mail_from: String,
  pub smtp_username_env: Option<String>,
  pub smtp_password_env: Option<String>,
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
      public_path: input.public_path,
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
  pub fn public_url(
    &self,
  ) -> Result<crate::PublicUrl, StartupError> {
    Ok(crate::PublicUrl::new(
      self.origin()?,
      self.public_path.as_deref().unwrap_or_default(),
    ))
  }

  pub fn validate(&self) -> Result<Url, StartupError> {
    let origin = self.origin()?;
    if let Some(smtp) = &self.smtp {
      smtp.validate()?;
    }
    Ok(origin)
  }

  pub fn origin(&self) -> Result<Url, StartupError> {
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
      || origin.port() == Some(0)
    {
      return Err(invalid_origin());
    }
    if self.public_path.as_deref().is_some_and(|path| {
      !sousarc_model::valid_public_path(path)
    }) {
      return Err(StartupError::new(
        "公開 URL の設定",
        "配置パスが正規形式ではありません。",
        "先頭に / を付け、末尾の / を除いて指定してください。例 public_path = \"/apps/arc\"。直下ではキーを省略してください。",
      ).with_setting("auth.public_path"));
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
    let domain = origin.domain().ok_or_else(|| {
          webauthn_failure(
            "auth.public_origin",
            "WebAuthn の公開オリジンに IP アドレスが指定されています。",
            "公開オリジンにはホスト名を使い、対応する rp_id を指定してください。開発時の例は public_origin = \"https://localhost:8443\"、rp_id = \"localhost\" です。",
          )
        })?;
    if domain != self.rp_id
      && !domain
        .strip_suffix(&self.rp_id)
        .is_some_and(|prefix| prefix.ends_with('.'))
    {
      return Err(webauthn_failure(
        "auth.rp_id / auth.public_origin",
        "RP ID が公開オリジンのホスト名に対応していません。",
        "rp_id に公開オリジンのホスト名または対応する親ドメインを指定してください。例 public_origin = \"https://app.example.test\"、rp_id = \"example.test\"。",
      ));
    }
    Ok(origin)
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
  /// The normalized sender and loopback IP (when TLS is disabled).
  pub fn validate(
    &self,
  ) -> Result<(String, Option<IpAddr>), StartupError> {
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
    let loopback = if self.smtp_tls {
      None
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
      Some(loopback)
    };
    match (&self.smtp_username_env, &self.smtp_password_env) {
      (None, None) => {}
      (Some(username), Some(password)) => {
        for (setting, name) in [
          ("auth.smtp_username_env", username),
          ("auth.smtp_password_env", password),
        ] {
          if !super::valid_env_name(name) {
            return Err(smtp_failure(
              setting,
              "SMTP 認証に使う環境変数の名前が無効です。",
              "環境変数名を確認し、起動プロセスの環境で対応する認証情報を設定してください。",
            ));
          }
        }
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
      .ok_or_else(|| smtp_failure(
        "auth.mail_from",
        "送信元メールアドレスの形式が正しくありません。",
        "送信元をメールアドレスとして指定してください。例 mail_from = \"sousarc@example.test\"。",
      ))?;

    Ok((from, loopback))
  }

  pub fn environment(&self) -> impl Iterator<Item = &str> {
    self.environment_settings().map(|(_, name)| name)
  }

  pub(crate) fn environment_settings(
    &self,
  ) -> impl Iterator<Item = (&'static str, &str)> {
    [
      ("auth.smtp_username_env", &self.smtp_username_env),
      ("auth.smtp_password_env", &self.smtp_password_env),
    ]
    .into_iter()
    .filter_map(|(key, name)| Some((key, name.as_deref()?)))
  }
}

pub fn smtp_failure(
  setting: &'static str,
  cause: &'static str,
  repair: &'static str,
) -> StartupError {
  StartupError::new("SMTP の初期化", cause, repair)
    .with_setting(setting)
}

pub fn normalize_email(input: &str) -> Option<String> {
  if input.len() > 254
    || !input.is_ascii()
    || input.bytes().any(|byte| byte.is_ascii_control())
  {
    return None;
  }
  let (local, domain) = input.rsplit_once('@')?;
  use email_address::EmailAddress;
  let domain = domain.to_ascii_lowercase();
  let valid_domain = |domain: &str| {
    EmailAddress::is_valid_domain(domain)
      || domain
        .strip_prefix('[')
        .and_then(|ip| ip.strip_suffix(']'))
        .unwrap_or(domain)
        .parse::<IpAddr>()
        .is_ok()
  };
  if !EmailAddress::is_valid_local_part(local)
    || !valid_domain(&domain)
  {
    return None;
  }
  Some(format!("{local}@{domain}"))
}
