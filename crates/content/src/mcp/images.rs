//! Resources follow the URI verbatim. The tool can override its variant.
use super::{external::McpGrant, presentation};
use axum::{
  http::StatusCode,
  response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use sousarc_mcp::{
  DispatchError, IMAGE_SIZE_ERROR, RpcError, tool_error,
};
use sousarc_model::external::images::ImageVariant;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Asset {
  uri: String,
  #[serde(default)]
  variant: ImageVariant,
}

impl Asset {
  pub(super) async fn get(
    self,
    grant: &McpGrant,
  ) -> Result<Value, DispatchError> {
    if !grant.images() {
      crate::operations::access(
        sousarc_logging::Stage::Dispatch,
        sousarc_logging::Code::AuthRejected,
      )
      .await;
      return Err(RpcError(-32602, "Unknown tool").into());
    }
    read(grant, &self.uri, Some(self.variant)).await
  }
}

pub(super) async fn read(
  grant: &McpGrant,
  uri: &str,
  variant: Option<ImageVariant>,
) -> Result<Value, DispatchError> {
  let image = match grant.image(uri, variant).await {
    Ok(image) => image,
    Err(error) => {
      return failure(error.into_response(), variant.is_some())
        .await;
    }
  };
  let data = Value::String(STANDARD.encode(&image.bytes));
  if variant.is_some() {
    let mut result = json!({
      "content":[{"type":"image","mimeType":image.mime_type}],
      "structuredContent":{"uri":image.uri,"variant":image.variant,"size":image.bytes.len()}
    });
    result["content"][0]["data"] = data;
    Ok(result)
  } else {
    let mut result = json!({"contents":[{"uri":image.uri,"mimeType":image.mime_type}]});
    result["contents"][0]["blob"] = data;
    Ok(result)
  }
}

async fn failure(
  reply: Response,
  tool: bool,
) -> Result<Value, DispatchError> {
  let status = reply.status();
  let error = match status {
    StatusCode::UNAUTHORIZED => {
      return Err(DispatchError::Http(Box::new(reply)));
    }
    StatusCode::BAD_REQUEST => {
      return Err(RpcError::INVALID_PARAMS.into());
    }
    StatusCode::NOT_FOUND | StatusCode::FORBIDDEN => {
      RpcError(-32002, "Resource not found (HTTP 404).")
    }
    StatusCode::CONFLICT => RpcError(
      -32001,
      "revision_conflict (HTTP 409). Reload the document for a current image URI.",
    ),
    StatusCode::PAYLOAD_TOO_LARGE => {
      RpcError(-32603, IMAGE_SIZE_ERROR)
    }
    StatusCode::UNPROCESSABLE_ENTITY => RpcError(
      -32603,
      "Image conversion failed (HTTP 422). Try stored.",
    ),
    _ if tool => {
      return Ok(
        presentation::domain_error(reply).await.result,
      );
    }
    _ => RpcError(-32603, "Image service failed"),
  };
  if tool {
    Ok(tool_error(error.1))
  } else {
    Err(error.into())
  }
}
