//! 作業版・保存要求の結果・検索索引・配信イベントを同じ比較付きバッチで確定する。
mod entry_move;
mod external_edit;
pub use external_edit::external_write_router;
use external_edit::{
  NodeKeys, NodeOperation, Reservation, WriteAttempt,
};
mod library;
mod page_move;
mod portable;
pub use portable::transfer_router;

use crate::observe;
use crate::{
  api::{ApiError, ApiResult, Owner, msgpack, no_store},
  catalog::{
    Catalog, EntryRow, Group, Namespace, OrderRecord,
    WorkingEntry, WorkingVersion, advance, claim, encode,
    parse_key,
  },
  hooks::{DocumentEvent, DocumentHooks, EventType},
  index,
};
use anyhow::{Context, Result};
use axum::{
  Router,
  body::{Bytes, to_bytes},
  extract::{Path, Query, Request, State},
  http::{StatusCode, header},
  middleware,
  response::IntoResponse,
  routing::{get, post},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use sousarc_logging::{Operation as Logged, Outcome, Stage};
use sousarc_model::external::{DocumentLink, ExternalAccess};
use sousarc_model::{
  CreatePage, EditSnapshot, Entry, Kind, ReorderEntries,
  SaveReceipt, Scope, UpdateDocument,
};
use sousarc_ssdf::{
  Document, WriteDocument, decode_named, pack_with_limit,
  unpack,
};
use sousarc_store::{Batch, SharedStore};
use std::{collections::BTreeMap, sync::Arc};
use uuid::Uuid;

#[derive(Clone)]
struct Editor {
  store: SharedStore,
  max_bytes: usize,
  request_limit: usize,
  hooks: DocumentHooks,
}

/// 権威側はこのルートにセッション認証と同一Originの書き込み検証を適用する。
pub fn editor_router(
  store: SharedStore,
  max_bytes: usize,
  request_limit: usize,
  hooks: DocumentHooks,
) -> Router {
  Router::new()
    .route("/library/command", post(library::command))
    .route(
      "/pages",
      post(create).layer(middleware::from_fn_with_state(
        Logged::DocumentWrite,
        observe::mutation,
      )),
    )
    .route(
      "/documents/{key}/edit-receipt",
      get(edit_receipt).layer(middleware::from_fn_with_state(
        observe::Read(Logged::DocumentRead, Stage::Lookup),
        observe::read,
      )),
    )
    .route(
      "/workshops/{key}/tree/reorder",
      post(reorder).layer(middleware::from_fn_with_state(
        Logged::DocumentMove,
        observe::mutation,
      )),
    )
    .route(
      "/workshops/{key}/tree/move-entries",
      post(entry_move::move_entries).layer(
        middleware::from_fn_with_state(
          Logged::DocumentMove,
          observe::mutation,
        ),
      ),
    )
    .route(
      "/workshops/{key}/tree/move-page",
      post(page_move::move_page).layer(
        middleware::from_fn_with_state(
          Logged::DocumentMove,
          observe::mutation,
        ),
      ),
    )
    .route(
      "/documents/{key}/edit",
      get(snapshot)
        .layer(middleware::from_fn_with_state(
          observe::Read(Logged::DocumentRead, Stage::Read),
          observe::read,
        ))
        .merge(post(update).layer(
          middleware::from_fn_with_state(
            Logged::DocumentWrite,
            observe::mutation,
          ),
        )),
    )
    .layer(middleware::map_response(no_store))
    .with_state(Editor {
      store,
      max_bytes,
      request_limit,
      hooks,
    })
}

#[derive(Default, Deserialize)]
struct SnapshotQuery {
  #[serde(default)]
  include_tags: bool,
}

async fn snapshot(
  Owner { key: owner, .. }: Owner,
  State(state): State<Editor>,
  Path(key): Path<String>,
  Query(query): Query<SnapshotQuery>,
) -> ApiResult {
  let key = parse_key(&key).ok_or(ApiError::NOT_FOUND)?;
  let namespace = Namespace::Owner(owner);
  loop {
    let before = state.store.get(&namespace.revision()).await?;
    let global = if query.include_tags {
      state.store.get(&Namespace::Global.revision()).await?
    } else {
      None
    };
    let catalog = Catalog::load(&state.store, owner).await?;
    let row = editable(&catalog, key)?;
    let stored = state
      .store
      .get(&catalog.body_key(namespace, key))
      .await?;
    let tags = if query.include_tags {
      Some(
        catalog
          .assigned_tags(&state.store, owner, key, &row.entry)
          .await?,
      )
    } else {
      None
    };
    if state.store.get(&namespace.revision()).await? != before {
      continue;
    }
    if query.include_tags
      && state.store.get(&Namespace::Global.revision()).await?
        != global
    {
      continue;
    }
    let row = row.clone();
    let revision = catalog.version(key).revision.to_string();
    let limit = state.max_bytes;
    return crate::observe::spawn_blocking(move || {
      let body = stored
        .as_deref()
        .map(|value| unpack(value, limit))
        .transpose()?;
      msgpack(&EditSnapshot {
        entry: row.entry,
        short_summary: row.short_summary,
        overview_markdown: row.overview_markdown,
        body,
        revision,
        tags,
      })
    })
    .await
    .context("join editor snapshot task")?;
  }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum ReceiptMode {
  Create,
  Update,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReceiptQuery {
  mode: ReceiptMode,
  request_id: String,
}

/// A previous browser may have lost a response just before the SSDF cutover.
/// Resolve the original receipt without accepting a legacy body or writing
/// anything. Only an explicit 204 permits starting a new save attempt.
async fn edit_receipt(
  Owner { key: owner, .. }: Owner,
  State(state): State<Editor>,
  Path(key): Path<String>,
  Query(query): Query<ReceiptQuery>,
) -> ApiResult {
  let target = parse_key(&key).ok_or(ApiError::NOT_FOUND)?;
  if query.request_id.trim().is_empty() {
    return Err(ApiError(StatusCode::BAD_REQUEST));
  }
  loop {
    let mut attempt = WriteAttempt::load(
      &state,
      owner,
      None,
      target,
      &BTreeMap::new(),
      &query.request_id,
    )
    .await?;
    editable(&attempt.catalog, target)?;
    let result = match attempt.completed.take() {
      None => StatusCode::NO_CONTENT.into_response(),
      Some(completed) => {
        let entry = &completed.receipt.entry;
        let valid = match query.mode {
          ReceiptMode::Create => {
            entry.kind == Kind::Page
              && entry.parent.as_deref().and_then(parse_key)
                == Some(target)
          }
          ReceiptMode::Update => {
            parse_key(&entry.key) == Some(target)
          }
        };
        if !valid || completed.reservation.is_some() {
          return Err(ApiError(StatusCode::CONFLICT));
        }
        editable(
          &attempt.catalog,
          parse_key(&entry.key).ok_or(ApiError::NOT_FOUND)?,
        )?;
        msgpack(&completed.receipt)?
      }
    };
    if attempt.commit(&state.store).await? {
      return Ok(result);
    }
  }
}

fn editable(
  catalog: &Catalog,
  key: Uuid,
) -> Result<&EntryRow, ApiError> {
  let row = catalog.entry(key).ok_or(ApiError::NOT_FOUND)?;
  if row.entry.scope == Some(Scope::Global) {
    return Err(ApiError(StatusCode::FORBIDDEN));
  }
  Ok(row)
}

async fn create(
  Owner { key: owner, .. }: Owner,
  State(state): State<Editor>,
  request: Request,
) -> ApiResult {
  let change = prepare::<CreatePage<WriteDocument>>(
    request,
    &state,
    Operation::Create,
  )
  .await?;
  msgpack(&state.save(owner, change, None).await?.receipt)
}

async fn update(
  Owner { key: owner, .. }: Owner,
  State(state): State<Editor>,
  Path(key): Path<String>,
  request: Request,
) -> ApiResult {
  let key = parse_key(&key).ok_or(ApiError::NOT_FOUND)?;
  let change = prepare::<UpdateDocument<WriteDocument>>(
    request,
    &state,
    move |value| Operation::Update(key, value),
  )
  .await?;
  msgpack(&state.save(owner, change, None).await?.receipt)
}

async fn prepare<T: DeserializeOwned + Send + 'static>(
  request: Request,
  state: &Editor,
  operation: impl FnOnce(T) -> Operation + Send + 'static,
) -> Result<Change, ApiError> {
  let bytes =
    msgpack_body(request, state.request_limit).await?;
  crate::observe::spawn_blocking(move || {
    let value = decode_named::<T>(&bytes)
      .map_err(|_| ApiError(StatusCode::BAD_REQUEST))?;
    operation(value).prepare()
  })
  .await
  .context("join document write decoder")?
}

#[derive(Serialize)]
enum Operation {
  Create(CreatePage<WriteDocument>),
  Update(Uuid, UpdateDocument<WriteDocument>),
}

enum Action {
  Create { id: Option<String> },
  Update { base: u64 },
}

struct Change {
  target: Uuid,
  action: Action,
  request_id: String,
  fingerprint: [u8; 32],
  title: Option<String>,
  short_summary: Option<String>,
  overview_markdown: Option<String>,
  body: Option<WriteDocument>,
  links: Option<Vec<DocumentLink>>,
  operations: Vec<NodeOperation>,
  tag_changes: BTreeMap<Uuid, bool>,
}

fn valid_id(id: &str) -> bool {
  (4..=32).contains(&id.len())
    && id.bytes().all(|c| {
      c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')
    })
}

fn base_revision(text: &str) -> Result<u64, ApiError> {
  text
    .parse::<u64>()
    .ok()
    .filter(|n| n.to_string() == text)
    .ok_or(ApiError(StatusCode::BAD_REQUEST))
}

impl Operation {
  fn prepare(self) -> Result<Change, ApiError> {
    // 名前付きDTOに戻してからハッシュし、フィールド順や整数の表記の違いを取り除く。
    let mut hash = Sha256::new();
    rmp_serde::encode::write_named(&mut hash, &self)
      .context("hash document mutation")?;
    let (
      target,
      action,
      request_id,
      title,
      short_summary,
      overview_markdown,
      body,
      links,
      tag_changes,
    ) = match self {
      Self::Create(input) => {
        let parent = parse_key(&input.parent_key)
          .ok_or(ApiError::NOT_FOUND)?;
        if input.id.as_deref().is_some_and(|id| !valid_id(id)) {
          return Err(ApiError(StatusCode::BAD_REQUEST));
        }
        (
          parent,
          Action::Create { id: input.id },
          input.request_id,
          Some(input.title),
          input.short_summary,
          input.overview_markdown,
          Some(input.body),
          None,
          BTreeMap::new(),
        )
      }
      Self::Update(key, input) => {
        let base = base_revision(&input.base_revision)?;
        if input.title.is_none()
          && input.body.is_none()
          && input.short_summary.is_none()
          && input.overview_markdown.is_none()
          && input.links.is_none()
          && input.tag_changes.is_empty()
        {
          return Err(ApiError(StatusCode::BAD_REQUEST));
        }
        if input.links.is_some()
          && input
            .body
            .as_ref()
            .is_some_and(WriteDocument::has_explicit_links)
        {
          return Err(ApiError(StatusCode::BAD_REQUEST));
        }
        let mut tag_changes = BTreeMap::new();
        for (text, assigned) in input.tag_changes {
          let key = parse_key(&text)
            .ok_or(ApiError(StatusCode::BAD_REQUEST))?;
          // Reject aliases of the same UUID rather than applying conflicting
          // desired states in map iteration order.
          if tag_changes.insert(key, assigned).is_some() {
            return Err(ApiError(StatusCode::BAD_REQUEST));
          }
        }
        (
          key,
          Action::Update { base },
          input.request_id,
          input.title,
          input.short_summary,
          input.overview_markdown,
          input.body,
          input.links,
          tag_changes,
        )
      }
    };
    if request_id.trim().is_empty()
      || title.as_deref().is_some_and(|t| t.trim().is_empty())
    {
      return Err(ApiError(StatusCode::BAD_REQUEST));
    }
    Ok(Change {
      target,
      action,
      request_id,
      fingerprint: hash.finalize().into(),
      operations: Vec::new(),
      title,
      short_summary,
      overview_markdown,
      body,
      links,
      tag_changes,
    })
  }
}

struct PreparedBody {
  document: Document,
  packed: Vec<u8>,
  input_version: u8,
}

impl PreparedBody {
  fn new(
    document: Document,
    limit: usize,
  ) -> Result<Self, ApiError> {
    let input_version = document.schema_version();
    let document = document.into_current();
    if sousarc_ssdf::encode(&document)?.len() > limit {
      return Err(ApiError(StatusCode::PAYLOAD_TOO_LARGE));
    }
    let packed = pack_with_limit(&document, limit)?;
    Ok(Self {
      document,
      packed,
      input_version,
    })
  }
}

// Omission inherits each list independently. An explicit [] clears it.
fn patch_body(
  replacement: Option<Arc<PreparedBody>>,
  previous: Option<&Document>,
  links: Option<Vec<DocumentLink>>,
  inherit_links: bool,
  inherit_exports: bool,
  title: &str,
  limit: usize,
) -> Result<Option<Arc<PreparedBody>>, ApiError> {
  // Compare the submitted version before v9 promotion, after replay checks.
  if let (Some(input), Some(saved)) = (&replacement, previous)
    && input.input_version < saved.schema_version()
  {
    return Err(ApiError(StatusCode::BAD_REQUEST));
  }
  let links = links.or_else(|| {
    let saved = previous?.explicit_links();
    (inherit_links && !saved.is_empty()).then(|| saved.to_vec())
  });
  let exports = previous
    .filter(|_| inherit_exports)
    .map(Document::exports)
    .filter(|items| !items.is_empty());
  if links.is_none() && exports.is_none() {
    return Ok(replacement);
  }
  let mut document = match replacement
    .as_ref()
    .map(|body| &body.document)
    .or(previous)
  {
    Some(body) => body.clone(),
    None if links.as_ref().is_none_or(Vec::is_empty) => {
      return Ok(None);
    }
    None => Document::empty_with_title(title)?,
  };
  if let Some(links) = links {
    document
      .set_explicit_links(links)
      .map_err(|_| ApiError(StatusCode::BAD_REQUEST))?;
  }
  if let Some(exports) = exports {
    // The replacement may have deleted or split an exported range.
    document
      .set_exports(exports.to_vec())
      .map_err(|_| ApiError(StatusCode::BAD_REQUEST))?;
  }
  Ok(Some(Arc::new(PreparedBody::new(document, limit)?)))
}

impl Change {
  fn assign_tags(
    &self,
    catalog: &Catalog,
    target: &Entry,
    namespace: Namespace,
    batch: &mut Batch,
  ) -> Result<(), ApiError> {
    if !self.tag_changes.is_empty()
      && !matches!(target.kind, Kind::Book | Kind::Page)
    {
      return Err(ApiError(StatusCode::FORBIDDEN));
    }
    for (&key, &assigned) in &self.tag_changes {
      let tag =
        catalog.entry(key).ok_or(ApiError::NOT_FOUND)?;
      if tag.entry.kind != Kind::Tag
        || !catalog.can_assign(&tag.entry, target)
      {
        return Err(ApiError(StatusCode::BAD_REQUEST));
      }
      // Only explicit, currently applicable changes touch assignment edges.
      // Inactive definitions and out-of-scope memberships remain dormant.
      batch.writes.push((
        namespace.assignment(key, self.target),
        assigned.then(Vec::new),
      ));
    }
    Ok(())
  }

  fn working_entry(
    &self,
    catalog: &Catalog,
    target: &EntryRow,
    workshop: &str,
    owner: Uuid,
    batch: &mut Batch,
  ) -> Result<(Uuid, WorkingEntry, EventType), ApiError> {
    let (key, mut row, mut version, event_type) = match &self
      .action
    {
      Action::Create { id } => {
        if id.as_deref().is_some_and(|id| {
          catalog.has_book_id(self.target, id)
        }) {
          return Err(ApiError(StatusCode::CONFLICT));
        }
        let key = Uuid::now_v7();
        batch.checks.push((claim(key), None));
        batch
          .writes
          .push((claim(key), Some(owner.as_bytes().to_vec())));
        let row = EntryRow {
          entry: Entry {
            key: key.to_string(),
            kind: Kind::Page,
            id: id.clone(),
            title: self
              .title
              .clone()
              .context("create Page requires a title")?,
            parent: Some(target.entry.key.clone()),
            workshop: Some(workshop.to_owned()),
            scope: None,
          },
          order: catalog.next_order(workshop)?,
          short_summary: None,
          overview_markdown: None,
        };
        (
          key,
          row,
          WorkingVersion::default(),
          EventType::PageCreated,
        )
      }
      Action::Update { base } => {
        let version = catalog.version(self.target);
        if version.revision != *base {
          return Err(ApiError(StatusCode::CONFLICT));
        }
        let mut row = target.clone();
        if let Some(title) = &self.title {
          row.entry.title.clone_from(title);
        }
        (self.target, row, version, EventType::DocumentUpdated)
      }
    };
    row.update_descriptions(
      self.short_summary.as_deref(),
      self.overview_markdown.as_deref(),
    )?;
    version.revision = version
      .revision
      .checked_add(1)
      .context("document version exhausted")?;
    Ok((key, WorkingEntry { row, version }, event_type))
  }
}

impl EntryRow {
  fn update_descriptions(
    &mut self,
    short_summary: Option<&str>,
    overview_markdown: Option<&str>,
  ) -> Result<(), ApiError> {
    if let Some(text) = short_summary
      && self.short_summary.as_deref() != Some(text)
    {
      if text.contains([
        '\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}',
        '\u{2029}',
      ]) || sousarc_ssdf::summary_units(text) > 80
      {
        return Err(ApiError(StatusCode::BAD_REQUEST));
      }
      self.short_summary =
        (!text.is_empty()).then(|| text.to_owned());
    }
    if let Some(source) = overview_markdown
      && self.overview_markdown.as_deref() != Some(source)
    {
      let overview = sousarc_ssdf::try_analyze_overview(source)
        .map_err(|_| ApiError(StatusCode::PAYLOAD_TOO_LARGE))?;
      if overview.units > 600 {
        return Err(ApiError(StatusCode::BAD_REQUEST));
      }
      self.overview_markdown =
        (!source.is_empty()).then(|| source.to_owned());
    }
    Ok(())
  }
}

#[derive(Serialize, Deserialize)]
struct Completed {
  fingerprint: [u8; 32],
  receipt: SaveReceipt,
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  node_keys: NodeKeys,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  reservation: Option<Reservation>,
}

impl Editor {
  async fn save(
    &self,
    owner: Uuid,
    mut change: Change,
    access: Option<&ExternalAccess>,
  ) -> Result<Completed, ApiError> {
    let namespace = Namespace::Owner(owner);
    let inherit_links = change
      .body
      .as_ref()
      .is_some_and(|b| !b.has_explicit_links());
    let inherit_exports =
      change.body.as_ref().is_some_and(|b| !b.has_exports());
    let mut replacement = None;
    loop {
      let mut attempt = WriteAttempt::load(
        self,
        owner,
        access,
        change.target,
        &change.tag_changes,
        &change.request_id,
      )
      .await?;
      let catalog = &attempt.catalog;
      let target = editable(catalog, change.target)?;
      if matches!(change.action, Action::Create { .. })
        && !matches!(target.entry.kind, Kind::Book | Kind::Page)
      {
        return Err(ApiError(StatusCode::FORBIDDEN));
      }
      if let Some(completed) = attempt.completed.take() {
        let replay = completed
          .matches(change.fingerprint)
          .and_then(|completed| {
            let key = parse_key(&completed.receipt.entry.key)
              .ok_or(ApiError::NOT_FOUND)?;
            external_edit::require_scope(catalog, access, key)?;
            editable(catalog, key)?;
            Ok(completed)
          });
        // A receipt can be newer than the catalog. Check the
        // revisions before returning any replay result.
        if attempt.commit(&self.store).await? {
          if replay.is_ok() {
            if access.is_some() {
              observe::access(Outcome::Success).await;
            }
            observe::success(
              Logged::DocumentReplay,
              Stage::Reused,
            );
          }
          return replay;
        }
        observe::retry(Logged::DocumentWrite);
        continue;
      }

      // Prepare a new write only after ruling out a replay.
      if let Some(original) = change.body.take() {
        let limit = self.max_bytes;
        replacement = Some(
          crate::observe::spawn_blocking(move || {
            let document =
              original.into_document().map_err(|_| {
                ApiError(StatusCode::PAYLOAD_TOO_LARGE)
              })?;
            PreparedBody::new(document, limit).map(Arc::new)
          })
          .await
          .context("join SSDF write preparation")??,
        );
      }

      let workshop = target
        .entry
        .workshop
        .as_deref()
        .context("editable document has no workshop")?;
      let batch = &mut attempt.batch;
      let (key, mut working, event_type) = change
        .working_entry(
          catalog, target, workshop, owner, batch,
        )?;
      if !change.tag_changes.is_empty() {
        change.assign_tags(
          catalog,
          &target.entry,
          namespace,
          batch,
        )?;
      }
      let previous_row =
        matches!(change.action, Action::Update { .. })
          .then(|| target.clone());
      // Body and explicit-link index rows have their own keys. A header-only
      // change can replace the header rows without decoding the stored SSDF.
      let edits_body = replacement.is_some()
        || change.links.is_some()
        || !change.operations.is_empty();
      let previous_bytes =
        if previous_row.is_some() && edits_body {
          self
            .store
            .get(&catalog.body_key(namespace, key))
            .await?
        } else {
          None
        };
      if self.store.get(&namespace.revision()).await?
        != attempt.owner_revision
      {
        continue;
      }

      let limit = self.max_bytes;
      let next_row = working.row.clone();
      let supplied = replacement.clone();
      let links = change.links.clone();
      let operations = change.operations.clone();
      let (body, node_keys, index_writes, new_images) =
        crate::observe::spawn_blocking(
          move || -> Result<_, ApiError> {
            let previous = previous_bytes
              .as_deref()
              .map(|bytes| unpack(bytes, limit))
              .transpose()?;
            let (body, node_keys) = if operations.is_empty() {
              (
                patch_body(
                  supplied,
                  previous.as_ref(),
                  links,
                  inherit_links,
                  inherit_exports,
                  &next_row.entry.title,
                  limit,
                )?,
                NodeKeys::new(),
              )
            } else {
              let (document, keys) = external_edit::edit_body(
                previous.as_ref().ok_or(ApiError::NOT_FOUND)?,
                key,
                operations,
              )?;
              (
                Some(Arc::new(PreparedBody::new(
                  document, limit,
                )?)),
                keys,
              )
            };
            let next = body
              .as_ref()
              .map(|body| &body.document)
              .or(previous.as_ref());
            let writes = index::replacement(
              namespace,
              key,
              previous_row.as_ref(),
              previous.as_ref(),
              &next_row,
              next,
            )?;
            let mut new_images = body
              .as_ref()
              .map(|body| body.document.image_keys())
              .unwrap_or_default();
            if !new_images.is_empty()
              && let Some(previous) = previous.as_ref()
            {
              let existing = previous.image_keys();
              new_images.retain(|key| !existing.contains(key));
            }
            Ok((body, node_keys, writes, new_images))
          },
        )
        .await
        .context("join document mutation and reindex task")??;

      // Only the owner's browser session may introduce an image.
      // Check the live record in the commit batch to serialize with
      // deletion. Existing images may already have been removed.
      if !new_images.is_empty() {
        if access.is_some() {
          return Err(ApiError(StatusCode::FORBIDDEN));
        }
        if !sousarc_images::check_references(
          &self.store,
          owner,
          &new_images,
          batch,
        )
        .await?
        {
          if self.store.get(&namespace.revision()).await?
            != attempt.owner_revision
          {
            continue;
          }
          return Err(ApiError::NOT_FOUND);
        }
      }

      if !node_keys.is_empty()
        && let Err(error) = external_edit::consume(
          &self.store,
          namespace,
          access
            .context("node edit requires external access")?,
          key,
          &node_keys,
          batch,
          &mut attempt.deadline,
        )
        .await
      {
        // A concurrent identical request can consume the reservation after
        // we read the receipt. Reload its committed result in that case.
        if self.store.get(&namespace.revision()).await?
          != attempt.owner_revision
        {
          continue;
        }
        return Err(error);
      }
      let mut completed = Completed {
        fingerprint: change.fingerprint,
        receipt: SaveReceipt {
          entry: working.row.entry.clone(),
          revision: working.version.revision.to_string(),
        },
        node_keys,
        reservation: None,
      };
      if let Some(access) = access {
        external_edit::check_receipt(
          &mut completed,
          &change,
          access,
          self.request_limit,
        )?;
      }
      batch.writes.extend(index_writes);
      if let Some(body) = body {
        working.version.has_working_body = true;
        batch.writes.push((
          namespace.working_body(key),
          Some(
            Arc::try_unwrap(body)
              .map(|body| body.packed)
              .unwrap_or_else(|body| body.packed.clone()),
          ),
        ));
      }
      let event = DocumentEvent {
        event_id: Uuid::now_v7().to_string(),
        request_id: change.request_id.clone(),
        owner: owner.to_string(),
        workshop: workshop.to_owned(),
        document: key.to_string(),
        parent: working.row.entry.parent.clone(),
        kind: working.row.entry.kind,
        revision: working.version.revision,
        event_type,
      };
      batch.writes.push((
        namespace.working_entry(key),
        Some(encode(&working)?),
      ));
      batch.writes.push((
        attempt.request_key.clone(),
        Some(encode(&completed)?),
      ));
      advance(batch, namespace);
      self.hooks.enqueue(batch, &event)?;
      if attempt.commit(&self.store).await? {
        observe::success(Logged::DocumentWrite, Stage::Commit);
        if access.is_some() {
          observe::access(Outcome::Success).await;
        }
        return Ok(completed);
      }
      observe::retry(Logged::DocumentWrite);
    }
  }
}

async fn msgpack_body(
  request: Request,
  limit: usize,
) -> Result<Bytes, ApiError> {
  let mut media =
    request.headers().get_all(header::CONTENT_TYPE).iter();
  if !media.next().is_some_and(|value| {
    value
      .as_bytes()
      .eq_ignore_ascii_case(b"application/msgpack")
  }) || media.next().is_some()
  {
    return Err(ApiError(StatusCode::UNSUPPORTED_MEDIA_TYPE));
  }
  to_bytes(request.into_body(), limit)
    .await
    .map_err(|_| ApiError(StatusCode::PAYLOAD_TOO_LARGE))
}

async fn reorder(
  Owner { key: owner, .. }: Owner,
  State(state): State<Editor>,
  Path(key): Path<String>,
  request: Request,
) -> ApiResult {
  let workshop = parse_key(&key).ok_or(ApiError::NOT_FOUND)?;
  // 並べ替えの要求に本文は含まれない。
  let bytes =
    msgpack_body(request, state.request_limit.min(4096))
      .await?;
  let input: ReorderEntries = decode_named(&bytes)
    .map_err(|_| ApiError(StatusCode::BAD_REQUEST))?;
  let source =
    parse_key(&input.source_key).ok_or(ApiError::NOT_FOUND)?;
  let anchor =
    parse_key(&input.anchor_key).ok_or(ApiError::NOT_FOUND)?;
  let namespace = Namespace::Owner(owner);
  loop {
    // 作成や別グループの並べ替えと競合したら、最新の兄弟を読み直して版を再確認する。
    let before = state.store.get(&namespace.revision()).await?;
    let catalog = Catalog::load(&state.store, owner).await?;
    if !catalog.workshops.contains_key(&workshop) {
      return Err(ApiError::NOT_FOUND);
    }
    let group_of = |key| -> Result<Group, ApiError> {
      let row = editable(&catalog, key)?;
      Group::of(&row.entry)
        .filter(|group| group.workshop == workshop)
        .ok_or(ApiError::NOT_FOUND)
    };
    let group = group_of(source)?;
    if group != group_of(anchor)? {
      return Err(ApiError(StatusCode::BAD_REQUEST));
    }
    let siblings = catalog
      .retained()
      .siblings(group)
      .context("visible group missing")?;
    if input.base_revision != siblings.revision() {
      return Err(ApiError(StatusCode::CONFLICT));
    }
    let Some(keys) = siblings
      .placed(source, Some((anchor, input.placement)))?
    else {
      observe::success(Logged::DocumentMove, Stage::Unchanged);
      return Ok(StatusCode::NO_CONTENT.into_response());
    };
    let mut batch = Batch {
      checks: vec![(namespace.revision(), before)],
      ..Batch::default()
    };
    OrderRecord::replace(&mut batch, namespace, group, keys)?;
    advance(&mut batch, namespace);
    if state.store.commit(batch).await? {
      observe::success(Logged::DocumentMove, Stage::Commit);
      return Ok(StatusCode::NO_CONTENT.into_response());
    }
    observe::retry(Logged::DocumentMove);
  }
}
