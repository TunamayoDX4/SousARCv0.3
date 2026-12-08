//! Lightweight authority projections for handle inspection and navigation.
use super::{
  AuthorityAccess, DocumentState, Generations, JsonBuffer,
  METADATA_BYTES, ReadError, canonical_key, permits,
  stable_read,
};
use crate::{
  catalog::{Catalog, EntryRow, parse_key},
  index,
};
use axum::{
  Router,
  extract::{
    Path, Query, State,
    rejection::{PathRejection, QueryRejection},
  },
  http::{StatusCode, header},
  response::{IntoResponse, Response},
  routing::get,
};
use serde::{Deserialize, Serialize};
use sousarc_model::{
  Entry, Kind,
  external::{HopRange, Hops, Relation},
};
use sousarc_store::{Batch, SharedStore};
mod cursor;
mod tags;
mod traversal;
use cursor::Cursor;
use std::collections::HashSet;
use tags::tag_relations;
use uuid::Uuid;

pub(super) fn routes() -> Router<DocumentState> {
  Router::new()
    .route("/documents/{key}/relations", get(relations))
    .route("/documents/{key}/summary", get(summary))
}

const INVALID: ReadError =
  ReadError(StatusCode::BAD_REQUEST, "invalid_request");
const STALE: ReadError =
  ReadError(StatusCode::CONFLICT, "stale_cursor");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SummaryQuery {
  include: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RelationQuery {
  relation: Relation,
  hops: Option<String>,
  include: Option<String>,
  limit: Option<usize>,
  cursor: Option<String>,
}

#[derive(Clone, Copy, Default, Serialize)]
struct Include {
  description: bool,
  snippet: bool,
}

impl Include {
  fn parse(fields: Option<&str>) -> Result<Self, ReadError> {
    let mut include = Self::default();
    if let Some(fields) = fields {
      for field in fields.split(',') {
        match field {
          "description" if !include.description => {
            include.description = true
          }
          "snippet" if !include.snippet => {
            include.snippet = true
          }
          _ => return Err(INVALID),
        }
      }
    }
    Ok(include)
  }
}

#[derive(Serialize)]
struct Description<'a> {
  format: &'static str,
  text: &'a str,
}

#[derive(Serialize)]
struct Snippet {
  r#type: &'static str,
  text: String,
}

#[derive(Serialize)]
struct Item<'a> {
  key: Uuid,
  kind: Kind,
  title: &'a str,
  #[serde(skip_serializing_if = "Option::is_none")]
  id: Option<&'a str>,
  #[serde(skip_serializing_if = "Option::is_none")]
  summary: Option<&'a str>,
  #[serde(skip_serializing_if = "Option::is_none")]
  description: Option<Description<'a>>,
  #[serde(skip_serializing_if = "Option::is_none")]
  snippet: Option<Snippet>,
}

async fn item<'a>(
  store: &SharedStore,
  owner: Uuid,
  key: Uuid,
  row: &'a EntryRow,
  include: Include,
) -> Result<Item<'a>, ReadError> {
  let description = row
    .overview_markdown
    .as_deref()
    .filter(|_| include.description)
    .map(|text| Description {
      format: "markdown",
      text,
    });
  let snippet = if include.snippet {
    index::body_lead(store, owner, row, key)
      .await?
      .filter(|s| !s.is_empty())
      .map(|text| Snippet {
        r#type: "body_lead",
        text,
      })
  } else {
    None
  };
  Ok(Item {
    key,
    kind: row.entry.kind,
    title: &row.entry.title,
    id: row.entry.id.as_deref().filter(|id| !id.is_empty()),
    summary: row.short_summary.as_deref(),
    description,
    snippet,
  })
}

#[derive(Serialize)]
struct Summary<'a> {
  #[serde(flatten)]
  item: Item<'a>,
  revision: String,
}

#[derive(Serialize)]
struct RelationPage<'a> {
  // hierarchy has a nullable parent; every other relation omits this field.
  #[serde(skip_serializing_if = "Option::is_none")]
  parent: Option<Option<Item<'a>>>,
  items: Vec<Item<'a>>,
  #[serde(skip_serializing_if = "Option::is_none")]
  next_cursor: Option<String>,
}

