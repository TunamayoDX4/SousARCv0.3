//! Native public-client authorization for the two external document resources.
mod cimd;
mod consent;
mod grants;
pub(crate) mod management;
#[cfg(test)]
mod tests;
mod tokens;

use crate::{
  Auth,
  records::{Stored, load, now},
};
use axum::{
  Json, Router,
  extract::{DefaultBodyLimit, State},
  http::{HeaderMap, StatusCode, header},
  middleware::map_response,
  response::{IntoResponse, Response},
  routing::{get, post},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sousarc_store::Batch;
use std::sync::Arc;

const REST: &str = "/api/v1/external";
const MCP: &str = "/api/v1/mcp";
const READ: &str = "documents:read";
const WRITE: &str = "documents:write";
const IMAGES: &str = "images:read";
const BATCH_READ: &str = "documents:batch-read";

#[derive(Clone)]
struct OAuth {
  auth: Auth,
  clients: Arc<cimd::Clients>,
  consents: Arc<consent::Consents>,
}

impl Auth {
  /// Content maps the public endpoints and discovery URLs to these fixed routes.
  pub fn oauth_router(&self) -> Router {
    build(OAuth {
      auth: self.clone(),
      clients: Arc::default(),
      consents: Arc::default(),
    })
  }
}

fn build(state: OAuth) -> Router {
  let mcp_metadata = get(|State(s): State<OAuth>| async move {
    resource_metadata(&s, MCP)
  });
  Router::new()
    .route(
      "/.well-known/oauth-authorization-server",
      get(metadata),
    )
    .route(
      "/.well-known/oauth-protected-resource",
      mcp_metadata.clone(),
    )
    .route(
      "/.well-known/oauth-protected-resource/api/v1/mcp",
      mcp_metadata,
    )
    .route(
      "/.well-known/oauth-protected-resource/api/v1/external",
      get(|State(s): State<OAuth>| async move {
        resource_metadata(&s, REST)
      }),
    )
    .route(
      "/oauth/authorize",
      get(consent::authorize).post(consent::decide),
    )
    .route("/oauth/token", post(tokens::exchange))
    .route("/oauth/revoke", post(tokens::revoke))
    .layer(DefaultBodyLimit::max(16 * 1024))
    .layer(map_response(private_response))
    .with_state(state)
}

// Match the authority audit stream. Only validated identifiers go here.
fn audit(
  action: &'static str,
  user: &str,
  grant: Option<&str>,
  target: Option<&sousarc_model::external::GrantTarget>,
) {
  eprintln!(
    "{}",
    json!({
      "event":"oauth", "time":now(), "action":action, "user":user,
      "grant_id":grant.map(|id|format!("oauth:{id}")), "target":target,
    })
  );
}

async fn private_response(mut response: Response) -> Response {
  const CSP: &str = "default-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'";
  for (name, value) in [
    (header::CACHE_CONTROL, "no-store"),
    (header::PRAGMA, "no-cache"),
    (header::REFERRER_POLICY, "no-referrer"),
    (header::CONTENT_SECURITY_POLICY, CSP),
    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
  ] {
    response.headers_mut().insert(
      name,
      axum::http::HeaderValue::from_static(value),
    );
  }
  response
}

async fn metadata(State(s): State<OAuth>) -> Json<Value> {
  let issuer = s.auth.public_base();
  Json(json!({
    "issuer":issuer,
    "authorization_endpoint":format!("{issuer}/oauth/authorize"),
    "token_endpoint":format!("{issuer}/oauth/token"),
    "revocation_endpoint":format!("{issuer}/oauth/revoke"),
    "response_types_supported":["code"],
    "response_modes_supported":["query"],
    "grant_types_supported":["authorization_code","refresh_token"],
    "token_endpoint_auth_methods_supported":["none"],
    "revocation_endpoint_auth_methods_supported":["none"],
    "code_challenge_methods_supported":["S256"],
    "client_id_metadata_document_supported":true,
    "authorization_response_iss_parameter_supported":true,
    "scopes_supported":[READ,WRITE,IMAGES,BATCH_READ],
  }))
}

fn resource_metadata(s: &OAuth, path: &str) -> Json<Value> {
  let issuer = s.auth.public_base();
  let scopes: &[&str] = if path == MCP {
    &[READ, IMAGES, BATCH_READ]
  } else {
    &[READ, WRITE, IMAGES, BATCH_READ]
  };
  Json(json!({
    "resource":format!("{issuer}{path}"),
    "authorization_servers":[issuer],
    "scopes_supported":scopes,
    "bearer_methods_supported":["header"],
  }))
}

#[derive(
  Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize,
)]
struct Scopes {
  read: bool,
  write: bool,
  #[serde(default)]
  images: bool,
  #[serde(default)]
  batch_export: bool,
}
impl Scopes {
  fn parse(input: &str) -> Result<Self> {
    let mut s = Self {
      read: false,
      write: false,
      images: false,
      batch_export: false,
    };
    for name in input.split(' ') {
      match name {
        READ => s.read = true,
        WRITE => s.write = true,
        IMAGES => s.images = true,
        BATCH_READ => s.batch_export = true,
        _ => return Err(Error::Scope),
      }
    }
    if (s.images || s.batch_export) && !s.read {
      return Err(Error::Scope);
    }
    Ok(s)
  }
  fn names(self) -> impl Iterator<Item = &'static str> {
    [
      self.read.then_some(READ),
      self.write.then_some(WRITE),
      self.images.then_some(IMAGES),
      self.batch_export.then_some(BATCH_READ),
    ]
    .into_iter()
    .flatten()
  }
}

