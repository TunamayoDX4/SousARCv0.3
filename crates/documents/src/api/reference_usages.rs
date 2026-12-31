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
  http::{StatusCode, header},
  response::IntoResponse,
};
use exports::{ExportTotal, Totals};
use serde::{
  Deserialize, Deserializer, Serialize,
  de::{
    Error, MapAccess, Visitor, value::MapAccessDeserializer,
  },
};
use sha2::{Digest, Sha256};
use sousarc_store::Batch;
use std::fmt;
use uuid::Uuid;

mod exports;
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

enum View {
  // Older callers expect usage totals alongside their first locations.
  Combined,
  Locations,
  Exports {
    after: Option<String>,
    search: String,
  },
}

struct Request {
  view: View,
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
      view: Option<String>,
      #[serde(default, deserialize_with = "present")]
      after: Option<String>,
      #[serde(default, deserialize_with = "present")]
      search: Option<String>,
      #[serde(default, deserialize_with = "present")]
      export_id: Option<String>,
      #[serde(default, deserialize_with = "present")]
      kind: Option<Kind>,
      #[serde(default, deserialize_with = "present")]
      offset: Option<usize>,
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
        let view = match fields.view.as_deref() {
          Some("exports")
            if fields.offset.is_none()
              && fields.kind.is_none()
              && fields.export_id.is_none()
              && fields.after.as_ref().is_none_or(|id| {
                canonical_key(id).is_some()
                  && fields.version.is_some()
              })
              && fields
                .search
                .as_ref()
                .is_none_or(|q| q.chars().count() <= 128) =>
          {
            View::Exports {
              after: fields.after,
              search: fields.search.unwrap_or_default(),
            }
          }
          None | Some("locations")
            if fields.after.is_none()
              && fields.search.is_none() =>
          {
            if fields.view.is_some() {
              View::Locations
            } else {
              View::Combined
            }
          }
          _ => {
            return Err(M::Error::custom("invalid usage view"));
          }
        };
        Ok(Request {
          view,
          document: canonical_key(&fields.document)
            .ok_or_else(|| {
              M::Error::custom("invalid document")
            })?,
          export_id: fields.export_id,
          kind: fields.kind,
          offset: fields.offset.unwrap_or_default(),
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
  title: super::DisplayTitle,
  revision: String,
  document_total: usize,
  #[serde(flatten)]
  occurrence: Occurrence,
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
  #[serde(skip_serializing_if = "Option::is_none")]
  exports: Option<Vec<ExportTotal>>,
  #[serde(skip_serializing_if = "std::ops::Not::not")]
  exports_truncated: bool,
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

  if let View::Exports { after, search } = &request.view {
    return exports::read(
      state,
      access.owner,
      catalog,
      request,
      version,
      after.as_deref(),
      search,
    )
    .await;
  }
  let mut page = Page {
    document,
    version,
    offset: request.offset,
    limit: request.limit,
    total: 0,
    documents: 0,
    imports: 0,
    retrieves: 0,
    exports: None,
    exports_truncated: false,
    items: Vec::new(),
  };
  let mut preview = matches!(request.view, View::Combined)
    .then(|| Totals::new(100));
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
      for occurrence in occurrences {
        match &occurrence.usage {
          Usage::Import { export_id } => {
            page.imports += 1;
            if let Some(totals) = &mut preview {
              totals.record(export_id, Some(consumer));
            }
          }
          Usage::Retrieve { .. } => page.retrieves += 1,
        }
        if page.total >= page.offset
          && page.items.len() < page.limit
        {
          page.items.push(Item {
            document: consumer,
            title: title.into(),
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
  if let Some(totals) = preview {
    let (exports, more) = totals.finish();
    page.exports = Some(exports);
    page.exports_truncated = more;
  }
  let mut response = respond(&page)?;
  if page.exports_truncated {
    response
      .extensions_mut()
      .insert(crate::observe::Partial);
  }
  Ok(response)
}

fn respond(page: &impl Serialize) -> ApiResult {
  let body =
    serde_json::to_vec(page).context("encode usage page")?;
  if body.len() > 4 * 1024 * 1024 {
    return Err(ApiError(StatusCode::PAYLOAD_TOO_LARGE));
  }
  Ok(
    ([(header::CONTENT_TYPE, "application/json")], body)
      .into_response(),
  )
}
