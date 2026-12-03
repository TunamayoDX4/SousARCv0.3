//! 作業版・保存要求の結果・検索索引・配信イベントを同じ比較付きバッチで確定する。
mod entry_move;
mod library;
mod page_move;

use crate::{
  api::{ApiError, ApiResult, Owner, msgpack, no_store},
  catalog::{
    Catalog, EntryRow, Group, Namespace, OrderRecord,
    WorkingEntry, WorkingVersion, advance, claim, decode,
    encode, parse_key,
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
use sousarc_model::{
  CreatePage, EditSnapshot, Entry, Kind, ReorderEntries,
  SaveReceipt, Scope, UpdateDocument,
};
use sousarc_ssdf::{
  Document, decode_named, pack_with_limit, unpack,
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
    .route("/pages", post(create))
    .route("/workshops/{key}/tree/reorder", post(reorder))
    .route(
      "/workshops/{key}/tree/move-entries",
      post(entry_move::move_entries),
    )
    .route(
      "/workshops/{key}/tree/move-page",
      post(page_move::move_page),
    )
    .route("/documents/{key}/edit", get(snapshot).post(update))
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
    return tokio::task::spawn_blocking(move || {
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
  let change = prepare::<CreatePage<Document>>(
    request,
    &state,
    Operation::Create,
  )
  .await?;
  msgpack(&state.save(owner, change).await?)
}

async fn update(
  Owner { key: owner, .. }: Owner,
  State(state): State<Editor>,
  Path(key): Path<String>,
  request: Request,
) -> ApiResult {
  let key = parse_key(&key).ok_or(ApiError::NOT_FOUND)?;
  let change = prepare::<UpdateDocument<Document>>(
    request,
    &state,
    move |value| Operation::Update(key, value),
  )
  .await?;
  msgpack(&state.save(owner, change).await?)
}

async fn prepare<T: DeserializeOwned + Send + 'static>(
  request: Request,
  state: &Editor,
  operation: impl FnOnce(T) -> Operation + Send + 'static,
) -> Result<Change, ApiError> {
  let bytes =
    msgpack_body(request, state.request_limit).await?;
  let limit = state.max_bytes;
  tokio::task::spawn_blocking(move || {
    let value = decode_named::<T>(&bytes)
      .map_err(|_| ApiError(StatusCode::BAD_REQUEST))?;
    operation(value).prepare(limit)
  })
  .await
  .context("join document write decoder")?
}

#[derive(Serialize)]
enum Operation {
  Create(CreatePage<Document>),
  Update(Uuid, UpdateDocument<Document>),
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
  body: Option<(Arc<Document>, Vec<u8>)>,
  tag_changes: BTreeMap<Uuid, bool>,
}

fn valid_id(id: &str) -> bool {
  (4..=32).contains(&id.len())
    && id.bytes().all(|c| {
      c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')
    })
}

impl Operation {
  fn prepare(self, limit: usize) -> Result<Change, ApiError> {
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
          BTreeMap::new(),
        )
      }
      Self::Update(key, input) => {
        let base = input
          .base_revision
          .parse::<u64>()
          .ok()
          .filter(|n| n.to_string() == input.base_revision)
          .ok_or(ApiError(StatusCode::BAD_REQUEST))?;
        if input.title.is_none()
          && input.body.is_none()
          && input.short_summary.is_none()
          && input.overview_markdown.is_none()
          && input.tag_changes.is_empty()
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
          tag_changes,
        )
      }
    };
    if request_id.trim().is_empty()
      || title.as_deref().is_some_and(|t| t.trim().is_empty())
    {
      return Err(ApiError(StatusCode::BAD_REQUEST));
    }
    let body = body
      .map(|document| -> Result<_, ApiError> {
        if sousarc_ssdf::encode(&document)?.len() > limit {
          return Err(ApiError(StatusCode::PAYLOAD_TOO_LARGE));
        }
        let packed = pack_with_limit(&document, limit)?;
        Ok((Arc::new(document), packed))
      })
      .transpose()?;
    Ok(Change {
      target,
      action,
      request_id,
      fingerprint: hash.finalize().into(),
      title,
      short_summary,
      overview_markdown,
      body,
      tag_changes,
    })
  }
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
    version.has_working_body |= self.body.is_some();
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
}

