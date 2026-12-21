//! Browser-only, direct uses of a saved document across the visible catalog.
use super::{ApiError, ApiResult, DocumentState, Owner};
use crate::{
  catalog::Catalog,
  external::{
    AuthorityAccess, Generations, canonical_key, stable_read,
  },
  index::{
    self,
    usages::{self, Occurrence, Usage},
  },
};
use anyhow::Context;
use axum::{
  Json, Router,
  extract::{
    DefaultBodyLimit, State, rejection::JsonRejection,
  },
  http::StatusCode,
  response::IntoResponse,
};
use serde::{
  Deserialize, Deserializer, Serialize,
  de::{
    Error, MapAccess, Visitor, value::MapAccessDeserializer,
  },
};
use sha2::{Digest, Sha256};
use sousarc_store::Batch;
use std::{
  collections::{BTreeMap, HashSet},
  fmt,
};
use uuid::Uuid;

#[cfg(test)]
mod tests;

pub(super) fn routes() -> Router<DocumentState> {
  Router::new().route(
    "/reference-usages",
    sousarc_transport::query::json_query(query)
      .layer(DefaultBodyLimit::max(8 * 1024)),
  )
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "snake_case", try_from = "String")]
enum Kind {
  Import,
  Retrieve,
}

impl TryFrom<String> for Kind {
  type Error = &'static str;
  fn try_from(value: String) -> Result<Self, Self::Error> {
    match value.as_str() {
      "import" => Ok(Self::Import),
      "retrieve" => Ok(Self::Retrieve),
      _ => Err("invalid reference kind"),
    }
  }
}

struct Request {
  document: Uuid,
  export_id: Option<String>,
  kind: Option<Kind>,
  offset: usize,
  limit: usize,
  version: Option<String>,
}

fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
  input: D,
) -> Result<Option<T>, D::Error> {
  T::deserialize(input).map(Some)
}

impl<'de> Deserialize<'de> for Request {
  fn deserialize<D: Deserializer<'de>>(
    input: D,
  ) -> Result<Self, D::Error> {
    // Require named fields and reject duplicate, unknown and null properties.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Fields {
      document: String,
      #[serde(default, deserialize_with = "present")]
      export_id: Option<String>,
      #[serde(default, deserialize_with = "present")]
      kind: Option<Kind>,
      #[serde(default)]
      offset: usize,
      #[serde(default, deserialize_with = "present")]
      limit: Option<usize>,
      #[serde(default, deserialize_with = "present")]
      version: Option<String>,
    }

    struct Object;
    impl<'de> Visitor<'de> for Object {
      type Value = Request;
      fn expecting(
        &self,
        f: &mut fmt::Formatter,
      ) -> fmt::Result {
        f.write_str("reference usage request object")
      }
      fn visit_map<M: MapAccess<'de>>(
        self,
        map: M,
      ) -> Result<Request, M::Error> {
        let fields =
          Fields::deserialize(MapAccessDeserializer::new(map))?;
        let limit = fields.limit.unwrap_or(50);
        if !(1..=100).contains(&limit)
          || fields.export_id.as_deref().is_some_and(|id| {
            canonical_key(id).is_none()
              || fields.kind == Some(Kind::Retrieve)
          })
        {
          return Err(M::Error::custom(
            "invalid usage filter or limit",
          ));
        }
        Ok(Request {
          document: canonical_key(&fields.document)
            .ok_or_else(|| {
              M::Error::custom("invalid document")
            })?,
          export_id: fields.export_id,
          kind: fields.kind,
          offset: fields.offset,
          limit,
          version: fields.version,
        })
      }
    }
    input.deserialize_map(Object)
  }
}

impl Request {
  fn matches(&self, occurrence: &Occurrence) -> bool {
    match &occurrence.usage {
      Usage::Import { export_id } => {
        self.kind != Some(Kind::Retrieve)
          && self
            .export_id
            .as_ref()
            .is_none_or(|id| id == export_id)
      }
      Usage::Retrieve { .. } => {
        self.kind != Some(Kind::Import)
          && self.export_id.is_none()
      }
    }
  }
}

#[derive(Serialize)]
struct Item {
  document: Uuid,
  title: String,
  revision: String,
  document_total: usize,
  #[serde(flatten)]
  occurrence: Occurrence,
}

