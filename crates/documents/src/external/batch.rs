//! One authorization and generation boundary for the complete export.
use super::{
  AuthorityAccess, Batch, Catalog, DefaultBodyLimit,
  DocumentState, ExternalAccess, Generations, Json,
  JsonRejection, Kind, ReadError, Response, Router, State,
  StatusCode, Uuid, canonical_key, permits,
};
use crate::api::Owner;
use anyhow::Context;
use axum::response::IntoResponse;
use sha2::{Digest, Sha256};
use sousarc_model::external::batch::{
  Check, ExportRequest, MAX_DOCUMENTS, Resolution,
};
use sousarc_transport::query::json_query;
use std::{
  collections::HashSet,
  sync::{Arc, Mutex},
  time::Duration,
};
use tokio::time::{Instant, timeout_at};

mod inputs;
mod output;

const INVALID: ReadError =
  ReadError(StatusCode::BAD_REQUEST, "invalid_request");
const CONFLICT: ReadError =
  ReadError(StatusCode::CONFLICT, "revision_conflict");
const TIMEOUT: ReadError =
  ReadError(StatusCode::GATEWAY_TIMEOUT, "timeout");
const MAX_TIME: Duration = Duration::from_secs(60);

pub(crate) fn web_routes() -> Router<DocumentState> {
  Router::new().route(
    "/document-exports",
    json_query(web).layer(DefaultBodyLimit::max(32 * 1024)),
  )
}

pub(super) fn internal_routes() -> Router<DocumentState> {
  Router::new()
    .route("/document-exports", json_query(internal))
    .route("/document-exports/check", json_query(check))
    .layer(DefaultBodyLimit::max(32 * 1024))
}

// Serde also accepts positional arrays for structs. Require named fields
// while preserving the shared types' duplicate and unknown-field checks.
struct Object<T>(T);

impl<'de, T: serde::Deserialize<'de>> serde::Deserialize<'de>
  for Object<T>
{
  fn deserialize<D: serde::Deserializer<'de>>(
    input: D,
  ) -> Result<Self, D::Error> {
    use serde::de::{
      MapAccess, Visitor, value::MapAccessDeserializer,
    };
    struct Fields<T>(std::marker::PhantomData<T>);
    impl<'de, T: serde::Deserialize<'de>> Visitor<'de>
      for Fields<T>
    {
      type Value = Object<T>;
      fn expecting(
        &self,
        f: &mut std::fmt::Formatter,
      ) -> std::fmt::Result {
        f.write_str("an export request object")
      }
      fn visit_map<M: MapAccess<'de>>(
        self,
        map: M,
      ) -> Result<Self::Value, M::Error> {
        T::deserialize(MapAccessDeserializer::new(map))
          .map(Object)
      }
    }
    input.deserialize_map(Fields(std::marker::PhantomData))
  }
}

type Request<T> = Result<Json<Object<T>>, JsonRejection>;

fn authorized<T>(
  access: &ExternalAccess,
  request: Request<T>,
) -> Result<T, ReadError> {
  if !access.read
    || !access.batch_export
    || access.checks.is_empty()
  {
    return Err(ReadError::FORBIDDEN);
  }
  request.map(|Json(Object(v))| v).map_err(|err| {
    if err.status() == StatusCode::PAYLOAD_TOO_LARGE {
      ReadError::TOO_LARGE
    } else {
      INVALID
    }
  })
}

async fn web(
  owner: Owner,
  access: AuthorityAccess,
  State(state): State<DocumentState>,
  request: Request<ExportRequest>,
) -> Result<Response, ReadError> {
  if access.owner != owner.key
    || access.grant.user.id != owner.id
    || access.grant.target.is_some()
    || access.grant.write
  {
    return Err(ReadError::FORBIDDEN);
  }
  let request = authorized(&access.grant, request)?;
  export(state, access, request, false).await
}

async fn internal(
  access: AuthorityAccess,
  State(state): State<DocumentState>,
  request: Request<ExportRequest>,
) -> Result<Response, ReadError> {
  let request = authorized(&access.grant, request)?;
  export(state, access, request, true).await
}

fn stamp(
  generations: &Generations,
  access: &AuthorityAccess,
) -> Result<String, ReadError> {
  let grant = &access.grant;
  let mut hash = Sha256::new();
  hash.update(b"sousarc-document-exports-v1");
  hash.update(
    rmp_serde::to_vec(&(
      &generations.owner,
      &generations.global,
      access.owner,
      &grant.user.id,
      &grant.grant_id,
      &grant.target,
      grant.read,
      grant.batch_export,
      grant.write,
      grant.images,
      grant.expires_at,
      &grant.checks,
    ))
    .context("encode export stamp")?,
  );
  Ok(format!("{:x}", hash.finalize()))
}

async fn verify(
  state: &DocumentState,
  access: &AuthorityAccess,
  generations: Generations,
) -> Result<(), ReadError> {
  if !generations
    .current(
      &state.store,
      access.owner,
      Some(&access.grant),
      Batch::default(),
    )
    .await?
  {
    return Err(CONFLICT);
  }
  Ok(())
}

async fn check(
  access: AuthorityAccess,
  State(state): State<DocumentState>,
  request: Request<Check>,
) -> Result<StatusCode, ReadError> {
  let request = authorized(&access.grant, request)?;
  let generations =
    Generations::load(&state.store, access.owner).await?;
  let expected = stamp(&generations, &access)?;
  verify(&state, &access, generations).await?;
  if request.stamp != expected {
    return Err(CONFLICT);
  }
  Ok(StatusCode::NO_CONTENT)
}

