//! Public browsing sessions. The authority owns PAT binding, positions, and expiry.
use super::{
  Call, Failure, JSON, Param, Result, SMALL, decode,
  document_query, encode, focus_section, input, read_operation,
  response, search,
};
use crate::Upstream;
use axum::{
  Router,
  body::{Bytes, to_bytes},
  extract::Request,
  http::{Method, StatusCode, Uri, header},
  response::{IntoResponse, Response},
  routing::{get, patch},
};
use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sousarc_model::external::browsing::{
  BrowseScope, BrowseSession, CursorAction, MoveCursor,
  StartSession,
};
use sousarc_search::SearchRequest;
use std::collections::HashSet;

#[cfg(test)]
mod tests;

const LIMIT: usize = sousarc_mcp::MAX_SEARCH_RESPONSE_BYTES;

pub(super) fn routes() -> Router<Upstream> {
  Router::new()
    .route("/sessions", get(list).post(create))
    .route("/sessions/{code}", get(status).delete(close))
    .route("/sessions/{code}/cursor", patch(cursor))
    .route("/sessions/{code}/current", get(current))
    .route(
      "/sessions/{code}/current/{operation}",
      get(current_operation),
    )
    .route(
      "/sessions/{code}/current/nodes/{node}",
      get(current_node),
    )
    .route(
      "/sessions/{code}/search",
      sousarc_transport::query::json_query(session_search),
    )
}

fn session_path(code: &str) -> Result<String> {
  let (name, nonce) =
    code.split_once(':').ok_or_else(Failure::missing)?;
  if !(1..=80).contains(&name.len())
    || !name.bytes().all(|b| {
      b.is_ascii_alphanumeric() || b"-._~".contains(&b)
    })
    || nonce.is_empty()
    || URL_SAFE_NO_PAD.decode(nonce).is_err()
  {
    return Err(Failure::missing());
  }
  Ok(format!("/sessions/{code}"))
}

fn no_query(uri: &Uri) -> Result<()> {
  if uri.query().is_some() {
    return Err(Failure::invalid());
  }
  Ok(())
}

// The shared form decoder accepts malformed escapes and replaces invalid UTF-8.
fn query_component(raw: &str) -> Result<String> {
  let mut decoded = Vec::with_capacity(raw.len());
  let mut bytes = raw.bytes();
  while let Some(byte) = bytes.next() {
    let byte = match byte {
      b'%' => {
        let mut digit = || {
          bytes
            .next()
            .and_then(|b| char::from(b).to_digit(16))
            .ok_or_else(Failure::invalid)
        };
        (16 * digit()? + digit()?) as u8
      }
      b'+' => b' ',
      other => other,
    };
    decoded.push(byte);
  }
  let value = String::from_utf8(decoded)
    .map_err(|_| Failure::invalid())?;
  if value.is_empty()
    || value.trim() != value
    || value.chars().any(char::is_control)
  {
    return Err(Failure::invalid());
  }
  Ok(value)
}

fn validate_query(uri: &Uri) -> Result<()> {
  let Some(query) = uri.query() else {
    return Ok(());
  };
  let mut names = HashSet::new();
  for field in query.split('&') {
    let (name, value) =
      field.split_once('=').ok_or_else(Failure::invalid)?;
    if !names.insert(query_component(name)?) {
      return Err(Failure::invalid());
    }
    query_component(value)?;
  }
  Ok(())
}

async fn bodyless_uri(req: Request) -> Result<Uri> {
  let (parts, body) = req.into_parts();
  to_bytes(body, 0)
    .await
    .map_err(|_| Failure::invalid())?;
  Ok(parts.uri)
}

fn object<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
  if bytes.iter().find(|b| !b.is_ascii_whitespace())
    != Some(&b'{')
  {
    return Err(Failure::invalid());
  }
  serde_json::from_slice(bytes).map_err(|_| Failure::invalid())
}

async fn create(call: Call, req: Request) -> Result<Response> {
  no_query(req.uri())?;
  let bytes =
    if req.headers().contains_key(header::CONTENT_TYPE) {
      input(req, SMALL).await?
    } else {
      to_bytes(req.into_body(), 0).await.map_err(|_| {
        Failure::new(
          StatusCode::UNSUPPORTED_MEDIA_TYPE,
          "invalid_content_type",
        )
      })?
    };
  let start = if bytes.is_empty() {
    StartSession::default()
  } else {
    object(&bytes)?
  };
  manage(&call, "create", None, start.idle_seconds).await
}

