//! Convert each public representation to the MCP content requested by the client.
use super::listings;
use axum::{
  body::to_bytes, http::StatusCode, response::Response,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sousarc_mcp::{
  MAX_SEARCH_RESPONSE_BYTES, PreparedCall, RpcError, ToolCall,
  tool_error,
};
use sousarc_model::external::batch::Resolution;
use std::io::{self, Write};

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Format {
  Markdown,
  Text,
  Json,
  JsonMarkdown,
  Html,
  Annotated,
}

pub(super) fn prose(name: &str) -> bool {
  matches!(name, "get_document" | "get_section" | "get_node")
}

impl Format {
  pub(super) fn schema(name: &str) -> Value {
    let mut choices =
      vec!["markdown", "text", "json", "json_markdown"];
    if prose(name) {
      choices.extend(["html", "annotated"]);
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
      Self::Annotated => "annotated",
    })
  }
}

pub(super) fn resolved(
  tool: &ToolCall,
) -> Result<bool, RpcError> {
  if !prose(&tool.name) {
    return Ok(false);
  }
  let args = &tool.arguments;
  let requested = match args.get("resolution") {
    Some(v) if v == "resolved" => Some(Resolution::Resolved),
    Some(v) if v == "source" => Some(Resolution::Source),
    Some(_) => return Err(RpcError::INVALID_PARAMS),
    None => None,
  };
  let format = match args.get("format").and_then(Value::as_str)
  {
    None | Some("json_markdown") => "markdown",
    Some(format) => format,
  };
  let part = match tool.name.as_str() {
    "get_section" => "section",
    "get_node" => "node",
    _ => args
      .get("part")
      .and_then(Value::as_str)
      .unwrap_or("document"),
  };
  crate::external::read_resolution(format, part, requested)
    .map(|mode| mode == Resolution::Resolved)
    .ok_or(RpcError::INVALID_PARAMS)
}

pub(super) struct Output {
  format: Format,
  resolved: bool,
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
    if matches!(format, Format::Html | Format::Annotated)
      && !prose(&tool.name)
    {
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
      resolved: resolved(tool)?,
      format,
      identifiers,
    })
  }

  pub(super) async fn render(
    mut self,
    name: &str,
    response: Response,
  ) -> Result<PreparedCall, RpcError> {
    if !response.status().is_success() {
      if self.format == Format::Annotated
        && response.status() == StatusCode::BAD_REQUEST
      {
        return Err(RpcError::INVALID_PARAMS);
      }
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
    if self.resolved
      || self.format == Format::Annotated
      || name == "get_documents"
    {
      let name = name.to_owned();
      return tokio::task::spawn_blocking(move || {
        self.present(&name, bytes, closed, no_content)
      })
      .await
      .map_err(|_| invalid_response())?;
    }
    self.present(name, bytes, closed, no_content)
  }

  fn present(
    self,
    name: &str,
    bytes: axum::body::Bytes,
    closed: bool,
    no_content: bool,
  ) -> Result<PreparedCall, RpcError> {
    if name == "get_documents" {
      let mut data: Value = serde_json::from_slice(&bytes)
        .map_err(|_| invalid_response())?;
      let mut content = Vec::new();
      for document in data["documents"]
        .as_array_mut()
        .ok_or_else(invalid_response)?
      {
        let text = document
          .as_object_mut()
          .and_then(|d| d.remove("markdown"))
          .filter(Value::is_string)
          .ok_or_else(invalid_response)?;
        content.push(json!({"type":"text","text":text}));
      }
      let mut result = json!({});
      result["content"] = Value::Array(content);
      result["structuredContent"] = data;
      return Ok(bounded(result));
    }
    if self.format == Format::Annotated {
      return annotated(&bytes, self.resolved).map(bounded);
    }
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
    Ok(bounded(result))
  }
}

