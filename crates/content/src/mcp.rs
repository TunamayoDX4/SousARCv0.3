//! PAT/OAuth document tools and the legacy delegated-search endpoint.
mod images;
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
use sousarc_mcp::{
  CompletionError, DispatchError, MissingResourceTarget,
  PreparedCall, RpcError, Service, ToolCall, tool_error,
};

pub(super) async fn rpc(
  State(up): State<Upstream>,
  req: Request,
) -> Response {
  let legacy = req
    .headers()
    .get(header::AUTHORIZATION)
    .and_then(|v| v.to_str().ok())
    .and_then(sousarc_model::external::bearer_token)
    .is_some_and(|token| token.starts_with("sarc_mcp_"));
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
    schema::tools(self.max_relation_hops, false, false)
  }

  fn tools_for(&self, grant: &Self::Grant) -> Value {
    let mut tools = schema::tools(
      self.max_relation_hops,
      grant.sessions(),
      grant.images(),
    );
    if grant.batch_export() {
      tools["tools"]
        .as_array_mut()
        .unwrap()
        .push(schema::batch());
    }
    tools
  }

  fn resources_for(&self, grant: &Self::Grant) -> bool {
    grant.images()
  }

  async fn read_resource(
    &self,
    grant: Self::Grant,
    uri: String,
  ) -> Result<Value, DispatchError> {
    if !grant.images() {
      return Err(RpcError(-32601, "Method not found").into());
    }
    images::read(&grant, &uri, None).await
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
    external::authenticate_mcp(self, headers).await.map_err(
      |failure| {
        let mut reply = failure.into_response();
        if reply.status() == axum::http::StatusCode::NOT_FOUND {
          reply
            .extensions_mut()
            .insert(MissingResourceTarget("asset_get"));
        }
        reply
      },
    )
  }

  async fn call(
    &self,
    grant: Self::Grant,
    params: Map<String, Value>,
  ) -> Result<Value, RpcError> {
    let call = self.prepare_call(grant, params).await.map_err(
      |error| match error {
        DispatchError::Rpc(error) => error,
        DispatchError::Http(_) => {
          RpcError(-32603, "Authorization failed")
        }
      },
    )?;
    if let Some(finish) = call.completion
      && let Err(error) = finish.await
    {
      return match error {
        CompletionError::Tool(value) => Ok(value),
        CompletionError::Http(_) => {
          Err(RpcError(-32603, "Authorization failed"))
        }
      };
    }
    Ok(call.result)
  }

  async fn prepare_call(
    &self,
    grant: Self::Grant,
    params: Map<String, Value>,
  ) -> Result<PreparedCall, DispatchError> {
    let mut tool: ToolCall =
      serde_json::from_value(Value::Object(params))
        .map_err(|_| RpcError::INVALID_PARAMS)?;
    schema::validate(&tool)?;
    // The transport has already logged credential verification.
    // A missing tool permission denies dispatch within the same RPC.
    if tool.name == "get_documents" && !grant.batch_export() {
      crate::operations::access(
        sousarc_logging::Stage::Dispatch,
        sousarc_logging::Code::AuthRejected,
      )
      .await;
      return Ok(tool_error(
        "Document API returned HTTP 403 (batch export permission required)."
      ).into());
    }
    if tool.name == "asset_get" {
      let asset: images::Asset =
        serde_json::from_value(Value::Object(tool.arguments))
          .map_err(|_| RpcError::INVALID_PARAMS)?;
      let mut call =
        PreparedCall::from(asset.get(&grant).await?);
      call.overflow = Some(sousarc_mcp::IMAGE_SIZE_ERROR);
      return Ok(call);
    }
    if !grant.sessions()
      && (matches!(
        tool.name.as_str(),
        "manage_session" | "move_cursor"
      ) || tool.arguments.contains_key("session_code"))
    {
      crate::operations::access(
        sousarc_logging::Stage::Dispatch,
        sousarc_logging::Code::AuthRejected,
      )
      .await;
      return Ok(tool_error(
        "Document API returned HTTP 403 (sessions permission required).",
      ).into());
    }
    let output = presentation::Output::prepare(&mut tool)?;
    let mut response =
      external::invoke_mcp(&grant, &tool.name, tool.arguments)
        .await?;
    if response.status() == axum::http::StatusCode::UNAUTHORIZED
    {
      return Err(DispatchError::Http(Box::new(response)));
    }
    let batch = response
      .extensions_mut()
      .remove::<external::PendingBatch>();
    let read = response
      .extensions_mut()
      .remove::<external::PendingRead>();
    let pending = response
      .extensions_mut()
      .remove::<external::PendingSessionRead>();
    let partial = response
      .extensions_mut()
      .remove::<crate::operations::Partial>();
    let mut call = output.render(&tool.name, response).await?;
    call.overflow = Some(presentation::SIZE_ERROR);
    if call.result["isError"] != true
      && (pending.is_some()
        || read.is_some()
        || batch.is_some())
    {
      call.completion = Some(Box::pin(async move {
        let result = if let Some(batch) = batch {
          grant.finish_batch(batch).await
        } else {
          grant.finish_read(read, pending).await
        };
        match result {
          Ok(()) => {
            if let Some(partial) = partial {
              partial.record(
                sousarc_logging::Operation::DocumentRead,
              );
            }
            Ok(())
          }
          Err(error) => {
            let response = error.into_response();
            if response.status()
              == axum::http::StatusCode::UNAUTHORIZED
            {
              Err(CompletionError::Http(Box::new(response)))
            } else {
              Err(CompletionError::Tool(
                presentation::domain_error(response)
                  .await
                  .result,
              ))
            }
          }
        }
      }));
    }
    Ok(call)
  }
}
