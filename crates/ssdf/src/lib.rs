//! SSDF version 1 documents and their storage and transfer codecs.
#![forbid(unsafe_code)]

mod document;
mod msgpack;
#[cfg(not(target_arch = "wasm32"))]
mod storage;
#[cfg(target_arch = "wasm32")]
mod wasm;

pub use document::{Document, search_fields};
#[cfg(not(target_arch = "wasm32"))]
pub use storage::{from_mock, pack, unpack};
#[cfg(target_arch = "wasm32")]
pub use wasm::decode;

use anyhow::{Context, Result};

/// Serialize a validated SSDF document as uncompressed named MessagePack.
pub fn encode(document: &Document) -> Result<Vec<u8>> {
  rmp_serde::to_vec_named(document).context("encode SSDF")
}
