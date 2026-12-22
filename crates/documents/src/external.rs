//! Authority-side document access for scoped external grants.

use crate::{
  api::{ApiError, DocumentState, no_store},
  catalog::{Catalog, EntryRow, Namespace, owner_key},
  search::{self, GrantScope},
};
use anyhow::Context;
use axum::{
  Json, Router,
  extract::{
    DefaultBodyLimit, FromRequestParts, Path, Query, State,
    rejection::{JsonRejection, PathRejection, QueryRejection},
  },
  http::{StatusCode, header, request::Parts},
  middleware,
  response::{IntoResponse, Response},
  routing::get,
};
use sha2::{Digest, Sha256};
use sousarc_lindera::DictionaryAnalyzer;
use sousarc_model::{
  DocumentHeader, Entry, Kind, Scope, User,
  external::{
    DocumentSnapshot, DocumentVersion, ExternalAccess,
    GrantTarget, Locator, TargetKind,
  },
};
use sousarc_ssdf::Document;
use sousarc_store::{Batch, SharedStore, deadline_expired};
use std::{future::Future, io, sync::Arc};
use url::Url;
use uuid::{Uuid, Variant};

pub(crate) mod batch;
mod browsing;
pub use browsing::{
  BrowseSessionLimits, start_browse_session_cleanup,
};
mod images;
mod navigation;
#[cfg(test)]
mod tests;

const LOCATOR_BYTES: usize = 32 * 1024;
const STABLE_READ_ATTEMPTS: usize = 4;
const METADATA_BYTES: usize = 8 * 1024 * 1024;
const TAG_LOOKUPS: usize = 16_384;

/// Routes relative to the authority's authenticated external API base.
pub fn external_read_router(
  store: SharedStore,
  max_bytes: usize,
  dictionary: Option<Arc<DictionaryAnalyzer>>,
) -> Router {
  external_read_router_with_hop_limit(
    store,
    max_bytes,
    dictionary,
    sousarc_model::external::default_max_relation_hops(),
  )
}

pub fn external_read_router_with_hop_limit(
  store: SharedStore,
  max_bytes: usize,
  dictionary: Option<Arc<DictionaryAnalyzer>>,
  max_relation_hops: std::num::NonZeroU32,
) -> Router {
  external_read_router_with_limits(
    store,
    max_bytes,
    dictionary,
    max_relation_hops,
    BrowseSessionLimits::default(),
  )
}

pub fn external_read_router_with_limits(
  store: SharedStore,
  max_bytes: usize,
  dictionary: Option<Arc<DictionaryAnalyzer>>,
  max_relation_hops: std::num::NonZeroU32,
  session_limits: BrowseSessionLimits,
) -> Router {
  let sessions =
    browsing::routes(store.clone(), max_bytes, session_limits);
  Router::new()
    .route(
      "/resolve",
      sousarc_transport::query::json_query(resolve)
        .layer(DefaultBodyLimit::max(LOCATOR_BYTES)),
    )
    .route("/documents/{key}/version", get(version))
    .route("/documents/{key}/snapshot", get(snapshot))
    .route("/documents/{key}/dependency", get(dependency))
    .merge(batch::internal_routes())
    .merge(images::routes())
    .merge(navigation::routes())
    .merge(search::external_routes())
    .with_state(DocumentState {
      store,
      max_bytes,
      max_relation_hops,
      dictionary,
    })
    .merge(sessions)
    .layer(middleware::map_response(no_store))
}

pub(crate) fn canonical_key(text: &str) -> Option<Uuid> {
  let key = Uuid::parse_str(text).ok()?;
  (key.get_version_num() == 7
    && key.get_variant() == Variant::RFC4122
    && key.to_string() == text)
    .then_some(key)
}

/// Verify a proposed grant against the owner's current visible catalog.
pub async fn grant_target_visible(
  store: &SharedStore,
  user: &User,
  target: &GrantTarget,
) -> anyhow::Result<bool> {
  let Some(key) = canonical_key(&target.key) else {
    return Ok(false);
  };
  let catalog = Catalog::load(store, owner_key(user)?).await?;
  Ok(target_visible(&catalog, target.kind, key))
}

fn target_visible(
  catalog: &Catalog,
  kind: TargetKind,
  key: Uuid,
) -> bool {
  match kind {
    TargetKind::Book => catalog
      .entry(key)
      .is_some_and(|row| row.entry.kind == Kind::Book),
    TargetKind::Workshop => {
      catalog.workshops.contains_key(&key)
    }
  }
}

