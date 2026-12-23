use crate::{Document, encode, msgpack};
use anyhow::{Context, Result, ensure};
use std::io::Read;
use uuid::Uuid;

/// モックの JSON に文書 UUID と各ノードの位置から決まるキーを付けて取り込む。
pub fn from_mock(key: &str, json: &[u8]) -> Result<Document> {
  let uuid = Uuid::parse_str(key)
    .context("invalid SSDF document UUID")?;
  Document::from_mock_json(*uuid.as_bytes(), json)
    .context("import mock document")
}

/// 名前付き MessagePack を Zstd で圧縮して保存用に変換する。
pub fn pack(document: &Document) -> Result<Vec<u8>> {
  pack_with_limit(document, usize::MAX)
}

/// 保存する文書が、読み取り側の展開上限に収まることを圧縮前に確かめる。
pub fn pack_with_limit(
  document: &Document,
  max_bytes: usize,
) -> Result<Vec<u8>> {
  let bytes = encode(document)?;
  ensure!(
    bytes.len() <= max_bytes,
    "SSDF のサイズ {} バイトが上限 {} バイトを超えています",
    bytes.len(),
    max_bytes
  );
  zstd::bulk::compress(&bytes, 3).context("compress SSDF")
}

/// 展開後のバイト数が上限以下であることを確認して文書を復号する。
pub fn unpack(bytes: &[u8], limit: usize) -> Result<Document> {
  msgpack::object(&expand(bytes, limit)?)
}

pub(crate) fn expand(
  bytes: &[u8],
  limit: usize,
) -> Result<Vec<u8>> {
  let mut decoder =
    zstd::stream::read::Decoder::with_buffer(bytes)
      .context("open SSDF Zstd stream")?;
  // 圧縮レベル 3 は 2 MiB の窓を使う場合がある。出力と展開窓の両方に上限を設ける。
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
  Ok(expanded)
}
