use anyhow::{Context, Result, bail, ensure};
use rmp::{Marker, decode};
use serde::de::DeserializeOwned;

const MAX_DEPTH: usize = 128;

pub(crate) fn object<T: DeserializeOwned>(
  bytes: &[u8],
) -> Result<T> {
  ensure!(is_map(marker(bytes)?), "expected a MessagePack map");
  read_named(bytes)
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn array<T: DeserializeOwned>(
  bytes: &[u8],
) -> Result<Vec<T>> {
  ensure!(
    is_array(marker(bytes)?),
    "expected a MessagePack array"
  );
  read_named(bytes)
}

fn read_named<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
  // Inspect the borrowed wire data before Serde buffers tagged nodes.
  // The typed decode also checks the field names and scalar types.
  let mut tail = bytes;
  check_value(&mut tail, 0)?;
  ensure!(tail.is_empty(), "trailing MessagePack data");

  let mut deserializer =
    rmp_serde::Deserializer::from_read_ref(bytes);
  deserializer.set_max_depth(MAX_DEPTH);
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

fn check_value(bytes: &mut &[u8], depth: usize) -> Result<()> {
  use Marker::*;

  ensure!(
    depth < MAX_DEPTH,
    "MessagePack nesting limit exceeded"
  );
  match marker(bytes)? {
    FixMap(_) | Map16 | Map32 => {
      let len = decode::read_map_len(bytes)?;
      for _ in 0..len {
        let field = read_string(bytes)?;
        let value = marker(bytes)?;
        if matches!(field, "children" | "entries") {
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
        check_value(bytes, depth + 1)?;
      }
    }
    FixArray(_) | Array16 | Array32 => {
      let len = decode::read_array_len(bytes)?;
      for _ in 0..len {
        ensure!(
          is_map(marker(bytes)?),
          "expected a MessagePack map in array"
        );
        check_value(bytes, depth + 1)?;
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
  Ok(())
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