type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy)]
enum Error {
  Request,
  Client,
  Target,
  Grant,
  Scope,
  GrantType,
  ResponseType,
  Forbidden,
  Login,
  Busy,
  Service,
}
impl Error {
  fn status(self) -> StatusCode {
    match self {
      Self::Forbidden => StatusCode::FORBIDDEN,
      Self::Login => StatusCode::UNAUTHORIZED,
      Self::Busy => StatusCode::TOO_MANY_REQUESTS,
      Self::Service => StatusCode::SERVICE_UNAVAILABLE,
      _ => StatusCode::BAD_REQUEST,
    }
  }
  fn name(self) -> &'static str {
    match self {
      Self::Request => "invalid_request",
      Self::Client => "invalid_client",
      Self::Target => "invalid_target",
      Self::Grant => "invalid_grant",
      Self::Scope => "invalid_scope",
      Self::GrantType => "unsupported_grant_type",
      Self::ResponseType => "unsupported_response_type",
      Self::Forbidden => "access_denied",
      Self::Login => "login_required",
      Self::Busy | Self::Service => "temporarily_unavailable",
    }
  }
}
impl IntoResponse for Error {
  fn into_response(self) -> Response {
    (self.status(), Json(json!({"error":self.name()})))
      .into_response()
  }
}
impl From<anyhow::Error> for Error {
  fn from(_: anyhow::Error) -> Self {
    Self::Service
  }
}

async fn read<T: DeserializeOwned>(
  auth: &Auth,
  key: String,
  missing: Error,
) -> Result<Stored<T>> {
  load(&auth.0.store, key).await?.ok_or(missing)
}

async fn commit(
  auth: &Auth,
  batch: Batch,
  expires: u64,
  conflict: Error,
) -> Result<()> {
  if auth.0.store.commit_before(batch, Some(expires)).await? {
    Ok(())
  } else {
    Err(conflict)
  }
}

fn resource_path<'a>(
  auth: &Auth,
  resource: &'a str,
) -> Result<&'a str> {
  resource
    .strip_prefix(auth.public_base())
    .filter(|p| matches!(*p, REST | MCP))
    .ok_or(Error::Target)
}

fn form_media(headers: &HeaderMap) -> Result<()> {
  let media =
    crate::router::only_header(headers, header::CONTENT_TYPE)
      .and_then(|s| s.parse::<mime::Mime>().ok());
  if media.is_some_and(|m| {
    m.essence_str()
      == mime::APPLICATION_WWW_FORM_URLENCODED.essence_str()
      && m
        .params()
        .all(|(k, v)| k == mime::CHARSET && v == mime::UTF_8)
  }) {
    Ok(())
  } else {
    Err(Error::Request)
  }
}

fn public_client(headers: &HeaderMap) -> Result<()> {
  if headers.contains_key(header::AUTHORIZATION) {
    Err(Error::Client)
  } else {
    form_media(headers)
  }
}
