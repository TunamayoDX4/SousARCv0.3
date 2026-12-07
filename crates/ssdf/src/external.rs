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
