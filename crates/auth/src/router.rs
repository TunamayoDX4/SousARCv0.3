use crate::{
  Auth, User,
  crypto::{hash, is_token},
  observation::{RequestAuth, route},
  records::{Method, now},
};
use axum::{
  Json, Router,
  body::{Body, to_bytes},
  extract::FromRequest,
  http::{HeaderMap, HeaderValue, Request, StatusCode, header},
  middleware::map_response,
  response::{IntoResponse, Response},
  routing::{get, post},
};
use serde::{
  Deserialize, Deserializer, Serialize, de::DeserializeOwned,
};
use serde_json::Value;
use sousarc_logging::Operation;

pub(crate) const PRE_COOKIE: &str = "__Host-sousarc-pre";
pub(crate) const SESSION_COOKIE: &str =
  "__Host-sousarc-session";

#[derive(Clone, Copy, Debug)]
pub(crate) enum Error {
  InvalidRequest,
  UnsupportedMediaType,
  Forbidden,
  Unauthenticated,
  InvalidProof,
  InvalidFlow,
  AlreadyRegistered,
  RateLimited(u64),
  Unavailable,
  Unknown,
}

impl IntoResponse for Error {
  fn into_response(self) -> Response {
    let (status, error) = match self {
      Self::InvalidRequest => {
        (StatusCode::BAD_REQUEST, "invalid_request")
      }
      Self::UnsupportedMediaType => (
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        "unsupported_media_type",
      ),
      Self::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
      Self::Unauthenticated => {
        (StatusCode::UNAUTHORIZED, "unauthenticated")
      }
      Self::InvalidProof => {
        (StatusCode::UNAUTHORIZED, "invalid_proof")
      }
      Self::InvalidFlow => {
        (StatusCode::CONFLICT, "invalid_flow")
      }
      Self::AlreadyRegistered => {
        (StatusCode::CONFLICT, "already_registered")
      }
      Self::RateLimited(_) => {
        (StatusCode::TOO_MANY_REQUESTS, "rate_limited")
      }
      Self::Unavailable | Self::Unknown => {
        (StatusCode::SERVICE_UNAVAILABLE, "unavailable")
      }
    };
    let mut response =
      (status, Json(serde_json::json!({ "error": error })))
        .into_response();
    if let Self::RateLimited(seconds) = self {
      response.headers_mut().insert(
        header::RETRY_AFTER,
        HeaderValue::from(seconds),
      );
    }
    response.extensions_mut().insert(self);
    response
  }
}

impl From<anyhow::Error> for Error {
  fn from(error: anyhow::Error) -> Self {
    if error
      .downcast_ref::<sousarc_logging::storage::DbFailure>()
      .is_some_and(|db| {
        db.outcome == sousarc_logging::Outcome::Unknown
      })
    {
      Self::Unknown
    } else {
      Self::Unavailable
    }
  }
}

impl From<serde_json::Error> for Error {
  fn from(_: serde_json::Error) -> Self {
    Self::Unavailable
  }
}

pub(crate) type Result<T> = std::result::Result<T, Error>;

fn cookie_values<'a>(
  headers: &'a HeaderMap,
  name: &'a str,
) -> impl Iterator<Item = &'a str> {
  headers
    .get_all(header::COOKIE)
    .iter()
    .filter_map(|header| header.to_str().ok())
    .flat_map(|value| value.split(';'))
    .filter_map(|pair| pair.trim().split_once('='))
    .filter_map(move |(key, value)| {
      (key == name).then_some(value)
    })
}

pub(crate) fn cookie_hash(
  headers: &HeaderMap,
  name: &str,
) -> Option<String> {
  let mut values = cookie_values(headers, name);
  let value = values.next()?;
  (values.next().is_none() && is_token::<32>(value))
    .then(|| hash(value))
}

pub(crate) fn set_cookie(
  response: &mut Response,
  name: &str,
  value: &str,
  expires: u64,
) {
  let max_age = expires.saturating_sub(now());
  let value = format!(
    "{name}={value}; Secure; HttpOnly; SameSite=Strict; Path=/; Max-Age={max_age}"
  );
  response.headers_mut().append(
    header::SET_COOKIE,
    HeaderValue::from_str(&value).expect("valid cookie"),
  );
}

