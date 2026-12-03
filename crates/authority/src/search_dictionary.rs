//! Deliver only the selected public IPADIC files at their content fingerprint.
use axum::{
  Router,
  body::Body,
  extract::{Path, State},
  http::{StatusCode, header},
  response::Response,
  routing::get,
};
use sousarc_lindera::{DICTIONARY_FILES, DictionaryAnalyzer};
use std::sync::Arc;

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
) -> Result<Response, StatusCode> {
  let dictionary = dictionary
    .filter(|d| {
      d.name == "ipadic" && d.fingerprint == fingerprint
    })
    .ok_or(StatusCode::NOT_FOUND)?;
  if file != "NOTICE.txt" && !DICTIONARY_FILES.contains(&file.as_str()) {
    return Err(StatusCode::NOT_FOUND);
  }
  // The admin installs dictionary generations in immutable directories.
  let bytes = tokio::fs::read(dictionary.dir().join(file))
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
  Ok(
    Response::builder()
      .header(header::CONTENT_TYPE, "application/octet-stream")
      .body(Body::from(bytes))
      .unwrap(),
  )
}
