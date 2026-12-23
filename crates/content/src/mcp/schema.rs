//! MCP discovery. Each schema describes the operations available to this grant.
use super::presentation::{Format, prose};
use crate::external::navigation::{
  DEFAULT_LIMIT, Include, MAX_LIMIT, RELATIONS,
};
use serde_json::{Value, json};
use sousarc_mcp::search_tools;
use std::num::NonZeroU32;

fn string() -> Value {
  json!({"type":"string"})
}
fn uuid() -> Value {
  json!({"type":"string","format":"uuid"})
}
fn handle() -> Value {
  json!({"type":"string","pattern":"^[A-Za-z0-9_-]{11}$"})
}
fn code() -> Value {
  json!({"type":"string","pattern":"^[A-Za-z0-9._~-]{1,80}:[A-Za-z0-9_-]+$","description":"Session code issued to this PAT."})
}

fn tool(
  name: &str,
  description: &str,
  mut properties: Value,
  required: &[&str],
  read_only: bool,
) -> Value {
  properties["format"] = Format::schema(name);
  json!({
    "name":name, "description":description,
    "inputSchema":{"type":"object","additionalProperties":false,"properties":properties,"required":required},
    "annotations":{"readOnlyHint":read_only,"openWorldHint":false}
  })
}

fn document_tool(
  name: &str,
  description: &str,
  mut properties: Value,
  required: &[&str],
  sessions: bool,
) -> Value {
  properties["handle"] = handle();
  let mut t =
    tool(name, description, properties, required, true);
  let s = &mut t["inputSchema"];
  if prose(name) {
    s["properties"]["expand_collapses"] =
      json!({"type":"boolean","default":false});
    s["properties"]["images"] = json!({"enum":["none","metadata","links"],"default":"metadata",
      "description":"With annotated output, request image references or links for permitted images."});
    s["properties"]["expected_revision"] =
      json!({"type":"string","pattern":"^(0|[1-9][0-9]*)$"});
    s["if"] = json!({"required":["format"],"properties":{"format":{"const":"annotated"}}});
    s["then"] =
      json!({"properties":{"part":{"const":"document"}}});
    s["else"] = json!({"properties":{"expand_collapses":false,"images":false,"expected_revision":false}});
    s["properties"]["resolution"] = json!({
      "type":"string","enum":["source","resolved"],"default":"resolved",
      "description":"Reading formats evaluate formulas and expand authorized references by default. Use source for formulas and reference markers. JSON and metadata always use source. Resolved annotations include sources and diagnostics."
    });
    s["allOf"] = json!([{
      "if":{"required":["resolution"],"properties":{"resolution":{"const":"resolved"}}},
      "then":{"properties":{"part":{"const":"document"},"format":{"enum":["markdown","text","html","annotated","json_markdown"]}}}
    }]);
  }
  if sessions {
    s["properties"]["session_code"] = code();
    s["anyOf"] = json!([{"required":["handle"]},{"required":["session_code"]}]);
  } else {
    s["required"]
      .as_array_mut()
      .unwrap()
      .push(json!("handle"));
  }
  t
}

pub(super) fn batch() -> Value {
  json!({
    "name": "get_documents",
    "description": "Read a Book or Page and descendant Pages in tree order, or a list of documents in the given order. Returns one Markdown text block per document. Request source for formulas and original SSDF bodies.",
    "inputSchema": {
      "type": "object", "additionalProperties":false,
      "properties": {
        "root_handle":handle(),
        "handles":{"type":"array","minItems":1,"maxItems":sousarc_model::external::batch::MAX_DOCUMENTS,"uniqueItems":true,"items":handle()},
        "resolution":{"type":"string","enum":["resolved","source"],"default":"resolved"},
        "strict":{"type":"boolean","default":false,"description":"Fail on any unresolved insertion."}
      },
      "oneOf":[{"required":["root_handle"]},{"required":["handles"]}]
    },
    "annotations":{"readOnlyHint":true,"openWorldHint":false}
  })
}

fn search(sessions: bool) -> Value {
  let mut t = search_tools()["tools"][0].take();
  t["description"] = json!(
    "Search visible documents and matching nodes. Use document_handle and node_handle to read a match."
  );
  // Plain Markdown and text do not carry a structuredContent payload.
  t.as_object_mut().unwrap().remove("outputSchema");
  let s = &mut t["inputSchema"];
  s["properties"]["book"] = uuid();
  s["properties"]["workshop"] = uuid();
  s["properties"]["format"] = Format::schema("search");
  s["properties"]["scope"] = json!({"enum":["global"]});
  if sessions {
    s["properties"]["session_code"] = code();
    s["properties"]["scope"] = json!({"enum":["document","subtree","global"],"description":"Session searches default to subtree. Global searches the whole grant."});
    s["if"] = json!({"required":["scope"],"properties":{"scope":{"enum":["document","subtree"]}}});
    s["then"] = json!({"required":["session_code"]});
  }
  t
}