impl Editor {
  async fn save(
    &self,
    owner: Uuid,
    change: Change,
  ) -> Result<SaveReceipt, ApiError> {
    let namespace = Namespace::Owner(owner);
    // 利用者指定の文字や長さに依存しないキーで、所有者ごとに要求結果を記録する。
    let request_key = namespace.receipt(&format!(
      "{:x}",
      Sha256::digest(change.request_id.as_bytes())
    ));
    loop {
      let before =
        self.store.get(&namespace.revision()).await?;
      let global = if !change.tag_changes.is_empty() {
        self.store.get(&Namespace::Global.revision()).await?
      } else {
        None
      };
      let catalog = Catalog::load(&self.store, owner).await?;
      let target = editable(&catalog, change.target)?;
      if matches!(change.action, Action::Create { .. })
        && !matches!(target.entry.kind, Kind::Book | Kind::Page)
      {
        return Err(ApiError(StatusCode::FORBIDDEN));
      }
      if let Some(bytes) = self.store.get(&request_key).await? {
        if self.store.get(&namespace.revision()).await?
          != before
        {
          continue;
        }
        let completed: Completed = decode(&bytes)?;
        return if completed.fingerprint == change.fingerprint {
          editable(
            &catalog,
            parse_key(&completed.receipt.entry.key)
              .ok_or(ApiError::NOT_FOUND)?,
          )?;
          Ok(completed.receipt)
        } else {
          Err(ApiError(StatusCode::CONFLICT))
        };
      }

      let workshop = target
        .entry
        .workshop
        .as_deref()
        .context("editable document has no workshop")?;
      let mut batch = Batch {
        checks: vec![
          (namespace.revision(), before),
          (request_key.clone(), None),
        ],
        ..Batch::default()
      };
      let (key, working, event_type) = change.working_entry(
        &catalog, target, workshop, owner, &mut batch,
      )?;
      if !change.tag_changes.is_empty() {
        batch
          .checks
          .push((Namespace::Global.revision(), global));
        change.assign_tags(
          &catalog,
          &target.entry,
          namespace,
          &mut batch,
        )?;
      }
      let previous_row =
        matches!(change.action, Action::Update { .. })
          .then(|| target.clone());
      // The description and body have independent index keys.
      let previous_bytes =
        if previous_row.is_some() && change.body.is_some() {
          self
            .store
            .get(&catalog.body_key(namespace, key))
            .await?
        } else {
          None
        };
      let limit = self.max_bytes;
      let next_row = working.row.clone();
      let next_body =
        change.body.as_ref().map(|(doc, _)| Arc::clone(doc));
      let index_writes =
        tokio::task::spawn_blocking(move || {
          let previous_body = previous_bytes
            .as_deref()
            .map(|bytes| unpack(bytes, limit))
            .transpose()?;
          index::replacement(
            namespace,
            key,
            previous_row.as_ref(),
            previous_body.as_ref(),
            &next_row,
            next_body.as_deref(),
          )
        })
        .await
        .context("join document reindex task")??;
      batch.writes.extend(index_writes);
      if let Some((_, packed)) = &change.body {
        batch.writes.push((
          namespace.working_body(key),
          Some(packed.clone()),
        ));
      }
      let receipt = SaveReceipt {
        entry: working.row.entry.clone(),
        revision: working.version.revision.to_string(),
      };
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
      let completed = Completed {
        fingerprint: change.fingerprint,
        receipt,
      };
      batch
        .writes
        .push((request_key.clone(), Some(encode(&completed)?)));
      advance(&mut batch, namespace);
      self.hooks.enqueue(&mut batch, &event)?;
      if self.store.commit(batch).await? {
        return Ok(completed.receipt);
      }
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
      return Ok(StatusCode::NO_CONTENT.into_response());
    };
    let mut batch = Batch {
      checks: vec![(namespace.revision(), before)],
      ..Batch::default()
    };
    OrderRecord::replace(&mut batch, namespace, group, keys)?;
    advance(&mut batch, namespace);
    if state.store.commit(batch).await? {
      return Ok(StatusCode::NO_CONTENT.into_response());
    }
  }
}
