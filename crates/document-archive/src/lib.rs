//! Portable document snapshots. The outer format evolves separately from SSDF.
#![forbid(unsafe_code)]

use bytes::Bytes;
use sousarc_model::Entry;
use sousarc_ssdf::Document;
use uuid::Uuid;

pub mod codec;
pub mod merge;

pub const MAX_BYTES: usize = 512 * 1024 * 1024;
pub const MAX_ENTRIES: usize = 10_000;
pub const VERSION: u8 = 1;

/// The first entry is the root. Parents precede children, in saved sibling order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archive {
  pub entries: Vec<Item>,
  pub images: Vec<Asset>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
  /// The root and separately bundled tags have no parent. Workshop is always None.
  pub entry: Entry,
  pub lineage: Uuid,
  /// Newest first, including the snapshot issued by the immediate sender.
  pub bases: Vec<Uuid>,
  pub short_summary: Option<String>,
  pub overview_markdown: Option<String>,
  pub tags: Vec<Uuid>,
  pub body: Option<Document>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
  pub key: Uuid,
  pub id: String,
  pub display_name: String,
  pub description: String,
  pub bytes: Bytes,
}
