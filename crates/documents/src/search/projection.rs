use super::{BrowseSelection, Selection};
use crate::{
  api::{ApiError, DocumentState},
  catalog::{Catalog, EntryRow, Namespace, parse_key},
};
use anyhow::{Context, Result};
use sousarc_model::{Kind, Scope};
use sousarc_search::{Fragment, SearchDocument};
use std::{
  collections::{BTreeSet, HashMap, HashSet},
  io::{self, Write},
  iter::from_fn,
  sync::Arc,
};
use uuid::Uuid;

// Bound both source processing and the searchable corpus. A compressed
// document can expand substantially and a short code line is a fragment.
const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_BODY_BYTES: usize = 1024 * 1024;
const MAX_DOCUMENTS: usize = 2048;
const MAX_FRAGMENTS: usize = 16_384;

pub(super) fn search_bytes(state: &DocumentState) -> usize {
  state.max_bytes.min(MAX_BYTES)
}

pub(super) fn rows(
  catalog: &Catalog,
  selection: Selection,
) -> impl Iterator<Item = (Uuid, &EntryRow)> {
  catalog.visible().filter(move |&(key, row)| {
    permits(catalog, selection, key, row)
  })
}

fn permits(
  catalog: &Catalog,
  selection: Selection,
  key: Uuid,
  row: &EntryRow,
) -> bool {
  if selection.grant.is_some_and(|grant| {
    !grant.permits(catalog, key, &row.entry)
  }) {
    return false;
  }
  if let Some(book) = selection.book {
    return catalog.containing_book(key, &row.entry)
      == Some(book);
  }
  selection.workshop.is_none_or(|workshop| {
    row.entry.scope == Some(Scope::Global)
      || row.entry.workshop.as_deref().and_then(parse_key)
        == Some(workshop)
  })
}

pub(super) fn candidates(
  catalog: &Catalog,
  selection: Selection,
  browse: Option<BrowseSelection>,
) -> Result<impl Iterator<Item = (Uuid, &EntryRow)>, ApiError> {
  let mut all = rows(catalog, selection);
  let mut scoped = browse
    .map(|browse| browse_rows(catalog, selection, browse))
    .transpose()?;
  Ok(from_fn(move || match &mut scoped {
    Some(rows) => rows.next(),
    None => all.next(),
  }))
}

fn browse_rows(
  catalog: &Catalog,
  selection: Selection,
  browse: BrowseSelection,
) -> Result<impl Iterator<Item = (Uuid, &EntryRow)>, ApiError> {
  let root = catalog
    .entry(browse.root)
    .filter(|row| permits(catalog, selection, browse.root, row))
    .ok_or(ApiError::NOT_FOUND)?;
  let workshop = root
    .entry
    .workshop
    .as_deref()
    .and_then(parse_key)
    .filter(|_| browse.subtree && root.entry.kind != Kind::Tag);
  let mut pending = vec![browse.root];
  Ok(from_fn(move || {
    while let Some(key) = pending.pop() {
      // Only a visible, permitted row can lead to another candidate.
      if let Some(row) = catalog
        .entry(key)
        .filter(|row| permits(catalog, selection, key, row))
      {
        if let Some(workshop) = workshop {
          pending.extend(
            catalog
              .projection
              .children(workshop, key, Kind::Page)
              .iter()
              .rev()
              .copied(),
          );
        }
        return Some((key, row));
      }
    }
    None
  }))
}

#[derive(Default)]
pub(super) struct Projection {
  pub documents: Vec<SearchDocument>,
  pub node_keys: Vec<Vec<Option<String>>>,
  pub incomplete: bool,
}

impl Projection {
  fn truncated(mut self) -> Self {
    self.incomplete = true;
    self
  }
}

