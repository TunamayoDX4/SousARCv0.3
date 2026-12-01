use crate::{Document, encode, msgpack};
use anyhow::{Context, Result, ensure};
use std::io::Read;
use uuid::Uuid;

/// Import mock JSON, assigning stable keys from its document UUID
/// and each node's original position.
pub fn from_mock(key: &str, json: &[u8]) -> Result<Document> {
  let uuid = Uuid::parse_str(key)
    .context("invalid SSDF document UUID")?;
  Document::from_mock_json(*uuid.as_bytes(), json)
    .context("import mock document")
}

/// Compress the named MessagePack storage representation with Zstd.
pub fn pack(document: &Document) -> Result<Vec<u8>> {
  zstd::bulk::compress(&encode(document)?, 3)
    .context("compress SSDF")
}

/// Decode a stored document with an inclusive expanded byte limit.
pub fn unpack(bytes: &[u8], limit: usize) -> Result<Document> {
  let mut decoder =
    zstd::stream::read::Decoder::with_buffer(bytes)
      .context("open SSDF Zstd stream")?;
  // Level 3 may use a 2 MiB window. Bound the decoder's window as
  // well as its output so a frame cannot request unlimited memory.
  let window = limit.max(2 * 1024 * 1024);
  let window_log = usize::BITS - (window - 1).leading_zeros();
  decoder.window_log_max(window_log.min(30))?;

  let mut expanded = Vec::new();
  decoder
    .by_ref()
    .take(limit as u64)
    .read_to_end(&mut expanded)
    .context("expand SSDF")?;
  let mut extra = [0];
  ensure!(
    decoder
      .read(&mut extra)
      .context("finish expanding SSDF")?
      == 0,
    "SSDF expanded byte limit exceeded"
  );
  msgpack::object(&expanded)
}
