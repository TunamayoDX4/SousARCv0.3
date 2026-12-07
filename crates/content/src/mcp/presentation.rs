//! Convert each public representation to the MCP content requested by the client.
use super::listings;
use axum::{
  body::to_bytes, http::StatusCode, response::Response,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sousarc_mcp::{
  MAX_SEARCH_RESPONSE_BYTES, RpcError, ToolCall, tool_error,
};
use std::io::{self, Write};

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Format {
  Markdown,
  Text,
  Json,
  JsonMarkdown,
  Html,
}

fn prose(name: &str) -> bool {
  matches!(name, "get_document" | "get_section" | "get_node")
}

impl Format {
  pub(super) fn schema(name: &str) -> Value {
    let mut choices =
      vec!["markdown", "text", "json", "json_markdown"];
    if prose(name) {
      choices.push("html");
    }
    json!({"type":"string","enum":choices,"default":if prose(name) {"markdown"} else {"json_markdown"}})
  }

  fn upstream(self, name: &str) -> Option<&'static str> {
    if name == "get_index" {
      return Some("json");
    }
    prose(name).then_some(match self {
      Self::Markdown | Self::JsonMarkdown => "markdown",
      Self::Json => "json",
      Self::Html => "html",
      Self::Text => "text",
    })
  }
}

pub(super) struct Output {
  format: Format,
  identifiers: Map<String, Value>,
}

impl Output {
  pub(super) fn prepare(
    tool: &mut ToolCall,
  ) -> Result<Self, RpcError> {
    let format = match tool.arguments.remove("format") {
      Some(value) => serde_json::from_value(value)
        .map_err(|_| RpcError::INVALID_PARAMS)?,
      None if prose(&tool.name) => Format::Markdown,
      None => Format::JsonMarkdown,
    };
    if format == Format::Html && !prose(&tool.name) {
      return Err(RpcError::INVALID_PARAMS);
    }
    let mut identifiers = Map::new();
    for key in [
      "handle",
      "session_code",
      "node",
      "heading_id",
      "heading",
      "occurrence",
      "part",
      "action",
    ] {
      if let Some(value) = tool.arguments.get(key) {
        identifiers.insert(key.into(), value.clone());
      }
    }
    if let Some(upstream) = format.upstream(&tool.name) {
      tool.arguments.insert("format".into(), json!(upstream));
    }
    Ok(Self {
      format,
      identifiers,
    })
  }

  pub(super) async fn render(
    mut self,
    name: &str,
    response: Response,
  ) -> Result<Value, RpcError> {
    if !response.status().is_success() {
      return Ok(domain_error(response).await);
    }
    if self.format == Format::JsonMarkdown
      && prose(name)
      && let Some(target) = response
        .extensions()
        .get::<crate::external::ReadReference>(
      )
    {
      self.identifiers.insert("key".into(), json!(target.key));
      self
        .identifiers
        .insert("handle".into(), json!(target.handle));
      self
        .identifiers
        .insert("revision".into(), json!(target.revision));
      if let Some(id) = target.heading_id {
        self.identifiers.insert("heading_id".into(), json!(id));
      }
    }
    let closed = name == "manage_session"
      && self.identifiers.get("action")
        == Some(&json!("close"));
    let no_content =
      response.status() == StatusCode::NO_CONTENT;
    let bytes = match to_bytes(
      response.into_body(),
      MAX_SEARCH_RESPONSE_BYTES,
    )
    .await
    {
      Ok(bytes) => bytes,
      Err(_) => return Ok(oversized()),
    };
    let (text, structured) = if prose(name)
      && self.format != Format::Json
    {
      let text = String::from_utf8(bytes.into())
        .map_err(|_| invalid_response())?;
      let structured = (self.format == Format::JsonMarkdown)
        .then_some(Value::Object(self.identifiers));
      (text, structured)
    } else {
      let value: Value = if closed
        && (no_content || bytes.is_empty())
      {
        json!({"closed":true,"session_code":self.identifiers["session_code"]})
      } else {
        serde_json::from_slice(&bytes)
          .map_err(|_| invalid_response())?
      };
      if !value.is_object() {
        return Err(invalid_response());
      }
      let text = if self.format == Format::Json {
        value.to_string()
      } else {
        listings::render(
          name,
          &value,
          self.format != Format::Text,
          closed,
        )?
      };
      let structured = matches!(
        self.format,
        Format::Json | Format::JsonMarkdown
      )
      .then_some(value);
      (text, structured)
    };
    let mut result =
      json!({"content":[{"type":"text","text":text}]});
    if let Some(structured) = structured {
      result["structuredContent"] = structured;
    }
    // The wire representation can be much larger than the upstream body:
    // escaped text and the structured payload both count toward the limit.
    if serde_json::to_writer(
      Budget(MAX_SEARCH_RESPONSE_BYTES),
      &result,
    )
    .is_err()
    {
      return Ok(oversized());
    }
    Ok(result)
  }
}

struct Budget(usize);
impl Write for Budget {
  fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
    self.0 = self
      .0
      .checked_sub(bytes.len())
      .ok_or(io::ErrorKind::FileTooLarge)?;
    Ok(bytes.len())
  }
  fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }
}

pub(super) fn invalid_response() -> RpcError {
  RpcError(-32603, "Invalid document tool response")
}

fn oversized() -> Value {
  tool_error(
    "Tool response exceeded the size limit. Request a smaller section, a narrower search, or a shorter listing.",
  )
}

pub(super) async fn domain_error(response: Response) -> Value {
  let status = response.status().as_u16();
  let body = to_bytes(response.into_body(), 4096)
    .await
    .ok()
    .and_then(|bytes| {
      serde_json::from_slice::<Value>(&bytes).ok()
    });
  let code = body
    .as_ref()
    .and_then(|v| v["error"].as_str())
    .filter(|s| {
      !s.is_empty()
        && s.len() <= 64
        && s.bytes().all(|c| {
          c.is_ascii_lowercase()
            || c.is_ascii_digit()
            || c == b'_'
        })
    });
  match code {
    Some("stale_cursor") => tool_error(&format!(
      "Document API returned HTTP {status} (stale_cursor). Retry from the first page."
    )),
    Some(code) => tool_error(&format!(
      "Document API returned HTTP {status} ({code})."
    )),
    None => tool_error(&format!(
      "Document API returned HTTP {status}."
    )),
  }
}
