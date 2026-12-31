//! Resolve only the requested insertions from the current, visible document.
use super::{
  AuthorityAccess, Catalog, DocumentState, ReadError,
  canonical_key, permits, stable_read_with_checks, unpack_body,
};
use axum::{
  Extension, Json, Router,
  extract::{
    DefaultBodyLimit, Path, Query, State,
    rejection::{JsonRejection, PathRejection, QueryRejection},
  },
  http::{StatusCode, header},
  response::{IntoResponse, Response},
  routing::get,
};
use sousarc_images::{ImageReadError, ImageService};
use sousarc_model::external::images::{
  IMAGE_NODE_BATCH, ImageNodes, ImageQuery, ImageVariant,
  valid_revision,
};
use sousarc_ssdf::external::image_keys_for_nodes;
use sousarc_store::Batch;
use std::{
  collections::{HashMap, hash_map::Entry},
  sync::Arc,
};
use uuid::Uuid;

const INVALID: ReadError =
  ReadError(StatusCode::BAD_REQUEST, "invalid_request");
const UNAVAILABLE: ReadError =
  ReadError(StatusCode::SERVICE_UNAVAILABLE, "unavailable");

pub(super) fn routes() -> Router<DocumentState> {
  Router::new()
    .route(
      "/documents/{key}/image-links",
      sousarc_transport::query::json_query(links)
        .layer(DefaultBodyLimit::max(128 * 1024)),
    )
    .layer(axum::middleware::from_fn_with_state(
      crate::observe::Read(
        sousarc_logging::Operation::ImageFetch,
        sousarc_logging::Stage::Lookup,
      ),
      crate::observe::read,
    ))
    .route(
      "/documents/{key}/images/{node}",
      get(image).layer(axum::middleware::from_fn_with_state(
        crate::observe::Read(
          sousarc_logging::Operation::ImageFetch,
          sousarc_logging::Stage::Read,
        ),
        crate::observe::read,
      )),
    )
}

impl From<ImageReadError> for ReadError {
  fn from(error: ImageReadError) -> Self {
    match error {
      ImageReadError::NotFound => Self::NOT_FOUND,
      ImageReadError::TooLarge => Self::TOO_LARGE,
      ImageReadError::Conversion => {
        Self(StatusCode::UNPROCESSABLE_ENTITY, "invalid_image")
      }
      ImageReadError::Unavailable(_) => UNAVAILABLE,
    }
  }
}

enum Request {
  Links(ImageNodes),
  Image(String, ImageQuery),
}

fn document_key(
  access: &AuthorityAccess,
  key: &str,
) -> Result<Uuid, ReadError> {
  let grant = &access.grant;
  if !grant.read || !grant.images || grant.target.is_none() {
    return Err(ReadError::NOT_FOUND);
  }
  canonical_key(key).ok_or(ReadError::NOT_FOUND)
}

async fn links(
  access: AuthorityAccess,
  State(state): State<DocumentState>,
  Extension(service): Extension<Arc<ImageService>>,
  path: Result<Path<String>, PathRejection>,
  input: Result<Json<ImageNodes>, JsonRejection>,
) -> Result<Response, ReadError> {
  let Path(key) = path.map_err(|_| ReadError::NOT_FOUND)?;
  let key = document_key(&access, &key)?;
  let Json(input) = input.map_err(|error| {
    if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
      ReadError::TOO_LARGE
    } else {
      INVALID
    }
  })?;
  if input.nodes.len() > IMAGE_NODE_BATCH {
    return Err(ReadError::TOO_LARGE);
  }
  read(&state, &access, &service, key, &Request::Links(input))
    .await
}

async fn image(
  access: AuthorityAccess,
  State(state): State<DocumentState>,
  Extension(service): Extension<Arc<ImageService>>,
  path: Result<Path<(String, String)>, PathRejection>,
  query: Result<Query<ImageQuery>, QueryRejection>,
) -> Result<Response, ReadError> {
  let Path((key, node)) =
    path.map_err(|_| ReadError::NOT_FOUND)?;
  let key = document_key(&access, &key)?;
  let Query(query) = query.map_err(|_| INVALID)?;
  read(
    &state,
    &access,
    &service,
    key,
    &Request::Image(node, query),
  )
  .await
}

