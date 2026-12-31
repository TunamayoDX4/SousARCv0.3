//! Public handles are owner-local leases. Only the mTLS authority decides which documents a grant can use.
mod annotated;
mod authority;
mod batch;
pub(crate) use batch::PendingBatch;
mod browsing;
pub(crate) use browsing::PendingSessionRead;
mod operations;
mod outline;
pub(crate) use operations::{
  McpGrant, authenticate_mcp, invoke_mcp,
};
use operations::{
  document_query, focus_section, read_operation,
};
mod handles;
mod images;
pub(super) mod navigation;
mod resolution;
use resolution::Versions;
pub(crate) use resolution::read_resolution;
mod search;
mod snapshot;
#[cfg(test)]
mod tests;
mod writes;

use crate::{Upstream, proxy};
use authority::{
  Call, Channel, Failure, Param, Result, decode, encode, input,
  response,
};
use axum::{
  Extension, Router,
  extract::{MatchedPath, Query, Request, State},
  http::{Method, StatusCode, Uri},
  middleware::{self, Next},
  response::{IntoResponse, Response},
  routing::{get, patch, post},
};
pub(crate) use handles::HandleStore;
use handles::{Handle, now};
use serde::Deserialize;
use serde_json::{Value, json};
use snapshot::{Snapshot, document_key};
use sousarc_model::external::{
  DocumentVersion, Locator, batch::Resolution,
};
use sousarc_ssdf::external as ssdf;
use std::sync::Arc;
use uuid::Uuid;

const SMALL: usize = 128 * 1024;
const MARKDOWN: &str = "text/markdown; charset=utf-8";
const TEXT: &str = "text/plain; charset=utf-8";
const JSON: &str = "application/json";

pub(super) fn query_path(
  path: String,
  query: &[(&str, &str)],
) -> String {
  let encoded =
    url::form_urlencoded::Serializer::new(String::new())
      .extend_pairs(query.iter().copied())
      .finish();
  if encoded.is_empty() {
    path
  } else {
    format!("{path}?{encoded}")
  }
}

pub(super) fn routes() -> Router<Upstream> {
  routes_for("rest")
}

pub(super) fn routes_for(
  channel: &'static str,
) -> Router<Upstream> {
  assert!(matches!(channel, "rest" | "mcp"));
  Router::new()
    .route("/handles", post(create_handle))
    .route("/handles/{h}", get(navigation::summary))
    .route("/ssdf", get(locator_ssdf))
    .route("/documents/{h}/ssdf", get(handle_ssdf))
    .route("/documents/{h}/metadata", get(metadata))
    .route(
      "/documents/{h}/relations",
      get(navigation::relations),
    )
    .route(
      "/documents/{h}/nodes",
      get(nodes).patch(writes::edit),
    )
    .merge(browsing::routes())
    .route("/documents/{h}/index", get(index))
    .route("/documents/{h}/section", get(section))
    .route("/documents/{h}/images/{n}", get(images::get))
    .route("/documents/{h}/nodes/{n}", get(node))
    .route("/documents/{h}/export", get(export))
    .route(
      "/document-exports",
      sousarc_transport::query::json_query(batch::export),
    )
    .route(
      "/search",
      sousarc_transport::query::json_query(
        search::external_search,
      ),
    )
    .route("/pages", post(writes::create))
    .route("/documents/{h}", patch(writes::update))
    .route(
      "/documents/{h}/node-reservations",
      post(writes::reserve),
    )
    .fallback(|| async { Failure::missing() })
    .method_not_allowed_fallback(|| async {
      Failure::new(
        StatusCode::METHOD_NOT_ALLOWED,
        "method_not_allowed",
      )
    })
    .layer(middleware::from_fn(observe_result))
    .layer(Extension(Channel(channel)))
}

async fn observe_result(req: Request, next: Next) -> Response {
  let op = crate::operations::external(
    req.method(),
    req.extensions().get::<MatchedPath>(),
  );
  let mut response = next.run(req).await;
  crate::operations::finish(op, &mut response).await;
  response
}

#[derive(Deserialize, Default)]
struct BrowserQuery {
  #[serde(default)]
  include_handles: bool,
}