pub(super) async fn collect<'a>(
  state: &DocumentState,
  owner: Uuid,
  catalog: &Catalog,
  rows: impl Iterator<Item = (Uuid, &'a EntryRow)>,
  mut transfer: usize,
  include_relations: bool,
  include_nodes: bool,
) -> Result<Projection> {
  let mut selected: Vec<_> =
    rows.take(MAX_DOCUMENTS + 1).collect();
  let mut incomplete = selected.len() > MAX_DOCUMENTS;
  selected.truncate(MAX_DOCUMENTS);
  let eligible: Arc<HashSet<_>> =
    Arc::new(selected.iter().map(|(key, _)| *key).collect());
  let mut tags = HashMap::new();
  if include_relations
    && selected
      .iter()
      .any(|(_, row)| row.entry.kind == Kind::Tag)
    && selected
      .iter()
      .any(|(_, row)| row.entry.kind != Kind::Tag)
  {
    let (assignments, truncated) =
      assigned_tags(state, owner, catalog, &eligible).await?;
    tags = assignments;
    incomplete |= truncated;
  }
  let mut projection = Projection {
    incomplete,
    ..Projection::default()
  };
  let mut source = search_bytes(state);
  let mut fragments = MAX_FRAGMENTS;
  for (key, row) in selected {
    if fragments == 0 {
      return Ok(projection.truncated());
    }
    for text in [
      Some(row.entry.title.as_str()),
      row.entry.id.as_deref(),
      row.short_summary.as_deref(),
      row.overview_markdown.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
      let Some(left) = source.checked_sub(text.len()) else {
        return Ok(projection.truncated());
      };
      source = left;
    }
    let body_key = catalog
      .visible_body_key(owner, key)
      .context("search row missing from the visible catalog")?;
    let body = state.store.get(&body_key).await?;
    if let Some(body) = &body {
      let Some(left) = source.checked_sub(body.len()) else {
        return Ok(projection.truncated());
      };
      source = left;
    }
    let mut row = row.clone();
    row.entry.parent = row
      .entry
      .parent
      .as_deref()
      .and_then(parse_key)
      .filter(|key| eligible.contains(key))
      .map(|key| key.to_string());
    let targets =
      include_relations.then(|| Arc::clone(&eligible));
    let limit = source.min(MAX_BODY_BYTES);
    let projected = tokio::task::spawn_blocking(move || {
      project(
        row,
        body,
        limit,
        targets.as_deref(),
        include_nodes,
      )
    })
    .await
    .context("join search projection task")?
    .with_context(|| {
      format!("project search document {key}")
    })?;
    let Some((mut document, keys, decoded_bytes)) = projected
    else {
      return Ok(projection.truncated());
    };
    if let Some(keys) = tags.remove(&key) {
      document.tags =
        keys.into_iter().map(|key| key.to_string()).collect();
    }
    let Some(left) = source.checked_sub(decoded_bytes) else {
      return Ok(projection.truncated());
    };
    source = left;
    let Some(left) =
      fragments.checked_sub(document.fragments.len())
    else {
      return Ok(projection.truncated());
    };
    fragments = left;
    let comma = usize::from(!projection.documents.is_empty());
    let Some(available) = transfer.checked_sub(comma) else {
      return Ok(projection.truncated());
    };
    let Some(left) = json_space_left(&document, available)?
    else {
      return Ok(projection.truncated());
    };
    transfer = left;
    if include_nodes {
      let Some(left) = json_space_left(&keys, transfer)? else {
        return Ok(projection.truncated());
      };
      transfer = left;
      projection.node_keys.push(keys);
    }
    projection.documents.push(document);
  }
  Ok(projection)
}

type AssignedTags = HashMap<Uuid, BTreeSet<Uuid>>;

async fn assigned_tags(
  state: &DocumentState,
  owner: Uuid,
  catalog: &Catalog,
  eligible: &HashSet<Uuid>,
) -> Result<(AssignedTags, bool)> {
  // Even assignments of Global tags live under the current owner's namespace.
  let prefix = Namespace::Owner(owner).assignment_prefix();
  let mut tags = AssignedTags::new();
  let mut remaining = search_bytes(state);
  // Each assignment key has two hyphenated UUIDs separated by a slash.
  // Fetch one extra row to distinguish a full result from an exhausted budget.
  let limit = remaining / (prefix.len() + 36 + 1 + 36);
  let rows =
    state.store.scan_limited(&prefix, limit + 1).await?;
  for (i, (key, value)) in rows.into_iter().enumerate() {
    if i == limit {
      return Ok((tags, true));
    }
    let Some(left) = remaining
      .checked_sub(key.len().saturating_add(value.len()))
    else {
      return Ok((tags, true));
    };
    remaining = left;
    let Some((tag, target)) = key
      .strip_prefix(&prefix)
      .and_then(|key| key.split_once('/'))
      .and_then(|(tag, target)| {
        Some((parse_key(tag)?, parse_key(target)?))
      })
    else {
      continue;
    };
    if eligible.contains(&tag)
      && eligible.contains(&target)
      && let (Some(tag_row), Some(target_row)) =
        (catalog.entry(tag), catalog.entry(target))
      && tag_row.entry.kind == Kind::Tag
      && catalog.can_assign(&tag_row.entry, &target_row.entry)
    {
      tags.entry(target).or_default().insert(tag);
    }
  }
  Ok((tags, false))
}