fn resolve() -> Value {
  let mut t = tool(
    "resolve_document",
    "Resolve a local reader URL or a document UUIDv7 to a handle.",
    json!({"key":uuid(),"url":string(),"kind":{"enum":["book","page","tag"]},"workshop_key":uuid(),"book_key":uuid()}),
    &[],
    true,
  );
  t["inputSchema"]["oneOf"] = json!([
    {"required":["key"],"properties":{"url":false}},
    {"required":["url"],"properties":{"key":false,"kind":false,"book_key":false,"workshop_key":false}}
  ]);
  t
}

fn session_tools() -> [Value; 2] {
  let mut manage = tool(
    "manage_session",
    "Create, list, inspect or close this PAT's browsing sessions. Closing a session discards its history.",
    json!({"action":{"enum":["create","list","status","close"]},"session_code":code(),"idle_seconds":{"type":"integer","minimum":1}}),
    &["action"],
    false,
  );
  manage["inputSchema"]["oneOf"] = json!([
    {"properties":{"action":{"const":"create"},"session_code":false}},
    {"properties":{"action":{"const":"list"},"session_code":false,"idle_seconds":false}},
    {"properties":{"action":{"enum":["status","close"]},"idle_seconds":false},"required":["session_code"]}
  ]);
  let mut cursor = tool(
    "move_cursor",
    "Move from the specified session revision. Open accepts one document key, local URL (including an index href), or handle and an optional heading_id.",
    json!({"action":{"enum":["open","first_child","parent","back","forward"]},"session_code":code(),"base_revision":{"type":"integer","minimum":0},
      "key":uuid(),"url":string(),"handle":handle(),"heading_id":uuid()}),
    &["session_code", "action", "base_revision"],
    false,
  );
  cursor["inputSchema"]["oneOf"] = json!([
    {"properties":{"action":{"const":"open"}},"oneOf":[{"required":["key"]},{"required":["url"]},{"required":["handle"]}]},
    {"properties":{"action":{"enum":["first_child","parent","back","forward"]},"key":false,"url":false,"handle":false,"heading_id":false}}
  ]);
  [manage, cursor]
}

pub(super) fn tools(
  max_relation_hops: NonZeroU32,
  sessions: bool,
  images: bool,
) -> Value {
  let include = json!({"type":"array","uniqueItems":true,"items":{"enum":[Include::Description, Include::Snippet]}});
  let hop_distance = json!({"type":"integer","minimum":1,"maximum":max_relation_hops});
  let hops = json!({
    "description":"Follow this relation up to a distance or within an inclusive shortest-path range.",
    "default":1,
    "oneOf":[hop_distance, {"type":"object","additionalProperties":false,"required":["min","max"],"properties":{"min":hop_distance,"max":hop_distance}}]
  });
  let mut section = document_tool(
    "get_section",
    "Read a complete section as resolved Markdown by default. Select by heading_id or by exact heading and 1-based occurrence. With only a session_code, read its current heading.",
    json!({"heading_id":uuid(),"heading":string(),"occurrence":{"type":"integer","minimum":1,"default":1}}),
    &[],
    sessions,
  );
  section["inputSchema"]["oneOf"] = json!([
    {"required":["heading"],"properties":{"heading_id":false}},
    {"required":["heading_id"],"properties":{"heading":false,"occurrence":false}}
  ]);
  if sessions {
    section["inputSchema"]["oneOf"].as_array_mut().unwrap().push(json!({
      "required":["session_code"],"properties":{"handle":false,"heading":false,"heading_id":false,"occurrence":false}
    }));
  }
  let mut tools = vec![
    search(sessions),
    resolve(),
    document_tool(
      "get_document",
      "Read the document as resolved Markdown by default. Use JSON for metadata and original SSDF, or part metadata for metadata alone.",
      json!({"part":{"enum":["document","metadata"],"default":"document"}}),
      &[],
      sessions,
    ),
    document_tool(
      "list_nodes",
      "List document nodes and their handles. Optionally filter to sections with an exact heading.",
      json!({"heading":string()}),
      &[],
      sessions,
    ),
    section,
    document_tool(
      "get_node",
      "Read a node as resolved Markdown by default. Use JSON for its original SSDF subtree.",
      json!({"node":handle()}),
      &["node"],
      sessions,
    ),
    document_tool(
      "get_handle",
      "Read a document summary and refresh its handle.",
      json!({"include":include}),
      &[],
      sessions,
    ),
    document_tool(
      "list_document_relations",
      "List visible related documents in tree order within each hop distance. Children lists direct child Pages.",
      json!({"relation":{"enum":RELATIONS},"hops":hops,"include":include,"limit":{"type":"integer","minimum":1,"maximum":MAX_LIMIT,"default":DEFAULT_LIMIT},"cursor":string()}),
      &["relation"],
      sessions,
    ),
    document_tool(
      "get_index",
      "List up to 50 headings in document order. Supply next_cursor with the same levels to continue.",
      json!({"levels":{"type":"string","description":"H1–H6 level or range, e.g. 2, 1..=3, 2..4, ..=3 or 3.."},"cursor":string()}),
      &[],
      sessions,
    ),
  ];
  if sessions {
    tools.extend(session_tools());
  }
  if images {
    tools.push(json!({
      "name":"asset_get",
      "description":"Read an image from an annotated document link. Defaults to vision even for a stored URI.",
      "inputSchema":{"type":"object","additionalProperties":false,"required":["uri"],
        "properties":{"uri":{"type":"string","format":"uri"},
          "variant":{"enum":["vision","stored"],"default":"vision"}}},
      "annotations":{"readOnlyHint":true,"openWorldHint":false}
    }));
  }
  json!({"tools":tools})
}

