//! SSDF の文書型と保存・転送形式の変換。
#![forbid(unsafe_code)]

/// Latest document schema. Existing v9–14 bodies remain readable in place.
pub const SCHEMA_VERSION: u8 = 15;

mod document;
pub mod external;
mod msgpack;
mod overview;
#[cfg(not(target_arch = "wasm32"))]
mod storage;
#[cfg(target_arch = "wasm32")]
mod wasm;

pub use document::formula::FormulaResults;
pub use document::reference;
pub use document::resolution;
pub use document::{
  Document, RangeCopies, SearchText, WriteDocument,
  parse_reader_url, search_fields, search_node_fields,
  searchable_nodes, visit_body_link_hrefs,
  visit_internal_links,
};
pub use overview::{
  Overview, analyze_overview, analyze_overview_with_links,
  legacy_overview, redirect_overview, remap_overview_links,
  summary_units, try_analyze_overview,
  visit_overview_link_hrefs,
};
#[cfg(not(target_arch = "wasm32"))]
pub use storage::{from_mock, pack, pack_with_limit, unpack};
#[cfg(target_arch = "wasm32")]
pub use wasm::{decode, encode_write, validate_draft_body};

use anyhow::{Context, Result};
use serde::de::DeserializeOwned;

/// 名前付きのマップ・配列と完全な消費を確認して、SSDF の API 要求を復号する。
pub fn decode_named<T: DeserializeOwned>(
  bytes: &[u8],
) -> Result<T> {
  msgpack::object(bytes)
}

/// 検証済み文書を非圧縮の名前付き MessagePack に変換する。
pub fn encode(document: &Document) -> Result<Vec<u8>> {
  rmp_serde::to_vec_named(document).context("encode SSDF")
}
