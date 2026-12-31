mod collection;
mod reference_health;
mod reference_sources;
mod reference_usages;

use crate::{
  catalog::{
    Catalog, EntryRow, Namespace, encode, owner_key, parse_key,
    workshops,
  },
  search,
};
use anyhow::{Context, ensure};
use axum::{
  Router,
  extract::{FromRequestParts, Path, Query, State},
  http::{HeaderValue, StatusCode, header, request::Parts},
  middleware,
  response::{IntoResponse, Response},
  routing::get,
};
use serde::{Deserialize, Serialize};
use sousarc_lindera::DictionaryAnalyzer;
use sousarc_model::{
  DocumentHeader, Entry, GroupVersion, Kind, Scope, User,
  Workshop,
};
use sousarc_store::SharedStore;
use std::{collections::HashSet, sync::Arc};
use uuid::Uuid;

// Bound even legacy titles before repeating them at every insertion.
#[derive(Serialize)]
#[serde(transparent)]
struct DisplayTitle(String);

impl From<&str> for DisplayTitle {
  fn from(value: &str) -> Self {
    let mut chars = value.chars();
    let mut title: String = chars.by_ref().take(256).collect();
    if chars.next().is_some() {
      title.push('…');
    }
    Self(title)
  }
}

#[derive(Clone)]
pub(crate) struct DocumentState {
  pub(crate) store: SharedStore,
  pub(crate) max_bytes: usize,
  pub(crate) max_relation_hops: std::num::NonZeroU32,
  pub(crate) dictionary: Option<Arc<DictionaryAnalyzer>>,
}

/// 権威サーバーが `/api/v1` に配置し、認証した利用者を渡す文書ルート。
pub fn router(store: SharedStore, max_bytes: usize) -> Router {
  router_with_dictionary(store, max_bytes, None)
}

/// Configures the dictionary used for scoped search and snapshot revisions.
pub fn router_with_dictionary(
  store: SharedStore,
  max_bytes: usize,
  dictionary: Option<Arc<DictionaryAnalyzer>>,
) -> Router {
  Router::new()
    .route("/workshops", get(list_workshops))
    .route("/workshops/{key}/tree", get(workshop_tree))
    .route("/documents/{key}", get(document))
    .route("/documents/{key}/collection", get(collection::read))
    .route("/document-header", get(document_header))
    .route("/tags/{key}/documents", get(tag_documents))
    .merge(reference_health::routes())
    .merge(reference_sources::routes())
    .merge(reference_usages::routes())
    .layer(middleware::from_fn_with_state(
      crate::observe::Read(
        sousarc_logging::Operation::DocumentRead,
        sousarc_logging::Stage::Read,
      ),
      crate::observe::read,
    ))
    .merge(crate::external::batch::web_routes())
    .merge(search::routes())
    .layer(middleware::map_response(no_store))
    .with_state(DocumentState {
      store,
      max_bytes,
      max_relation_hops:
        sousarc_model::external::default_max_relation_hops(),
      dictionary,
    })
}

pub(crate) async fn no_store(
  mut response: Response,
) -> Response {
  response.headers_mut().insert(
    header::CACHE_CONTROL,
    HeaderValue::from_static("no-store"),
  );
  response
}

pub(crate) struct Owner {
  pub(crate) key: Uuid,
  pub(crate) id: String,
}

impl<S: Send + Sync> FromRequestParts<S> for Owner {
  type Rejection = StatusCode;

  async fn from_request_parts(
    parts: &mut Parts,
    _: &S,
  ) -> Result<Self, Self::Rejection> {
    let user = parts
      .extensions
      .get::<User>()
      .ok_or(StatusCode::UNAUTHORIZED)?;
    Ok(Self {
      key: owner_key(user)
        .map_err(|_| StatusCode::UNAUTHORIZED)?,
      id: user.id.clone(),
    })
  }
}

pub(crate) struct ApiError(pub(crate) StatusCode);
pub(crate) type ApiResult = Result<Response, ApiError>;

impl ApiError {
  pub(crate) const NOT_FOUND: Self =
    Self(StatusCode::NOT_FOUND);
}

impl From<anyhow::Error> for ApiError {
  fn from(_: anyhow::Error) -> Self {
    Self(StatusCode::INTERNAL_SERVER_ERROR)
  }
}

impl IntoResponse for ApiError {
  fn into_response(self) -> Response {
    self.0.into_response()
  }
}

fn msgpack_bytes(bytes: Vec<u8>) -> Response {
  ([(header::CONTENT_TYPE, "application/msgpack")], bytes)
    .into_response()
}

pub(crate) fn msgpack(value: &impl Serialize) -> ApiResult {
  Ok(msgpack_bytes(encode(value)?))
}

async fn list_workshops(
  Owner { key: owner, .. }: Owner,
  State(state): State<DocumentState>,
) -> ApiResult {
  let workshops: Vec<_> = workshops(&state.store, owner)
    .await?
    .into_values()
    .collect();
  msgpack(&workshops)
}

#[derive(Deserialize)]
struct TreeQuery {
  #[serde(default)]
  order_versions: bool,
}

