use crate::{
  Document, WriteDocument, document::deserialize_object,
  msgpack,
};
use anyhow::{Context, Result, bail};
use serde::{
  Deserialize, Deserializer, Serialize, de::DeserializeOwned,
};
use serde_json::value::RawValue;
use sousarc_model::{
  CollectionResponse, CreatePage, DocumentHeader, EditSnapshot,
  Entry, Hit, MoveEntries, MovePage, MovePageConflict,
  MovePageReceipt, ReorderEntries, SaveReceipt, Tree,
  UpdateDocument, Workshop,
};
use sousarc_search::{
  Analyzer, SearchDocument, SearchRequest, Token,
};
use wasm_bindgen::prelude::*;

mod references;

#[derive(Deserialize)]
#[wasm_bindgen]
pub struct BookSearchSnapshot {
  revision: String,
  documents: Vec<SearchDocument>,
}

#[wasm_bindgen]
impl BookSearchSnapshot {
  #[wasm_bindgen(constructor)]
  pub fn new(
    json: &[u8],
  ) -> Result<BookSearchSnapshot, JsValue> {
    serde_json::from_slice(json).map_err(search_error)
  }

  #[wasm_bindgen(getter)]
  pub fn revision(&self) -> String {
    self.revision.clone()
  }

  #[wasm_bindgen(getter)]
  pub fn document_count(&self) -> usize {
    self.documents.len()
  }

  pub fn search(
    &self,
    request_json: &str,
    analyze: Option<js_sys::Function>,
  ) -> Result<JsValue, JsValue> {
    let request: SearchRequest =
      serde_json::from_str(request_json)
        .map_err(search_error)?;
    let analyzer = analyze.map(JsAnalyzer);
    let analyzer =
      analyzer.as_ref().map(|value| value as &dyn Analyzer);
    let response =
      sousarc_search::run(&request, &self.documents, analyzer)
        .map_err(search_error)?;
    to_js(&response).map_err(search_error)
  }
}

struct JsAnalyzer(js_sys::Function);

impl Analyzer for JsAnalyzer {
  fn analyze(&self, text: &str) -> Result<Vec<Token>, String> {
    let tokens = self
      .0
      .call1(&JsValue::UNDEFINED, &JsValue::from_str(text))
      .map_err(|_| "Lindera tokenization failed".to_string())?;
    serde_wasm_bindgen::from_value(tokens)
      .map_err(|error| error.to_string())
  }
}

fn search_error(error: impl std::fmt::Display) -> JsValue {
  js_sys::Error::new(&error.to_string()).into()
}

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
    "collection" => to_js(&msgpack::object_with_arrays::<
      CollectionResponse,
    >(bytes, &["items", "tags"])?),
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
pub fn validate_draft_body(
  value: JsValue,
) -> Result<JsValue, JsValue> {
  let result = parse_object::<crate::document::Body>(&value)
    .and_then(crate::document::Body::validate_draft)
    .and_then(|body| to_js(&body));
  result
    .map_err(|error| JsValue::from_str(&format!("{error:#}")))
}

#[wasm_bindgen]
#[cfg(feature = "formula-metrics")]
pub fn measure_functions(
  value: JsValue,
  direct: bool,
) -> Result<JsValue, JsValue> {
  parse_object::<Document>(&value)
    .and_then(|doc| to_js(&doc.measure_functions(direct)))
    .map_err(|error| JsValue::from_str(&format!("{error:#}")))
}

#[wasm_bindgen]
pub fn preview_function(
  value: JsValue,
  key: String,
  source: String,
) -> Result<JsValue, JsValue> {
  parse_object::<crate::document::Body>(&value)
    .and_then(crate::document::Body::validate_draft)
    .and_then(|body| body.preview(key, &source))
    .and_then(|preview| to_js(&preview))
    .map_err(|error| JsValue::from_str(&format!("{error:#}")))
}

#[wasm_bindgen]
pub fn evaluate_functions(
  value: JsValue,
  preview_key: Option<String>,
  preview_source: Option<String>,
) -> Result<JsValue, JsValue> {
  parse_object::<crate::document::Body>(&value)
    .and_then(crate::document::Body::validate_draft)
    .and_then(|body| {
      body.evaluate_draft(preview_key, preview_source)
    })
    .and_then(|results| to_js(&results))
    .map_err(|error| JsValue::from_str(&format!("{error:#}")))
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
    "moveEntries" => encode_request::<MoveEntries>(value),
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
struct WriteBody(WriteDocument);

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
  let request: T = parse_object(&value)?;
  rmp_serde::to_vec_named(&request)
    .context("encode write request")
}

fn parse_object<T: DeserializeOwned>(
  value: &JsValue,
) -> Result<T> {
  // 名前・未知フィールド・入れ子の深さも検査する。JS の struct 専用デシリアライザは
  // 型に列挙されたプロパティだけを読むため、ここでは JSON の名前付きマップを読む。
  let text = js_sys::JSON::stringify(value)
    .map_err(|_| anyhow::anyhow!("invalid write request"))?
    .as_string()
    .context("expected a write request object")?;
  let mut input = serde_json::Deserializer::from_str(&text);
  let request: T = deserialize_object(&mut input)?;
  input.end()?;
  Ok(request)
}

fn to_js(value: &impl Serialize) -> Result<JsValue> {
  value
    .serialize(
      &serde_wasm_bindgen::Serializer::json_compatible(),
    )
    .map_err(|error| anyhow::anyhow!("{error}"))
}
