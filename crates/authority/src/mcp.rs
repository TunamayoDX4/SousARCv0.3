use axum::{
  Json, Router,
  body::{Body, to_bytes},
  extract::{
    DefaultBodyLimit, FromRequest, Request, State,
    rejection::JsonRejection,
  },
  http::{HeaderMap, HeaderValue, StatusCode, header},
  middleware,
  response::{IntoResponse, Response},
  routing::post,
};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value, json};
use sousarc_auth::Auth;
use sousarc_model::User;
use tower::ServiceExt;
use uuid::Uuid;

const SUPPORTED_VERSIONS: [&str; 2] =
  ["2025-11-25", "2025-06-18"];
const VERSION_HEADER: &str = "mcp-protocol-version";
const MAX_REQUEST_BYTES: usize = 128 * 1024;
const MAX_SEARCH_RESPONSE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone)]
struct Mcp {
  auth: Auth,
  read: Router,
}

pub(crate) fn router(auth: Auth, read: Router) -> Router {
  Router::new()
    .route("/search/delegations", post(issue))
    .route("/mcp", post(rpc))
    .layer(DefaultBodyLimit::max(MAX_REQUEST_BYTES))
    .layer(middleware::map_response(no_store))
    .with_state(Mcp { auth, read })
}

async fn no_store(mut response: Response) -> Response {
  response.headers_mut().insert(
    header::CACHE_CONTROL,
    HeaderValue::from_static("no-store"),
  );
  response
}

#[derive(Deserialize)]
struct DelegationRequest {
  book: Uuid,
  #[serde(flatten)]
  extra: Map<String, Value>,
}

async fn issue(
  State(mcp): State<Mcp>,
  req: Request,
) -> Result<Response, StatusCode> {
  let headers = req.headers().clone();
  let input =
    Json::<DelegationRequest>::from_request(req, &mcp).await;
  let session = mcp.auth.delegation_session(&headers).await?;
  let Json(input) = input.map_err(|error| error.status())?;
  if !input.extra.is_empty() {
    return Err(StatusCode::UNPROCESSABLE_ENTITY);
  }
  mcp.check_book(session.user(), input.book).await?;
  let grant =
    mcp.auth.issue_search_delegation(session, input.book)?;
  Ok((StatusCode::CREATED, Json(grant)).into_response())
}

impl Mcp {
  async fn check_book(
    &self,
    user: &User,
    book: Uuid,
  ) -> Result<(), StatusCode> {
    let request =
      Request::get(format!("/search/books/{book}/revision"))
        .extension(user.clone())
        .body(Body::empty())
        .expect("valid Book revision URI");
    let response =
      self.read.clone().oneshot(request).await.unwrap();
    match response.status() {
      StatusCode::OK => Ok(()),
      // Give invisible and absent Books the same response.
      StatusCode::FORBIDDEN | StatusCode::NOT_FOUND => {
        Err(StatusCode::NOT_FOUND)
      }
      StatusCode::UNAUTHORIZED => Err(StatusCode::UNAUTHORIZED),
      _ => Err(StatusCode::SERVICE_UNAVAILABLE),
    }
  }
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

async fn rpc(State(mcp): State<Mcp>, req: Request) -> Response {
  if !mcp.auth.accepts_mcp_origin(req.headers()) {
    return StatusCode::FORBIDDEN.into_response();
  }
  // Resolve credentials after reading the body so a slow upload cannot
  // carry a revoked or expired session into dispatch.
  let headers = req.headers().clone();
  let parsed =
    Json::<RpcMessage>::from_request(req, &mcp).await;
  let (user, book) =
    match mcp.auth.delegated_search_user(&headers).await {
      Ok(grant) => grant,
      Err(status) => return auth_error(status),
    };
  if let Err(status) = mcp.check_book(&user, book).await {
    return auth_error(status);
  }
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
      "initialize" => initialize(&params),
      "ping" if params.is_empty() => Ok(json!({})),
      "tools/list" if params.is_empty() => Ok(tools()),
      "ping" | "tools/list" => Err(RpcError::INVALID_PARAMS),
      "tools/call" => mcp.call_tool(user, book, params).await,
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

fn auth_error(status: StatusCode) -> Response {
  let mut response = status.into_response();
  if status == StatusCode::UNAUTHORIZED {
    response.headers_mut().insert(
      header::WWW_AUTHENTICATE,
      HeaderValue::from_static("Bearer realm=\"sousarc-mcp\""),
    );
  }
  response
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

struct RpcError(i32, &'static str);

impl RpcError {
  const INVALID_PARAMS: Self = Self(-32602, "Invalid params");
  const SEARCH_FAILED: Self =
    Self(-32603, "Search service failed");
}

fn initialize(
  params: &Map<String, Value>,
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
    "serverInfo": {"name": "sousarc-search", "version": env!("CARGO_PKG_VERSION")}
  }))
}

fn tools() -> Value {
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
struct ToolCall {
  name: String,
  #[serde(default)]
  arguments: Map<String, Value>,
}

impl Mcp {
  async fn call_tool(
    &self,
    user: User,
    book: Uuid,
    params: Map<String, Value>,
  ) -> Result<Value, RpcError> {
    let ToolCall {
      name,
      mut arguments,
    } = serde_json::from_value(Value::Object(params))
      .map_err(|_| RpcError::INVALID_PARAMS)?;
    if name != "search" {
      return Err(RpcError(-32602, "Unknown tool"));
    }
    if arguments.contains_key("book")
      || arguments.contains_key("workshop")
    {
      return Ok(tool_error(
        "The delegation sets the Book scope. Omit book and workshop.",
      ));
    }
    arguments.insert("book".into(), json!(book));
    let request = Request::post("/search")
      .header(header::CONTENT_TYPE, "application/json")
      .extension(user)
      .body(Body::from(Value::Object(arguments).to_string()))
      .expect("valid search request");
    let response =
      self.read.clone().oneshot(request).await.unwrap();
    match response.status() {
      StatusCode::OK => {}
      StatusCode::BAD_REQUEST
      | StatusCode::UNPROCESSABLE_ENTITY => {
        return Ok(tool_error(
          "Search arguments were rejected. Check the search options and query.",
        ));
      }
      StatusCode::FORBIDDEN | StatusCode::NOT_FOUND => {
        return Ok(tool_error(
          "The delegated Book is no longer visible.",
        ));
      }
      StatusCode::PAYLOAD_TOO_LARGE => {
        return Ok(tool_error(
          "Search exceeded the service limit. Narrow the query.",
        ));
      }
      _ => return Err(RpcError::SEARCH_FAILED),
    }
    let bytes =
      to_bytes(response.into_body(), MAX_SEARCH_RESPONSE_BYTES)
        .await
        .map_err(|_| RpcError::SEARCH_FAILED)?;
    let response: Value = serde_json::from_slice(&bytes)
      .map_err(|_| RpcError::SEARCH_FAILED)?;
    if !response.get("hits").is_some_and(Value::is_array)
      || !response
        .get("incomplete")
        .is_some_and(Value::is_boolean)
    {
      return Err(RpcError::SEARCH_FAILED);
    }
    Ok(json!({
      "structuredContent": response,
      "content": [{"type": "text", "text": response.to_string()}]
    }))
  }
}

fn tool_error(message: &str) -> Value {
  json!({"isError": true, "content": [{"type": "text", "text": message}]})
}

#[cfg(test)]
mod tests;