// The shared dispatcher decodes typed operations. Check the MCP-specific
// argument forms that differ from the REST query and body representations.
pub(super) fn validate(
  tool: &sousarc_mcp::ToolCall,
) -> Result<(), sousarc_mcp::RpcError> {
  let a = &tool.arguments;
  let has = |key: &str| a.contains_key(key);
  let invalid = sousarc_mcp::RpcError::INVALID_PARAMS;
  if tool.name == "get_documents" {
    // The typed operation validates all other fields before resolving handles.
    return if has("format") || has("session_code") {
      Err(invalid)
    } else {
      Ok(())
    };
  }
  if prose(&tool.name) {
    if has("node") && tool.name != "get_node"
      || has("part") && tool.name != "get_document"
    {
      return Err(invalid);
    }
    super::presentation::resolved(tool)?;
  } else if let Some(resolution) = a.get("resolution")
    && (tool.name != "search"
      || !matches!(
        resolution.as_str(),
        Some("source" | "resolved")
      ))
  {
    return Err(invalid);
  }
  if a.get("format").is_some_and(|v| v == "annotated") {
    if !prose(&tool.name)
      || a.get("part").is_some_and(|v| {
        v != "document" || tool.name != "get_document"
      })
      || a
        .get("expand_collapses")
        .is_some_and(|v| !v.is_boolean())
      || a.get("images").is_some_and(|v| {
        !matches!(
          v.as_str(),
          Some("none" | "metadata" | "links")
        )
      })
      || a.get("expected_revision").is_some_and(|v| {
        !v.as_str().is_some_and(
          sousarc_model::external::images::valid_revision,
        )
      })
    {
      return Err(invalid);
    }
  } else if has("expand_collapses")
    || has("images")
    || has("expected_revision")
  {
    return Err(invalid);
  }
  for (key, v) in a {
    // Serde enums also accept a single-key map. The wire schema
    // requires the string spelling of the selected representation.
    if matches!(key.as_str(), "format" | "variant")
      && !v.is_string()
    {
      return Err(invalid);
    }
    let nullable = tool.name == "search"
      && matches!(
        key.as_str(),
        "preprocess"
          | "condition"
          | "methods"
          | "sort"
          | "limit"
      );
    if v.is_null() && !nullable {
      return Err(invalid);
    }
  }
  if tool.name == "resolve_document" && has("session_code") {
    return Err(invalid);
  }
  for key in [
    "key",
    "workshop_key",
    "book_key",
    "heading_id",
    "book",
    "workshop",
  ] {
    if let Some(value) = a.get(key)
      && !value
        .as_str()
        .is_some_and(|id| uuid::Uuid::parse_str(id).is_ok())
    {
      return Err(invalid);
    }
  }
  if let Some(include) = a.get("include") {
    let Some(fields) = include.as_array() else {
      return Err(invalid);
    };
    if fields.len() > 2
      || (fields.len() == 2 && fields[0] == fields[1])
    {
      return Err(invalid);
    }
  }
  let valid = match tool.name.as_str() {
    "resolve_document" => {
      (has("key") && !has("url"))
        || (has("url")
          && !["key", "book_key", "workshop_key", "kind"]
            .iter()
            .any(|k| has(k)))
    }
    "get_section" => {
      (has("heading") && !has("heading_id"))
        || (!has("heading")
          && !has("occurrence")
          && (has("heading_id")
            || has("session_code") && !has("handle")))
    }
    "manage_session" => a
      .get("idle_seconds")
      .is_none_or(|v| v.as_u64().is_some_and(|n| n > 0)),
    "move_cursor" => {
      let targets = ["key", "url", "handle"]
        .iter()
        .filter(|k| has(k))
        .count();
      if a.get("action").and_then(Value::as_str) == Some("open")
      {
        targets == 1
      } else {
        targets == 0 && !has("heading_id")
      }
    }
    _ => true,
  };
  if valid { Ok(()) } else { Err(invalid) }
}
