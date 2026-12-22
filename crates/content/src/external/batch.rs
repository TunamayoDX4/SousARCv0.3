//! Resolve only the handles supplied by the caller. The authority selects
//! visible children, renders their contents and stamps one consistent read.
use super::*;
use serde::{Deserialize, Serialize};
use sousarc_model::external::batch::{
  Check, ExportRequest, MAX_BYTES, MAX_DOCUMENTS, Resolution,
};
use std::collections::HashSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Selection {
  #[serde(default, deserialize_with = "present")]
  root_handle: Option<String>,
  #[serde(default, deserialize_with = "present")]
  handles: Option<Vec<String>>,
  #[serde(default)]
  resolution: Resolution,
  #[serde(default)]
  strict: bool,
}

fn present<'de, D, T>(
  d: D,
) -> std::result::Result<Option<T>, D::Error>
where
  D: serde::Deserializer<'de>,
  T: Deserialize<'de>,
{
  T::deserialize(d).map(Some)
}

impl Selection {
  pub(super) fn validate(&self) -> Result<&[String]> {
    let ids = match (&self.root_handle, &self.handles) {
      (Some(id), None) => std::slice::from_ref(id),
      (None, Some(ids))
        if (1..=MAX_DOCUMENTS).contains(&ids.len()) =>
      {
        ids
      }
      _ => return Err(Failure::invalid()),
    };
    let mut seen = HashSet::new();
    if ids
      .iter()
      .all(|id| operations::handle_id(id) && seen.insert(id))
    {
      Ok(ids)
    } else {
      Err(Failure::invalid())
    }
  }
}

#[derive(Clone)]
pub(crate) struct PendingBatch {
  stamp: String,
  handles: Vec<Handle>,
}

impl PendingBatch {
  pub(super) async fn finish(self, call: &Call) -> Result<()> {
    let check = Check { stamp: self.stamp };
    let (status, _) = call
      .request(
        Method::QUERY,
        "/document-exports/check",
        Some(encode(&check)?),
        0,
      )
      .await?;
    if status != StatusCode::NO_CONTENT {
      return Err(Failure::upstream());
    }
    if call
      .up
      .handles
      .touch_batch(
        call.principal.user_key,
        &self.handles,
        now(),
      )
      .await
      .map_err(Failure::internal)?
      .is_none()
    {
      return Err(Failure::missing());
    }
    Ok(())
  }
}

pub(super) async fn export(
  call: Call,
  req: Request,
) -> Result<Response> {
  call.require(
    call.principal.read && call.principal.batch_export,
  )?;
  let bytes = input(req, SMALL).await?;
  let selection = serde_json::from_slice(&bytes)
    .map_err(|_| Failure::invalid())?;
  run(&call, selection).await
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Location {
  key: Uuid,
  node_handle: String,
  issue: String,
}

#[derive(Deserialize)]
struct Unresolved {
  diagnostics: Vec<Location>,
}

pub(super) async fn run(
  call: &Call,
  selection: Selection,
) -> Result<Response> {
  call.require(
    call.principal.read && call.principal.batch_export,
  )?;
  let mut handles = vec![];
  for id in selection.validate()? {
    handles.push(call.lookup(id).await?);
  }
  let root = selection.root_handle.map(|_| handles[0].key);
  let request = ExportRequest {
    root,
    keys: root
      .is_none()
      .then(|| handles.iter().map(|h| h.key).collect()),
    resolution: selection.resolution,
    strict: selection.strict,
  };
  let limit = if call.channel == "mcp" {
    sousarc_mcp::MAX_SEARCH_RESPONSE_BYTES
  } else {
    MAX_BYTES
  };
  let (status, raw) = call
    .request(
      Method::QUERY,
      "/document-exports",
      Some(encode(&request)?),
      limit + 256,
    )
    .await?;
  if status == StatusCode::UNPROCESSABLE_ENTITY
    && request.strict
  {
    let locations: Unresolved = decode(&raw)?;
    return Ok((status, axum::Json(json!({
      "error":"unresolved", "diagnostics": locations.diagnostics,
    }))).into_response());
  }
  let (stamp, bytes) = resolution::blocking(move || {
    let mut result: Value = decode(&raw)?;
    let stamp = match result
      .as_object_mut()
      .and_then(|o| o.remove("stamp"))
    {
      Some(Value::String(stamp)) if !stamp.is_empty() => stamp,
      _ => return Err(Failure::upstream()),
    };
    let documents = result["documents"]
      .as_array()
      .ok_or_else(Failure::upstream)?;
    if status != StatusCode::OK
      || result["resolution"] != json!(request.resolution)
      || !(1..=MAX_DOCUMENTS).contains(&documents.len())
      || request
        .keys
        .as_ref()
        .is_some_and(|keys| keys.len() != documents.len())
      || documents.iter().enumerate().any(|(index, doc)| {
        let key = doc["key"]
          .as_str()
          .and_then(|k| Uuid::parse_str(k).ok());
        key.is_none()
          || request
            .keys
            .as_ref()
            .is_some_and(|keys| Some(keys[index]) != key)
          || (index == 0
            && request.root.is_some()
            && request.root != key)
          || !doc["title"].is_string()
          || !doc["revision"].is_string()
          || !doc["markdown"].is_string()
          || !doc["diagnostics"].is_array()
          || doc.get("source").is_some()
            != (request.resolution == Resolution::Source)
      })
    {
      return Err(Failure::upstream());
    }
    Ok((stamp, encode(&result)?))
  })
  .await?;
  if bytes.len() > limit {
    return Err(Failure::oversized());
  }
  let mut reply = response(status, JSON, bytes, limit);
  let pending = PendingBatch { stamp, handles };
  if call.channel == "mcp" {
    reply.extensions_mut().insert(pending);
  } else {
    pending.finish(call).await?;
  }
  Ok(reply)
}