// 旧WASMは未知の配列フィールドを拒むため、要求したクライアントだけに版を返す。
#[derive(Serialize)]
struct TreeResponse<'a> {
  workshop: &'a Workshop,
  entries: Vec<&'a Entry>,
  #[serde(skip_serializing_if = "Option::is_none")]
  order_versions: Option<Vec<GroupVersion>>,
}

async fn workshop_tree(
  Owner { key: owner, .. }: Owner,
  State(state): State<DocumentState>,
  Path(key): Path<String>,
  Query(query): Query<TreeQuery>,
) -> ApiResult {
  let key = parse_key(&key).ok_or(ApiError::NOT_FOUND)?;
  let catalog = Catalog::load(&state.store, owner).await?;
  let workshop =
    catalog.workshops.get(&key).ok_or(ApiError::NOT_FOUND)?;
  msgpack(&TreeResponse {
    workshop,
    entries: catalog
      .visible()
      .filter(|(_, row)| {
        row.entry.workshop.as_ref() == Some(&workshop.key)
          || row.entry.scope == Some(Scope::Global)
      })
      .map(|(_, row)| &row.entry)
      .collect(),
    order_versions: query
      .order_versions
      .then(|| catalog.projection.versions(key)),
  })
}

async fn document(
  Owner { key: owner, .. }: Owner,
  State(state): State<DocumentState>,
  Path(key): Path<String>,
) -> ApiResult {
  let key = parse_key(&key).ok_or(ApiError::NOT_FOUND)?;
  let catalog = Catalog::load(&state.store, owner).await?;
  let body_key = catalog
    .visible_body_key(owner, key)
    .ok_or(ApiError::NOT_FOUND)?;
  let Some(body) = state.store.get(&body_key).await? else {
    return Ok(StatusCode::NO_CONTENT.into_response());
  };
  let bytes = crate::observe::spawn_blocking(move || {
    let document =
      sousarc_ssdf::unpack(&body, state.max_bytes)?;
    let bytes = sousarc_ssdf::encode(&document)?;
    ensure!(
      bytes.len() <= state.max_bytes,
      "SSDF transfer byte limit exceeded"
    );
    Ok::<_, anyhow::Error>(bytes)
  })
  .await
  .context("join SSDF decode task")??;
  Ok(msgpack_bytes(bytes))
}

#[derive(Deserialize)]
struct HeaderQuery {
  key: Option<String>,
  path: Option<String>,
}

async fn document_header(
  owner: Owner,
  State(state): State<DocumentState>,
  Query(query): Query<HeaderQuery>,
) -> ApiResult {
  let catalog = Catalog::load(&state.store, owner.key).await?;
  let (key, row) =
    match (query.key.as_deref(), query.path.as_deref()) {
      (Some(key), None) => parse_key(key).and_then(|key| {
        catalog.entry(key).map(|row| (key, row))
      }),
      (None, Some(path)) => catalog.at_address(&owner.id, path),
      _ => return Err(ApiError(StatusCode::BAD_REQUEST)),
    }
    .ok_or(ApiError::NOT_FOUND)?;
  msgpack(&DocumentHeader {
    entry: row.entry.clone(),
    breadcrumbs: catalog.breadcrumbs(&owner.id, &row.entry),
    tags: catalog
      .assigned_tags(&state.store, owner.key, key, &row.entry)
      .await?,
    summary: row.overview_markdown.as_deref().map(|source| {
      sousarc_ssdf::analyze_overview(source).text
    }),
    short_summary: row.short_summary.clone(),
    overview_markdown: row.overview_markdown.clone(),
    can_create_child_page: matches!(
      row.entry.kind,
      Kind::Book | Kind::Page
    ),
    can_update_document: row.entry.scope != Some(Scope::Global),
  })
}

async fn tag_documents(
  Owner { key: owner, .. }: Owner,
  State(state): State<DocumentState>,
  Path(key): Path<String>,
) -> ApiResult {
  let key = parse_key(&key).ok_or(ApiError::NOT_FOUND)?;
  let catalog = Catalog::load(&state.store, owner).await?;
  let tag = &catalog
    .entry(key)
    .filter(|row| row.entry.kind == Kind::Tag)
    .ok_or(ApiError::NOT_FOUND)?
    .entry;

  let members =
    tag_members(&state.store, owner, &catalog, key, tag)
      .await?;
  let entries: Vec<_> =
    members.into_iter().map(|(_, row)| &row.entry).collect();
  msgpack(&entries)
}

async fn tag_members<'a>(
  store: &SharedStore,
  owner: Uuid,
  catalog: &'a Catalog,
  key: Uuid,
  tag: &Entry,
) -> anyhow::Result<Vec<(Uuid, &'a EntryRow)>> {
  let prefix = Namespace::Owner(owner).assignments(key);
  let targets: HashSet<_> = store
    .scan(&prefix)
    .await?
    .into_iter()
    .filter_map(|(assignment, _)| {
      assignment.strip_prefix(&prefix).and_then(parse_key)
    })
    .collect();
  Ok(
    catalog
      .visible()
      .filter(|(key, row)| {
        targets.contains(key)
          && catalog.can_assign(tag, &row.entry)
      })
      .collect(),
  )
}
