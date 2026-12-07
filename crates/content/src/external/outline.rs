//! A continuation identifies a 50-heading page in one version of one outline.
use super::{
  Failure, JSON, Result, Snapshot, document_key, encode, ssdf,
};
use axum::{http::StatusCode, response::Response};
use serde::Deserialize;
use serde_json::json;
use std::ops::RangeInclusive;

const PAGE: usize = 50;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct IndexQuery {
  levels: Option<String>,
  cursor: Option<String>,
  format: Option<String>,
}

fn levels(source: Option<&str>) -> Result<RangeInclusive<u8>> {
  fn level(s: &str) -> Result<u8> {
    match s.as_bytes() {
      [n @ b'1'..=b'6'] => Ok(n - b'0'),
      _ => Err(Failure::invalid()),
    }
  }
  let Some(s) = source else { return Ok(1..=6) };
  let Some((start, end)) = s.split_once("..") else {
    let n = level(s)?;
    return Ok(n..=n);
  };
  let start = if start.is_empty() { 1 } else { level(start)? };
  let end = match end {
    "" => 6,
    "7" => 6,
    value if value.starts_with('=') => level(&value[1..])?,
    value => level(value)? - 1,
  };
  if end < start {
    return Err(Failure::invalid());
  }
  Ok(start..=end)
}

pub(super) fn represent(
  snapshot: &Snapshot,
  q: IndexQuery,
  limit: usize,
) -> Result<Response> {
  let range = levels(q.levels.as_deref())?;
  let key = document_key(&snapshot.version.key)?;
  let prefix =
    format!("idx1.{key}.{}-{}.", range.start(), range.end());
  let stamp =
    blake3::hash(snapshot.version.version.as_bytes()).to_hex();
  let offset = match q.cursor.as_deref() {
    None => 0,
    Some(cursor) => {
      let (version, offset) = cursor
        .strip_prefix(&prefix)
        .and_then(|v| v.split_once('.'))
        .ok_or_else(Failure::invalid)?;
      let offset = offset
        .parse::<usize>()
        .ok()
        .filter(|n| *n > 0 && n.is_multiple_of(PAGE))
        .ok_or_else(Failure::invalid)?;
      if version != stamp.as_str() {
        return Err(Failure::new(
          StatusCode::CONFLICT,
          "stale_cursor",
        ));
      }
      offset
    }
  };
  let mut entries = match snapshot.body.as_ref() {
    Some(body) => ssdf::heading_index(key, body)
      .map_err(Failure::internal)?,
    None => Vec::new(),
  };
  entries.retain(|entry| range.contains(&entry.level));
  let total = entries.len();
  if offset != 0 && offset >= total {
    return Err(Failure::invalid());
  }
  let end = offset.saturating_add(PAGE).min(total);
  let items = &entries[offset..end];
  let next =
    (end < total).then(|| format!("{prefix}{stamp}.{end}"));
  let (mime, bytes) =
    match q.format.as_deref().unwrap_or("json") {
      "json" => {
        let mut value = json!({"items":items,"total":total});
        if let Some(cursor) = &next {
          value["next_cursor"] = json!(cursor);
        }
        (JSON, encode(&value)?)
      }
      "markdown" => {
        (super::MARKDOWN, ssdf::index_markdown(items).into())
      }
      "text" => (super::TEXT, ssdf::index_text(items).into()),
      _ => return Err(Failure::invalid()),
    };
  let mut reply =
    super::response(StatusCode::OK, mime, bytes, limit);
  if reply.status().is_success() {
    reply
      .headers_mut()
      .insert("x-sousarc-total", total.into());
    if let Some(cursor) = next {
      reply.headers_mut().insert(
        "x-sousarc-next-cursor",
        cursor.parse().map_err(|_| Failure::upstream())?,
      );
    }
  }
  Ok(reply)
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn ranges_select_authored_heading_levels() {
    for (range, expected) in [
      (None, 1..=6),
      (Some("3"), 3..=3),
      (Some("..=3"), 1..=3),
      (Some("2..4"), 2..=3),
      (Some("4.."), 4..=6),
      (Some("1..7"), 1..=6),
    ] {
      assert_eq!(levels(range).ok(), Some(expected));
    }
    for invalid in [
      "0", "7", "..=7", "3..3", "4..=2", "1..=", " 2",
      "2..4..6", "",
    ] {
      assert!(levels(Some(invalid)).is_err(), "{invalid}");
    }
  }
}
