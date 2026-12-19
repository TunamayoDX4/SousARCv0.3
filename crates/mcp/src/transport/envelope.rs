//! Compatibility checks for the existing, bounded SousARC MCP endpoint.
use crate::{
  Completion, CompletionError, MAX_SEARCH_RESPONSE_BYTES,
  SUPPORTED_VERSIONS, VERSION_HEADER,
};
use axum::{
  Json,
  body::{Body, Bytes, to_bytes},
  http::{HeaderMap, StatusCode, header},
  response::{IntoResponse, Response},
};
use rmcp::model::JsonRpcVersion2_0;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value, json};

pub(super) fn validate_version(
  headers: &HeaderMap,
) -> Result<(), Rejection> {
  let mut versions = headers.get_all(VERSION_HEADER).iter();
  if let Some(version) = versions.next()
    && (versions.next().is_some()
      || !version
        .to_str()
        .is_ok_and(|v| SUPPORTED_VERSIONS.contains(&v)))
  {
    return Err(rpc_error(
      StatusCode::BAD_REQUEST,
      None,
      -32600,
      "Unsupported MCP protocol version",
    ));
  }
  Ok(())
}

// The SDK accepts protocol extensions, extra fields and additional notification
// methods. Check the existing SousARC wire contract before handing off to it.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
  jsonrpc: JsonRpcVersion2_0,
  method: String,
  #[serde(
    default,
    deserialize_with = "present",
    skip_serializing_if = "Option::is_none"
  )]
  id: Option<Value>,
  #[serde(
    default,
    deserialize_with = "present",
    skip_serializing_if = "Option::is_none"
  )]
  params: Option<Map<String, Value>>,
}

fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
  d: D,
) -> Result<Option<T>, D::Error> {
  T::deserialize(d).map(Some)
}

fn wide_id(id: &Value) -> bool {
  id.as_u64().is_some_and(|n| n > i64::MAX as u64)
}

pub(super) fn validate(
  bytes: Bytes,
  resources: bool,
) -> Result<(Bytes, Option<Value>), Rejection> {
  let invalid = || {
    rpc_error(
      StatusCode::BAD_REQUEST,
      None,
      -32600,
      "Invalid Request",
    )
  };
  let mut message: Envelope = serde_json::from_slice(&bytes)
    .map_err(|e| {
      if e.is_data() {
        invalid()
      } else {
        rpc_error(
          StatusCode::BAD_REQUEST,
          None,
          -32700,
          "Parse error",
        )
      }
    })?;
  if message.method.is_empty()
    || bytes.iter().find(|b| !b.is_ascii_whitespace())
      != Some(&b'{')
    || message.id.as_ref().is_some_and(|id| {
      !(id.is_string() || id.is_i64() || id.is_u64())
    })
  {
    return Err(invalid());
  }
  let params = message.params.as_ref();
  let clean =
    params.is_none_or(|p| p.keys().all(|k| k == "_meta"));
  let valid_meta = params
    .and_then(|p| p.get("_meta"))
    .is_none_or(Value::is_object);
  if message.id.is_none() {
    if message.method == "notifications/initialized"
      && clean
      && valid_meta
    {
      return Ok((bytes, None));
    }
    return Err(Rejection(StatusCode::BAD_REQUEST, None));
  }
  if !valid_meta {
    return Err(rpc_error(
      StatusCode::OK,
      message.id,
      -32602,
      "Invalid params",
    ));
  }
  let valid = match message.method.as_str() {
    "ping" | "tools/list" => clean,
    "resources/list" if resources => clean,
    "resources/read" if resources => params.is_some_and(|p| {
      p.get("uri").is_some_and(Value::is_string)
        && p
          .keys()
          .all(|k| matches!(k.as_str(), "uri" | "_meta"))
    }),
    "tools/call" => params.is_some_and(|p| {
      p.get("name").is_some_and(Value::is_string)
        && p.get("arguments").is_none_or(Value::is_object)
        && p.keys().all(|k| {
          matches!(k.as_str(), "name" | "arguments" | "_meta")
        })
    }),
    "initialize" => params.is_some_and(|p| {
      p.get("protocolVersion")
        .and_then(Value::as_str)
        .is_some_and(|v| !v.is_empty())
        && p.get("capabilities").is_some_and(Value::is_object)
        && p.get("clientInfo").is_some_and(|c| {
          c["name"].is_string() && c["version"].is_string()
        })
    }),
    _ => {
      return Err(rpc_error(
        StatusCode::OK,
        message.id,
        -32601,
        "Method not found",
      ));
    }
  };
  if !valid {
    return Err(rpc_error(
      StatusCode::OK,
      message.id,
      -32602,
      "Invalid params",
    ));
  }
  if message.id.as_ref().is_some_and(wide_id) {
    let original = message.id.replace(json!(0));
    return Ok((
      serde_json::to_vec(&message)
        .expect("valid JSON envelope")
        .into(),
      original,
    ));
  }
  Ok((bytes, message.id))
}

