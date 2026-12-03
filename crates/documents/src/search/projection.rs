use super::Selection;
use crate::{
  api::DocumentState,
  catalog::{Catalog, EntryRow, parse_key},
};
use anyhow::{Context, Result};
use sousarc_model::Scope;
use sousarc_search::{Fragment, SearchDocument};
use std::io::{self, Write};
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
  catalog.visible().filter(move |(key, row)| {
    if let Some(book) = selection.book {
      return catalog.containing_book(*key, &row.entry)
        == Some(book);
    }
    selection.workshop.is_none_or(|workshop| {
      row.entry.scope == Some(Scope::Global)
        || row.entry.workshop.as_deref().and_then(parse_key)
          == Some(workshop)
    })
  })
}

pub(super) async fn collect(
  state: &DocumentState,
  owner: Uuid,
  catalog: &Catalog,
  selection: Selection,
  mut transfer: usize,
) -> Result<(Vec<SearchDocument>, bool)> {
  let mut documents = Vec::new();
  let mut source = search_bytes(state);
  let mut fragments = MAX_FRAGMENTS;
  for (key, row) in rows(catalog, selection) {
    if documents.len() == MAX_DOCUMENTS || fragments == 0 {
      return Ok((documents, true));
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
        return Ok((documents, true));
      };
      source = left;
    }
    let body_key = catalog.body_key(row.namespace(owner), key);
    let body = state.store.get(&body_key).await?;
    if let Some(body) = &body {
      let Some(left) = source.checked_sub(body.len()) else {
        return Ok((documents, true));
      };
      source = left;
    }
    let row = row.clone();
    let limit = source.min(MAX_BODY_BYTES);
    let projected = tokio::task::spawn_blocking(move || {
      project(row, body, limit)
    })
    .await
    .context("join search projection task")?
    .with_context(|| {
      format!("project search document {key}")
    })?;
    let Some((document, decoded_bytes)) = projected else {
      return Ok((documents, true));
    };
    let Some(left) = source.checked_sub(decoded_bytes) else {
      return Ok((documents, true));
    };
    source = left;
    let Some(left) =
      fragments.checked_sub(document.fragments.len())
    else {
      return Ok((documents, true));
    };
    fragments = left;
    let comma = usize::from(!documents.is_empty());
    let Some(available) = transfer.checked_sub(comma) else {
      return Ok((documents, true));
    };
    let Some(left) = json_space_left(&document, available)?
    else {
      return Ok((documents, true));
    };
    transfer = left;
    documents.push(document);
  }
  Ok((documents, false))
}

fn project(
  row: EntryRow,
  body: Option<Vec<u8>>,
  limit: usize,
) -> Result<Option<(SearchDocument, usize)>> {
  let mut fragments = Vec::new();
  let mut add = |field: &str, text: &str| {
    fragments.push(Fragment {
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
  let overview = row
    .overview_markdown
    .as_deref()
    .map(sousarc_ssdf::analyze_overview);
  if let Some(overview) = &overview {
    for block in &overview.blocks {
      add("overview", block);
    }
  }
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
    fragments.extend(
      sousarc_ssdf::search_fields(&document).into_iter().map(
        |(field, anchor, text)| Fragment {
          field,
          anchor: Some(anchor),
          text,
        },
      ),
    );
  }
  Ok(Some((
    SearchDocument {
      entry: row.entry,
      fragments,
      snippet: row
        .short_summary
        .or_else(|| overview.map(|value| value.text))
        .unwrap_or_default(),
    },
    decoded_bytes,
  )))
}

// Count actual JSON bytes without keeping a second copy of the projected corpus.
fn json_space_left(
  document: &SearchDocument,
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