// Browser and internal routers share the same four process-wide slots.
static ACTIVE: Mutex<Vec<Uuid>> = Mutex::new(Vec::new());

struct Slot {
  owner: Uuid,
  deadline: Instant,
}

impl Slot {
  fn acquire(owner: Uuid) -> Result<Arc<Self>, ReadError> {
    let mut active = ACTIVE.lock().unwrap();
    if active.len() >= 4 || active.contains(&owner) {
      return Err(ReadError(
        StatusCode::TOO_MANY_REQUESTS,
        "busy",
      ));
    }
    active.push(owner);
    Ok(Arc::new(Self {
      owner,
      deadline: Instant::now() + MAX_TIME,
    }))
  }

  // Dropping a request stops further input reads. A blocking step already
  // running must retain its slot until its CPU work has actually ended.
  async fn run<T: Send + 'static>(
    self: &Arc<Self>,
    work: impl FnOnce() -> Result<T, ReadError> + Send + 'static,
  ) -> Result<T, ReadError> {
    let slot = self.clone();
    tokio::task::spawn_blocking(move || {
      if Instant::now() >= slot.deadline
        || Arc::strong_count(&slot) == 1
      {
        return Err(TIMEOUT);
      }
      work()
    })
    .await
    .context("join export task")?
  }
}

impl Drop for Slot {
  fn drop(&mut self) {
    ACTIVE
      .lock()
      .unwrap()
      .retain(|owner| *owner != self.owner);
  }
}

async fn export(
  state: DocumentState,
  access: AuthorityAccess,
  request: ExportRequest,
  internal: bool,
) -> Result<Response, ReadError> {
  let slot = Slot::acquire(access.owner)?;
  timeout_at(slot.deadline, async {
    let generations =
      Generations::load(&state.store, access.owner).await?;
    verify(&state, &access, generations.clone()).await?;
    let stamp = internal
      .then(|| stamp(&generations, &access))
      .transpose()?;
    let result =
      generate(&state, &access, request, stamp, &slot).await;
    // Include diagnostics and misses. Never retry into a different snapshot.
    verify(&state, &access, generations).await?;
    if Instant::now() >= slot.deadline {
      return Err(TIMEOUT);
    }
    result
  })
  .await
  .map_err(|_| TIMEOUT)?
}

fn selection(
  catalog: &Catalog,
  grant: &ExternalAccess,
  request: &ExportRequest,
) -> Result<Vec<Uuid>, ReadError> {
  let keys = match (request.root, &request.keys) {
    (None, Some(keys)) if !keys.is_empty() => {
      if keys.len() > MAX_DOCUMENTS {
        return Err(ReadError::TOO_LARGE);
      }
      if keys.iter().collect::<HashSet<_>>().len() != keys.len()
      {
        return Err(INVALID);
      }
      keys.clone()
    }
    (Some(root), None) => {
      let row = catalog
        .entry(root)
        .filter(|_| permits(catalog, grant, root))
        .ok_or(ReadError::NOT_FOUND)?;
      if !matches!(row.entry.kind, Kind::Book | Kind::Page) {
        return Err(INVALID);
      }
      let workshop = row
        .entry
        .workshop
        .as_deref()
        .and_then(canonical_key)
        .ok_or(ReadError::NOT_FOUND)?;
      let mut keys = Vec::new();
      let mut stack = vec![root];
      while let Some(key) = stack.pop() {
        keys.push(key);
        let children = catalog.projection.children(
          workshop,
          key,
          Kind::Page,
        );
        if keys.len() + stack.len() + children.len()
          > MAX_DOCUMENTS
        {
          return Err(ReadError::TOO_LARGE);
        }
        stack.extend(children.iter().rev().copied());
      }
      keys
    }
    _ => return Err(INVALID),
  };
  if keys.iter().any(|&key| !permits(catalog, grant, key)) {
    return Err(ReadError::NOT_FOUND);
  }
  Ok(keys)
}

async fn generate(
  state: &DocumentState,
  access: &AuthorityAccess,
  request: ExportRequest,
  stamp: Option<String>,
  slot: &Arc<Slot>,
) -> Result<Response, ReadError> {
  let catalog =
    Catalog::load(&state.store, access.owner).await?;
  let keys = selection(&catalog, &access.grant, &request)?;
  let mut inputs =
    inputs::Inputs::new(state, access, &catalog, slot);
  let mut output =
    output::Output::new(request.resolution, stamp)?;
  for key in keys {
    let source =
      inputs.read(key).await?.ok_or(ReadError::NOT_FOUND)?;
    let revision = catalog.version(key).revision.to_string();
    let resolved = if request.resolution == Resolution::Resolved
    {
      inputs.resolve(key, &source).await?
    } else {
      None
    };
    if request.strict
      && let Some(d) =
        resolved.as_ref().and_then(|r| r.diagnostics.first())
    {
      return Ok((
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(serde_json::json!({
          "error": "unresolved",
          "diagnostics": [{"key":key, "node_handle":d.node_handle,"issue":d.issue}]
        })),
      ).into_response());
    }
    output = slot
      .run(move || {
        output.push(key, revision, source, resolved)?;
        Ok(output)
      })
      .await?;
  }
  slot.run(move || output.finish()).await
}
