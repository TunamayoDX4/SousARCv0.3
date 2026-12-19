//! Read-only, body-only presentation of a selection in a validated document.

use crate::{Document, document::external};
use anyhow::Result;
use serde::Serialize;
use std::{collections::HashMap, num::NonZeroUsize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy)]
pub enum Selection<'a> {
  Document,
  Node(&'a str),
  /// Exact heading title, with occurrences numbered from one in preorder.
  Section {
    heading: &'a str,
    occurrence: NonZeroUsize,
  },
  SectionById {
    document_key: Uuid,
    heading_id: Uuid,
  },
}

#[derive(Debug, Clone, Copy)]
pub struct AnnotatedOptions {
  pub expand_collapses: bool,
  /// Include insertion handles and metadata for both metadata and links modes.
  /// Authorization and link creation belong to the caller.
  pub include_images: bool,
}

impl Default for AnnotatedOptions {
  fn default() -> Self {
    Self {
      expand_collapses: false,
      include_images: true,
    }
  }
}

#[derive(Debug, Default, Serialize)]
pub struct Annotated {
  pub markdown: String,
  pub styles: Vec<Style>,
  pub collapses: Vec<Collapse>,
  pub images: Vec<Image>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleKind {
  TextColor,
  BackgroundColor,
}

#[derive(Debug, Serialize)]
pub struct Style {
  pub node_handle: String,
  #[serde(rename = "type")]
  pub kind: StyleKind,
  pub color: String,
  pub targets: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Collapse {
  pub node_handle: String,
  pub title: String,
  pub default_close: bool,
  pub omitted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageKind {
  Image,
  InlineImage,
}

#[derive(Debug, Serialize)]
pub struct Image {
  pub node_handle: String,
  #[serde(rename = "type")]
  pub kind: ImageKind,
  pub image_key: Uuid,
  pub alt: String,
  pub element_description: String,
}

/// Missing nodes and sections return None. A whole document without a body
/// still has an empty presentation. No document metadata is rendered.
pub fn annotated(
  body: Option<&Document>,
  selection: Selection<'_>,
  options: AnnotatedOptions,
) -> Result<Option<Annotated>> {
  let Some(body) = body else {
    return Ok(
      matches!(selection, Selection::Document)
        .then(Annotated::default),
    );
  };
  external::annotated(body, selection, options)
}

/// Resolve requested image insertions in one pass over the original body,
/// including closed frames. Invalid, missing and non-image handles are absent.
pub fn image_keys_for_nodes(
  body: &Document,
  nodes: &[impl AsRef<str>],
) -> HashMap<String, Uuid> {
  external::image_keys_for_nodes(body, nodes)
}
