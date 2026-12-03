//! Deliver only the selected public IPADIC files at their content fingerprint.
use axum::{
  Router,
  body::Body,
  extract::{Path, State},
  http::{Method, StatusCode, header},
  response::Response,
  routing::get,
};
use sousarc_lindera::{
  DictionaryAnalyzer, is_dictionary_asset,
};
use std::sync::Arc;
use tokio::fs::{File, symlink_metadata};
use tokio_util::io::ReaderStream;

pub(crate) fn router(
  dictionary: Option<Arc<DictionaryAnalyzer>>,
) -> Router {
  Router::new()
    .route(
      "/search/dictionary/{fingerprint}/{file}",
      get(asset),
    )
    .with_state(dictionary)
}

async fn asset(
  State(dictionary): State<Option<Arc<DictionaryAnalyzer>>>,
  Path((fingerprint, file)): Path<(String, String)>,
  method: Method,
) -> Result<Response, StatusCode> {
  let dictionary = dictionary
    .filter(|d| {
      d.name == "ipadic" && d.fingerprint == fingerprint
    })
    .ok_or(StatusCode::NOT_FOUND)?;
  if !is_dictionary_asset(&file) {
    return Err(StatusCode::NOT_FOUND);
  }
  // The admin installs dictionary generations in immutable directories.
  let path = dictionary.dir().join(file);
  let metadata = symlink_metadata(&path)
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
  if !metadata.is_file() {
    return Err(StatusCode::SERVICE_UNAVAILABLE);
  }
  let file = File::open(path)
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
  let body = if method == Method::HEAD {
    Body::empty()
  } else {
    Body::from_stream(ReaderStream::new(file))
  };
  Ok(
    Response::builder()
      .header(header::CONTENT_TYPE, "application/octet-stream")
      .header(header::CONTENT_LENGTH, metadata.len())
      .body(body)
      .unwrap(),
  )
}
