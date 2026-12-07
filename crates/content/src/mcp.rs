//! PAT/OAuth document tools and the legacy delegated-search endpoint.
mod listings;
mod presentation;
mod schema;
#[cfg(test)]
mod tests;

use crate::{Upstream, external, proxy};
use axum::{
  extract::{Request, State},
  http::{HeaderMap, header},
  response::{IntoResponse, Response},
};
use serde_json::{Map, Value};
use sousarc_mcp::{RpcError, Service, ToolCall, tool_error};

pub(super) async fn rpc(
  State(up): State<Upstream>,
  req: Request,
) -> Response {
  let legacy = req
    .headers()
    .get(header::AUTHORIZATION)
    .and_then(|v| v.to_str().ok())
    .and_then(|v| v.split_once(' '))
    .is_some_and(|(scheme, token)| {
      scheme.eq_ignore_ascii_case("bearer")
        && token.starts_with("sarc_mcp_")
    });
  if legacy {
    return proxy(State(up), req).await;
  }
  sousarc_mcp::respond(&up, req).await
}

#[async_trait::async_trait]
impl Service for Upstream {
  type Grant = external::McpGrant;
  fn name(&self) -> &'static str {
    "sousarc-documents"
  }

  fn accepts_origin(&self, _: &HeaderMap) -> bool {
    // The authority validates Origin together with the credential.
    true
  }

  fn tools(&self) -> Value {
    schema::tools(self.max_relation_hops, false)
  }

  fn tools_for(&self, grant: &Self::Grant) -> Value {
    schema::tools(self.max_relation_hops, grant.sessions())
  }

  fn public_origin<'a>(
    &'a self,
    grant: &'a Self::Grant,
  ) -> Option<&'a str> {
    grant.public_origin()
  }

  async fn authenticate(
    &self,
    headers: &HeaderMap,
  ) -> Result<Self::Grant, Response> {
    external::authenticate_mcp(self, headers)
      .await
      .map_err(IntoResponse::into_response)
  }

  async fn call(
    &self,
    grant: Self::Grant,
    params: Map<String, Value>,
  ) -> Result<Value, RpcError> {
    let mut tool: ToolCall =
      serde_json::from_value(Value::Object(params))
        .map_err(|_| RpcError::INVALID_PARAMS)?;
    schema::validate(&tool)?;
    if !grant.sessions()
      && (matches!(
        tool.name.as_str(),
        "manage_session" | "move_cursor"
      ) || tool.arguments.contains_key("session_code"))
    {
      return Ok(tool_error(
        "Document API returned HTTP 403 (sessions permission required).",
      ));
    }
    let output = presentation::Output::prepare(&mut tool)?;
    let mut response =
      external::invoke_mcp(&grant, &tool.name, tool.arguments)
        .await?;
    let pending = response
      .extensions_mut()
      .remove::<external::PendingSessionRead>();
    let result = output.render(&tool.name, response).await?;
    if result["isError"] != true
      && let Some(read) = pending
      && let Err(error) = grant.finish_read(read).await
    {
      return Ok(
        presentation::domain_error(error.into_response()).await,
      );
    }
    Ok(result)
  }
}