pub(super) async fn browser_search(
  State(up): State<Upstream>,
  req: Request,
) -> Response {
  match Query::<BrowserQuery>::try_from_uri(req.uri()) {
    Ok(q) if q.include_handles => {
      let mut response = match Call::start(
        &up,
        "session",
        req.headers(),
      )
      .await
      {
        Ok(call) => search::external_search(call, req)
          .await
          .into_response(),
        Err(e) => e.into_response(),
      };
      crate::operations::finish(
        Some(sousarc_logging::Operation::DocumentSearch),
        &mut response,
      )
      .await;
      response
    }
    _ => proxy(State(up), req).await,
  }
}

async fn resolve(
  call: &Call,
  locator: &Locator,
) -> Result<DocumentVersion> {
  call.require(call.principal.read || call.principal.write)?;
  let body = encode(locator)?;
  if body.len() > SMALL {
    return Err(Failure::new(
      StatusCode::PAYLOAD_TOO_LARGE,
      "invalid_request",
    ));
  }
  let (_, bytes) = call
    .request(Method::QUERY, "/resolve", Some(body), SMALL)
    .await?;
  let version: DocumentVersion = decode(&bytes)?;
  document_key(&version.key)?;
  Ok(version)
}

async fn create_handle(
  call: Call,
  req: Request,
) -> Result<Response> {
  let locator: Locator =
    serde_json::from_slice(&input(req, SMALL).await?)
      .map_err(|_| Failure::invalid())?;
  resolve_handle(&call, &locator).await
}

async fn resolve_handle(
  call: &Call,
  locator: &Locator,
) -> Result<Response> {
  let version = resolve(call, locator).await?;
  let handle = call.issue(document_key(&version.key)?).await?;
  Ok(
    axum::Json(json!({
      "handle": handle.id,
      "key": version.key,
      "revision": version.revision,
      "expires_at": handle.expires_at,
    }))
    .into_response(),
  )
}

