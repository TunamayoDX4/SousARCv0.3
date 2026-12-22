//! Private, fixed-route authority calls. Never use public paths or caller-selected hosts here.
use super::{Handle, SMALL, now};
use crate::{Upstream, api_error};
use axum::{
  body::{Body, Bytes, to_bytes},
  extract::{FromRequestParts, Path, Request},
  http::{
    HeaderMap, HeaderValue, Method, StatusCode, header,
    request::Parts,
  },
  response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use uuid::Uuid;

#[derive(Clone, Copy)]
pub(super) struct Channel(pub &'static str);

pub(crate) struct Failure {
  status: StatusCode,
  code: String,
  challenge: Option<HeaderValue>,
}

impl Failure {
  pub(super) fn new(status: StatusCode, code: &str) -> Self {
    Self {
      status,
      code: code.to_owned(),
      challenge: None,
    }
  }
  pub(super) fn inaccessible(&self) -> bool {
    matches!(
      self.status,
      StatusCode::NOT_FOUND | StatusCode::FORBIDDEN
    )
  }
  pub(super) fn dependency_too_large(&self) -> bool {
    self.status == StatusCode::PAYLOAD_TOO_LARGE
      || (self.status == StatusCode::BAD_GATEWAY
        && self.code == "response_too_large")
  }
  pub(super) fn invalid() -> Self {
    Self::new(StatusCode::BAD_REQUEST, "invalid_request")
  }
  pub(super) fn missing() -> Self {
    Self::new(StatusCode::NOT_FOUND, "not_found")
  }
  pub(super) fn upstream() -> Self {
    Self::new(StatusCode::BAD_GATEWAY, "unavailable")
  }
  pub(super) fn oversized() -> Self {
    Self::new(StatusCode::BAD_GATEWAY, "response_too_large")
  }
  pub(super) fn internal(_: anyhow::Error) -> Self {
    Self::new(StatusCode::INTERNAL_SERVER_ERROR, "unavailable")
  }
}

impl IntoResponse for Failure {
  fn into_response(self) -> Response {
    let mut response = (
      self.status,
      axum::Json(serde_json::json!({"error":self.code})),
    )
      .into_response();
    if let Some(value) = self.challenge {
      response
        .headers_mut()
        .insert(header::WWW_AUTHENTICATE, value);
    }
    response
  }
}

pub(super) type Result<T> = std::result::Result<T, Failure>;

#[derive(Deserialize)]
pub(super) struct Principal {
  pub user_key: Uuid,
  pub grant_id: String,
  pub read: bool,
  pub write: bool,
  #[serde(default)]
  pub images: bool,
  #[serde(default)]
  pub batch_export: bool,
  #[serde(default)]
  pub sessions: bool,
  #[serde(default)]
  pub public_origin: String,
}

pub(super) struct Call {
  pub up: Upstream,
  pub principal: Principal,
  pub channel: &'static str,
  headers: HeaderMap,
}

fn request(
  up: &Upstream,
  channel: &str,
  headers: &HeaderMap,
  method: Method,
  path: &str,
) -> reqwest::RequestBuilder {
  up.client
    .request(
      method,
      format!(
        "{}/internal/external/{channel}{path}",
        up.origin
      ),
    )
    .headers(headers.clone())
}

async fn send(
  up: &Upstream,
  channel: &str,
  headers: &HeaderMap,
  method: Method,
  path: &str,
  data: Option<Bytes>,
  limit: usize,
) -> Result<(StatusCode, Bytes)> {
  let mut req = request(up, channel, headers, method, path)
    .header(header::ACCEPT, "application/json");
  if let Some(data) = data {
    req = req
      .header(header::CONTENT_TYPE, "application/json")
      .body(data);
  }
  let reply =
    req.send().await.map_err(|_| Failure::upstream())?;
  // Strict exports return a bounded, typed list of repair locations.
  let strict_error = path == "/document-exports"
    && reply.status() == StatusCode::UNPROCESSABLE_ENTITY;
  receive_inner(reply, limit, strict_error).await
}

pub(super) async fn receive(
  reply: reqwest::Response,
  limit: usize,
) -> Result<(StatusCode, Bytes)> {
  receive_inner(reply, limit, false).await
}

async fn receive_inner(
  mut reply: reqwest::Response,
  limit: usize,
  strict_error: bool,
) -> Result<(StatusCode, Bytes)> {
  let status = reply.status();
  let limit = if status.is_success() { limit } else { 4096 };
  let challenge =
    reply.headers().get(header::WWW_AUTHENTICATE).cloned();
  if reply.content_length().is_some_and(|n| n > limit as u64) {
    return Err(Failure::oversized());
  }
  let mut out = Vec::new();
  while let Some(chunk) =
    reply.chunk().await.map_err(|_| Failure::upstream())?
  {
    if chunk.len() > limit - out.len() {
      return Err(Failure::oversized());
    }
    out.extend_from_slice(&chunk);
  }
  if status.is_success() || strict_error {
    return Ok((status, Bytes::from(out)));
  }
  if !(status.is_client_error() || status.is_server_error()) {
    return Err(Failure::upstream());
  }
  #[derive(Deserialize)]
  struct ErrorCode {
    error: String,
  }
  let mut failure = Failure::new(status, "request_failed");
  if let Ok(code) = serde_json::from_slice::<ErrorCode>(&out)
    && !code.error.is_empty()
    && code.error.len() <= 64
    && code.error.bytes().all(|b| {
      b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'
    })
  {
    failure.code = code.error;
  }
  failure.challenge = challenge;
  Err(failure)
}

impl Call {
  pub(super) async fn image_request(
    &self,
    path: &str,
  ) -> Result<reqwest::Response> {
    request(
      &self.up,
      self.channel,
      &self.headers,
      Method::GET,
      path,
    )
    .header(header::ACCEPT, "image/*, application/json")
    .send()
    .await
    .map_err(|_| Failure::upstream())
  }

  pub(super) async fn start(
    up: &Upstream,
    channel: &'static str,
    source: &HeaderMap,
  ) -> Result<Self> {
    let mut headers = HeaderMap::new();
    let names: &[&str] = match channel {
      // Both bearer channels enforce the authority's Origin policy when a
      // browser supplied Origin. Command-line clients may omit it.
      "rest" | "mcp" => &["authorization", "origin"],
      "session" => &["cookie", "origin", "x-sousarc-csrf"],
      _ => return Err(Failure::upstream()),
    };
    for &name in names {
      for value in source.get_all(name) {
        headers.append(name, value.clone());
      }
    }
    let (_, bytes) = send(
      up,
      channel,
      &headers,
      Method::GET,
      "/principal",
      None,
      SMALL,
    )
    .await?;
    let principal: Principal = decode(&bytes)?;
    if principal.grant_id.is_empty() {
      return Err(Failure::upstream());
    }
    Ok(Self {
      up: up.clone(),
      channel,
      principal,
      headers,
    })
  }

  pub(super) fn require(&self, allowed: bool) -> Result<()> {
    if allowed {
      Ok(())
    } else {
      Err(Failure::new(StatusCode::FORBIDDEN, "forbidden"))
    }
  }

  pub(super) async fn request(
    &self,
    method: Method,
    path: &str,
    data: Option<Bytes>,
    limit: usize,
  ) -> Result<(StatusCode, Bytes)> {
    send(
      &self.up,
      self.channel,
      &self.headers,
      method,
      path,
      data,
      limit,
    )
    .await
  }

  pub(super) async fn lookup(
    &self,
    id: &str,
  ) -> Result<Handle> {
    self
      .up
      .handles
      .lookup(self.principal.user_key, id, now())
      .await
      .map_err(Failure::internal)?
      .ok_or_else(Failure::missing)
  }

  pub(super) async fn issue(
    &self,
    key: Uuid,
  ) -> Result<Handle> {
    self
      .up
      .handles
      .issue(self.principal.user_key, key, now())
      .await
      .map_err(Failure::internal)
  }

  pub(super) async fn touch(
    &self,
    handle: &Handle,
  ) -> Result<()> {
    self.refresh(handle).await.map(drop)
  }

  pub(super) async fn refresh(
    &self,
    handle: &Handle,
  ) -> Result<Option<Handle>> {
    self
      .up
      .handles
      .touch(self.principal.user_key, handle, now())
      .await
      .map_err(Failure::internal)
  }
}

impl FromRequestParts<Upstream> for Call {
  type Rejection = Failure;
  async fn from_request_parts(
    parts: &mut Parts,
    up: &Upstream,
  ) -> Result<Self> {
    let channel = parts
      .extensions
      .get::<Channel>()
      .ok_or_else(Failure::upstream)?
      .0;
    let call = Self::start(up, channel, &parts.headers).await?;
    if let Some(identity) =
      parts.extensions.get::<super::AuditIdentity>()
    {
      let _ = identity.set((
        call.principal.user_key,
        call.principal.grant_id.clone(),
      ));
    }
    Ok(call)
  }
}

/// Map malformed path segments into the same public error as an unknown handle.
pub(super) struct Param<T>(pub T);

impl<T: DeserializeOwned + Send> FromRequestParts<Upstream>
  for Param<T>
{
  type Rejection = Failure;

  async fn from_request_parts(
    parts: &mut Parts,
    up: &Upstream,
  ) -> Result<Self> {
    Path::from_request_parts(parts, up)
      .await
      .map(|Path(value)| Self(value))
      .map_err(|_| Failure::missing())
  }
}

pub(super) async fn input(
  req: Request,
  limit: usize,
) -> Result<Bytes> {
  if !req
    .headers()
    .get(header::CONTENT_TYPE)
    .and_then(|h| h.to_str().ok())
    .and_then(|s| s.split(';').next())
    .is_some_and(|s| {
      s.trim().eq_ignore_ascii_case("application/json")
    })
  {
    return Err(Failure::new(
      StatusCode::UNSUPPORTED_MEDIA_TYPE,
      "invalid_content_type",
    ));
  }
  to_bytes(req.into_body(), limit).await.map_err(|_| {
    Failure::new(
      StatusCode::PAYLOAD_TOO_LARGE,
      "invalid_request",
    )
  })
}

pub(super) fn decode<T: DeserializeOwned>(
  bytes: &[u8],
) -> Result<T> {
  serde_json::from_slice(bytes).map_err(|_| Failure::upstream())
}

pub(super) fn encode<T: Serialize>(value: &T) -> Result<Bytes> {
  serde_json::to_vec(value)
    .map(Bytes::from)
    .map_err(|_| Failure::upstream())
}

pub(super) fn response(
  status: StatusCode,
  mime: &'static str,
  bytes: Bytes,
  limit: usize,
) -> Response {
  if bytes.len() > limit {
    return api_error(
      StatusCode::BAD_GATEWAY,
      "response_too_large",
    );
  }
  (
    status,
    [(header::CONTENT_TYPE, mime)],
    Body::from(bytes),
  )
    .into_response()
}
