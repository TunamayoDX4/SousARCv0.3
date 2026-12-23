use crate::reference::MAX_EXPORTS;
use anyhow::{Context, Result, bail, ensure};
use rmp::{Marker, decode};
use serde::de::DeserializeOwned;

const MAX_DEPTH: usize = 128;
const ARRAY_FIELDS: &[&str] = &[
  "children", "rows", "cols", "entries", "tags", "links",
  "exports", "keys", "owners", "outputs",
];

pub(crate) fn object<T: DeserializeOwned>(
  bytes: &[u8],
) -> Result<T> {
  object_with_arrays(bytes, ARRAY_FIELDS)
}

pub(crate) fn object_with_arrays<T: DeserializeOwned>(
  bytes: &[u8],
  array_fields: &[&str],
) -> Result<T> {
  ensure!(is_map(marker(bytes)?), "expected a MessagePack map");
  read_named(bytes, array_fields)
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn array<T: DeserializeOwned>(
  bytes: &[u8],
) -> Result<Vec<T>> {
  ensure!(
    is_array(marker(bytes)?),
    "expected a MessagePack array"
  );
  read_named(bytes, ARRAY_FIELDS)
}

fn read_named<T: DeserializeOwned>(
  bytes: &[u8],
  array_fields: &[&str],
) -> Result<T> {
  // Serde がタグ付きノードをバッファに積む前に受信データを検査し、型への変換でフィールド名と値の型を確認する。
  let mut tail = bytes;
  let wrapped_body =
    check_value(&mut tail, 0, array_fields, MAX_DEPTH)?;
  ensure!(tail.is_empty(), "trailing MessagePack data");

  let mut deserializer =
    rmp_serde::Deserializer::from_read_ref(bytes);
  deserializer
    .set_max_depth(MAX_DEPTH + usize::from(wrapped_body));
  T::deserialize(&mut deserializer)
    .context("decode named MessagePack")
}

fn marker(bytes: &[u8]) -> Result<Marker> {
  bytes
    .first()
    .copied()
    .map(Marker::from_u8)
    .context("incomplete MessagePack value")
}

fn is_array(marker: Marker) -> bool {
  matches!(
    marker,
    Marker::FixArray(_) | Marker::Array16 | Marker::Array32
  )
}

fn is_map(marker: Marker) -> bool {
  matches!(
    marker,
    Marker::FixMap(_) | Marker::Map16 | Marker::Map32
  )
}

fn check_value(
  bytes: &mut &[u8],
  depth: usize,
  array_fields: &[&str],
  limit: usize,
) -> Result<bool> {
  use Marker::*;

  ensure!(depth < limit, "MessagePack nesting limit exceeded");
  let mut wrapped_body = false;
  match marker(bytes)? {
    FixMap(_) | Map16 | Map32 => {
      let len = decode::read_map_len(bytes)?;
      for _ in 0..len {
        let field = read_string(bytes)?;
        let value = marker(bytes)?;
        if array_fields.contains(&field) {
          // Block and row keys share this field. The typed target enforces
          // the smaller block limit after decoding. Keep the map
          // requirement for every node and metadata item.
          if field == "keys" {
            ensure!(
              depth + 2 < limit,
              "MessagePack nesting limit exceeded"
            );
            let len = decode::read_array_len(bytes)? as usize;
            ensure!(
              (1..=65_536).contains(&len),
              "invalid SSDF block range length"
            );
            for _ in 0..len {
              read_string(bytes)?;
            }
            continue;
          }
          // Reject excess definitions before buffering their targets.
          if field == "outputs" {
            let mut header = *bytes;
            ensure!(
              (1..=32).contains(&decode::read_array_len(
                &mut header
              )?),
              "invalid function output count"
            );
          }
          if field == "exports" {
            let mut header = *bytes;
            ensure!(
              decode::read_array_len(&mut header)? as usize
                <= MAX_EXPORTS,
              "too many SSDF exports"
            );
          }
          ensure!(
            is_array(value),
            "expected an array in {field}"
          );
        } else {
          ensure!(
            !is_array(value),
            "unexpected array in {field}"
          );
        }
        // 編集要求・スナップショットは既存の SSDF を body に1段包む。
        // 本文以外のフィールドや本文内の同名キーには余裕を与えない。
        let body =
          depth == 0 && field == "body" && is_map(value);
        wrapped_body |= body;
        check_value(
          bytes,
          depth + 1,
          array_fields,
          limit + usize::from(body),
        )?;
      }
    }
    FixArray(_) | Array16 | Array32 => {
      let len = decode::read_array_len(bytes)?;
      for _ in 0..len {
        ensure!(
          is_map(marker(bytes)?),
          "expected a MessagePack map in array"
        );
        check_value(bytes, depth + 1, array_fields, limit)?;
      }
    }
    FixStr(_) | Str8 | Str16 | Str32 => {
      read_string(bytes)?;
    }
    FixPos(_) | FixNeg(_) | Null | True | False => {
      skip(bytes, 1)?
    }
    U8 | I8 => skip(bytes, 2)?,
    U16 | I16 => skip(bytes, 3)?,
    U32 | I32 => skip(bytes, 5)?,
    U64 | I64 => skip(bytes, 9)?,
    _ => bail!("unsupported MessagePack value"),
  }
  Ok(wrapped_body)
}

fn read_string<'a>(bytes: &mut &'a [u8]) -> Result<&'a str> {
  let (text, rest) = decode::read_str_from_slice(*bytes)
    .map_err(|_| {
      anyhow::anyhow!("expected a valid MessagePack string")
    })?;
  *bytes = rest;
  Ok(text)
}

fn skip(bytes: &mut &[u8], len: usize) -> Result<()> {
  *bytes = bytes
    .get(len..)
    .context("incomplete MessagePack value")?;
  Ok(())
}
