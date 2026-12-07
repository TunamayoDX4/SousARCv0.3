//! Stateless Streamable HTTP transport shared by the search delegation and document tools.
use axum::{
  Json,
  extract::{FromRequest, Request, rejection::JsonRejection},
  http::{HeaderMap, StatusCode},
  response::{IntoResponse, Response},
};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value, json};

pub const SUPPORTED_VERSIONS: [&str; 2] =
  ["2025-11-25", "2025-06-18"];
pub const VERSION_HEADER: &str = "mcp-protocol-version";
pub const MAX_REQUEST_BYTES: usize = 128 * 1024;
pub const MAX_SEARCH_RESPONSE_BYTES: usize = 8 * 1024 * 1024;

#[async_trait::async_trait]
pub trait Service: Send + Sync {
  type Grant: Send;
  fn name(&self) -> &'static str;
  fn accepts_origin(&self, headers: &HeaderMap) -> bool;
  async fn authenticate(
    &self,
    headers: &HeaderMap,
  ) -> Result<Self::Grant, Response>;
  fn tools(&self) -> Value;
  async fn call(
    &self,
    grant: Self::Grant,
    params: Map<String, Value>,
  ) -> Result<Value, RpcError>;
}

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum RpcId {
  Text(String),
  Signed(i64),
  Unsigned(u64),
}

#[derive(Deserialize)]
struct RpcMessage {
  jsonrpc: String,
  method: String,
  #[serde(default, deserialize_with = "present")]
  id: Option<RpcId>,
  #[serde(default, deserialize_with = "present")]
  params: Option<Map<String, Value>>,
  #[serde(flatten)]
  extra: Map<String, Value>,
}

fn present<'de, D, T>(
  deserializer: D,
) -> Result<Option<T>, D::Error>
where
  D: Deserializer<'de>,
  T: Deserialize<'de>,
{
  T::deserialize(deserializer).map(Some)
}

pub async fn respond<S: Service>(
  mcp: &S,
  req: Request,
) -> Response {
  if !mcp.accepts_origin(req.headers()) {
    return StatusCode::FORBIDDEN.into_response();
  }
  // Resolve credentials after reading the body so a slow upload cannot
  // carry a revoked or expired session into dispatch.
  let headers = req.headers().clone();
  let parsed = Json::<RpcMessage>::from_request(req, &()).await;
  let grant = match mcp.authenticate(&headers).await {
    Ok(grant) => grant,
    Err(response) => return response,
  };
  if !supported_version_header(&headers) {
    return rpc_error(
      StatusCode::BAD_REQUEST,
      None,
      -32600,
      "Unsupported MCP protocol version",
    );
  }

  let mut message = match parsed {
    Ok(Json(message))
      if message.jsonrpc == "2.0"
        && !message.method.is_empty()
        && message.extra.is_empty() =>
    {
      message
    }
    Ok(_) | Err(JsonRejection::JsonDataError(_)) => {
      return rpc_error(
        StatusCode::BAD_REQUEST,
        None,
        -32600,
        "Invalid Request",
      );
    }
    Err(JsonRejection::JsonSyntaxError(_)) => {
      return rpc_error(
        StatusCode::BAD_REQUEST,
        None,
        -32700,
        "Parse error",
      );
    }
    Err(error) => return error.status().into_response(),
  };
  let mut params = message.params.take().unwrap_or_default();
  let valid_meta = params
    .remove("_meta")
    .is_none_or(|meta| meta.is_object());
  let Some(id) = message.id else {
    return if message.method == "notifications/initialized"
      && valid_meta
      && params.is_empty()
    {
      StatusCode::ACCEPTED.into_response()
    } else {
      StatusCode::BAD_REQUEST.into_response()
    };
  };

  let result = if !valid_meta {
    Err(RpcError::INVALID_PARAMS)
  } else {
    match message.method.as_str() {
      "initialize" => initialize(&params, mcp.name()),
      "ping" if params.is_empty() => Ok(json!({})),
      "tools/list" if params.is_empty() => Ok(mcp.tools()),
      "ping" | "tools/list" => Err(RpcError::INVALID_PARAMS),
      "tools/call" => mcp.call(grant, params).await,
      _ => Err(RpcError(-32601, "Method not found")),
    }
  };
  match result {
    Ok(result) => Json(
      json!({"jsonrpc": "2.0", "id": id, "result": result}),
    )
    .into_response(),
    Err(RpcError(code, message)) => {
      rpc_error(StatusCode::OK, Some(id), code, message)
    }
  }
}

