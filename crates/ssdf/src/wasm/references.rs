use super::{parse_object, search_error, to_js};
use crate::{
  Document,
  document::Body,
  resolution::{Preview, Resolver, Source},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::value::RawValue;
use std::sync::Arc;
use uuid::Uuid;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct ReferenceSession(Resolver);

#[wasm_bindgen]
impl ReferenceSession {
  /// The root can be an unsaved draft. Its index always uses its own
  /// current headings and does not require a network lookup.
  #[wasm_bindgen(constructor)]
  pub fn new(
    document_key: &str,
    body: JsValue,
    refs: JsValue,
  ) -> Result<ReferenceSession, JsValue> {
    let key = if document_key.is_empty() {
      Uuid::nil()
    } else {
      Uuid::parse_str(document_key).map_err(search_error)?
    };
    let draft = parse_object::<Body>(&body)
      .and_then(Body::validate_draft)
      .map_err(search_error)?;
    let nodes =
      parse_list::<Preview>(&refs).map_err(search_error)?;
    Resolver::preview(key, draft, nodes)
      .map(ReferenceSession)
      .map_err(search_error)
  }

  #[wasm_bindgen(js_name=calculation)]
  pub fn calculation(
    document_key: &str,
    body: JsValue,
    key: Option<String>,
    source: Option<String>,
  ) -> Result<ReferenceSession, JsValue> {
    let document = if document_key.is_empty() {
      Uuid::nil()
    } else {
      Uuid::parse_str(document_key).map_err(search_error)?
    };
    let draft = parse_object::<Body>(&body)
      .and_then(Body::validate_draft)
      .map_err(search_error)?;
    let preview = match (key, source) {
      (Some(k), Some(s)) => Some((k, s)),
      (None, None) => None,
      _ => return Err(search_error("incomplete preview")),
    };
    Resolver::calculation(document, draft, preview)
      .map(ReferenceSession)
      .map_err(search_error)
  }

  /// Each input record answers one pending request. Only the worker
  /// manages opaque versions, fetches and session invalidation.
  pub fn step(
    &mut self,
    sources: JsValue,
  ) -> Result<JsValue, JsValue> {
    for row in parse_list::<BrowserSource>(&sources)
      .map_err(search_error)?
    {
      row.provide(&mut self.0).map_err(search_error)?;
    }
    self
      .0
      .step()
      .and_then(|step| to_js(&step))
      .map_err(search_error)
  }
}

fn parse_list<T: DeserializeOwned>(
  input: &JsValue,
) -> Result<Vec<T>> {
  let text = js_sys::JSON::stringify(input)
    .map_err(|_| anyhow::anyhow!("invalid reference input"))?
    .as_string()
    .context("expected an array")?;
  Ok(serde_json::from_str(&text)?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BrowserSource {
  key: Uuid,
  #[serde(default)]
  limited: bool,
  title: Option<String>,
  version: Option<String>,
  body: Option<Box<RawValue>>,
}

impl BrowserSource {
  fn provide(self, resolver: &mut Resolver) -> Result<()> {
    let Some(title) = self.title else {
      ensure!(
        self.version.is_none() && self.body.is_none(),
        "unexpected source fields"
      );
      return if self.limited {
        resolver.limit(self.key)
      } else {
        resolver.provide(self.key, None)
      };
    };
    ensure!(
      !self.limited
        && self.version.is_some_and(|v| !v.is_empty()),
      "missing source version"
    );
    // Decode each document independently, at the full SSDF depth limit.
    let body = self
      .body
      .map(|raw| serde_json::from_str::<Document>(raw.get()))
      .transpose()?
      .map(Arc::new);
    resolver.provide(self.key, Some(Source { title, body }))
  }
}

/// Both the selection dialog and the resolver use SSDF grapheme boundaries.
#[wasm_bindgen]
pub fn range_basis(
  document: &str,
  body: JsValue,
  target: JsValue,
) -> Result<String, JsValue> {
  let document =
    Uuid::parse_str(document).map_err(search_error)?;
  let body = parse_object::<Body>(&body)
    .and_then(Body::validate_draft)
    .map_err(search_error)?;
  let target =
    parse_object::<crate::reference::Target>(&target)
      .map_err(search_error)?;
  Document(body)
    .range_basis(document, &target)
    .ok_or_else(|| search_error("範囲を再選択してください"))
}