pub(super) struct Rejection(StatusCode, Option<Value>);

impl IntoResponse for Rejection {
  fn into_response(self) -> Response {
    match self.1 {
      Some(error) => (self.0, Json(error)).into_response(),
      None => self.0.into_response(),
    }
  }
}

fn rpc_error(
  status: StatusCode,
  id: Option<Value>,
  code: i32,
  message: &str,
) -> Rejection {
  Rejection(
    status,
    Some(
      json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}}),
    ),
  )
}

pub(super) enum Overflow {
  Tool(&'static str),
  Rpc(&'static str),
}

// Only invoked on a verified credential whose document target no longer
// exists. Ordinary authentication errors and search-only grants bypass it.
pub(super) fn missing_resource(
  bytes: &Bytes,
  tool: &str,
) -> Option<Response> {
  let (message, id) = validate(bytes.clone(), true).ok()?;
  let request: Envelope =
    serde_json::from_slice(&message).ok()?;
  let reason = "Resource not found (HTTP 404).";
  match request.method.as_str() {
    "resources/read" => Some(
      rpc_error(StatusCode::OK, id, -32002, reason)
        .into_response(),
    ),
    "tools/call"
      if request.params?.get("name")?.as_str()? == tool =>
    {
      Some(tool_failure(id, crate::tool_error(reason)))
    }
    _ => None,
  }
}

fn tool_failure(id: Option<Value>, error: Value) -> Response {
  let message = json!({"jsonrpc":"2.0","id":id,"result":error});
  let bytes = serde_json::to_vec(&message).expect("valid JSON");
  if bytes.len() > MAX_SEARCH_RESPONSE_BYTES {
    return rpc_error(
      StatusCode::OK,
      id,
      -32603,
      "Tool error exceeded the size limit",
    )
    .into_response();
  }
  ([(header::CONTENT_TYPE, "application/json")], bytes)
    .into_response()
}

pub(super) async fn bounded_response(
  response: Response,
  id: Option<Value>,
  completion: Option<Completion>,
  overflow: Overflow,
) -> Response {
  let (mut parts, body) = response.into_parts();
  let too_large = || match overflow {
    Overflow::Tool(message) => {
      tool_failure(id.clone(), crate::tool_error(message))
    }
    Overflow::Rpc(message) => {
      rpc_error(StatusCode::OK, id.clone(), -32603, message)
        .into_response()
    }
  };
  let Ok(mut bytes) =
    to_bytes(body, MAX_SEARCH_RESPONSE_BYTES).await
  else {
    return too_large();
  };
  // rmcp stores numeric IDs in i64. Restore a wide unsigned ID before
  // committing the read, checking the exact re-serialized response.
  if let Some(original) = id.as_ref().filter(|id| wide_id(id))
    && let Ok(mut json) =
      serde_json::from_slice::<Value>(&bytes)
    && json.get("id").is_some()
  {
    json["id"] = original.clone();
    bytes =
      serde_json::to_vec(&json).expect("valid JSON").into();
    if bytes.len() > MAX_SEARCH_RESPONSE_BYTES {
      return too_large();
    }
    parts.headers.remove(header::CONTENT_LENGTH);
  }
  // A service result can still be rejected by rmcp. Check the actual
  // envelope without allocating another copy of the document.
  #[derive(Deserialize)]
  struct Success {
    #[serde(rename = "result")]
    _result: serde::de::IgnoredAny,
  }
  if let Some(finish) = completion
    && parts.status.is_success()
    && serde_json::from_slice::<Success>(&bytes).is_ok()
    && let Err(error) = finish.await
  {
    return match error {
      CompletionError::Tool(value) => tool_failure(id, value),
      CompletionError::Http(response) => *response,
    };
  }
  Response::from_parts(parts, Body::from(bytes))
}
