//! Stateless Streamable HTTP transport shared by the search delegation and document tools.
mod transport;
pub use transport::respond;

use axum::{http::HeaderMap, response::Response};
use serde::Deserialize;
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
  async fn call(
    &self,
    grant: Self::Grant,
    params: Map<String, Value>,
  ) -> Result<Value, RpcError>;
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
