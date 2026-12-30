use super::{
  ApiError, ApiResult, DocumentState, Owner, msgpack,
  tag_members,
};
use crate::catalog::{
  Catalog, EntryRow, Group, Namespace, Siblings, parse_key,
};
use anyhow::{Context, Result};
use axum::{
  extract::{Path, Query, State},
  http::StatusCode,
};
use serde::Deserialize;
use sousarc_model::{
  CollectionItem, CollectionResponse, Entry, Kind,
};
use sousarc_store::SharedStore;
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CollectionQuery {
  include: Option<String>,
}

#[derive(Default)]
struct Include {
  overview: bool,
  snippet: bool,
}

impl Include {
  fn parse(fields: Option<&str>) -> Result<Self, ApiError> {
    let mut include = Self::default();
    if let Some(fields) = fields {
      for field in fields.split(',') {
        match field {
          "overview" if !include.overview => {
            include.overview = true
          }
          "snippet" if !include.snippet => {
            include.snippet = true
          }
          _ => return Err(ApiError(StatusCode::BAD_REQUEST)),
        }
      }
    }
    Ok(include)
  }
}

pub(super) async fn read(
  Owner { key: owner, .. }: Owner,
  State(state): State<DocumentState>,
  Path(key): Path<String>,
  Query(query): Query<CollectionQuery>,
) -> ApiResult {
  let include = Include::parse(query.include.as_deref())?;
  let key = parse_key(&key).ok_or(ApiError::NOT_FOUND)?;
  let catalog = Catalog::load(&state.store, owner).await?;
  let parent =
    &catalog.entry(key).ok_or(ApiError::NOT_FOUND)?.entry;
  let (members, order_revision, tag_order_revision) =
    match parent.kind {
      Kind::Book | Kind::Page => {
        let workshop = parent
          .workshop
          .as_deref()
          .and_then(parse_key)
          .ok_or(ApiError::NOT_FOUND)?;
        let pages = catalog
          .projection
          .siblings(Group::pages(workshop, key));
        let local_tags = if parent.kind == Kind::Book {
          catalog
            .projection
            .siblings(Group::tags(workshop, Some(key)))
        } else {
          None
        };
        let members = pages
          .into_iter()
          .chain(local_tags)
          .flat_map(|group| &group.keys)
          .filter_map(|&key| {
            catalog.entry(key).map(|row| (key, row))
          })
          .collect();
        (
          members,
          Some(
            pages.map_or("0", Siblings::revision).to_owned(),
          ),
          local_tags.map(|group| group.revision().to_owned()),
        )
      }
      Kind::Tag => (
        tag_members(&state.store, owner, &catalog, key, parent)
          .await?,
        None,
        None,
      ),
    };

  let mut tags =
    assigned_tags(&state.store, owner, &catalog, &members)
      .await?;
  let mut items = Vec::with_capacity(members.len());
  for (key, row) in members {
    let snippet = if include.snippet {
      read_snippet(
        &state,
        catalog.body_key(row.namespace(owner), key),
        &row.entry.title,
      )
      .await?
    } else {
      None
    };
    items.push(CollectionItem {
      entry: row.entry.clone(),
      path: title_path(&catalog, &row.entry),
      tags: tags.remove(&key).unwrap_or_default(),
      short_summary: row.short_summary.clone(),
      overview_markdown: row
        .overview_markdown
        .as_ref()
        .filter(|_| include.overview)
        .cloned(),
      snippet,
    });
  }
  msgpack(&CollectionResponse {
    items,
    order_revision,
    tag_order_revision,
  })
}

fn title_path(catalog: &Catalog, entry: &Entry) -> String {
  let mut parts = vec![entry.title.as_str()];
  let mut parent = entry.parent.as_deref().and_then(parse_key);
  while let Some(row) =
    parent.and_then(|key| catalog.entry(key))
  {
    parts.push(&row.entry.title);
    parent = row.entry.parent.as_deref().and_then(parse_key);
  }
  if let Some(workshop) = entry
    .workshop
    .as_deref()
    .and_then(parse_key)
    .and_then(|key| catalog.workshops.get(&key))
  {
    parts.push(&workshop.title);
  }
  parts.reverse();
  parts.join(" / ")
}

async fn assigned_tags(
  store: &SharedStore,
  owner: Uuid,
  catalog: &Catalog,
  members: &[(Uuid, &EntryRow)],
) -> Result<HashMap<Uuid, Vec<Entry>>> {
  let mut tags = HashMap::<_, Vec<&EntryRow>>::new();
  if members.is_empty() {
    return Ok(HashMap::new());
  }
  let targets: HashMap<_, _> =
    members.iter().copied().collect();
  let prefix = Namespace::Owner(owner).assignment_prefix();
  for (assignment, _) in store.scan(&prefix).await? {
    let Some((tag, target)) = assignment
      .strip_prefix(&prefix)
      .and_then(|relative| relative.split_once('/'))
    else {
      continue;
    };
    if let Some(key) = parse_key(target)
      && let Some(target_row) = targets.get(&key)
      && target == target_row.entry.key
      && let Some(tag_row) =
        parse_key(tag).and_then(|key| catalog.entry(key))
      && tag == tag_row.entry.key
      && tag_row.entry.kind == Kind::Tag
      && catalog.can_assign(&tag_row.entry, &target_row.entry)
    {
      tags.entry(key).or_default().push(tag_row);
    }
  }
  Ok(
    tags
      .into_iter()
      .map(|(key, mut rows)| {
        rows.sort_by_key(|row| row.sort_key());
        (
          key,
          rows
            .into_iter()
            .map(|row| row.entry.clone())
            .collect(),
        )
      })
      .collect(),
  )
}

async fn read_snippet(
  state: &DocumentState,
  body_key: String,
  title: &str,
) -> Result<Option<String>> {
  let Some(body) = state.store.get(&body_key).await? else {
    return Ok(None);
  };
  let limit = state.max_bytes;
  let title = title.to_owned();
  crate::observe::spawn_blocking(move || {
    Ok(
      sousarc_ssdf::unpack(&body, limit)?
        .collection_snippet(&title),
    )
  })
  .await
  .context("join SSDF snippet task")?
}
