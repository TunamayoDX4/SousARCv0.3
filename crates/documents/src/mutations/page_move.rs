use super::{Editor, editable, msgpack_body};
use crate::{
  api::{ApiError, ApiResult, Owner, msgpack},
  catalog::{
    Catalog, Group, Namespace, OrderRecord, Siblings, advance,
    encode, parse_key,
  },
};
use anyhow::Context;
use axum::{
  extract::{Path, Request, State},
  http::StatusCode,
  response::IntoResponse,
};
use sousarc_model::{
  ConflictingPageId, Entry, Kind, MovePage, MovePageConflict,
  MovePageReceipt, PagePlacement, Placement, Scope,
  SuspendedTag,
};
use sousarc_ssdf::decode_named;
use sousarc_store::{Batch, SharedStore};
use std::collections::{BTreeSet, HashSet};
use uuid::Uuid;

pub(super) async fn move_page(
  Owner { key: owner, .. }: Owner,
  State(state): State<Editor>,
  Path(key): Path<String>,
  request: Request,
) -> ApiResult {
  let uuid =
    |key: &str| parse_key(key).ok_or(ApiError::NOT_FOUND);
  let workshop = uuid(&key)?;
  let bytes =
    msgpack_body(request, state.request_limit.min(4096))
      .await?;
  let input: MovePage = decode_named(&bytes)
    .map_err(|_| ApiError(StatusCode::BAD_REQUEST))?;
  let source = uuid(&input.source_key)?;
  let from = uuid(&input.source_parent_key)?;
  let to = uuid(&input.destination_parent_key)?;
  let anchor =
    match (input.placement, input.anchor_key.as_deref()) {
      (PagePlacement::Before, Some(key)) => {
        Some((uuid(key)?, Placement::Before))
      }
      (PagePlacement::After, Some(key)) => {
        Some((uuid(key)?, Placement::After))
      }
      (PagePlacement::Last, None) => None,
      _ => return Err(ApiError(StatusCode::BAD_REQUEST)),
    };
  let original_group = Group::pages(workshop, from);
  let destination_group = Group::pages(workshop, to);
  let namespace = Namespace::Owner(owner);
  loop {
    let before = state.store.get(&namespace.revision()).await?;
    let catalog = Catalog::load(&state.store, owner).await?;
    let local =
      |key, allowed: &[Kind]| -> Result<&Entry, ApiError> {
        let row = editable(&catalog, key)?;
        if row.entry.workshop.as_deref().and_then(parse_key)
          != Some(workshop)
        {
          return Err(ApiError::NOT_FOUND);
        }
        if !allowed.contains(&row.entry.kind) {
          return Err(ApiError(StatusCode::BAD_REQUEST));
        }
        Ok(&row.entry)
      };
    if !catalog.workshops.contains_key(&workshop) {
      return Err(ApiError::NOT_FOUND);
    }
    let page = local(source, &[Kind::Page])?;
    local(from, &[Kind::Book, Kind::Page])?;
    local(to, &[Kind::Book, Kind::Page])?;
    let anchor_entry = anchor
      .map(|(key, _)| local(key, &[Kind::Page]))
      .transpose()?;
    if page.parent.as_deref().and_then(parse_key) != Some(from)
    {
      return Err(ApiError(StatusCode::CONFLICT));
    }
    let view = catalog.retained();
    let original = view
      .siblings(original_group)
      .context("visible source group missing")?;
    let empty = Siblings::default();
    let destination =
      view.siblings(destination_group).unwrap_or(&empty);
    if original.revision() != input.source_revision
      || destination.revision() != input.destination_revision
    {
      return Err(ApiError(StatusCode::CONFLICT));
    }
    if anchor_entry.is_some_and(|entry| {
      entry.parent.as_deref().and_then(parse_key) != Some(to)
    }) {
      return Err(ApiError(StatusCode::BAD_REQUEST));
    }
    let subtree: HashSet<_> =
      catalog.subtree(source, true).into_iter().collect();
    if subtree.contains(&to)
      || anchor.is_some_and(|(key, _)| key == source)
    {
      return Err(ApiError(StatusCode::BAD_REQUEST));
    }

    let old_book =
      view.book(from).context("source parent has no Book")?;
    let new_book = view
      .book(to)
      .context("destination parent has no Book")?;
    let mut receipt = MovePageReceipt {
      suspended_tags: Vec::new(),
    };
    if old_book != new_book {
      let conflicts = conflicting_ids(
        &catalog,
        subtree.iter().copied(),
        new_book,
      );
      if !conflicts.is_empty() {
        return Ok(
          (
            StatusCode::CONFLICT,
            msgpack(&MovePageConflict { conflicts })?,
          )
            .into_response(),
        );
      }
      receipt.suspended_tags = suspended_tags(
        &state.store,
        namespace,
        &catalog,
        |book| (book == old_book).then_some(&subtree),
      )
      .await?;
    }

    let Some(keys) = destination.placed(source, anchor)? else {
      crate::observe::success(
        super::Logged::DocumentMove,
        super::Stage::Unchanged,
      );
      return msgpack(&receipt);
    };
    let mut batch = Batch {
      checks: vec![(namespace.revision(), before)],
      ..Batch::default()
    };
    if from != to {
      batch.writes.push((
        namespace.page_parent(source),
        Some(encode(&to)?),
      ));
      OrderRecord::replace(
        &mut batch,
        namespace,
        original_group,
        original.without(source),
      )?;
    }
    OrderRecord::replace(
      &mut batch,
      namespace,
      destination_group,
      keys,
    )?;
    advance(&mut batch, namespace);
    if state.store.commit(batch).await? {
      crate::observe::success(
        super::Logged::DocumentMove,
        super::Stage::Commit,
      );
      return msgpack(&receipt);
    }
    crate::observe::retry(super::Logged::DocumentMove);
  }
}

pub(super) fn conflicting_ids(
  catalog: &Catalog,
  pages: impl IntoIterator<Item = Uuid>,
  destination_book: Uuid,
) -> Vec<ConflictingPageId> {
  let mut ids: HashSet<_> =
    catalog.book_ids(destination_book).collect();
  let mut conflicts = BTreeSet::new();
  for key in pages {
    if let Some(id) = catalog
      .retained_entry(key)
      .and_then(|row| row.entry.id.as_deref())
      && !ids.insert(id)
    {
      conflicts.insert(id);
    }
  }
  conflicts
    .into_iter()
    .map(|id| ConflictingPageId { id: id.to_owned() })
    .collect()
}

pub(super) async fn suspended_tags<'a>(
  store: &SharedStore,
  namespace: Namespace,
  catalog: &Catalog,
  departing: impl Fn(Uuid) -> Option<&'a HashSet<Uuid>>,
) -> anyhow::Result<Vec<SuspendedTag>> {
  let mut suspended = Vec::new();
  for (tag, row) in catalog.visible() {
    if row.entry.scope != Some(Scope::Book) {
      continue;
    }
    let Some(subtree) = row
      .entry
      .parent
      .as_deref()
      .and_then(parse_key)
      .and_then(&departing)
    else {
      continue;
    };
    let prefix = namespace.assignments(tag);
    for (key, _) in store.scan(&prefix).await? {
      if let Some(page) =
        key.strip_prefix(&prefix).and_then(parse_key)
        && subtree.contains(&page)
        && catalog.entry(page).is_some()
      {
        suspended.push(SuspendedTag {
          page_key: page.to_string(),
          tag_key: tag.to_string(),
        });
      }
    }
  }
  Ok(suspended)
}