pub(crate) fn valid_id(id: &str) -> bool {
  (1..=32).contains(&id.len())
    && id.bytes().all(|b| {
      b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')
    })
}

pub(crate) fn valid_name(name: &str) -> bool {
  (1..=80).contains(&name.chars().count())
    && !name.chars().any(char::is_control)
}

#[derive(Default)]
pub(crate) struct Cookies {
  pub pre: Option<String>,
  pub session: Option<String>,
}

pub(crate) struct Post<T>(pub Cookies, pub T);

impl<T: DeserializeOwned> FromRequest<Auth> for Post<T> {
  type Rejection = Error;

  async fn from_request(
    request: Request<Body>,
    auth: &Auth,
  ) -> Result<Self> {
    let headers = request.headers();
    if !auth.is_same_origin_write(headers) {
      return Err(Error::Forbidden);
    }
    let media = only_header(headers, header::CONTENT_TYPE)
      .and_then(|value| value.parse::<mime::Mime>().ok());
    if !media.is_some_and(|mime| {
      mime.type_() == mime::APPLICATION
        && mime.subtype() == mime::JSON
        && mime.suffix().is_none()
        && mime.params().all(|(name, value)| {
          name == mime::CHARSET && value == mime::UTF_8
        })
    }) {
      return Err(Error::UnsupportedMediaType);
    }
    let cookies = Cookies {
      pre: cookie_hash(headers, PRE_COOKIE),
      session: cookie_hash(headers, SESSION_COOKIE),
    };
    let bytes = to_bytes(request.into_body(), 128 * 1024)
      .await
      .map_err(|_| Error::InvalidRequest)?;
    let body = serde_json::from_slice(&bytes)
      .map_err(|_| Error::InvalidRequest)?;
    Ok(Self(cookies, body))
  }
}

impl Auth {
  /// Distinguish missing credentials from a rejected session in a challenge.
  pub fn has_session_cookie(headers: &HeaderMap) -> bool {
    cookie_values(headers, SESSION_COOKIE).next().is_some()
  }

  /// ブラウザーの状態変更に必要なOriginとCSRFの両ヘッダーを各1件照合する。
  pub fn is_same_origin_write(
    &self,
    headers: &HeaderMap,
  ) -> bool {
    only_header(headers, header::ORIGIN)
      == Some(self.public_origin())
      && only_header(headers, "x-sousarc-csrf") == Some("1")
  }
}

pub(crate) fn only_header(
  headers: &HeaderMap,
  name: impl header::AsHeaderName,
) -> Option<&str> {
  let mut values = headers.get_all(name).iter();
  let value = values.next()?.to_str().ok()?;
  values.next().is_none().then_some(value)
}

