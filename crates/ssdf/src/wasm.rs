use crate::{Document, document::deserialize_object, msgpack};
use anyhow::{Context, Result, bail};
use serde::{Serialize, de::DeserializeOwned};
use sousarc_model::{
  CreatePage, DocumentHeader, EditSnapshot, Entry, Hit,
  SaveReceipt, Tree, UpdateDocument, Workshop,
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
    "editSnapshot" => {
      to_js(&msgpack::object::<EditSnapshot<Document>>(bytes)?)
    }
    "saveReceipt" => {
      to_js(&msgpack::object::<SaveReceipt>(bytes)?)
    }
    _ => bail!("unknown SSDF decode kind"),
  }
}

#[wasm_bindgen]
pub fn encode_write(
  kind: &str,
  value: JsValue,
) -> Result<Vec<u8>, JsValue> {
  let result = match kind {
    "create" => encode_request::<CreatePage<Document>>(value),
    "update" => {
      encode_request::<UpdateDocument<Document>>(value)
    }
    _ => Err(anyhow::anyhow!("unknown SSDF write kind")),
  };
  result
    .map_err(|error| JsValue::from_str(&format!("{error:#}")))
}

fn encode_request<T: DeserializeOwned + Serialize>(
  value: JsValue,
) -> Result<Vec<u8>> {
  // 名前・未知フィールド・入れ子の深さも検査する。JS の struct 専用デシリアライザは
  // 型に列挙されたプロパティだけを読むため、ここでは JSON の名前付きマップを読む。
  let text = js_sys::JSON::stringify(&value)
    .map_err(|_| anyhow::anyhow!("invalid write request"))?
    .as_string()
    .context("expected a write request object")?;
  let mut input = serde_json::Deserializer::from_str(&text);
  let request: T = deserialize_object(&mut input)?;
  input.end()?;
  rmp_serde::to_vec_named(&request)
    .context("encode write request")
}

fn to_js(value: &impl Serialize) -> Result<JsValue> {
  value
    .serialize(
      &serde_wasm_bindgen::Serializer::json_compatible(),
    )
    .map_err(|error| anyhow::anyhow!("{error}"))
}
