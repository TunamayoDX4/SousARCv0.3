//! Structural validation for one externally supplied subtree. Whole-document
//! validation after the batch checks keys, links, and the final table grid.
use super::{
  Block, Cell, Document, Inline, ListItem, Row,
  deserialize_object,
};
use anyhow::{Result, bail, ensure};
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
        deserialize_object::<_, Block>(node)?;
      }
      Some(
        "link" | "strong" | "emphasis" | "italic" | "small"
        | "strike" | "ruby" | "text_color" | "background_color",
      ) => {
        ensure!(
          !matches!(
            deserialize_object::<_, Inline>(node)?,
            Inline::Image(_) | Inline::Reference { .. }
          ),
          "inline_image and inline_reference require a paragraph or table_cell parent"
        );
      }
      Some("paragraph" | "table_cell") => {
        deserialize_object::<_, Inline>(node)?;
      }
      Some("list") => {
        deserialize_object::<_, ListItem>(node)?;
      }
      Some("table") => {
        deserialize_object::<_, Row>(node)?;
      }
      Some("table_row") => {
        ensure!(
          matches!(
            deserialize_object::<_, Cell>(node)?,
            Cell::Inline { .. } | Cell::Function { .. }
          ),
          "dummy is not an editable node"
        );
      }
      Some(other) => {
        bail!("{other} cannot contain an SSDF child")
      }
    }
    Ok(())
  }
}