async fn locator_ssdf(
  call: Call,
  uri: Uri,
) -> Result<Response> {
  call.require(call.principal.read)?;
  let Query(locator) = Query::<Locator>::try_from_uri(&uri)
    .map_err(|_| Failure::invalid())?;
  let version = resolve(&call, &locator).await?;
  let snapshot =
    call.snapshot(document_key(&version.key)?).await?;
  project(snapshot, Projection::Ssdf, call.up.document_limit)
    .await
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct NodesQuery {
  heading: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionQuery {
  resolution: Option<Resolution>,
  heading: Option<String>,
  heading_id: Option<Uuid>,
  format: Option<String>,
  occurrence: Option<std::num::NonZeroUsize>,
  expand_collapses: Option<bool>,
  images: Option<annotated::Images>,
  expected_revision: Option<String>,
}
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExportQuery {
  resolution: Option<Resolution>,
  format: Option<String>,
  part: Option<String>,
  node: Option<String>,
  expand_collapses: Option<bool>,
  images: Option<annotated::Images>,
  expected_revision: Option<String>,
}

enum Projection {
  Ssdf,
  Metadata,
  Index(outline::IndexQuery),
  Nodes(NodesQuery),
  Section(SectionQuery),
  Node(String),
  Export(ExportQuery),
}

impl Projection {
  fn format(&self) -> Result<&str> {
    match self {
      Self::Export(q) => {
        Ok(q.format.as_deref().unwrap_or("markdown"))
      }
      Self::Section(q) => {
        Ok(q.format.as_deref().unwrap_or("json"))
      }
      _ => Err(Failure::invalid()),
    }
  }
}

// These routes otherwise ignore query parameters. Never silently pass
// a request for projected content through to a binary read or mutation.
fn reject_resolution(uri: &Uri) -> Result<()> {
  if url::form_urlencoded::parse(
    uri.query().unwrap_or_default().as_bytes(),
  )
  .any(|(key, _)| key == "resolution")
  {
    return Err(Failure::invalid());
  }
  Ok(())
}

async fn handle_ssdf(
  call: Call,
  Param(id): Param<String>,
  uri: Uri,
) -> Result<Response> {
  reject_resolution(&uri)?;
  read(&call, &id, Projection::Ssdf).await
}
async fn metadata(
  call: Call,
  Param(id): Param<String>,
  uri: Uri,
) -> Result<Response> {
  reject_resolution(&uri)?;
  read(&call, &id, Projection::Metadata).await
}
async fn nodes(
  call: Call,
  Param(id): Param<String>,
  uri: Uri,
) -> Result<Response> {
  let Query(q) = Query::try_from_uri(&uri)
    .map_err(|_| Failure::invalid())?;
  read(&call, &id, Projection::Nodes(q)).await
}
async fn node(
  call: Call,
  Param((id, key)): Param<(String, String)>,
  uri: Uri,
) -> Result<Response> {
  reject_resolution(&uri)?;
  read(&call, &id, Projection::Node(key)).await
}
async fn index(
  call: Call,
  Param(id): Param<String>,
  uri: Uri,
) -> Result<Response> {
  let Query(q) = Query::try_from_uri(&uri)
    .map_err(|_| Failure::invalid())?;
  read(&call, &id, Projection::Index(q)).await
}
async fn section(
  call: Call,
  Param(id): Param<String>,
  uri: Uri,
) -> Result<Response> {
  read_operation(
    &call,
    &id,
    document_query("section", None, &uri)?,
  )
  .await
}
async fn export(
  call: Call,
  Param(id): Param<String>,
  uri: Uri,
) -> Result<Response> {
  read_operation(
    &call,
    &id,
    document_query("export", None, &uri)?,
  )
  .await
}
/// Resolved identifiers for a mixed Markdown and structured MCP response.
#[derive(Clone)]
pub(crate) struct ReadReference {
  pub key: Uuid,
  pub handle: String,
  pub revision: String,
  pub heading_id: Option<Uuid>,
}

/// Hold the handle renewal until MCP has a complete response to release.
#[derive(Clone)]
pub(crate) struct PendingRead {
  versions: Versions,
  handle: Handle,
}

impl PendingRead {
  async fn finish(self, call: &Call) -> Result<()> {
    self.versions.recheck(call).await?;
    call
      .refresh(&self.handle)
      .await?
      .ok_or_else(Failure::missing)?;
    Ok(())
  }
}

async fn read(
  call: &Call,
  id: &str,
  projection: Projection,
) -> Result<Response> {
  call.require(call.principal.read)?;
  let annotated = annotated::validate(&projection, false)?;
  let handle = call.lookup(id).await?;
  let snapshot = call.snapshot(handle.key).await?;
  let reference =
    (call.channel == "mcp").then(|| ReadReference {
      key: handle.key,
      handle: handle.id.clone(),
      revision: snapshot.version.revision.clone(),
      heading_id: match &projection {
        Projection::Section(q) => q.heading_id,
        _ => None,
      },
    });
  if annotated {
    annotated::check_revision(
      &projection,
      &snapshot.version.revision,
    )?;
  }
  let mut versions = Versions::default();
  let (projection, expanded) =
    if let Some(purpose) = resolution::purpose(&projection)? {
      versions
        .expand(
          call,
          handle.key,
          snapshot.clone(),
          purpose,
          projection,
        )
        .await?
    } else {
      (projection, None)
    };
  let limited = expanded
    .as_ref()
    .is_some_and(|display| display.limited());
  let mut reply = if annotated {
    annotated::project(
      call, &handle, snapshot, projection, expanded, &versions,
    )
    .await?
  } else if let Some(display) = expanded {
    let limit =
      snapshot::transfer_limit(call.up.document_limit);
    resolution::blocking(move || {
      let format = projection.format()?;
      let mime = export_mime(format)?;
      let body = display
        .render(&header(&snapshot)?, format)
        .map_err(Failure::internal)?;
      Ok(response(StatusCode::OK, mime, body.into(), limit))
    })
    .await?
  } else {
    project(snapshot, projection, call.up.document_limit)
      .await?
  };
  if reply.status().is_success() {
    let pending = PendingRead { versions, handle };
    if call.channel == "mcp" {
      reply.extensions_mut().insert(pending);
    } else {
      pending.finish(call).await?;
    }
    if limited {
      reply
        .extensions_mut()
        .insert(crate::operations::Partial);
    }
    if let Some(reference) = reference {
      reply.extensions_mut().insert(reference);
    }
  }
  Ok(reply)
}

// Large SSDF encodes and standalone exports are CPU-bound.
async fn project(
  snapshot: Arc<Snapshot>,
  projection: Projection,
  document_limit: usize,
) -> Result<Response> {
  let limit = match projection {
    Projection::Ssdf => document_limit,
    _ => snapshot::transfer_limit(document_limit),
  };
  tokio::task::spawn_blocking(move || {
    represent(&snapshot, projection, limit)
  })
  .await
  .map_err(|_| Failure::upstream())?
}

fn header(snapshot: &Snapshot) -> Result<Value> {
  let mut metadata = serde_json::to_value(&snapshot.metadata)
    .map_err(|_| Failure::upstream())?;
  metadata["revision"] = json!(snapshot.version.revision);
  Ok(metadata)
}

fn subtree(snapshot: &Snapshot, key: &str) -> Result<Value> {
  let body =
    snapshot.body.as_ref().ok_or_else(Failure::missing)?;
  ssdf::node(body, key)
    .map_err(Failure::internal)?
    .ok_or_else(Failure::missing)
}

fn represent(
  snapshot: &Snapshot,
  projection: Projection,
  limit: usize,
) -> Result<Response> {
  let (mime, bytes) = match projection {
    Projection::Ssdf => {
      let Some(body) = &snapshot.body else {
        return Ok(StatusCode::NO_CONTENT.into_response());
      };
      (
        "application/msgpack",
        sousarc_ssdf::encode(body)
          .map_err(Failure::internal)?
          .into(),
      )
    }
    Projection::Metadata => (JSON, encode(&header(snapshot)?)?),
    Projection::Index(q) => {
      return outline::represent(snapshot, q, limit);
    }
    Projection::Section(ref q) => {
      let body =
        snapshot.body.as_ref().ok_or_else(Failure::missing)?;
      let section = match (
        q.heading_id,
        q.heading.as_deref(),
        q.occurrence,
      ) {
        (Some(id), None, None) => {
          let key = document_key(&snapshot.version.key)?;
          ssdf::section_by_id(key, body, id)
            .map_err(Failure::internal)?
            .ok_or_else(Failure::missing)?
        }
        (None, Some(heading), occurrence) => ssdf::section(
          body,
          heading,
          occurrence.unwrap_or(std::num::NonZeroUsize::MIN),
        )
        .map_err(Failure::internal)?
        .ok_or_else(Failure::missing)?,
        _ => return Err(Failure::invalid()),
      };
      let format = projection.format()?;
      let mime = export_mime(format)?;
      if format == "json" {
        (JSON, encode(&section)?)
      } else {
        (
          mime,
          ssdf::render(
            &Value::Null,
            Some(&section),
            "node",
            format,
          )
          .map_err(Failure::internal)?
          .into(),
        )
      }
    }
    Projection::Node(key) => {
      (JSON, encode(&subtree(snapshot, &key)?)?)
    }
    Projection::Nodes(q) => {
      let nodes = match &snapshot.body {
        Some(body) => ssdf::nodes(body, q.heading.as_deref())
          .map_err(Failure::internal)?,
        None => Vec::new(),
      };
      (JSON, encode(&json!({"nodes":nodes}))?)
    }
    Projection::Export(ref q) => {
      let format = projection.format()?;
      let mime = export_mime(format)?;
      let part = q.part.as_deref().unwrap_or("document");
      let body = match (part, q.node.as_deref()) {
        ("metadata", None) => None,
        ("document", None) => snapshot
          .body
          .as_ref()
          .map(serde_json::to_value)
          .transpose()
          .map_err(|_| Failure::upstream())?,
        ("node", Some(key)) => Some(subtree(snapshot, key)?),
        _ => return Err(Failure::invalid()),
      };
      let text = ssdf::render(
        &header(snapshot)?,
        body.as_ref(),
        part,
        format,
      )
      .map_err(Failure::internal)?;
      (mime, text.into())
    }
  };
  Ok(response(StatusCode::OK, mime, bytes, limit))
}

fn export_mime(format: &str) -> Result<&'static str> {
  match format {
    "markdown" => Ok(MARKDOWN),
    "text" => Ok(TEXT),
    "html" => Ok("text/html; charset=utf-8"),
    "json" => Ok(JSON),
    _ => Err(Failure::invalid()),
  }
}

#[cfg(test)]
pub(super) async fn test_handle(
  up: &Upstream,
  owner: &str,
) -> String {
  up.handles
    .issue(
      owner.parse().unwrap(),
      owner.parse().unwrap(),
      now(),
    )
    .await
    .unwrap()
    .id
}