async fn read(
  state: &DocumentState,
  access: &AuthorityAccess,
  service: &ImageService,
  key: Uuid,
  request: &Request,
) -> Result<Response, ReadError> {
  let (revision, nodes) = match request {
    Request::Links(input) => {
      (&input.revision, input.nodes.as_slice())
    }
    Request::Image(node, query) => {
      (&query.revision, std::slice::from_ref(node))
    }
  };
  if !valid_revision(revision) {
    return Err(INVALID);
  }
  stable_read_with_checks(
    state,
    access.owner,
    Some(&access.grant),
    |catalog, _| async move {
      let mut batch = Batch::default();
      let response = match resolve_nodes(
        state, access, catalog, key, revision, nodes,
      )
      .await
      {
        Ok(keys) => {
          request
            .respond(service, access.owner, keys, &mut batch)
            .await
        }
        Err(error) => Err(error),
      };
      (response, batch)
    },
  )
  .await
  .map_err(|error| match error.0 {
    StatusCode::INTERNAL_SERVER_ERROR => UNAVAILABLE,
    _ => error,
  })
}

async fn resolve_nodes(
  state: &DocumentState,
  access: &AuthorityAccess,
  catalog: Catalog,
  key: Uuid,
  revision: &str,
  nodes: &[String],
) -> Result<HashMap<String, Uuid>, ReadError> {
  let row = catalog
    .entry(key)
    .filter(|_| permits(&catalog, &access.grant, key))
    .ok_or(ReadError::NOT_FOUND)?;
  if catalog.version(key).revision.to_string() != revision {
    return Err(ReadError(
      StatusCode::CONFLICT,
      "revision_conflict",
    ));
  }
  let path = catalog.body_key(row.namespace(access.owner), key);
  let Some(bytes) = state.store.get(&path).await? else {
    return Ok(HashMap::new());
  };
  let nodes = nodes.to_vec();
  let limit = state.max_bytes;
  crate::observe::spawn_blocking(move || {
    let doc = unpack_body(&bytes, limit)?;
    Ok(image_keys_for_nodes(&doc, &nodes))
  })
  .await
  .map_err(|_| UNAVAILABLE)?
}

impl Request {
  async fn respond(
    &self,
    service: &ImageService,
    owner: Uuid,
    mut keys: HashMap<String, Uuid>,
    batch: &mut Batch,
  ) -> Result<Response, ReadError> {
    match self {
      Request::Image(node, query) => {
        let key = keys.get(node).ok_or(ReadError::NOT_FOUND)?;
        let data = service
          .read_image(owner, *key, query.variant, batch)
          .await?;
        if data.bytes.is_empty()
          || !matches!(
            (data.mime_type.as_str(), query.variant),
            ("image/png" | "image/jpeg", _)
              | (
                "image/gif" | "image/webp",
                ImageVariant::Stored
              )
          )
        {
          return Err(UNAVAILABLE);
        }
        Ok(
          (
            [
              (header::CONTENT_TYPE, data.mime_type),
              (
                header::CONTENT_LENGTH,
                data.bytes.len().to_string(),
              ),
              (
                header::X_CONTENT_TYPE_OPTIONS,
                "nosniff".into(),
              ),
            ],
            data.bytes,
          )
            .into_response(),
        )
      }
      Request::Links(input) => {
        let mut found = HashMap::new();
        let mut available = Vec::new();
        for node in &input.nodes {
          // Consume each requested handle once, sharing the catalog
          // probe (including absence) between insertions of one image.
          let Some(key) = keys.remove(node) else {
            continue;
          };
          let exists = match found.entry(key) {
            Entry::Occupied(entry) => *entry.get(),
            Entry::Vacant(entry) => *entry
              .insert(service.exists(owner, key, batch).await?),
          };
          if exists {
            available.push(node.clone());
          }
        }
        Ok(
          Json(ImageNodes {
            revision: input.revision.clone(),
            nodes: available,
          })
          .into_response(),
        )
      }
    }
  }
}