#[derive(Serialize)]
struct ExportTotal {
  export_id: String,
  documents: usize,
  total: usize,
}

#[derive(Serialize)]
struct Page {
  document: Uuid,
  version: String,
  offset: usize,
  limit: usize,
  total: usize,
  documents: usize,
  imports: usize,
  retrieves: usize,
  exports: Vec<ExportTotal>,
  items: Vec<Item>,
}

async fn query(
  owner: Owner,
  access: AuthorityAccess,
  State(state): State<DocumentState>,
  request: Result<Json<Request>, JsonRejection>,
) -> ApiResult {
  let session = &access.grant;
  if !session.read
    || session.target.is_some()
    || session.checks.is_empty()
    || access.owner != owner.key
    || session.user.id != owner.id
  {
    return Err(ApiError(StatusCode::FORBIDDEN));
  }
  let Json(request) =
    request.map_err(|error| match error.status() {
      status @ (StatusCode::PAYLOAD_TOO_LARGE
      | StatusCode::UNSUPPORTED_MEDIA_TYPE) => ApiError(status),
      _ => ApiError(StatusCode::BAD_REQUEST),
    })?;

  // A cold index can require a persistent rebuild. Check the session
  // before starting it as well as in stable_read's final comparison.
  let checks = Batch {
    checks: session.checks.clone(),
    ..Batch::default()
  };
  if !state
    .store
    .commit_before(checks, Some(session.expires_at))
    .await?
  {
    return Err(ApiError(StatusCode::UNAUTHORIZED));
  }
  let state = &state;
  let request = &request;
  let access = &access;
  stable_read(
    state,
    owner.key,
    Some(session),
    |catalog, generations| async move {
      read(state, access, &catalog, generations, request).await
    },
  )
  .await
}

async fn read(
  state: &DocumentState,
  access: &AuthorityAccess,
  catalog: &Catalog,
  generations: Generations,
  request: &Request,
) -> ApiResult {
  let document = request.document;
  catalog.entry(document).ok_or(ApiError::NOT_FOUND)?;
  // Both generations cover consumer visibility, titles, order and body
  // changes. The same snapshot token can be used to drill into an export.
  let mut hash = Sha256::new();
  hash.update(b"sousarc-reference-usages-v1");
  hash.update(
    serde_json::to_vec(&(
      access.owner,
      &access.grant.grant_id,
      document,
      catalog.version(document).revision,
      &generations.owner,
      &generations.global,
    ))
    .context("encode usage version")?,
  );
  let version = format!("{:x}", hash.finalize());
  if request
    .version
    .as_ref()
    .is_some_and(|expected| expected != &version)
  {
    return Err(ApiError(StatusCode::CONFLICT));
  }
  index::ensure_current(
    &state.store,
    access.owner,
    state.max_bytes,
  )
  .await?;

  let mut page = Page {
    document,
    version,
    offset: request.offset,
    limit: request.limit,
    total: 0,
    documents: 0,
    imports: 0,
    retrieves: 0,
    exports: Vec::new(),
    items: Vec::new(),
  };
  let mut exports = BTreeMap::<String, ExportTotal>::new();
  usages::visit(
    &state.store,
    access.owner,
    catalog,
    document,
    |consumer, title, mut occurrences| {
      occurrences.retain(|item| request.matches(item));
      if occurrences.is_empty() {
        return;
      }
      page.documents += 1;
      let document_total = occurrences.len();
      let mut seen = HashSet::new();
      for occurrence in occurrences {
        match &occurrence.usage {
          Usage::Import { export_id } => {
            page.imports += 1;
            let count = exports
              .entry(export_id.clone())
              .or_insert_with_key(|id| ExportTotal {
                export_id: id.clone(),
                documents: 0,
                total: 0,
              });
            count.total += 1;
            if seen.insert(export_id.clone()) {
              count.documents += 1;
            }
          }
          Usage::Retrieve { .. } => page.retrieves += 1,
        }
        if page.total >= page.offset
          && page.items.len() < page.limit
        {
          page.items.push(Item {
            document: consumer,
            title: title.to_owned(),
            revision: catalog
              .version(consumer)
              .revision
              .to_string(),
            document_total,
            occurrence,
          });
        }
        page.total += 1;
      }
    },
  )
  .await?;
  page.exports = exports.into_values().collect();
  Ok(Json(page).into_response())
}
