//! Browser-only portable documents. Nothing from a client may specify an owner,
//! an arbitrary destination row, or a batch to commit.
mod apply;
mod download;
mod preview;
mod sessions;
mod upload;

use super::{DocumentEvent, DocumentHooks, EventType};
use crate::observe;
use crate::{
  api::{ApiError, Owner, no_store},
  catalog::{
    Catalog, EntryRow, Group, Namespace, OrderRecord,
    WorkingEntry, WorkingVersion, advance, claim, decode,
    encode, parse_key,
  },
  external::{Generations, canonical_key, https_read_path},
  index,
};
use anyhow::Context;
use axum::{
  Json, Router,
  extract::{DefaultBodyLimit, Path, Request, State},
  http::{StatusCode, header},
  middleware,
  response::{IntoResponse, Response},
  routing::{get, post},
};
use serde::{Deserialize, Serialize};
use sousarc_document_archive::{
  Archive, Item, MAX_BYTES, MAX_ENTRIES, codec,
  merge::{self, Base, Conflict, Content},
};
use sousarc_images::{AssetPlan, ImageService};
use sousarc_logging::{
  Code, Level, LogContext, Operation, Outcome, Stage,
};
use sousarc_model::{Entry, Kind, Scope};
use sousarc_ssdf::{pack_with_limit, unpack};
use sousarc_store::{Batch, SharedStore};
use std::{
  collections::{BTreeMap, BTreeSet},
  fs::File,
  sync::Arc,
};
use tokio::sync::Semaphore;
use uuid::Uuid;

type Result<T> = std::result::Result<T, Error>;
#[derive(Clone, Copy, Debug)]
struct Error(StatusCode, &'static str);
const INVALID: Error =
  Error(StatusCode::BAD_REQUEST, "invalid_document");
const STALE: Error = Error(StatusCode::CONFLICT, "stale_plan");
const MISSING: Error =
  Error(StatusCode::NOT_FOUND, "not_found");
const LARGE: Error =
  Error(StatusCode::PAYLOAD_TOO_LARGE, "too_large");
const LEGACY: Error =
  Error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "legacy_archive");
const BUSY: Error =
  Error(StatusCode::TOO_MANY_REQUESTS, "transfer_busy");

impl From<anyhow::Error> for Error {
  fn from(err: anyhow::Error) -> Self {
    use sousarc_images::AssetError;
    match err.downcast_ref::<AssetError>() {
      Some(AssetError::Invalid) => {
        return Self(StatusCode::BAD_REQUEST, "invalid_image");
      }
      Some(AssetError::TooLarge) => return LARGE,
      Some(AssetError::Quota) => {
        return Self(StatusCode::CONFLICT, "quota_exceeded");
      }
      Some(AssetError::Conflict) => return STALE,
      None => {}
    }

    Self(StatusCode::INTERNAL_SERVER_ERROR, "transfer_failed")
  }
}
impl From<ApiError> for Error {
  fn from(err: ApiError) -> Self {
    Self(err.0, "invalid_document")
  }
}
impl IntoResponse for Error {
  fn into_response(self) -> Response {
    (self.0, Json(serde_json::json!({"error":self.1})))
      .into_response()
  }
}

struct Service {
  store: SharedStore,
  max_bytes: usize,
  images: Arc<ImageService>,
  hooks: DocumentHooks,
  public_base: String,
  sessions: Arc<sessions::Sessions>,
  jobs: Semaphore,
  pending: Arc<Semaphore>,
}