/// Check the document scope shared by reads, search and mutations.
pub(crate) fn permits(
  catalog: &Catalog,
  access: &ExternalAccess,
  key: Uuid,
) -> bool {
  let Some(row) = catalog.entry(key) else {
    return false;
  };
  let Some(target) = &access.target else {
    // Unscoped browser-session access is read-only.
    return access.read && !access.write;
  };
  let Some(target_key) = canonical_key(&target.key) else {
    return false;
  };
  if !target_visible(catalog, target.kind, target_key) {
    return false;
  }
  GrantScope::parse(target)
    .is_ok_and(|scope| scope.permits(catalog, key, &row.entry))
}

#[derive(Debug)]
pub(crate) struct ReadError(StatusCode, &'static str);

impl ReadError {
  const UNAUTHORIZED: Self =
    Self(StatusCode::UNAUTHORIZED, "unauthorized");
  const FORBIDDEN: Self =
    Self(StatusCode::FORBIDDEN, "forbidden");
  const INVALID_LOCATOR: Self =
    Self(StatusCode::BAD_REQUEST, "invalid_locator");
  const NOT_FOUND: Self =
    Self(StatusCode::NOT_FOUND, "not_found");
  const TOO_LARGE: Self =
    Self(StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large");
}

impl From<anyhow::Error> for ReadError {
  fn from(_: anyhow::Error) -> Self {
    tracing::error!("external document read failed");
    Self(StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
  }
}

impl IntoResponse for ReadError {
  fn into_response(self) -> Response {
    (self.0, Json(serde_json::json!({ "error": self.1 })))
      .into_response()
  }
}

impl From<ReadError> for ApiError {
  fn from(error: ReadError) -> Self {
    Self(error.0)
  }
}

pub(crate) struct AuthorityAccess {
  pub(crate) owner: Uuid,
  pub(crate) grant: ExternalAccess,
}

impl<S: Send + Sync> FromRequestParts<S> for AuthorityAccess {
  type Rejection = ReadError;

  async fn from_request_parts(
    parts: &mut Parts,
    _: &S,
  ) -> Result<Self, Self::Rejection> {
    let grant = parts
      .extensions
      .get::<ExternalAccess>()
      .filter(|access| {
        !deadline_expired(Some(access.expires_at))
      })
      .ok_or(ReadError::UNAUTHORIZED)?;
    Ok(Self {
      owner: owner_key(&grant.user)
        .map_err(|_| ReadError::UNAUTHORIZED)?,
      grant: grant.clone(),
    })
  }
}

enum Address {
  Path(String),
  Key {
    key: Uuid,
    workshop: Option<Uuid>,
    book: Option<Uuid>,
    kind: Option<Kind>,
  },
}

impl Address {
  fn parse(
    locator: Locator,
    public_origin: &str,
  ) -> Result<Self, ReadError> {
    fn key(text: &str) -> Result<Uuid, ReadError> {
      canonical_key(text).ok_or(ReadError::INVALID_LOCATOR)
    }

    let Locator {
      url,
      key: id,
      workshop_key,
      book_key,
      kind,
    } = locator;
    if let Some(url) = url {
      if id.is_some()
        || workshop_key.is_some()
        || book_key.is_some()
        || kind.is_some()
      {
        return Err(ReadError::INVALID_LOCATOR);
      }
      if let Some(id) = url.strip_prefix("sarcdoc:") {
        return Ok(Self::Key {
          key: key(id)?,
          workshop: None,
          book: None,
          kind: None,
        });
      }
      return https_read_path(&url, public_origin)
        .map(Self::Path)
        .ok_or(ReadError::INVALID_LOCATOR);
    }

    Ok(Self::Key {
      key: key(
        id.as_deref().ok_or(ReadError::INVALID_LOCATOR)?,
      )?,
      workshop: workshop_key.as_deref().map(key).transpose()?,
      book: book_key.as_deref().map(key).transpose()?,
      kind,
    })
  }

  fn find(
    &self,
    catalog: &Catalog,
    access: &ExternalAccess,
  ) -> Option<Uuid> {
    let key = match self {
      Self::Path(path) => {
        let (key, row) =
          catalog.at_address(&access.user.id, path)?;
        canonical_key(&row.entry.key)?;
        key
      }
      Self::Key {
        key,
        workshop,
        book,
        kind,
      } => {
        let row = catalog.entry(*key)?;
        if kind.is_some_and(|kind| row.entry.kind != kind)
          || workshop.is_some_and(|workshop| {
            row
              .entry
              .workshop
              .as_deref()
              .and_then(canonical_key)
              != Some(workshop)
          })
          || book.is_some_and(|book| {
            catalog.containing_book(*key, &row.entry)
              != Some(book)
          })
        {
          return None;
        }
        *key
      }
    };
    permits(catalog, access, key).then_some(key)
  }
}

pub(crate) fn https_read_path(
  input: &str,
  origin: &str,
) -> Option<String> {
  // WHATWG parsing normalizes dot segments, backslashes and some whitespace.
  // Require the reader's literal root path before comparing parsed origins.
  let (authority, path) = input
    .strip_prefix("https://")?
    .split_once('?')?
    .0
    .split_once('/')?;
  if !path.is_empty()
    || authority.contains(['@', '\\'])
    || input
      .bytes()
      .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
  {
    return None;
  }
  let url = Url::parse(input).ok()?;
  if url.origin() != Url::parse(origin).ok()?.origin()
    || url.fragment().is_some()
  {
    return None;
  }
  let mut query = url.query_pairs();
  let (name, address) = query.next()?;
  (name == "read"
    && !address.is_empty()
    && query.next().is_none())
  .then(|| address.into_owned())
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Generations {
  pub(crate) owner: Option<Vec<u8>>,
  pub(crate) global: Option<Vec<u8>>,
}

impl Generations {
  pub(crate) async fn load(
    store: &SharedStore,
    owner: Uuid,
  ) -> anyhow::Result<Self> {
    let local = Namespace::Owner(owner).revision();
    let shared = Namespace::Global.revision();
    let (owner, global) =
      tokio::try_join!(store.get(&local), store.get(&shared))?;
    Ok(Self { owner, global })
  }

  async fn current(
    self,
    store: &SharedStore,
    owner: Uuid,
    access: Option<&ExternalAccess>,
    additional: Batch,
  ) -> Result<bool, ReadError> {
    let Some(access) = access else {
      debug_assert!(additional.checks.is_empty());
      return Ok(self == Self::load(store, owner).await?);
    };
    let deadline = Some(access.expires_at);
    let mut batch = Batch {
      checks: additional.checks,
      ..Batch::default()
    };
    batch.checks.extend_from_slice(&access.checks);
    batch.checks.extend([
      (Namespace::Owner(owner).revision(), self.owner),
      (Namespace::Global.revision(), self.global),
    ]);
    if store.commit_before(batch, deadline).await? {
      return Ok(true);
    }
    // A failed comparison can be catalog drift or lost authorization.
    // Retry only while the original credential and its deadline still hold.
    let credential = Batch {
      checks: access.checks.clone(),
      ..Batch::default()
    };
    if store.commit_before(credential, deadline).await? {
      Ok(false)
    } else {
      Err(ReadError::UNAUTHORIZED)
    }
  }

  fn document_version(
    &self,
    catalog: &Catalog,
    access: &AuthorityAccess,
    key: Uuid,
    max_bytes: usize,
  ) -> Result<DocumentVersion, ReadError> {
    let revision = catalog.version(key).revision;
    let mut hash = Sha256::new();
    hash.update(b"sousarc-external-document-v3");
    hash.update(
      serde_json::to_vec(&(
        access.owner,
        &access.grant.user.id,
        key,
        revision,
        &self.owner,
        &self.global,
        &access.grant.target,
        access.grant.write,
        max_bytes,
      ))
      .context("encode external document generation")?,
    );
    Ok(DocumentVersion {
      key: key.to_string(),
      revision: revision.to_string(),
      version: format!("{:x}", hash.finalize()),
    })
  }
}

pub(crate) async fn stable_read<F, E>(
  state: &DocumentState,
  owner: Uuid,
  access: Option<&ExternalAccess>,
  read: impl Fn(Catalog, Generations) -> F,
) -> Result<Response, E>
where
  F: Future<Output = Result<Response, E>> + Send,
  E: From<anyhow::Error> + From<ReadError>,
{
  stable_read_with_checks(
    state,
    owner,
    access,
    |catalog, generations| {
      let response = read(catalog, generations);
      async move { (response.await, Batch::default()) }
    },
  )
  .await
}

/// Include any records consulted by this attempt in the same final
/// comparison as the credential and document, even for a negative result.
async fn stable_read_with_checks<F, E>(
  state: &DocumentState,
  owner: Uuid,
  access: Option<&ExternalAccess>,
  read: impl Fn(Catalog, Generations) -> F,
) -> Result<Response, E>
where
  F: Future<Output = (Result<Response, E>, Batch)> + Send,
  E: From<anyhow::Error> + From<ReadError>,
{
  for _ in 0..STABLE_READ_ATTEMPTS {
    let before = Generations::load(&state.store, owner).await?;
    let (response, batch) =
      match Catalog::load(&state.store, owner).await {
        Ok(catalog) => read(catalog, before.clone()).await,
        Err(error) => (Err(error.into()), Batch::default()),
      };
    // Catalog changes, assignments and body writes advance their namespace
    // in the same batch. Discard results (including misses) from mixed reads.
    if before
      .current(&state.store, owner, access, batch)
      .await?
    {
      return response;
    }
  }
  Err(
    ReadError(StatusCode::SERVICE_UNAVAILABLE, "unavailable")
      .into(),
  )
}

async fn resolve(
  access: AuthorityAccess,
  State(state): State<DocumentState>,
  request: Result<Json<Locator>, JsonRejection>,
) -> Result<Response, ReadError> {
  // A write-only grant needs a handle and an optimistic revision to edit.
  if !access.grant.read && !access.grant.write {
    return Err(ReadError::FORBIDDEN);
  }
  let Json(locator) = request.map_err(|error| {
    if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
      ReadError::TOO_LARGE
    } else {
      ReadError::INVALID_LOCATOR
    }
  })?;
  let address =
    Address::parse(locator, &access.grant.public_origin)?;
  let address = &address;
  let access = &access;
  let limit = state.max_bytes;
  stable_read(
    &state,
    access.owner,
    Some(&access.grant),
    |catalog, generations| async move {
      let key = address
        .find(&catalog, &access.grant)
        .ok_or(ReadError::NOT_FOUND)?;
      Ok(
        Json(
          generations
            .document_version(&catalog, access, key, limit)?,
        )
        .into_response(),
      )
    },
  )
  .await
}

async fn version(
  access: AuthorityAccess,
  State(state): State<DocumentState>,
  path: Result<Path<String>, PathRejection>,
) -> Result<Response, ReadError> {
  read_document(access, state, path, Read::Version).await
}

async fn snapshot(
  access: AuthorityAccess,
  State(state): State<DocumentState>,
  path: Result<Path<String>, PathRejection>,
) -> Result<Response, ReadError> {
  read_document(access, state, path, Read::Snapshot).await
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Dependency {
  bytes: usize,
  version: String,
}

async fn dependency(
  access: AuthorityAccess,
  State(state): State<DocumentState>,
  path: Result<Path<String>, PathRejection>,
  query: Result<Query<Dependency>, QueryRejection>,
) -> Result<Response, ReadError> {
  const INVALID: ReadError =
    ReadError(StatusCode::BAD_REQUEST, "invalid_request");
  let Query(query) = query.map_err(|_| INVALID)?;
  if query.bytes > sousarc_ssdf::resolution::MAX_BYTES {
    return Err(INVALID);
  }
  read_document(access, state, path, Read::Dependency(query))
    .await
}

enum Read {
  Version,
  Snapshot,
  Dependency(Dependency),
}

async fn read_document(
  access: AuthorityAccess,
  state: DocumentState,
  path: Result<Path<String>, PathRejection>,
  read: Read,
) -> Result<Response, ReadError> {
  if !access.grant.read {
    return Err(ReadError::FORBIDDEN);
  }
  let Path(key) = path.map_err(|_| ReadError::NOT_FOUND)?;
  let key = canonical_key(&key).ok_or(ReadError::NOT_FOUND)?;
  let state = &state;
  let access = &access;
  let read = &read;
  stable_read(
    state,
    access.owner,
    Some(&access.grant),
    |catalog, generations| async move {
      let row = catalog
        .entry(key)
        .filter(|_| permits(&catalog, &access.grant, key))
        .ok_or(ReadError::NOT_FOUND)?;
      let version = generations.document_version(
        &catalog,
        access,
        key,
        state.max_bytes,
      )?;
      if matches!(read, Read::Version) {
        return Ok(Json(version).into_response());
      }
      let body_key =
        catalog.body_key(row.namespace(access.owner), key);
      let max_bytes = state.max_bytes;
      if let Read::Dependency(query) = read {
        // Bind the compact reply to the authorized probe. A stable_read
        // retry after a change must not fetch another large body.
        if query.version != version.version {
          return Err(ReadError(
            StatusCode::CONFLICT,
            "revision_conflict",
          ));
        }
        let mut out = JsonBuffer::new(query.bytes);
        out.encode(&row.entry.title)?;
        let title = row.entry.title.clone();
        let body = state.store.get(&body_key).await?;
        return tokio::task::spawn_blocking(move || {
          encode_dependency(out, title, body, max_bytes)
        })
        .await
        .context("join external dependency task")?;
      }
      let metadata =
        metadata(&state.store, &catalog, access, key, row)
          .await?;
      let body = state.store.get(&body_key).await?;
      tokio::task::spawn_blocking(move || {
        encode_snapshot(version, metadata, body, max_bytes)
      })
      .await
      .context("join external document snapshot task")?
    },
  )
  .await
}

async fn metadata(
  store: &SharedStore,
  catalog: &Catalog,
  access: &AuthorityAccess,
  key: Uuid,
  row: &EntryRow,
) -> Result<DocumentHeader, ReadError> {
  let book_grant = access
    .grant
    .target
    .as_ref()
    .is_some_and(|target| target.kind == TargetKind::Book);
  let project = |mut entry: Entry| {
    entry.parent = entry.parent.filter(|parent| {
      canonical_key(parent).is_some_and(|parent| {
        permits(catalog, &access.grant, parent)
      })
    });
    if let Some(target) = &access.grant.target {
      target.kind.project_entry(&mut entry);
    }
    entry
  };
  let mut breadcrumbs =
    catalog.breadcrumbs(&access.grant.user.id, &row.entry);
  if book_grant {
    // The workshop segment is the second crumb of a reachable local document.
    breadcrumbs.remove(1);
  }
  breadcrumbs.retain_mut(|crumb| {
    if let Some(entry) = crumb.entry.take() {
      if !canonical_key(&entry.key)
        .is_some_and(|key| permits(catalog, &access.grant, key))
      {
        return false;
      }
      crumb.entry = Some(project(entry));
    }
    true
  });
  let can_update_document = access.grant.write
    && access.grant.target.is_some()
    && row.entry.scope != Some(Scope::Global);
  let tags =
    if matches!(row.entry.kind, Kind::Book | Kind::Page) {
      let mut tags = scoped_tag_rows(
        store, catalog, access, key, &row.entry,
      )
      .await?;
      tags.sort_by_key(|(_, row)| row.sort_key());
      tags
        .into_iter()
        .map(|(_, row)| row.entry.clone())
        .collect()
    } else {
      Vec::new()
    };
  Ok(DocumentHeader {
    entry: project(row.entry.clone()),
    breadcrumbs,
    tags: tags.into_iter().map(project).collect(),
    summary: None,
    short_summary: row.short_summary.clone(),
    overview_markdown: row.overview_markdown.clone(),
    can_create_child_page: can_update_document
      && matches!(row.entry.kind, Kind::Book | Kind::Page),
    can_update_document,
  })
}

async fn scoped_tag_rows<'a>(
  store: &SharedStore,
  catalog: &'a Catalog,
  access: &AuthorityAccess,
  key: Uuid,
  target: &Entry,
) -> Result<Vec<(Uuid, &'a EntryRow)>, ReadError> {
  let namespace = Namespace::Owner(access.owner);
  let mut tags = Vec::new();
  let mut lookups = 0;
  for (tag_key, row) in catalog.visible() {
    if row.entry.kind != Kind::Tag
      || !catalog.can_assign(&row.entry, target)
      || !permits(catalog, &access.grant, tag_key)
    {
      continue;
    }
    if lookups == TAG_LOOKUPS {
      return Err(ReadError::TOO_LARGE);
    }
    lookups += 1;
    if store
      .get(&namespace.assignment(tag_key, key))
      .await?
      .is_some()
    {
      tags.push((tag_key, row));
    }
  }
  Ok(tags)
}

pub(crate) fn unpack_body(
  bytes: &[u8],
  max_bytes: usize,
) -> Result<Document, ReadError> {
  unpack_sized(bytes, max_bytes).map(|(body, _)| body)
}

fn unpack_sized(
  bytes: &[u8],
  max_bytes: usize,
) -> Result<(Document, usize), ReadError> {
  // A valid compressed frame can be slightly larger than its source.
  if bytes.len()
    > max_bytes
      .saturating_add(max_bytes / 128)
      .saturating_add(256)
  {
    return Err(ReadError::TOO_LARGE);
  }
  let document = sousarc_ssdf::unpack(bytes, max_bytes)
    .map_err(|error| {
      if error.to_string()
        == "SSDF expanded byte limit exceeded"
      {
        ReadError::TOO_LARGE
      } else {
        error.into()
      }
    })?;
  // Check the canonical encoding without allocating a second body.
  let mut budget = EncodingBudget(Some(max_bytes));
  if let Err(error) =
    rmp_serde::encode::write_named(&mut budget, &document)
  {
    return Err(if budget.0.is_none() {
      ReadError::TOO_LARGE
    } else {
      anyhow::Error::from(error).into()
    });
  }
  let left = budget.0.ok_or(ReadError::TOO_LARGE)?;
  Ok((document, max_bytes - left))
}

struct EncodingBudget(Option<usize>);

impl io::Write for EncodingBudget {
  fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
    self.0 =
      self.0.and_then(|left| left.checked_sub(bytes.len()));
    self.0.map(|_| bytes.len()).ok_or_else(|| {
      io::Error::other("encoded SSDF byte limit exceeded")
    })
  }

  fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }
}

// The resolver charges the JSON title and saved body separately. Only the
// tuple punctuation and an absent body's null are outside that budget.
fn encode_dependency(
  mut out: JsonBuffer,
  title: String,
  stored: Option<Vec<u8>>,
  max_bytes: usize,
) -> Result<Response, ReadError> {
  let limit = max_bytes.min(out.limit - out.bytes.len());
  let body = stored
    .as_deref()
    .map(|bytes| unpack_body(bytes, limit))
    .transpose()?;
  out.bytes.clear();
  out.limit += if body.is_some() { 3 } else { 7 };
  out.encode(&(title, body))?;
  Ok(
    ([(header::CONTENT_TYPE, "application/json")], out.bytes)
      .into_response(),
  )
}

fn encode_snapshot(
  version: DocumentVersion,
  mut metadata: DocumentHeader,
  stored: Option<Vec<u8>>,
  max_bytes: usize,
) -> Result<Response, ReadError> {
  metadata.summary = metadata
    .overview_markdown
    .as_deref()
    .map(|source| sousarc_ssdf::analyze_overview(source).text);
  // Bound metadata even for a document without a body.
  let mut bytes = JsonBuffer::new(METADATA_BYTES);
  bytes.encode(&metadata)?;
  bytes.bytes.clear();
  let body = stored
    .as_deref()
    .map(|bytes| unpack_body(bytes, max_bytes))
    .transpose()?;
  // Allow JSON escapes and the envelope in addition to the named SSDF bytes.
  bytes.limit = max_bytes
    .saturating_mul(6)
    .saturating_add(METADATA_BYTES + 1024);
  bytes.encode(&DocumentSnapshot::<Document> {
    version,
    metadata,
    body,
  })?;
  Ok(
    (
      [(header::CONTENT_TYPE, "application/json")],
      bytes.bytes,
    )
      .into_response(),
  )
}

struct JsonBuffer {
  bytes: Vec<u8>,
  limit: usize,
  exceeded: bool,
}

impl JsonBuffer {
  fn new(limit: usize) -> Self {
    Self {
      bytes: Vec::new(),
      limit,
      exceeded: false,
    }
  }

  fn encode(
    &mut self,
    value: &impl serde::Serialize,
  ) -> Result<(), ReadError> {
    serde_json::to_writer(&mut *self, value).map_err(|error| {
      if self.exceeded {
        ReadError::TOO_LARGE
      } else {
        anyhow::Error::from(error).into()
      }
    })
  }
}

impl io::Write for JsonBuffer {
  fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
    if bytes.len() > self.limit.saturating_sub(self.bytes.len())
    {
      self.exceeded = true;
      return Err(io::Error::other(
        "external snapshot byte limit exceeded",
      ));
    }
    self.bytes.extend_from_slice(bytes);
    Ok(bytes.len())
  }

  fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }
}