type Projected = (SearchDocument, Vec<Option<String>>, usize);

fn project(
  row: EntryRow,
  body: Option<Vec<u8>>,
  limit: usize,
  eligible: Option<&HashSet<Uuid>>,
  include_nodes: bool,
) -> Result<Option<Projected>> {
  let mut fragments = Vec::new();
  let mut links = BTreeSet::new();
  let mut visit_link = |key| {
    if eligible.is_some_and(|keys| keys.contains(&key)) {
      links.insert(key);
    }
  };
  let mut add = |field: &str, text: &str| {
    fragments.push(Fragment {
      reading_of: None,
      field: field.into(),
      anchor: None,
      text: text.into(),
    });
  };
  add("title", &row.entry.title);
  if let Some(id) = &row.entry.id {
    add("id", id);
  }
  if let Some(summary) = &row.short_summary {
    add("summary", summary);
  }
  let overview =
    row.overview_markdown.as_deref().map(|source| {
      if eligible.is_some() {
        sousarc_ssdf::analyze_overview_with_links(
          source,
          &mut visit_link,
        )
      } else {
        sousarc_ssdf::analyze_overview(source)
      }
    });
  if let Some(overview) = &overview {
    for block in &overview.blocks {
      add("overview", block);
    }
  }
  let mut keys = if include_nodes {
    vec![None; fragments.len()]
  } else {
    Vec::new()
  };
  let mut decoded_bytes = 0;
  if let Some(body) = body {
    let document = match sousarc_ssdf::unpack(&body, limit) {
      Ok(document) => document,
      Err(error)
        if error.to_string()
          == "SSDF expanded byte limit exceeded" =>
      {
        return Ok(None);
      }
      Err(error) => return Err(error),
    };
    // Charge decoded SSDF as well as extracted text, including non-searchable markup.
    decoded_bytes = sousarc_ssdf::encode(&document)?.len();
    if eligible.is_some() {
      sousarc_ssdf::visit_internal_links(&document, visit_link);
    }
    for node in sousarc_ssdf::searchable_nodes(&document) {
      let base = fragments.len();
      if include_nodes {
        keys.push(Some(node.key.clone()));
      }
      fragments.push(Fragment {
        field: node.field.into(),
        anchor: Some(node.anchor.clone()),
        text: node.text,
        reading_of: None,
      });
      for (offset, reading) in node.readings {
        fragments.push(Fragment {
          field: node.field.into(),
          anchor: Some(node.anchor.clone()),
          text: reading,
          reading_of: Some((base, offset)),
        });
        if include_nodes {
          keys.push(Some(node.key.clone()));
        }
      }
    }
  }
  Ok(Some((
    SearchDocument {
      entry: row.entry,
      fragments,
      snippet: row
        .short_summary
        .or_else(|| overview.map(|value| value.text))
        .unwrap_or_default(),
      links: links
        .into_iter()
        .map(|key| key.to_string())
        .collect(),
      tags: Vec::new(),
    },
    keys,
    decoded_bytes,
  )))
}

// Count actual JSON bytes without keeping a second copy of the projected corpus.
fn json_space_left(
  document: &impl serde::Serialize,
  available: usize,
) -> Result<Option<usize>> {
  struct Space {
    left: usize,
    exceeded: bool,
  }

  impl Write for Space {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
      match self.left.checked_sub(bytes.len()) {
        Some(left) => {
          self.left = left;
          Ok(bytes.len())
        }
        None => {
          self.exceeded = true;
          Err(io::Error::other(
            "search transfer budget exceeded",
          ))
        }
      }
    }

    fn flush(&mut self) -> io::Result<()> {
      Ok(())
    }
  }

  let mut space = Space {
    left: available,
    exceeded: false,
  };
  match serde_json::to_writer(&mut space, document) {
    Ok(()) => Ok(Some(space.left)),
    Err(_) if space.exceeded => Ok(None),
    Err(error) => Err(error.into()),
  }
}