fn json_response(
  limit: usize,
  value: &impl Serialize,
) -> Result<Response, ReadError> {
  let mut buffer = JsonBuffer::new(limit);
  buffer.encode(value)?;
  Ok(
    (
      [(header::CONTENT_TYPE, "application/json")],
      buffer.bytes,
    )
      .into_response(),
  )
}

fn read_key(
  access: &AuthorityAccess,
  path: Result<Path<String>, PathRejection>,
) -> Result<Uuid, ReadError> {
  if !access.grant.read {
    return Err(ReadError::FORBIDDEN);
  }
  let Path(key) = path.map_err(|_| ReadError::NOT_FOUND)?;
  canonical_key(&key).ok_or(ReadError::NOT_FOUND)
}

fn authorized_row<'a>(
  catalog: &'a Catalog,
  access: &AuthorityAccess,
  key: Uuid,
) -> Result<&'a EntryRow, ReadError> {
  catalog
    .entry(key)
    .filter(|_| permits(catalog, &access.grant, key))
    .ok_or(ReadError::NOT_FOUND)
}

async fn ensure_index(
  state: &DocumentState,
  access: &AuthorityAccess,
) -> Result<(), ReadError> {
  // A cold index may require rebuilding persisted records. Recheck the grant
  // before starting this work as well as in stable_read's final guard.
  let checks = Batch {
    checks: access.grant.checks.clone(),
    ..Batch::default()
  };
  if !state
    .store
    .commit_before(checks, Some(access.grant.expires_at))
    .await?
  {
    return Err(ReadError::UNAUTHORIZED);
  }
  Ok(
    index::ensure_current(
      &state.store,
      access.owner,
      state.max_bytes,
    )
    .await?,
  )
}

async fn summary(
  access: AuthorityAccess,
  State(state): State<DocumentState>,
  path: Result<Path<String>, PathRejection>,
  query: Result<Query<SummaryQuery>, QueryRejection>,
) -> Result<Response, ReadError> {
  let key = read_key(&access, path)?;
  let include = Include::parse(
    query.map_err(|_| INVALID)?.include.as_deref(),
  )?;
  let state = &state;
  let access = &access;
  stable_read(
    state,
    access.owner,
    Some(&access.grant),
    |catalog, _| async move {
      let row = authorized_row(&catalog, access, key)?;
      if include.snippet {
        ensure_index(state, access).await?;
      }
      // Reserve space for the public handle and expiry envelope.
      json_response(
        METADATA_BYTES - 128,
        &Summary {
          revision: catalog.version(key).revision.to_string(),
          item: item(
            &state.store,
            access.owner,
            key,
            row,
            include,
          )
          .await?,
        },
      )
    },
  )
  .await
}

