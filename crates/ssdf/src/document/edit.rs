//! Structural validation for one externally supplied subtree. Whole-document
//! validation after the batch checks keys, links, and the final table grid.
use super::{Block, Cell, Document, Inline, ListItem, Row};
use anyhow::{Result, bail};
use serde::Deserialize;
use serde_json::Value;

impl Document {
  /// Check the SSDF child grammar at an edit boundary. A missing parent
  /// denotes the document root.
  pub fn validate_edit_child(
    parent: Option<&str>,
    node: &Value,
  ) -> Result<()> {
    match parent {
      None
      | Some(
        "section" | "quote" | "list_item" | "collapse" | "box",
      ) => {
        Block::deserialize(node)?;
      }
      Some(
        "paragraph" | "table_cell" | "link" | "strong"
        | "emphasis" | "italic" | "small" | "strike" | "ruby"
        | "text_color" | "background_color",
      ) => {
        Inline::deserialize(node)?;
      }
      Some("list") => {
        ListItem::deserialize(node)?;
      }
      Some("table") => {
        Row::deserialize(node)?;
      }
      Some("table_row") => {
        Cell::deserialize(node)?;
      }
      Some(other) => {
        bail!("{other} cannot contain an SSDF child")
      }
    }
    Ok(())
  }
}
