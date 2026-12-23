use super::{
  Call, Failure, JSON, Param, Result, SMALL, decode,
  document_key, encode, input, response,
};
use axum::{
  extract::Request, http::Method, response::Response,
};
use serde_json::{Map, Value, json};
use sousarc_model::{
  SaveReceipt,
  external::{
    created_page_receipt_limit, mutation_receipt_limit,
  },
};

pub(super) async fn create(
  call: Call,
  req: Request,
) -> Result<Response> {
  call.require(call.principal.write)?;
  super::reject_resolution(req.uri())?;
  let data = input(req, call.up.document_limit).await?;
  let mut page: Map<String, Value> =
    serde_json::from_slice(&data)
      .map_err(|_| Failure::invalid())?;
  if page.contains_key("parent_key")
    || page.contains_key("resolution")
  {
    return Err(Failure::invalid());
  }
  let id = page
    .remove("parent_handle")
    .ok_or_else(Failure::invalid)?;
  let parent = call
    .lookup(id.as_str().ok_or_else(Failure::invalid)?)
    .await?;
  page.insert("parent_key".into(), json!(parent.key));
  let body = encode(&page)?;
  if body.len() > call.up.document_limit {
    return Err(Failure::new(
      axum::http::StatusCode::PAYLOAD_TOO_LARGE,
      "invalid_request",
    ));
  }
  let limit = mutation_receipt_limit(call.up.document_limit);
  let (status, bytes) = call
    .request(
      Method::POST,
      "/pages",
      Some(body),
      created_page_receipt_limit(call.up.document_limit),
    )
    .await?;
  let receipt: SaveReceipt = decode(&bytes)?;
  let child =
    call.issue(document_key(&receipt.entry.key)?).await?;
  #[derive(serde::Serialize)]
  struct CreatedPage {
    #[serde(flatten)]
    receipt: SaveReceipt,
    document_handle: String,
  }
  let body = encode(&CreatedPage {
    receipt,
    document_handle: child.id,
  })?;
  call.touch(&parent).await?;
  Ok(response(status, JSON, body, limit))
}

pub(super) async fn update(
  call: Call,
  Param(id): Param<String>,
  req: Request,
) -> Result<Response> {
  let limit = call.up.document_limit;
  mutate(
    call,
    id,
    req,
    Method::PATCH,
    "",
    limit,
    mutation_receipt_limit(limit),
  )
  .await
}
pub(super) async fn reserve(
  call: Call,
  Param(id): Param<String>,
  req: Request,
) -> Result<Response> {
  mutate(
    call,
    id,
    req,
    Method::POST,
    "/node-reservations",
    SMALL,
    SMALL,
  )
  .await
}
pub(super) async fn edit(
  call: Call,
  Param(id): Param<String>,
  req: Request,
) -> Result<Response> {
  let limit = call.up.document_limit;
  mutate(
    call,
    id,
    req,
    Method::PATCH,
    "/nodes",
    limit,
    mutation_receipt_limit(limit),
  )
  .await
}

async fn mutate(
  call: Call,
  id: String,
  req: Request,
  method: Method,
  suffix: &str,
  input_limit: usize,
  reply_limit: usize,
) -> Result<Response> {
  call.require(call.principal.write)?;
  super::reject_resolution(req.uri())?;
  let body = input(req, input_limit).await?;
  let handle = call.lookup(&id).await?;
  let (status, bytes) = call
    .request(
      method,
      &format!("/documents/{}{suffix}", handle.key),
      Some(body),
      reply_limit,
    )
    .await?;
  let _: Map<String, Value> = decode(&bytes)?;
  call.touch(&handle).await?;
  Ok(response(status, JSON, bytes, reply_limit))
}