fn supported_version_header(headers: &HeaderMap) -> bool {
  let mut versions = headers.get_all(VERSION_HEADER).iter();
  let Some(version) = versions.next() else {
    // Older HTTP clients may omit the header.
    return true;
  };
  versions.next().is_none()
    && version
      .to_str()
      .is_ok_and(|value| SUPPORTED_VERSIONS.contains(&value))
}

fn rpc_error(
  status: StatusCode,
  id: Option<RpcId>,
  code: i32,
  message: &str,
) -> Response {
  (status, Json(json!({
    "jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}
  }))).into_response()
}

pub struct RpcError(pub i32, pub &'static str);

impl RpcError {
  pub const INVALID_PARAMS: Self =
    Self(-32602, "Invalid params");
  pub const SEARCH_FAILED: Self =
    Self(-32603, "Search service failed");
}

fn initialize(
  params: &Map<String, Value>,
  name: &str,
) -> Result<Value, RpcError> {
  let protocol = params
    .get("protocolVersion")
    .and_then(Value::as_str)
    .ok_or(RpcError::INVALID_PARAMS)?;
  let client = params
    .get("clientInfo")
    .and_then(Value::as_object)
    .ok_or(RpcError::INVALID_PARAMS)?;
  if protocol.is_empty()
    || !params.get("capabilities").is_some_and(Value::is_object)
    || !client.get("name").is_some_and(Value::is_string)
    || !client.get("version").is_some_and(Value::is_string)
  {
    return Err(RpcError::INVALID_PARAMS);
  }
  let version = if SUPPORTED_VERSIONS.contains(&protocol) {
    protocol
  } else {
    SUPPORTED_VERSIONS[0]
  };
  Ok(json!({
    "protocolVersion": version,
    "capabilities": {"tools": {}},
    "serverInfo": {"name": name, "version": env!("CARGO_PKG_VERSION")}
  }))
}

pub fn search_tools() -> Value {
  json!({"tools": [{
    "name": "search",
    "description": "Search documents visible in the delegated SousARC Book. Use query for space-separated AND terms, or condition for a Boolean expression.",
    "inputSchema": {
      "type": "object",
      "additionalProperties": false,
      "properties": {
        "query": {"type": "string"},
        "condition": {"anyOf": [{"$ref": "#/$defs/condition"}, {"type": "null"}]},
        "preprocess": {"enum": [null, "whitespace", "identity", "raw", "lines", "lindera"]},
        "methods": {"type": ["object", "null"], "additionalProperties": {"type": "number"}},
        "fields": {"type": "array", "items": {"type": "string"}},
        "kinds": {"type": "array", "items": {"enum": ["book", "page", "tag"]}},
        "sort": {"enum": [null, "relevance", "tree"]},
        "limit": {"type": ["integer", "null"], "minimum": 1, "maximum": 200},
        "explain": {"type": "boolean"},
        "context": {
          "type": "object",
          "additionalProperties": false,
          "properties": {
            "active_documents": {"type": "array", "items": {"type": "string", "format": "uuid"}},
            "anchor_page": {"type": ["string", "null"], "format": "uuid"},
            "weights": {
              "type": "object",
              "additionalProperties": false,
              "properties": {
                "parent": {"$ref": "#/$defs/weight"},
                "child": {"$ref": "#/$defs/weight"},
                "tag": {"$ref": "#/$defs/weight"},
                "link": {"$ref": "#/$defs/weight"}
              }
            }
          }
        }
      },
      "$defs": {"weight": {"type": "integer", "minimum": 0, "maximum": 10}, "condition": {
        "type": "object",
        "minProperties": 1,
        "maxProperties": 1,
        "additionalProperties": false,
        "properties": {
          "term": {"type": "string"},
          "and": {"type": "array", "items": {"$ref": "#/$defs/condition"}},
          "or": {"type": "array", "items": {"$ref": "#/$defs/condition"}},
          "not": {"$ref": "#/$defs/condition"}
        }
      }}
    },
    "outputSchema": {
      "type": "object",
      "required": ["hits", "incomplete"],
      "properties": {
        "hits": {"type": "array", "items": {"type": "object"}},
        "incomplete": {"type": "boolean"}
      }
    },
    "annotations": {"readOnlyHint": true, "openWorldHint": false}
  }]})
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolCall {
  pub name: String,
  #[serde(default)]
  pub arguments: Map<String, Value>,
}

pub fn tool_error(message: &str) -> Value {
  json!({"isError": true, "content": [{"type": "text", "text": message}]})
}