// Diagnostics name only insertion points. In particular, an unavailable
// source must never add a document identifier or title to a diagnostic.
fn valid_provenance(fields: &Map<String, Value>) -> bool {
  let (
    Some(Value::Array(sources)),
    Some(Value::Array(diagnostics)),
  ) = (fields.get("sources"), fields.get("diagnostics"))
  else {
    return false;
  };
  sources.iter().all(|s| {
    s.as_object().is_some_and(|o| {
      o.len() == 3 + usize::from(o.contains_key("anchor"))
    }) && s["node_handle"].is_string()
      && s["title"].is_string()
      && s["document"]
        .as_str()
        .is_some_and(|key| uuid::Uuid::parse_str(key).is_ok())
      && s.get("anchor").is_none_or(Value::is_string)
  }) && diagnostics.iter().all(|d| {
    d.as_object().is_some_and(|o| o.len() == 2)
      && d["node_handle"].is_string()
      && d["issue"].is_string()
  })
}

fn annotated(
  bytes: &[u8],
  resolved: bool,
) -> Result<Value, RpcError> {
  use std::fmt::Write;
  let mut fields: Map<String, Value> =
    serde_json::from_slice(bytes)
      .map_err(|_| invalid_response())?;
  let Some(Value::String(mut text)) = fields.remove("markdown")
  else {
    return Err(invalid_response());
  };
  if fields.len() != (if resolved { 7 } else { 5 })
    || resolved && !valid_provenance(&fields)
    || !fields.get("handle").is_some_and(Value::is_string)
    || !fields.get("revision").is_some_and(Value::is_string)
    || !fields.get("collapses").is_some_and(Value::is_array)
  {
    return Err(invalid_response());
  }
  let data = Value::Object(fields);
  for style in
    data["styles"].as_array().ok_or_else(invalid_response)?
  {
    let kind =
      style["type"].as_str().ok_or_else(invalid_response)?;
    let color =
      style["color"].as_str().ok_or_else(invalid_response)?;
    write!(text, "\n\n- `{kind}` `{color}`").unwrap();
    for target in style["targets"]
      .as_array()
      .ok_or_else(invalid_response)?
    {
      let key = target.as_str().ok_or_else(invalid_response)?;
      write!(text, " `{key}`").unwrap();
    }
  }
  let mut blocks = vec![json!({"type":"text"})];
  let images =
    data["images"].as_array().ok_or_else(invalid_response)?;
  for image in images {
    let node = image["node_handle"]
      .as_str()
      .ok_or_else(invalid_response)?;
    if let Some(uri) = image.get("uri") {
      let uri = uri.as_str().ok_or_else(invalid_response)?;
      write!(
        text,
        "\n\n- Image `{node}` — `asset_get` URI `{uri}`"
      )
      .unwrap();
      blocks.push(
        json!({"type":"resource_link","name":node,"uri":uri}),
      );
    }
  }
  if !images.is_empty() && blocks.len() == 1 {
    text.push_str("\n\nRequest `images: links` for available image URIs if authorized.");
  }
  blocks[0]["text"] = Value::String(text);
  let mut result = json!({});
  result["content"] = Value::Array(blocks);
  result["structuredContent"] = data;
  Ok(result)
}

fn bounded(result: Value) -> PreparedCall {
  // The wire representation can be much larger than the upstream body:
  // escaped text and the structured payload both count toward the limit.
  if serde_json::to_writer(
    Budget(MAX_SEARCH_RESPONSE_BYTES),
    &result,
  )
  .is_err()
  {
    return oversized();
  }
  result.into()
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

pub(super) const SIZE_ERROR: &str = "Tool response exceeded the size limit. Request a smaller section, a narrower search, or a shorter listing.";

fn oversized() -> PreparedCall {
  PreparedCall {
    limit_exceeded: true,
    ..tool_error(SIZE_ERROR).into()
  }
}

pub(super) async fn domain_error(
  response: Response,
) -> PreparedCall {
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
  let message = match code {
    Some("unresolved") if status == 422 => {
      let locations = &body.as_ref().unwrap()["diagnostics"];
      tool_error(&format!(
        "Unresolved document insertions: {locations}"
      ))
    }
    Some("response_too_large") => return oversized(),
    Some("revision_conflict") => tool_error(&format!(
      "Document API returned HTTP {status} (revision_conflict). Reload the document and retry with the current revision."
    )),
    Some("stale_cursor") => tool_error(&format!(
      "Document API returned HTTP {status} (stale_cursor). Retry from the first page."
    )),
    Some(code) => tool_error(&format!(
      "Document API returned HTTP {status} ({code})."
    )),
    None => tool_error(&format!(
      "Document API returned HTTP {status}."
    )),
  };
  message.into()
}
