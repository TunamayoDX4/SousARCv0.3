//! Stateless Streamable HTTP transport shared by the search delegation and document tools.
mod transport;
pub use transport::respond;

use axum::{http::HeaderMap, response::Response};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{future::Future, pin::Pin};

pub const SUPPORTED_VERSIONS: [&str; 2] =
  ["2025-11-25", "2025-06-18"];
pub const VERSION_HEADER: &str = "mcp-protocol-version";
pub const MAX_REQUEST_BYTES: usize = 128 * 1024;
pub const MAX_SEARCH_RESPONSE_BYTES: usize = 8 * 1024 * 1024;
pub const IMAGE_SIZE_ERROR: &str = "Image exceeds the response size limit. Use vision or the external REST API with separate authorization.";

#[async_trait::async_trait]
pub trait Service: Send + Sync {
  type Grant: Send;
  fn name(&self) -> &'static str;
  fn accepts_origin(&self, headers: &HeaderMap) -> bool;
  async fn authenticate(
    &self,
    headers: &HeaderMap,
  ) -> Result<Self::Grant, Response>;
  /// Public HTTPS origin supplied by the authenticated authority.
  fn public_origin<'a>(
    &'a self,
    _grant: &'a Self::Grant,
  ) -> Option<&'a str> {
    None
  }
  fn tools(&self) -> Value;
  fn tools_for(&self, _grant: &Self::Grant) -> Value {
    self.tools()
  }
  /// Resources are discovered through tool results, never enumerated.
  fn resources_for(&self, _grant: &Self::Grant) -> bool {
    false
  }
  async fn read_resource(
    &self,
    _grant: Self::Grant,
    _uri: String,
  ) -> Result<Value, DispatchError> {
    Err(RpcError(-32601, "Method not found").into())
  }
  async fn call(
    &self,
    grant: Self::Grant,
    params: Map<String, Value>,
  ) -> Result<Value, RpcError>;

  async fn prepare_call(
    &self,
    grant: Self::Grant,
    params: Map<String, Value>,
  ) -> Result<PreparedCall, DispatchError> {
    Ok(self.call(grant, params).await?.into())
  }
}

/// A credential can be revoked after initial authentication.
pub enum DispatchError {
  Rpc(RpcError),
  Http(Box<Response>),
}

impl From<RpcError> for DispatchError {
  fn from(error: RpcError) -> Self {
    Self::Rpc(error)
  }
}

/// A deleted grant target is an absent resource for resource reads. The
/// document service marks only that failure and identifies its image tool.
#[derive(Clone, Copy)]
pub struct MissingResourceTarget(pub &'static str);

pub enum CompletionError {
  Tool(Value),
  Http(Box<Response>),
}

/// Defer a session touch until the SDK has serialized a successful reply
/// within the wire limit. A failure replaces the result, including the
/// bearer challenge if the credential expired while producing the reply.
pub type Completion = Pin<
  Box<dyn Future<Output = Result<(), CompletionError>> + Send>,
>;

pub struct PreparedCall {
  pub result: Value,
  pub completion: Option<Completion>,
  /// Return an actionable tool error on overflow. Legacy services use -32603.
  pub overflow: Option<&'static str>,
  /// The renderer already replaced an oversized result with a tool error.
  pub limit_exceeded: bool,
}

impl From<Value> for PreparedCall {
  fn from(result: Value) -> Self {
    Self {
      result,
      completion: None,
      overflow: None,
      limit_exceeded: false,
    }
  }
}

pub struct RpcError(pub i32, pub &'static str);

impl RpcError {
  pub const INVALID_PARAMS: Self =
    Self(-32602, "Invalid params");
  pub const SEARCH_FAILED: Self =
    Self(-32603, "Search service failed");
}

pub fn search_tools() -> Value {
  json!({"tools": [{
    "name": "search",
    "description": "Search documents visible in the delegated SousARC Book. Use query for space-separated AND terms, or condition for a Boolean expression. Select only the table field to evaluate conditions within each table and return one hit per matching table.",
    "inputSchema": {
      "type": "object",
      "additionalProperties": false,
      "properties": {
        "query": {"type": "string"},
        "resolution": {"enum": ["source", "resolved"], "default": "source", "description": "Use resolved to search displayed formula values and references readable within the grant. Matches belong to the document containing the reference."},
        "condition": {"anyOf": [{"$ref": "#/$defs/condition"}, {"type": "null"}]},
        "preprocess": {"enum": [null, "whitespace", "identity", "raw", "lines", "lindera"]},
        "methods": {"type": ["object", "null"], "additionalProperties": {"type": "number"}},
        "fields": {"type": "array", "items": {"enum": ["title", "id", "heading", "summary", "overview", "body", "table"]}},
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

#[cfg(test)]
mod tests;