async fn list(call: Call, req: Request) -> Result<Response> {
  no_query(&bodyless_uri(req).await?)?;
  manage(&call, "list", None, None).await
}

async fn status(
  call: Call,
  Param(code): Param<String>,
  req: Request,
) -> Result<Response> {
  no_query(&bodyless_uri(req).await?)?;
  manage(&call, "status", Some(&code), None).await
}

async fn close(
  call: Call,
  Param(code): Param<String>,
  req: Request,
) -> Result<Response> {
  no_query(&bodyless_uri(req).await?)?;
  manage(&call, "close", Some(&code), None).await
}

async fn cursor(
  call: Call,
  Param(code): Param<String>,
  req: Request,
) -> Result<Response> {
  no_query(req.uri())?;
  let movement = object(&input(req, SMALL).await?)?;
  move_position(&call, &code, movement).await
}

#[derive(Deserialize, Serialize)]
struct SessionList {
  sessions: Vec<BrowseSession>,
}

async fn attach(
  call: &Call,
  session: &mut BrowseSession,
  code: Option<&str>,
) -> Result<()> {
  // The authenticated session endpoint projects only the PAT's visible current document.
  if session_path(&session.session_code).is_err()
    || code.is_some_and(|c| c != session.session_code)
  {
    return Err(Failure::upstream());
  }
  if let Some(position) = &mut session.current {
    // Like a search result, listing/inspecting a position need not renew an existing document lease.
    let handle = call
      .up
      .handles
      .for_search(
        call.principal.user_key,
        position.key,
        super::now(),
      )
      .await
      .map_err(Failure::internal)?;
    position.handle = Some(handle.id);
  }
  Ok(())
}

async fn session_request(
  call: &Call,
  method: Method,
  path: &str,
  body: Option<Bytes>,
  code: Option<&str>,
) -> Result<(StatusCode, BrowseSession)> {
  let (status, bytes) =
    call.request(method, path, body, LIMIT).await?;
  let mut session = decode(&bytes)?;
  attach(call, &mut session, code).await?;
  Ok((status, session))
}

pub(super) async fn manage(
  call: &Call,
  action: &str,
  code: Option<&str>,
  idle_seconds: Option<u64>,
) -> Result<Response> {
  call
    .require(call.principal.read && call.principal.sessions)?;
  match (action, code, idle_seconds) {
    ("create", None, idle_seconds)
      if idle_seconds != Some(0) =>
    {
      let (status, session) = session_request(
        call,
        Method::POST,
        "/sessions",
        Some(encode(&StartSession { idle_seconds })?),
        None,
      )
      .await?;
      Ok(response(status, JSON, encode(&session)?, LIMIT))
    }
    ("list", None, None) => {
      let (status, bytes) = call
        .request(Method::GET, "/sessions", None, LIMIT)
        .await?;
      let mut list: SessionList = decode(&bytes)?;
      for session in &mut list.sessions {
        attach(call, session, None).await?;
      }
      Ok(response(status, JSON, encode(&list)?, LIMIT))
    }
    ("status", Some(code), None) => {
      let (status, session) = session_request(
        call,
        Method::GET,
        &session_path(code)?,
        None,
        Some(code),
      )
      .await?;
      Ok(response(status, JSON, encode(&session)?, LIMIT))
    }
    ("close", Some(code), None) => {
      call
        .request(Method::DELETE, &session_path(code)?, None, 0)
        .await?;
      Ok(StatusCode::NO_CONTENT.into_response())
    }
    _ => Err(Failure::invalid()),
  }
}

pub(super) async fn move_position(
  call: &Call,
  code: &str,
  mut movement: MoveCursor,
) -> Result<Response> {
  call
    .require(call.principal.read && call.principal.sessions)?;
  let path = format!("{}/cursor", session_path(code)?);
  let selectors = usize::from(movement.key.is_some())
    + usize::from(movement.url.is_some())
    + usize::from(movement.handle.is_some());
  if movement.action == CursorAction::Open {
    if selectors != 1
      || [movement.url.as_deref(), movement.handle.as_deref()]
        .into_iter()
        .flatten()
        .any(|value| {
          value.is_empty()
            || value
              .chars()
              .any(|c| c.is_whitespace() || c.is_control())
        })
    {
      return Err(Failure::invalid());
    }
    if let Some(handle) = movement.handle.take() {
      movement.key = Some(call.lookup(&handle).await?.key);
    }
  } else if selectors != 0 || movement.heading_id.is_some() {
    return Err(Failure::invalid());
  }
  let (status, session) = session_request(
    call,
    Method::PATCH,
    &path,
    Some(encode(&movement)?),
    Some(code),
  )
  .await?;
  Ok(response(status, JSON, encode(&session)?, LIMIT))
}

