//! Browser-only diagnostics for a Book's saved documents.
use super::{ApiError, ApiResult, DocumentState, Owner};
use crate::{
  catalog::Catalog,
  external::{
    AuthorityAccess, Generations, canonical_key, stable_read,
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
use serde::{
  Deserialize, Deserializer, Serialize,
  de::{
    Error, MapAccess, Visitor, value::MapAccessDeserializer,
  },
};
use sha2::{Digest, Sha256};
use sousarc_model::Kind;
use sousarc_ssdf::resolution::Issue;
use sousarc_store::Batch;
use std::fmt;
use uuid::Uuid;

mod scan;
#[cfg(test)]
mod tests;

const MAX_RESPONSE: usize = 512 * 1024;

pub(super) fn routes() -> Router<DocumentState> {
  Router::new().route(
    "/reference-health",
    sousarc_transport::query::json_query(query)
      .layer(DefaultBodyLimit::max(8 * 1024)),
  )
}

struct Request {
  book: Uuid,
  offset: usize,
  limit: usize,
  version: Option<String>,
}

impl<'de> Deserialize<'de> for Request {
  fn deserialize<D: Deserializer<'de>>(
    input: D,
  ) -> Result<Self, D::Error> {
    fn default_limit() -> usize {
      50
    }
    fn version<'de, D: Deserializer<'de>>(
      input: D,
    ) -> Result<Option<String>, D::Error> {
      String::deserialize(input).map(Some)
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Fields {
      book: String,
      #[serde(default)]
      offset: usize,
      #[serde(default = "default_limit")]
      limit: usize,
      #[serde(default, deserialize_with = "version")]
      version: Option<String>,
    }

    // Do not accept positional arrays, duplicate fields or explicit nulls.
    struct Object;
    impl<'de> Visitor<'de> for Object {
      type Value = Request;
      fn expecting(
        &self,
        f: &mut fmt::Formatter,
      ) -> fmt::Result {
        f.write_str("reference health request object")
      }
      fn visit_map<M: MapAccess<'de>>(
        self,
        map: M,
      ) -> Result<Request, M::Error> {
        let fields =
          Fields::deserialize(MapAccessDeserializer::new(map))?;
        if !(1..=100).contains(&fields.limit) {
          return Err(M::Error::custom("invalid limit"));
        }
        Ok(Request {
          book: canonical_key(&fields.book)
            .ok_or_else(|| M::Error::custom("invalid book"))?,
          offset: fields.offset,
          limit: fields.limit,
          version: fields.version,
        })
      }
    }
    input.deserialize_map(Object)
  }
}

#[derive(Serialize)]
struct Location {
  document: Uuid,
  title: String,
  revision: String,
  anchor: String,
}

impl Location {
  fn new(
    catalog: &Catalog,
    document: Uuid,
    anchor: String,
  ) -> Self {
    let row =
      catalog.entry(document).expect("visible document");
    // Bound even legacy titles before repeating them at every insertion.
    let mut chars = row.entry.title.chars();
    let mut title: String = chars.by_ref().take(256).collect();
    if chars.next().is_some() {
      title.push('…');
    }
    Self {
      document,
      title,
      anchor,
      revision: catalog.version(document).revision.to_string(),
    }
  }
}

#[derive(Serialize)]
struct Formula {
  #[serde(flatten)]
  location: Location,
  cell: String,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Category {
  Broken,
  Formula,
  Empty,
  Unchecked,
}

#[derive(Serialize)]
enum HealthIssue {
  #[serde(rename = "invalid_link")]
  InvalidLink,
  #[serde(untagged)]
  Reference(Issue),
}

#[derive(Serialize)]
struct Item {
  #[serde(flatten)]
  location: Location,
  key: String,
  kind: &'static str,
  category: Category,
  issue: HealthIssue,
  message: &'static str,
  #[serde(skip_serializing_if = "Option::is_none")]
  source: Option<Formula>,
}

#[derive(Serialize)]
struct Page {
  book: Uuid,
  version: String,
  offset: usize,
  limit: usize,
  total: usize,
  documents: usize,
  unchecked: usize,
  items: Vec<Item>,
}

impl Page {
  fn push(&mut self, item: impl FnOnce() -> Item) {
    self.total += 1;
    if self.total > self.offset && self.items.len() < self.limit
    {
      self.items.push(item());
    }
  }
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

  // Check before starting expensive evaluations as well as at publication.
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
  let book = request.book;
  catalog
    .entry(book)
    .filter(|row| row.entry.kind == Kind::Book)
    .ok_or(ApiError::NOT_FOUND)?;
  let mut hash = Sha256::new();
  hash.update(b"sousarc-reference-health-v4");
  hash.update(
    serde_json::to_vec(&(
      access.owner,
      &access.grant.grant_id,
      book,
      &generations.owner,
      &generations.global,
      state.max_bytes,
    ))
    .context("encode health version")?,
  );

  let mut page = Page {
    book,
    version: String::new(),
    offset: request.offset,
    limit: request.limit,
    total: 0,
    documents: 0,
    unchecked: 0,
    items: Vec::new(),
  };
  let mut scan =
    scan::Scan::new(state, access.owner, catalog, &mut hash);
  for (key, row) in catalog.visible() {
    if catalog.containing_book(key, &row.entry) == Some(book) {
      page.documents += 1;
      if !scan.inspect(key, &mut page).await? {
        page.unchecked += 1;
      }
    }
  }
  page.version = format!("{:x}", hash.finalize());
  if request
    .version
    .as_ref()
    .is_some_and(|v| v != &page.version)
  {
    return Err(ApiError(StatusCode::CONFLICT));
  }
  let body =
    serde_json::to_vec(&page).context("encode health page")?;
  if body.len() > MAX_RESPONSE {
    return Err(ApiError(StatusCode::PAYLOAD_TOO_LARGE));
  }
  Ok(
    ([(header::CONTENT_TYPE, "application/json")], body)
      .into_response(),
  )
}
