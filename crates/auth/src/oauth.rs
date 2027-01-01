//! Native public-client authorization for the two external document resources.
mod browser;
mod cimd;
mod consent;
mod grants;
pub(crate) mod management;
#[cfg(test)]
mod tests;
mod tokens;

use crate::{
  Auth,
  observation::{Attempt, route},
  records::{Stored, load, now},
};
use axum::{
  Json, Router,
  extract::{DefaultBodyLimit, FromRequestParts, State},
  http::{HeaderMap, StatusCode, header},
  middleware::map_response,
  response::{IntoResponse, Response},
  routing::{get, post},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sousarc_logging::Operation;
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

struct RequestOAuth(OAuth);

impl FromRequestParts<OAuth> for RequestOAuth {
  type Rejection = std::convert::Infallible;
  async fn from_request_parts(
    parts: &mut axum::http::request::Parts,
    state: &OAuth,
  ) -> std::result::Result<Self, Self::Rejection> {
    let mut state = state.clone();
    state.auth.1 = parts.extensions.get::<Attempt>().cloned();
    Ok(Self(state))
  }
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
  let discovery = |method| {
    route(&state.auth, Operation::OauthDiscovery, method)
  };
  let mcp_metadata =
    discovery(get(|State(s): State<OAuth>| async move {
      resource_metadata(&s, MCP)
    }));
  Router::new()
    .route(
      "/.well-known/oauth-authorization-server",
      discovery(get(metadata)),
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
      discovery(get(|State(s): State<OAuth>| async move {
        resource_metadata(&s, REST)
      })),
    )
    .route(
      "/oauth/authorize",
      route(
        &state.auth,
        Operation::OauthAuthorize,
        get(browser::authorize),
      )
      .merge(route(
        &state.auth,
        Operation::OauthConsent,
        post(browser::decide),
      )),
    )
    .route(
      "/oauth/token",
      route(
        &state.auth,
        Operation::OauthExchange,
        post(tokens::exchange),
      ),
    )
    .route(
      "/oauth/revoke",
      route(
        &state.auth,
        Operation::OauthRevoke,
        post(tokens::revoke),
      ),
    )
    .layer(DefaultBodyLimit::max(16 * 1024))
    .layer(map_response(private_response))
    .with_state(state)
}

async fn private_response(mut response: Response) -> Response {
  sousarc_oauth_ui::protect(&mut response);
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

/// Internal discovery diagnostics. Browsers receive one public reason
/// for all client authentication method failures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClientAuthError {
  Invalid,
  Conflict,
  Unsupported,
  Secret,
}

impl ClientAuthError {
  pub(crate) fn code(self) -> sousarc_logging::Code {
    use sousarc_logging::Code;
    match self {
      Self::Invalid => Code::CimdMethodInvalid,
      Self::Conflict => Code::CimdMethodConflict,
      Self::Unsupported => Code::CimdMethodUnsupported,
      Self::Secret => Code::CimdSecret,
    }
  }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Error {
  Request,
  Client,
  ClientAuth(ClientAuthError),
  RedirectMismatch,
  Target,
  Grant,
  Scope,
  GrantType,
  ResponseType,
  Forbidden,
  Login,
  Busy,
  Service,
  Unknown,
}
impl Error {
  fn status(self) -> StatusCode {
    match self {
      Self::Forbidden => StatusCode::FORBIDDEN,
      Self::Login => StatusCode::UNAUTHORIZED,
      Self::Busy => StatusCode::TOO_MANY_REQUESTS,
      Self::Service | Self::Unknown => {
        StatusCode::SERVICE_UNAVAILABLE
      }
      _ => StatusCode::BAD_REQUEST,
    }
  }
  fn name(self) -> &'static str {
    match self {
      Self::Request => "invalid_request",
      Self::Client
      | Self::ClientAuth(_)
      | Self::RedirectMismatch => "invalid_client",
      Self::Target => "invalid_target",
      Self::Grant => "invalid_grant",
      Self::Scope => "invalid_scope",
      Self::GrantType => "unsupported_grant_type",
      Self::ResponseType => "unsupported_response_type",
      Self::Forbidden => "access_denied",
      Self::Login => "login_required",
      Self::Busy | Self::Service | Self::Unknown => {
        "temporarily_unavailable"
      }
    }
  }
}
impl IntoResponse for Error {
  fn into_response(self) -> Response {
    let mut response =
      (self.status(), Json(json!({"error":self.name()})))
        .into_response();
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
      Self::Service
    }
  }
}

impl From<crate::router::Error> for Error {
  fn from(error: crate::router::Error) -> Self {
    match error {
      crate::router::Error::Unknown => Self::Unknown,
      _ => Self::Service,
    }
  }
}

async fn read<T: DeserializeOwned>(
  auth: &Auth,
  key: String,
  missing: Error,
) -> Result<Stored<T>> {
  crate::observation::quiet(load(&auth.0.store, key))
    .await?
    .ok_or(missing)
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
