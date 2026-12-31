//! Private mTLS routes used by the public content adapter.
use super::decision;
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
use sousarc_logging::{Code, Operation, Stage};
use sousarc_model::external::ExternalAccess;
use sousarc_store::SharedStore;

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

  fn challenge(
    self,
    auth: &Auth,
    error: Option<&str>,
  ) -> String {
    // REST requests target child paths. Keep the historical metadata
    // link there only for root deployments. Session uses a cookie.
    let mut params = Vec::new();
    if self == Self::Mcp
      || (self == Self::Rest && auth.public_path().is_empty())
    {
      params.push(format!(
        r#"resource_metadata="{}/.well-known/oauth-protected-resource{}{}""#,
        auth.public_origin(),
        auth.public_path(),
        self.resource()
      ));
    }
    if let Some(reason) = error {
      params.push(format!(r#"error="{reason}""#));
    }
    if params.is_empty() {
      "Bearer".into()
    } else {
      format!("Bearer {}", params.join(", "))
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
  if let Some(target) = &access.target {
    let result = sousarc_documents::grant_target_visible(
      &store,
      &access.user,
      target,
    )
    .await;
    let failure = match result {
      Ok(true) => None,
      Ok(false) => {
        Some((Code::AuthRejected, StatusCode::NOT_FOUND))
      }
      Err(_) => Some((
        Code::DbUnavailable,
        StatusCode::SERVICE_UNAVAILABLE,
      )),
    };
    decision(
      Operation::AccessCheck,
      Stage::Lookup,
      failure.map(|(code, _)| code),
    )
    .await;
    if let Some((_, status)) = failure {
      return Err(status);
    }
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
  MissingCredentials,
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
    AccessFailure::MissingCredentials => {
      (StatusCode::UNAUTHORIZED, "invalid_token", None)
    }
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
  if status == StatusCode::UNAUTHORIZED
    || bearer_error.is_some()
  {
    let value = channel.challenge(auth, bearer_error);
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
    return auth.external_session(headers).await.map_err(
      |status| {
        if status == StatusCode::UNAUTHORIZED
          && !Auth::has_session_cookie(headers)
        {
          AccessFailure::MissingCredentials
        } else {
          AccessFailure::Status(status)
        }
      },
    );
  }
  if !auth.accepts_mcp_origin(headers) {
    return Err(AccessFailure::InvalidOrigin);
  }
  let mut values =
    headers.get_all(header::AUTHORIZATION).iter();
  let token = values
    .next()
    .ok_or(AccessFailure::MissingCredentials)?
    .to_str()
    .ok()
    .filter(|_| values.next().is_none())
    .and_then(sousarc_model::external::bearer_token)
    .ok_or(AccessFailure::Status(StatusCode::UNAUTHORIZED))?;
  let result = if token.starts_with("sarc_oauth_") {
    auth.oauth_access(headers, channel.resource()).await
  } else {
    auth.personal_access(headers, channel.resource()).await
  };
  result.map_err(AccessFailure::Status)
}

impl AccessFailure {
  fn classification(&self) -> (Stage, Code) {
    match self {
      Self::MissingCredentials => {
        (Stage::Lookup, Code::AuthDenied)
      }
      Self::InvalidOrigin => {
        (Stage::Verify, Code::AuthRejected)
      }
      Self::InsufficientScope => {
        (Stage::Dispatch, Code::AuthRejected)
      }
      Self::Status(status) if status.is_server_error() => {
        (Stage::Verify, Code::AuthUnavailable)
      }
      Self::Status(StatusCode::UNAUTHORIZED) => {
        (Stage::Verify, Code::AuthDenied)
      }
      Self::Status(_) => (Stage::Verify, Code::AuthRejected),
    }
  }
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
    decision(
      Operation::ExternalAuthorize,
      Stage::Dispatch,
      Some(Code::AuthRejected),
    )
    .await;
    return StatusCode::NOT_FOUND.into_response();
  }
  let access = access(&auth, channel, request.headers())
    .await
    .and_then(|actor| {
      if channel == Channel::Mcp && !actor.read {
        Err(AccessFailure::InsufficientScope)
      } else {
        Ok(actor)
      }
    });
  match access {
    Ok(actor) => {
      decision(
        Operation::ExternalAuthorize,
        Stage::Verify,
        None,
      )
      .await;
      request.extensions_mut().insert(actor);
      next.run(request).await
    }
    Err(failure) => {
      let (stage, code) = failure.classification();
      decision(Operation::ExternalAuthorize, stage, Some(code))
        .await;
      failure_response(&auth, channel, failure)
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use axum::{body::Body, http::Request};
  use tower::ServiceExt;

  const ORIGIN: &str = "https://localhost:8443";

  #[tokio::test]
  async fn bearer_challenges_follow_the_public_resource() {
    let dir = tempfile::tempdir().unwrap();
    let store =
      sousarc_fjall::open(&dir.path().join("db")).unwrap();
    for mount in [None, Some("/apps/arc")] {
      let config = serde_json::from_value(json!({
        "public_origin": ORIGIN, "public_path": mount, "rp_id": "localhost"
      })).unwrap();
      let auth = Auth::new(store.clone(), config).unwrap();
      let app = router(
        auth.clone(),
        store.clone(),
        Router::new(),
        Router::new(),
      );
      let discovery = format!(
        "{ORIGIN}/.well-known/oauth-protected-resource"
      );
      let mcp = format!(
        r#"Bearer resource_metadata="{discovery}{}/api/v1/mcp""#,
        mount.unwrap_or_default()
      );
      let rest = if mount.is_none() {
        format!(
          r#"Bearer resource_metadata="{discovery}/api/v1/external""#
        )
      } else {
        "Bearer".into()
      };
      for (channel, challenge) in [
        ("mcp", mcp.as_str()),
        ("rest", rest.as_str()),
        ("session", "Bearer"),
      ] {
        let uri =
          format!("/internal/external/{channel}/principal");
        for invalid in [false, true] {
          let mut req =
            Request::get(&uri).header(header::ORIGIN, ORIGIN);
          if channel == "session" {
            req = req.header("x-sousarc-csrf", "1").header(
              header::COOKIE,
              if invalid {
                "__Host-sousarc-session=invalid"
              } else {
                "unrelated=1"
              },
            );
          } else if invalid {
            req = req.header(
              header::AUTHORIZATION,
              "Bearer sarc_oauth_invalid",
            );
          }
          let reply = app
            .clone()
            .oneshot(req.body(Body::empty()).unwrap())
            .await
            .unwrap();
          assert_eq!(reply.status(), 401);
          let expected = match (invalid, challenge) {
            (false, _) => challenge.to_owned(),
            (true, "Bearer") => {
              r#"Bearer error="invalid_token""#.into()
            }
            (true, _) => {
              format!(r#"{challenge}, error="invalid_token""#)
            }
          };
          assert!(
            reply.headers()[header::WWW_AUTHENTICATE]
              == expected
          );
        }
        let req = Request::get(&uri)
          .header(header::ORIGIN, format!("{ORIGIN}/apps/arc"))
          .header("x-sousarc-csrf", "1")
          .body(Body::empty())
          .unwrap();
        let reply = app.clone().oneshot(req).await.unwrap();
        assert_eq!(reply.status(), 403);
        assert!(
          !reply
            .headers()
            .contains_key(header::WWW_AUTHENTICATE)
        );
      }
      let denied = failure_response(
        &auth,
        Channel::Mcp,
        AccessFailure::InsufficientScope,
      );
      assert_eq!(denied.status(), 403);
      assert!(
        denied.headers()[header::WWW_AUTHENTICATE]
          == format!(r#"{mcp}, error="insufficient_scope""#)
      );
    }
  }
}
