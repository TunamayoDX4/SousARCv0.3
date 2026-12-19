//! Keyed SSDF traversal and standalone export for the external document API.

use crate::{
  Document,
  document::{external, plain_text::single_line_text},
};
use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde_json::Value;
use std::fmt::Write;
use uuid::Uuid;

mod annotated;
pub use annotated::{
  Annotated, AnnotatedOptions, Collapse, Image, ImageKind,
  Selection, Style, StyleKind, annotated, image_keys_for_nodes,
};

/// List nodes in preorder, including the root. A heading filter includes each
/// exactly matching section and all of its descendants, in document order.
/// Table rows list real cells and their blocks, omitting dummy coordinates.
pub fn nodes(
  body: &Document,
  heading: Option<&str>,
) -> Result<Vec<Value>> {
  Ok(external::nodes(body, heading))
}

/// Read the original keyed SSDF subtree for a node handle.
/// A table handle addresses its metadata key, and the returned table keeps
/// the dummy coordinates needed to represent its grid.
pub fn node(
  body: &Document,
  key: &str,
) -> Result<Option<Value>> {
  external::node(body, key)
}

/// Return a complete section by its exact heading and 1-based occurrence in document order.
pub fn section(
  body: &Document,
  heading: &str,
  occurrence: std::num::NonZeroUsize,
) -> Result<Option<Value>> {
  external::section(body, heading, occurrence)
}

/// List headings in document order. Depth counts sections, starting at the root.
pub fn heading_index(
  document_key: Uuid,
  body: &Document,
) -> Result<Vec<HeadingEntry>> {
  Ok(heading_page(document_key, body, 1..=6, 0, usize::MAX).0)
}

/// Count matching headings and materialize only the requested window.
pub fn heading_page(
  document_key: Uuid,
  body: &Document,
  levels: std::ops::RangeInclusive<u8>,
  offset: usize,
  limit: usize,
) -> (Vec<HeadingEntry>, usize) {
  external::heading_page(
    document_key,
    body,
    levels,
    offset,
    limit,
  )
}

/// Read the keyed subtree for a document-local heading UUID.
pub fn section_by_id(
  document_key: Uuid,
  body: &Document,
  id: Uuid,
) -> Result<Option<Value>> {
  external::section_by_id(document_key, body, id)
}

/// Render the supplied headings as a nested Markdown list of links.
pub fn index_markdown(items: &[HeadingEntry]) -> String {
  render_index(items, |output, item| {
    output.push_str("- [");
    for c in single_line_text(&item.title).chars() {
      if c.is_ascii_punctuation() {
        output.push('\\');
      }
      output.push(c);
    }
    output.push_str("](");
    for c in item.href.chars() {
      if c.is_ascii_whitespace() || c.is_ascii_control() {
        write!(output, "%{:02X}", u32::from(c))
          .expect("writing to a String");
        continue;
      }
      if matches!(c, '\\' | '(' | ')' | '<' | '>' | '&') {
        output.push('\\');
      }
      output.push(c);
    }
    output.push(')');
  })
}

/// Render the supplied headings as an indented list of plain-text titles.
pub fn index_text(items: &[HeadingEntry]) -> String {
  render_index(items, |output, item| {
    output.push_str(&single_line_text(&item.title));
  })
}

fn render_index(
  items: &[HeadingEntry],
  mut line: impl FnMut(&mut String, &HeadingEntry),
) -> String {
  let mut output = String::new();
  let mut ancestors = Vec::new();
  for item in items {
    // A filtered or paginated index can start partway into the hierarchy.
    // Nest only under a parent whose list item is still open on this page.
    let nesting = item
      .parent_id
      .and_then(|parent| {
        ancestors.iter().rposition(|id| *id == parent)
      })
      .map_or(0, |index| index + 1);
    ancestors.truncate(nesting);
    for _ in 0..nesting {
      output.push_str("  ");
    }
    line(&mut output, item);
    output.push('\n');
    ancestors.push(item.heading_id);
  }
  output
}

/// Export a full document, metadata alone, or a keyed subtree.
pub fn render(
  metadata: &Value,
  body: Option<&Value>,
  part: &str,
  format: &str,
) -> Result<String> {
  #[derive(Serialize)]
  struct FullDocument<'a> {
    metadata: &'a Value,
    body: Option<&'a Value>,
  }

  let (include_metadata, body) = match part {
    "document" => (true, body),
    "metadata" => (true, None),
    "node" => {
      (false, Some(body.context("missing SSDF subtree")?))
    }
    _ => bail!("unsupported export part"),
  };
  match format {
    "json" => Ok(match part {
      "document" => {
        serde_json::to_string(&FullDocument { metadata, body })?
      }
      "metadata" => serde_json::to_string(metadata)?,
      _ => serde_json::to_string(&body)?,
    }),
    "markdown" | "html" => external::render(
      metadata,
      include_metadata,
      body,
      format == "markdown",
    ),
    "text" => {
      external::render_text(metadata, include_metadata, body)
    }
    _ => bail!("unsupported export format"),
  }
}

/// Portable heading identity, derived from the stored eight-byte SSDF anchor.
pub fn heading_id(
  document_key: Uuid,
  anchor: &str,
) -> Result<Uuid> {
  use base64::{
    Engine, engine::general_purpose::URL_SAFE_NO_PAD,
  };
  let raw: [u8; 8] = URL_SAFE_NO_PAD
    .decode(anchor)?
    .try_into()
    .map_err(|_| anyhow::anyhow!("invalid heading anchor"))?;
  Ok(heading_uuid(document_key, &raw))
}

pub(crate) fn heading_uuid(
  document_key: Uuid,
  anchor: &[u8; 8],
) -> Uuid {
  Uuid::new_v5(&document_key, anchor)
}

#[derive(
  Debug, Clone, serde::Deserialize, serde::Serialize,
)]
pub struct HeadingEntry {
  pub heading_id: Uuid,
  pub parent_id: Option<Uuid>,
  pub level: u8,
  pub depth: usize,
  pub title: String,
  pub node_handle: String,
  pub href: String,
}
