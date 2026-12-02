use crate::{Document, document::deserialize_object, msgpack};
use anyhow::{Context, Result, bail};
use serde::{
  Deserialize, Deserializer, Serialize, de::DeserializeOwned,
};
use serde_json::value::RawValue;
use sousarc_model::{
  CreatePage, DocumentHeader, EditSnapshot, Entry, Hit,
  MovePage, MovePageConflict, MovePageReceipt, ReorderEntries,
  SaveReceipt, Tree, UpdateDocument, Workshop,
};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn summary_units(source: &str) -> usize {
  crate::summary_units(source)
}

#[wasm_bindgen]
pub fn analyze_overview(
  source: &str,
) -> Result<JsValue, JsValue> {
  crate::try_analyze_overview(source)
    .and_then(|overview| to_js(&overview))
    .map_err(|error| {
      js_sys::Error::new(&error.to_string()).into()
    })
}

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
    "libraryResult" => to_js(&msgpack::object_with_arrays::<
      sousarc_model::LibraryResult,
    >(bytes, &["deleted"])?),
    "workshops" => to_js(&msgpack::array::<Workshop>(bytes)?),
    "tree" => to_js(&msgpack::object_with_arrays::<Tree>(
      bytes,
      &["entries", "order_versions"],
    )?),
    "movePageReceipt" => to_js(&msgpack::object_with_arrays::<
      MovePageReceipt,
    >(
      bytes, &["suspended_tags"]
    )?),
    "movePageConflict" => {
      to_js(&msgpack::object_with_arrays::<MovePageConflict>(
        bytes,
        &["conflicts"],
      )?)
    }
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
    "library" => {
      encode_request::<sousarc_model::LibraryCommand>(value)
    }
    "movePage" => encode_request::<MovePage>(value),
    "reorder" => encode_request::<ReorderEntries>(value),
    "create" => encode_request::<CreatePage<WriteBody>>(value),
    "update" => {
      encode_request::<UpdateDocument<WriteBody>>(value)
    }
    _ => Err(anyhow::anyhow!("unknown SSDF write kind")),
  };
  result
    .map_err(|error| JsValue::from_str(&format!("{error:#}")))
}

// 入力の本文を独立した JSON 文書として読み、外側の DTO で SSDF の深さを1段消費しない。
#[derive(Serialize)]
#[serde(transparent)]
struct WriteBody(Document);

impl<'de> Deserialize<'de> for WriteBody {
  fn deserialize<D: Deserializer<'de>>(
    input: D,
  ) -> Result<Self, D::Error> {
    let body = <&RawValue>::deserialize(input)?;
    serde_json::from_str(body.get())
      .map(Self)
      .map_err(serde::de::Error::custom)
  }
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