fn deserialize_present<'de, D, T>(
  deserializer: D,
) -> std::result::Result<Option<T>, D::Error>
where
  D: Deserializer<'de>,
  T: Deserialize<'de>,
{
  T::deserialize(deserializer).map(Some)
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Empty {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RegisterStart {
  pub id: String,
  pub display_name: String,
  #[serde(default, deserialize_with = "deserialize_present")]
  pub email: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProfileUpdate {
  pub display_name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EmailConfirmation {
  pub flow_id: String,
  pub email_token: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReauthStart {
  pub method: Method,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoginStart {
  pub id: String,
  pub method: Method,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Finish {
  pub challenge_id: String,
  pub proof: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RecoveryStart {
  pub id: String,
  #[serde(default, deserialize_with = "deserialize_present")]
  pub method: Option<RecoveryMethod>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RecoveryMethod {
  EmailAndCode,
  Code,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RecoveryEmail {
  pub flow_id: String,
  pub email: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RecoveryVerify {
  pub flow_id: String,
  #[serde(default, deserialize_with = "deserialize_present")]
  pub email_token: Option<String>,
  pub recovery_code: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CredentialsStart {
  pub flow_id: String,
  pub method: Method,
}

pub(crate) fn empty(status: StatusCode) -> Response {
  (status, Json(Empty {})).into_response()
}

#[derive(Serialize)]
pub(crate) struct SignedIn {
  pub user: User,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub recovery_codes: Option<Vec<String>>,
}

pub(crate) fn build(auth: Auth) -> Router {
  Router::new()
        .merge(crate::oauth::management::router(&auth))
        .route("/options", route(&auth, Operation::AuthOptions, get(|RequestAuth(auth): RequestAuth| async move {
            Json(serde_json::json!({
              "batch_export_enabled": auth.0.batch_export_enabled,
              "email_delivery_enabled": auth.0.mailer.is_some(),
              "api_verifier_protocols": auth.0.verifier_protocols,
            }))
        })))
        .route("/register/start", route(&auth, Operation::RegisterStart, post(|RequestAuth(auth): RequestAuth, Post(c, b)| async move { auth.register_start(c, b).await })))
        .route("/register/email", route(&auth, Operation::RegisterEmail, post(|RequestAuth(auth): RequestAuth, Post(c, b)| async move { auth.register_email(c, b).await })))
        .route("/login/start", route(&auth, Operation::LoginStart, post(|RequestAuth(auth): RequestAuth, Post(c, b)| async move { auth.login_start(c, b).await })))
        .route("/login/finish", route(&auth, Operation::LoginFinish, post(|RequestAuth(auth): RequestAuth, Post(c, b)| async move { auth.assertion_finish(c, b, crate::records::Purpose::Login).await })))
        .route("/me", route(&auth, Operation::AuthMe, get(|RequestAuth(auth): RequestAuth, headers: HeaderMap| async move {
            match auth.current_user(&headers).await {
                Ok(user) => Json(user).into_response(),
                Err(StatusCode::UNAUTHORIZED) => Error::Unauthenticated.into_response(),
                Err(_) => Error::Unavailable.into_response(),
            }
        })))
        .route("/profile", route(&auth, Operation::AccountProfile, post(|RequestAuth(auth): RequestAuth, Post(c, b)| async move { auth.update_profile(c, b).await })))
        .route("/logout", route(&auth, Operation::Logout, post(|RequestAuth(auth): RequestAuth, Post(c, _): Post<Empty>| async move { auth.logout(c).await })))
        .route("/reauth/start", route(&auth, Operation::ReauthStart, post(|RequestAuth(auth): RequestAuth, Post(c, b)| async move { auth.reauth_start(c, b).await })))
        .route("/reauth/finish", route(&auth, Operation::ReauthFinish, post(|RequestAuth(auth): RequestAuth, Post(c, b)| async move { auth.assertion_finish(c, b, crate::records::Purpose::Reauth).await })))
        .route("/recovery/start", route(&auth, Operation::RecoveryStart, post(|RequestAuth(auth): RequestAuth, Post(c, b)| async move { auth.recovery_start(c, b).await })))
        .route("/recovery/email", route(&auth, Operation::RecoveryEmail, post(|RequestAuth(auth): RequestAuth, Post(c, b)| async move { auth.recovery_email(c, b).await })))
        .route("/recovery/verify", route(&auth, Operation::RecoveryVerify, post(|RequestAuth(auth): RequestAuth, Post(c, b)| async move { auth.recovery_verify(c, b).await })))
        .route("/credentials/start", route(&auth, Operation::CredentialStart, post(|RequestAuth(auth): RequestAuth, Post(c, b)| async move { auth.credentials_start(c, b).await })))
        .route("/credentials/finish", route(&auth, Operation::CredentialFinish, post(|RequestAuth(auth): RequestAuth, Post(c, b)| async move { auth.credentials_finish(c, b).await })))
        .fallback(|| async { (StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "invalid_request"}))) })
        .method_not_allowed_fallback(|| async { (StatusCode::METHOD_NOT_ALLOWED, Json(serde_json::json!({"error": "invalid_request"}))) })
        .layer(map_response(|mut response: Response| async move {
            response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            response
        }))
        .with_state(auth)
}
