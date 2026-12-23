//! Private mTLS routes used by the public content adapter.
use axum::{
  Extension, Json, Router,
  extract::{Request, State},
  http::{HeaderMap, HeaderValue, StatusCode, header},
  middleware::{self, Next},
  response::{IntoResponse, Response},
  routing::get,
};
use serde_json::json;
use sousarc_auth::Auth;
use sousarc_model::external::ExternalAccess;
use sousarc_store::SharedStore;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Channel {
  Rest,
  Mcp,
  Session,
}

impl Channel {
  fn resource(self) -> &'static str {
    match self {
      Self::Rest | Self::Session => "/api/v1/external",
      Self::Mcp => "/api/v1/mcp",
    }
  }
}

pub(crate) fn router(
  auth: Auth,
  store: SharedStore,
  read: Router,
  write: Router,
) -> Router {
  let read = read.merge(
    Router::new()
      .route("/principal", get(principal))
      .with_state(store),
  );
  let rest = read.clone().merge(write);
  let mut app = Router::new();
  for (path, routes, channel) in [
    ("/internal/external/rest", rest, Channel::Rest),
    ("/internal/external/mcp", read.clone(), Channel::Mcp),
    ("/internal/external/session", read, Channel::Session),
  ] {
    app = app.nest(
      path,
      routes.route_layer(middleware::from_fn_with_state(
        (auth.clone(), channel),
        authorize,
      )),
    );
  }
  app
}

async fn principal(
  State(store): State<SharedStore>,
  Extension(access): Extension<ExternalAccess>,
) -> Result<Json<serde_json::Value>, StatusCode> {
  if let Some(target) = &access.target
    && !sousarc_documents::grant_target_visible(
      &store,
      &access.user,
      target,
    )
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
  {
    return Err(StatusCode::NOT_FOUND);
  }
  Ok(Json(json!({
    "user_key": access.user.key,
    "grant_id": access.grant_id,
    "read": access.read,
    "write": access.write,
    "images": access.read && access.images,
    "batch_export": access.batch_export,
    "sessions": access.session_name.is_some(),
    "public_origin": access.public_origin,
  })))
}

enum AccessFailure {
  InvalidOrigin,
  InsufficientScope,
  Status(StatusCode),
}

fn failure_response(
  auth: &Auth,
  channel: Channel,
  failure: AccessFailure,
) -> Response {
  let (status, code, bearer_error) = match failure {
    AccessFailure::InvalidOrigin => {
      (StatusCode::FORBIDDEN, "invalid_origin", None)
    }
    AccessFailure::InsufficientScope => (
      StatusCode::FORBIDDEN,
      "forbidden",
      Some("insufficient_scope"),
    ),
    AccessFailure::Status(status) => match status {
      StatusCode::UNAUTHORIZED => {
        (status, "invalid_token", Some("invalid_token"))
      }
      StatusCode::FORBIDDEN => (status, "forbidden", None),
      StatusCode::NOT_FOUND => (status, "not_found", None),
      _ => (status, "unavailable", None),
    },
  };
  let mut response =
    (status, Json(json!({"error":code}))).into_response();
  if let Some(reason) = bearer_error {
    let metadata = format!(
      "{}/.well-known/oauth-protected-resource{}",
      auth.public_origin(),
      channel.resource()
    );
    let value = format!(
      "Bearer resource_metadata=\"{metadata}\", error=\"{reason}\""
    );
    if let Ok(value) = HeaderValue::from_str(&value) {
      response
        .headers_mut()
        .insert(header::WWW_AUTHENTICATE, value);
    }
  }
  response
}

async fn access(
  auth: &Auth,
  channel: Channel,
  headers: &HeaderMap,
) -> Result<ExternalAccess, AccessFailure> {
  if channel == Channel::Session {
    return auth
      .external_session(headers)
      .await
      .map_err(AccessFailure::Status);
  }
  if !auth.accepts_mcp_origin(headers) {
    return Err(AccessFailure::InvalidOrigin);
  }
  let mut values =
    headers.get_all(header::AUTHORIZATION).iter();
  let token = values
    .next()
    .and_then(|v| v.to_str().ok())
    .and_then(|s| s.split_once(' '))
    .filter(|(scheme, _)| {
      scheme.eq_ignore_ascii_case("Bearer")
        && values.next().is_none()
    })
    .map(|(_, token)| token)
    .ok_or(AccessFailure::Status(StatusCode::UNAUTHORIZED))?;
  let result = if token.starts_with("sarc_oauth_") {
    auth.oauth_access(headers, channel.resource()).await
  } else {
    auth.personal_access(headers, channel.resource()).await
  };
  result.map_err(AccessFailure::Status)
}

async fn authorize(
  State((auth, channel)): State<(Auth, Channel)>,
  mut request: Request,
  next: Next,
) -> Response {
  let path = request.uri().path().trim_start_matches('/');
  if channel == Channel::Session
    && !matches!(path, "search" | "principal")
  {
    return StatusCode::NOT_FOUND.into_response();
  }
  let mut parts = path.split('/');
  let resource = parts.next().unwrap_or("");
  let document = if resource == "documents" {
    parts.next().and_then(|key| Uuid::parse_str(key).ok())
  } else {
    None
  };
  // Session paths contain a per-task code after the resource. Audit the
  // resource name, as the complete position is private to the PAT.
  let action = if resource == "sessions" {
    "sessions"
  } else {
    parts.next().unwrap_or(resource)
  }
  .to_owned();
  let method = request.method().as_str().to_owned();
  let (response, user, grant, target) =
    match access(&auth, channel, request.headers()).await {
      Ok(actor) => {
        let user = Some(actor.user.key.clone());
        let grant = Some(actor.grant_id.clone());
        let target = actor.target.clone();
        if channel == Channel::Mcp && !actor.read {
          (
            failure_response(
              &auth,
              channel,
              AccessFailure::InsufficientScope,
            ),
            user,
            grant,
            target,
          )
        } else {
          request.extensions_mut().insert(actor);
          let response = next.run(request).await;
          (response, user, grant, target)
        }
      }
      Err(failure) => (
        failure_response(&auth, channel, failure),
        None,
        None,
        None,
      ),
    };
  let time = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap_or_default()
    .as_secs();
  eprintln!(
    "{}",
    json!({"event":"external_api","time":time,"user":user,"grant_id":grant,
    "target":target,"resource":channel.resource(),"method":method,"action":action,"document":document,"status":response.status().as_u16()})
  );
  response
}
