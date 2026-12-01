use crate::{Document, msgpack};
use anyhow::{Result, bail};
use serde::Serialize;
use sousarc_model::{
  DocumentHeader, Entry, Hit, Tree, Workshop,
};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn decode(
  kind: &str,
  bytes: &[u8],
) -> Result<JsValue, JsValue> {
  decode_value(kind, bytes)
    .map_err(|error| JsValue::from_str(&format!("{error:#}")))
}

fn decode_value(kind: &str, bytes: &[u8]) -> Result<JsValue> {
  match kind {
    "workshops" => to_js(&msgpack::array::<Workshop>(bytes)?),
    "tree" => to_js(&msgpack::object::<Tree>(bytes)?),
    "entries" => to_js(&msgpack::array::<Entry>(bytes)?),
    "hits" => to_js(&msgpack::array::<Hit>(bytes)?),
    "documentHeader" => {
      to_js(&msgpack::object_with_arrays::<DocumentHeader>(
        bytes,
        &["breadcrumbs", "tags"],
      )?)
    }
    "document" => {
      to_js(&msgpack::object::<Document>(bytes)?.into_render()?)
    }
    _ => bail!("unknown SSDF decode kind"),
  }
}

fn to_js(value: &impl Serialize) -> Result<JsValue> {
  value
    .serialize(
      &serde_wasm_bindgen::Serializer::json_compatible(),
    )
    .map_err(|error| anyhow::anyhow!("{error}"))
}
