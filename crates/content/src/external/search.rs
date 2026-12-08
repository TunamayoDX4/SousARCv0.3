use super::{
  Call, JSON, Result, SMALL, decode, document_key, encode,
  input, response,
};
use axum::{
  body::Bytes, extract::Request, http::Method,
  response::Response,
};
use serde::Serialize;
use sousarc_search::{
  NodeHit, SearchHit, SearchResponseWithNodes,
};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Serialize)]
struct PublicHit<T> {
  #[serde(flatten)]
  hit: T,
  document_handle: String,
}
#[derive(Serialize)]
struct Results {
  hits: Vec<PublicHit<SearchHit>>,
  node_hits: Vec<PublicHit<NodeHit>>,
  incomplete: bool,
}

async fn handle(
  call: &Call,
  handles: &mut HashMap<Uuid, String>,
  key: &str,
) -> Result<String> {
  let key = document_key(key)?;
  if let Some(id) = handles.get(&key) {
    return Ok(id.clone());
  }
  let id = call
    .up
    .handles
    .for_search(call.principal.user_key, key, super::now())
    .await
    .map_err(super::Failure::internal)?
    .id;
  handles.insert(key, id.clone());
  Ok(id)
}

pub(super) async fn external_search(
  call: Call,
  req: Request,
) -> Result<Response> {
  call.require(call.principal.read)?;
  let body = input(req, SMALL).await?;
  query(&call, body, "/search").await
}

pub(super) async fn query(
  call: &Call,
  body: Bytes,
  path: &str,
) -> Result<Response> {
  call.require(call.principal.read)?;
  const LIMIT: usize = 8 * 1024 * 1024;
  let (status, bytes) = call
    .request(Method::QUERY, path, Some(body), LIMIT)
    .await?;
  let search: SearchResponseWithNodes = decode(&bytes)?;
  let mut handles = HashMap::new();
  let mut out = Results {
    hits: Vec::with_capacity(search.response.hits.len()),
    node_hits: Vec::with_capacity(search.node_hits.len()),
    incomplete: search.response.incomplete,
  };
  for hit in search.response.hits {
    out.hits.push(PublicHit {
      document_handle: handle(
        call,
        &mut handles,
        &hit.entry.key,
      )
      .await?,
      hit,
    });
  }
  for node in search.node_hits {
    out.node_hits.push(PublicHit {
      document_handle: handle(
        call,
        &mut handles,
        &node.document_key,
      )
      .await?,
      hit: node,
    });
  }
  Ok(response(status, JSON, encode(&out)?, LIMIT))
}