pub(super) async fn prepare(
  call: &Call,
  code: &str,
) -> Result<BrowseSession> {
  call
    .require(call.principal.read && call.principal.sessions)?;
  let path = format!("{}/position", session_path(code)?);
  Ok(
    session_request(call, Method::GET, &path, None, Some(code))
      .await?
      .1,
  )
}

pub(super) async fn finish(
  call: &Call,
  code: &str,
  revision: u64,
) -> Result<()> {
  call
    .require(call.principal.read && call.principal.sessions)?;
  let path = format!("{}/touch", session_path(code)?);
  call
    .request(
      Method::PATCH,
      &path,
      Some(encode(&json!({"base_revision":revision}))?),
      LIMIT,
    )
    .await?;
  Ok(())
}

fn no_position() -> Failure {
  Failure::new(StatusCode::CONFLICT, "no_current_document")
}

async fn finish_read(
  call: &Call,
  code: &str,
  revision: u64,
  reply: Response,
) -> Result<Response> {
  if reply.status().is_success() {
    finish(call, code, revision).await?;
  }
  Ok(reply)
}

async fn current(
  call: Call,
  Param(code): Param<String>,
  req: Request,
) -> Result<Response> {
  let uri = bodyless_uri(req).await?;
  read_current(&call, &code, "summary", None, &uri).await
}

async fn current_operation(
  call: Call,
  Param((code, op)): Param<(String, String)>,
  req: Request,
) -> Result<Response> {
  let uri = bodyless_uri(req).await?;
  if !matches!(
    op.as_str(),
    "export" | "index" | "relations" | "nodes" | "section"
  ) {
    return Err(Failure::missing());
  }
  read_current(&call, &code, &op, None, &uri).await
}

async fn current_node(
  call: Call,
  Param((code, node)): Param<(String, String)>,
  req: Request,
) -> Result<Response> {
  let uri = bodyless_uri(req).await?;
  no_query(&uri)?;
  read_current(&call, &code, "node", Some(&node), &uri).await
}

async fn read_current(
  call: &Call,
  code: &str,
  path: &str,
  node: Option<&str>,
  uri: &Uri,
) -> Result<Response> {
  validate_query(uri)?;
  let mut op = document_query(path, node, uri)?;
  let session = prepare(call, code).await?;
  let current = session.current.ok_or_else(no_position)?;
  focus_section(&mut op, current.heading_id);
  let handle = current.handle.ok_or_else(Failure::upstream)?;
  let reply = read_operation(call, &handle, op).await?;
  finish_read(call, code, session.revision, reply).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScopedRequest {
  #[serde(default)]
  scope: BrowseScope,
  #[serde(flatten)]
  search: SearchRequest,
}

async fn session_search(
  call: Call,
  Param(code): Param<String>,
  req: Request,
) -> Result<Response> {
  no_query(req.uri())?;
  let scoped: ScopedRequest =
    object(&input(req, SMALL).await?)?;
  search_position(
    &call,
    &code,
    encode(&scoped.search)?,
    scoped.scope,
  )
  .await
}

pub(super) async fn scoped_search(
  call: &Call,
  code: &str,
  body: Value,
  scope: BrowseScope,
) -> Result<Response> {
  if !body.is_object() {
    return Err(Failure::invalid());
  }
  let body = encode(&body)?;
  if body.len() > SMALL {
    return Err(Failure::new(
      StatusCode::PAYLOAD_TOO_LARGE,
      "invalid_request",
    ));
  }
  let _: SearchRequest = object(&body)?;
  search_position(call, code, body, scope).await
}

async fn search_position(
  call: &Call,
  code: &str,
  body: Bytes,
  scope: BrowseScope,
) -> Result<Response> {
  let session = prepare(call, code).await?;
  let path = match scope {
    BrowseScope::Global => "/search".to_owned(),
    BrowseScope::Document | BrowseScope::Subtree => {
      let root = session.current.ok_or_else(no_position)?.key;
      let scope = match scope {
        BrowseScope::Document => "document",
        _ => "subtree",
      };
      format!("/search?scope={scope}&root={root}")
    }
  };
  let reply = search::query(call, body, &path).await?;
  finish_read(call, code, session.revision, reply).await
}
