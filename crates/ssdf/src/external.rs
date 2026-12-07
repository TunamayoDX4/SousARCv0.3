//! Keyed SSDF traversal and standalone export for the external document API.

use crate::{Document, document::external};
use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde_json::Value;

/// List nodes in preorder, including the root. A heading filter includes each
/// exactly matching section and all of its descendants, in document order.
pub fn nodes(
  body: &Document,
  heading: Option<&str>,
) -> Result<Vec<Value>> {
  Ok(external::nodes(body, heading))
}

/// Read the original keyed SSDF subtree for a node handle.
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
    _ => bail!("unsupported export format"),
  }
}

/// Portable heading identity, derived from the stored eight-byte SSDF anchor.
pub fn heading_id(
  document_key: uuid::Uuid,
  anchor: &str,
) -> Result<uuid::Uuid> {
  use base64::{
    Engine, engine::general_purpose::URL_SAFE_NO_PAD,
  };
  let raw: [u8; 8] = URL_SAFE_NO_PAD
    .decode(anchor)?
    .try_into()
    .map_err(|_| anyhow::anyhow!("invalid heading anchor"))?;
  Ok(uuid::Uuid::new_v5(&document_key, &raw))
}

#[derive(
  Debug, Clone, serde::Deserialize, serde::Serialize,
)]
pub struct HeadingEntry {
  pub heading_id: uuid::Uuid,
  pub parent_id: Option<uuid::Uuid>,
  pub level: u8,
  pub depth: usize,
  pub title: String,
  pub node_handle: String,
  pub href: String,
}
