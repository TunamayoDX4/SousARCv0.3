//! One independent, ID-ordered window of current and detached exports.
use super::{
  ApiError, ApiResult, Catalog, DocumentState, Request, Usage,
  respond, usages,
};
use anyhow::Context;
use serde::Serialize;
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Serialize)]
pub(super) struct ExportTotal {
  export_id: String,
  documents: usize,
  total: usize,
  #[serde(skip)]
  last_document: Option<Uuid>,
}

pub(super) struct Totals {
  limit: usize,
  rows: BTreeMap<String, ExportTotal>,
  more: bool,
}

impl Totals {
  pub(super) fn new(limit: usize) -> Self {
    Self {
      limit,
      rows: BTreeMap::new(),
      more: false,
    }
  }

  // Keep only the smallest matching IDs. The greatest retained ID
  // only decreases after the window fills, so an evicted ID can never
  // return and no counts are lost for IDs in the final window.
  pub(super) fn record(
    &mut self,
    id: &str,
    consumer: Option<Uuid>,
  ) {
    if self.rows.len() == self.limit
      && !self.rows.contains_key(id)
    {
      self.more = true;
      if id > self.rows.last_key_value().unwrap().0.as_str() {
        return;
      }
      self.rows.pop_last();
    }
    let row = self
      .rows
      .entry(id.to_owned())
      .or_insert_with_key(|id| ExportTotal {
        export_id: id.clone(),
        documents: 0,
        total: 0,
        last_document: None,
      });
    if let Some(document) = consumer {
      row.total += 1;
      // The index visits one posting per visible consumer.
      if row.last_document != Some(document) {
        row.documents += 1;
        row.last_document = Some(document);
      }
    }
  }

  pub(super) fn finish(self) -> (Vec<ExportTotal>, bool) {
    (self.rows.into_values().collect(), self.more)
  }
}

#[derive(Serialize)]
struct ExportPage<'a> {
  document: Uuid,
  version: String,
  limit: usize,
  #[serde(skip_serializing_if = "Option::is_none")]
  after: Option<&'a str>,
  search: &'a str,
  more: bool,
  exports: Vec<ExportTotal>,
  // SSDF bounds this dictionary to 256 names of up to 128 characters.
  // Locations can refer to IDs outside the current candidate window.
  definitions: BTreeMap<String, String>,
}

pub(super) async fn read(
  state: &DocumentState,
  owner: Uuid,
  catalog: &Catalog,
  request: &Request,
  version: String,
  after: Option<&str>,
  search: &str,
) -> ApiResult {
  let document = request.document;
  let limit = request.limit;
  let key = catalog
    .visible_body_key(owner, document)
    .ok_or(ApiError::NOT_FOUND)?;
  let definitions: BTreeMap<String, String> =
    if let Some(bytes) = state.store.get(&key).await? {
      let max_bytes = state.max_bytes;
      crate::observe::spawn_blocking(move || {
        let body = sousarc_ssdf::unpack(&bytes, max_bytes)?;
        Ok::<_, anyhow::Error>(
          body
            .exports()
            .iter()
            .map(|e| (e.id.clone(), e.name.clone()))
            .collect(),
        )
      })
      .await
      .context("join export definitions")??
    } else {
      BTreeMap::new()
    };
  let matches = |id: &str| {
    after.is_none_or(|cursor| id > cursor)
      && (id.contains(search)
        || definitions
          .get(id)
          .is_some_and(|name| name.contains(search)))
  };
  let mut totals = Totals::new(limit);
  for id in definitions.keys() {
    if matches(id) {
      totals.record(id, None);
    }
  }
  usages::visit(
    &state.store,
    owner,
    catalog,
    document,
    |consumer, _, occurrences| {
      for item in occurrences {
        if let Usage::Import { export_id } = item.usage
          && matches(&export_id)
        {
          totals.record(&export_id, Some(consumer));
        }
      }
    },
  )
  .await?;
  let (exports, more) = totals.finish();
  respond(&ExportPage {
    document,
    version,
    limit,
    after,
    search,
    more,
    exports,
    definitions,
  })
}
