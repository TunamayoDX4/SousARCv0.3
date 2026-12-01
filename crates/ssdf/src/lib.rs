//! SSDF バージョン 1 の文書型と保存・転送形式の変換。
#![forbid(unsafe_code)]

mod document;
mod msgpack;
#[cfg(not(target_arch = "wasm32"))]
mod storage;
#[cfg(target_arch = "wasm32")]
mod wasm;

pub use document::{Document, search_fields};
#[cfg(not(target_arch = "wasm32"))]
pub use storage::{from_mock, pack, pack_with_limit, unpack};
#[cfg(target_arch = "wasm32")]
pub use wasm::decode;

use anyhow::{Context, Result};

/// 検証済み文書を非圧縮の名前付き MessagePack に変換する。
pub fn encode(document: &Document) -> Result<Vec<u8>> {
  rmp_serde::to_vec_named(document).context("encode SSDF")
}