pub fn transfer_router(
  store: SharedStore,
  max_bytes: usize,
  images: Arc<ImageService>,
  hooks: DocumentHooks,
  public_base: String,
) -> Router {
  Router::new()
    .route(
      "/document-downloads",
      post(download::prepare).layer(
        middleware::from_fn_with_state(
          Operation::DocumentTransfer,
          observe::mutation,
        ),
      ),
    )
    .route(
      "/document-downloads/{id}",
      get(download::fetch).layer(
        middleware::from_fn_with_state(
          Operation::DocumentExport,
          observe::mutation,
        ),
      ),
    )
    .route(
      "/document-uploads",
      post(upload::receive).layer(
        middleware::from_fn_with_state(
          Operation::DocumentTransfer,
          observe::mutation,
        ),
      ),
    )
    .route(
      "/document-uploads/{id}/preview",
      post(preview::preview)
        .layer(DefaultBodyLimit::max(8 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(
          Operation::DocumentPreview,
          observe::mutation,
        )),
    )
    .route("/document-uploads/{id}/apply", post(apply::apply))
    .route(
      "/document-uploads/{id}/cancel",
      post(upload::cancel).layer(
        middleware::from_fn_with_state(
          Operation::DocumentTransfer,
          observe::mutation,
        ),
      ),
    )
    .layer(middleware::map_response(no_store))
    .with_state(Arc::new(Service {
      store,
      max_bytes,
      images,
      hooks,
      public_base,
      sessions: Default::default(),
      jobs: Semaphore::new(2),
      pending: Arc::new(Semaphore::new(1024)),
    }))
}

fn checked_batch(
  owner: Uuid,
  generations: &Generations,
) -> Batch {
  Batch {
    checks: vec![
      (
        Namespace::Owner(owner).revision(),
        generations.owner.clone(),
      ),
      (
        Namespace::Global.revision(),
        generations.global.clone(),
      ),
    ],
    ..Default::default()
  }
}

fn key(e: &Entry) -> Result<Uuid> {
  canonical_key(&e.key).ok_or(INVALID)
}

async fn blocking<T: Send + 'static>(
  task: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
  observe::spawn_blocking(task)
    .await
    .context("join document transfer")?
}

impl Service {
  async fn content(
    &self,
    owner: Uuid,
    catalog: &Catalog,
    id: Uuid,
    row: &EntryRow,
  ) -> Result<Content> {
    let path = catalog.body_key(row.namespace(owner), id);
    let body = if let Some(data) = self.store.get(&path).await?
    {
      let limit = self.max_bytes;
      Some(blocking(move || Ok(unpack(&data, limit)?)).await?)
    } else {
      None
    };
    Ok(Content {
      title: row.entry.title.clone(),
      short_summary: row.short_summary.clone(),
      overview_markdown: row.overview_markdown.clone(),
      body,
    })
  }
}

// Keep lineage apart from the tree. Downloading does not change the document
// revision, navigation or search caches. A claimed base must exist locally.
#[derive(Serialize, Deserialize)]
struct History {
  lineage: Uuid,
  received: Vec<Uuid>,
  snapshots: Vec<(Uuid, Base)>,
}
impl History {
  fn path(owner: Uuid, doc: Uuid) -> String {
    format!("documents/transfer/{owner}/{doc}")
  }
  fn empty(lineage: Uuid) -> Self {
    Self {
      lineage,
      received: vec![],
      snapshots: vec![],
    }
  }
  async fn load(
    store: &SharedStore,
    owner: Uuid,
    doc: Uuid,
    batch: &mut Batch,
  ) -> Result<Self> {
    let path = Self::path(owner, doc);
    let raw = store.get(&path).await?;
    let history = match raw.as_deref() {
      Some(data) => decode(data)?,
      None => Self::empty(doc),
    };
    batch.checks.push((path, raw));
    Ok(history)
  }
  fn save(
    &self,
    batch: &mut Batch,
    owner: Uuid,
    doc: Uuid,
  ) -> Result<()> {
    batch
      .writes
      .push((Self::path(owner, doc), Some(encode(self)?)));
    Ok(())
  }
  fn remember(&mut self, id: Uuid, base: Base) {
    self.snapshots.retain(|(key, _)| *key != id);
    self.snapshots.insert(0, (id, base));
    self.snapshots.truncate(8);
  }
}

fn link_keys(content: &Content) -> BTreeSet<Uuid> {
  let mut keys = BTreeSet::new();
  let mut visit = |href: &str| {
    if let Some(key) = href
      .strip_prefix("sarcdoc:")
      .and_then(|s| parse_key(s.split('#').next()?))
    {
      keys.insert(key);
    }
  };
  if let Some(body) = &content.body {
    sousarc_ssdf::visit_body_link_hrefs(body, |href, _| {
      visit(href)
    });
    for link in body.explicit_links() {
      visit(&link.href);
    }
  }
  if let Some(source) = &content.overview_markdown {
    sousarc_ssdf::visit_overview_link_hrefs(source, visit);
  }
  keys
}