enum Candidates<'a> {
  Children(&'a str),
  OrderedPages(&'a [Uuid]),
  Siblings(&'a Entry),
  Documents(HashSet<Uuid>),
}

impl Candidates<'_> {
  fn ordered<'a>(
    &'a self,
    catalog: &'a Catalog,
  ) -> Box<dyn Iterator<Item = (Uuid, &'a EntryRow)> + 'a> {
    match self {
      Self::Children(parent) => {
        Box::new(catalog.visible().filter(|(_, row)| {
          row.entry.parent.as_deref() == Some(parent)
        }))
      }
      Self::OrderedPages(keys) => {
        Box::new(keys.iter().filter_map(|&key| {
          catalog.entry(key).map(|row| (key, row))
        }))
      }
      Self::Siblings(source) => {
        Box::new(catalog.visible().filter(|(_, row)| {
          row.entry.kind == source.kind
            && row.entry.parent == source.parent
            && row.entry.workshop == source.workshop
        }))
      }
      Self::Documents(keys) => Box::new(
        catalog.visible().filter(|(key, _)| keys.contains(key)),
      ),
    }
  }
}

async fn relations(
  access: AuthorityAccess,
  State(state): State<DocumentState>,
  path: Result<Path<String>, PathRejection>,
  query: Result<Query<RelationQuery>, QueryRejection>,
) -> Result<Response, ReadError> {
  let key = read_key(&access, path)?;
  let Query(query) = query.map_err(|_| INVALID)?;
  let include = Include::parse(query.include.as_deref())?;
  let range = query
    .hops
    .as_deref()
    .map(str::parse::<Hops>)
    .transpose()
    .map_err(|_| INVALID)?
    .unwrap_or_default()
    .bounds(state.max_relation_hops)
    .map_err(|_| INVALID)?;
  if query.relation == Relation::Children
    && range.max.get() != 1
  {
    return Err(INVALID);
  }
  let limit = query.limit.unwrap_or(25);
  if !(1..=100).contains(&limit) {
    return Err(INVALID);
  }
  let state = &state;
  let access = &access;
  let query = &query;
  // A generation change retries the read with a fresh catalog. Work already
  // performed by this request still counts against its traversal limit.
  let budget =
    &tokio::sync::Mutex::new(traversal::Budget::new());
  stable_read(
    state,
    access.owner,
    Some(&access.grant),
    |catalog, generations| async move {
      let source =
        &authorized_row(&catalog, access, key)?.entry;
      let cursor = Cursor::new(
        access,
        key,
        query.relation,
        include,
        limit,
        range,
        &generations,
      )?;
      let offset = cursor.offset(query.cursor.as_deref())?;

      let links = matches!(
        query.relation,
        Relation::OutgoingLinks | Relation::IncomingLinks
      );
      if links {
        ensure_index(state, access).await?;
      }
      if range.max.get() > 1 {
        let walk = traversal::Walk {
          state,
          catalog: &catalog,
          access,
        };
        let mut budget = budget.lock().await;
        let page = walk
          .select(
            key,
            query.relation,
            range,
            offset,
            limit,
            &mut budget,
          )
          .await?;
        return walk
          .project(page, query.relation, include, &cursor)
          .await;
      }
      let candidates = match query.relation {
        Relation::Hierarchy => {
          Candidates::Children(&source.key)
        }
        Relation::Children => Candidates::OrderedPages(
          source
            .workshop
            .as_deref()
            .and_then(parse_key)
            .map_or(&[], |workshop| {
              catalog.projection.children(
                workshop,
                key,
                Kind::Page,
              )
            }),
        ),
        Relation::Siblings => Candidates::Siblings(source),
        Relation::Tags
        | Relation::TagMembers
        | Relation::SharedTags => Candidates::Documents(
          tag_relations(
            &state.store,
            &catalog,
            access,
            key,
            source,
            query.relation,
          )
          .await?,
        ),
        Relation::OutgoingLinks | Relation::IncomingLinks => {
          Candidates::Documents(
            index::linked_documents(
              &state.store,
              access.owner,
              &catalog,
              &access.grant,
              key,
              query.relation == Relation::IncomingLinks,
            )
            .await?,
          )
        }
      };

      let parent = source
        .parent
        .as_deref()
        .and_then(canonical_key)
        .filter(|&parent| {
          query.relation == Relation::Hierarchy
            && permits(&catalog, &access.grant, parent)
        })
        .and_then(|key| {
          catalog.entry(key).map(|row| (key, row))
        });
      let (selected, more) = {
        let mut ordered = candidates
          .ordered(&catalog)
          .filter(|(target, _)| {
            *target != key
              && permits(&catalog, &access.grant, *target)
          })
          .skip(offset)
          .peekable();
        let selected: Vec<_> =
          ordered.by_ref().take(limit).collect();
        let more = ordered.peek().is_some();
        (selected, more)
      };
      if selected.is_empty() && offset > 0 {
        return Err(INVALID);
      }
      let next_cursor =
        more.then(|| cursor.encode(offset + selected.len()));
      if include.snippet
        && !links
        && (parent.is_some() || !selected.is_empty())
      {
        ensure_index(state, access).await?;
      }
      let parent = if let Some((key, row)) = parent {
        Some(
          item(&state.store, access.owner, key, row, include)
            .await?,
        )
      } else {
        None
      };
      let mut items = Vec::with_capacity(selected.len());
      for (key, row) in selected {
        items.push(
          item(&state.store, access.owner, key, row, include)
            .await?,
        );
      }
      json_response(
        METADATA_BYTES,
        &RelationPage {
          parent: (query.relation == Relation::Hierarchy)
            .then_some(parent),
          items,
          next_cursor,
        },
      )
    },
  )
  .await
}
