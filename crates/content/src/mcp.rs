//! Read-only document tools on the public Streamable HTTP endpoint.
use crate::{
  Upstream, api_error, external, proxy, upstream_response,
};
use axum::{
  body::{Body, to_bytes},
  extract::{Request, State},
  http::{HeaderMap, Method, StatusCode, header},
  response::{IntoResponse, Response},
};
use external::{
  navigation::{
    DEFAULT_LIMIT, Include, MAX_LIMIT, RELATIONS,
    relations_path, summary_path,
  },
  query_path as route,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sousarc_mcp::{
  MAX_SEARCH_RESPONSE_BYTES, RpcError, Service, ToolCall,
  search_tools, tool_error,
};
use sousarc_model::external::{Hops, Relation};
use std::num::NonZeroU32;
use tower::ServiceExt;

pub(super) async fn rpc(
  State(up): State<Upstream>,
  req: Request,
) -> Response {
  let legacy = req
    .headers()
    .get(header::AUTHORIZATION)
    .and_then(|v| v.to_str().ok())
    .and_then(|v| v.split_once(' '))
    .is_some_and(|(scheme, token)| {
      scheme.eq_ignore_ascii_case("bearer")
        && token.starts_with("sarc_mcp_")
    });
  if legacy {
    return proxy(State(up), req).await;
  }
  sousarc_mcp::respond(&up, req).await
}

#[derive(Deserialize)]
struct Principal {
  read: bool,
}

fn object_tool(
  name: &str,
  description: &str,
  properties: Value,
  required: &[&str],
) -> Value {
  json!({
    "name":name,"description":description,
    "inputSchema":{"type":"object","additionalProperties":false,"properties":properties,"required":required},
    "annotations":{"readOnlyHint":true,"openWorldHint":false}
  })
}

fn tools_list(max_relation_hops: NonZeroU32) -> Value {
  let mut search = search_tools()["tools"][0].take();
  search["description"] = json!(
    "Search visible documents in the granted Book or Workshop. Results include handles for the documents and matching nodes."
  );
  let field = || json!({"type":"string"});
  let props = &mut search["inputSchema"]["properties"];
  props["book"] = field();
  props["workshop"] = field();
  let format = || json!({"type":"string","enum":["json","markdown","html"]});
  let include = || {
    json!({
      "type":"array",
      "uniqueItems":true,
      "items":{"type":"string","enum":[Include::Description,Include::Snippet]}
    })
  };
  let hop_distance = json!({"type":"integer","minimum":1,"maximum":max_relation_hops});
  let hops = json!({
    "description":"Follow the same relation up to this distance, or select an inclusive range of shortest visible-path distances.",
    "default":1,
    "oneOf":[
      hop_distance,
      {"type":"object","additionalProperties":false,"required":["min","max"],
        "properties":{"min":hop_distance,"max":hop_distance}}
    ]
  });
  json!({"tools":[search,
    object_tool("resolve_document","Resolve a local reader URL or a UUIDv7 to a document handle.",
      json!({"key":field(),"url":field(),"kind":{"enum":["book","page","tag"]},"workshop_key":field(),"book_key":field()}), &[]),
    object_tool("get_document","Read a document including its metadata, or just the metadata.",
      json!({"handle":field(),"format":format(),"part":{"enum":["document","metadata"]}}), &["handle"]),
    object_tool("list_nodes","List document nodes, or return all sections with the exact heading.",
      json!({"handle":field(),"heading":field()}), &["handle"]),
    object_tool("get_section","Read a complete SSDF section by exact heading and occurrence in document order.",
      json!({"handle":field(),"heading":field(),"occurrence":{"type":"integer","minimum":1,"default":1}}), &["handle","heading"]),
    object_tool("get_node","Read the SSDF subtree, Markdown or HTML for a node.",
      json!({"handle":field(),"node":field(),"format":format()}), &["handle","node"]),
    object_tool("get_handle","Read a document's summary and refresh its handle.",
      json!({"handle":field(),"include":include()}), &["handle"]),
    object_tool("list_document_relations","List visible documents by hop distance and document tree order.",
      json!({
        "handle":field(),
        "relation":{"type":"string","enum":RELATIONS},
        "hops":hops,
        "include":include(),
        "limit":{"type":"integer","minimum":1,"maximum":MAX_LIMIT,"default":DEFAULT_LIMIT},
        "cursor":field()
      }), &["handle","relation"])
  ]})
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadDocument {
  handle: String,
  format: Option<String>,
  part: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadNodes {
  handle: String,
  heading: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadNode {
  handle: String,
  node: String,
  format: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadSection {
  handle: String,
  heading: String,
  occurrence: Option<std::num::NonZeroUsize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadHandle {
  handle: String,
  #[serde(default)]
  include: Vec<Include>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListRelations {
  handle: String,
  relation: Relation,
  #[serde(default)]
  hops: Hops,
  #[serde(default)]
  include: Vec<Include>,
  limit: Option<u16>,
  cursor: Option<String>,
}

fn segment(s: &str) -> Result<&str, RpcError> {
  if s.len() == 11
    && s.bytes().all(|b| {
      b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')
    })
  {
    Ok(s)
  } else {
    Err(RpcError::INVALID_PARAMS)
  }
}

fn args<T: serde::de::DeserializeOwned>(
  arguments: Map<String, Value>,
) -> Result<T, RpcError> {
  serde_json::from_value(Value::Object(arguments))
    .map_err(|_| RpcError::INVALID_PARAMS)
}

fn request_for(
  tool: ToolCall,
  max_relation_hops: NonZeroU32,
) -> Result<(Method, String, Body), RpcError> {
  let arguments = tool.arguments;
  let path = match tool.name.as_str() {
    "search" | "resolve_document" => {
      let (method, path) = if tool.name == "search" {
        (Method::QUERY, "/search")
      } else {
        (Method::POST, "/handles")
      };
      return Ok((
        method,
        path.into(),
        Body::from(Value::Object(arguments).to_string()),
      ));
    }
    "get_document" => {
      let a: ReadDocument = args(arguments)?;
      let part = a.part.as_deref().unwrap_or("document");
      if !matches!(part, "document" | "metadata") {
        return Err(RpcError::INVALID_PARAMS);
      }
      route(
        format!("/documents/{}/export", segment(&a.handle)?),
        &[
          ("format", a.format.as_deref().unwrap_or("json")),
          ("part", part),
        ],
      )
    }
    "list_nodes" => {
      let a: ReadNodes = args(arguments)?;
      let path =
        format!("/documents/{}/nodes", segment(&a.handle)?);
      if let Some(heading) = a.heading {
        route(path, &[("heading", &heading)])
      } else {
        path
      }
    }
    "get_section" => {
      let a: ReadSection = args(arguments)?;
      let occurrence = a
        .occurrence
        .unwrap_or(std::num::NonZeroUsize::MIN)
        .to_string();
      route(
        format!("/documents/{}/section", segment(&a.handle)?),
        &[("heading", &a.heading), ("occurrence", &occurrence)],
      )
    }
    "get_node" => {
      let a: ReadNode = args(arguments)?;
      let h = segment(&a.handle)?;
      let n = segment(&a.node)?;
      match a.format.as_deref().unwrap_or("json") {
        "json" => format!("/documents/{h}/nodes/{n}"),
        format @ ("html" | "markdown") => route(
          format!("/documents/{h}/export"),
          &[("part", "node"), ("node", n), ("format", format)],
        ),
        _ => return Err(RpcError::INVALID_PARAMS),
      }
    }
    "get_handle" => {
      let a: ReadHandle = args(arguments)?;
      summary_path(
        format!("/handles/{}", segment(&a.handle)?),
        &a.include,
      )
      .ok_or(RpcError::INVALID_PARAMS)?
    }
    "list_document_relations" => {
      let a: ListRelations = args(arguments)?;
      let hops = a
        .hops
        .bounds(max_relation_hops)
        .map_err(|_| RpcError::INVALID_PARAMS)?;
      relations_path(
        format!("/documents/{}/relations", segment(&a.handle)?),
        a.relation,
        hops,
        &a.include,
        a.limit,
        a.cursor.as_deref(),
      )
      .ok_or(RpcError::INVALID_PARAMS)?
    }
    _ => return Err(RpcError(-32602, "Unknown tool")),
  };
  Ok((Method::GET, path, Body::empty()))
}

#[async_trait::async_trait]
impl Service for Upstream {
  type Grant = HeaderMap;
  fn name(&self) -> &'static str {
    "sousarc-documents"
  }
  // The authority checks Origin against its configured public origin on every call.
  fn accepts_origin(&self, _: &HeaderMap) -> bool {
    true
  }
  fn tools(&self) -> Value {
    tools_list(self.max_relation_hops)
  }

  async fn authenticate(
    &self,
    headers: &HeaderMap,
  ) -> Result<HeaderMap, Response> {
    let mut forwarded = HeaderMap::new();
    for name in [header::AUTHORIZATION, header::ORIGIN] {
      for value in headers.get_all(&name) {
        forwarded.append(name.clone(), value.clone());
      }
    }
    let result = self
      .client
      .get(format!(
        "{}/internal/external/mcp/principal",
        self.origin
      ))
      .headers(forwarded.clone())
      .send()
      .await
      .map_err(|_| {
        api_error(StatusCode::BAD_GATEWAY, "unavailable")
      })?;
    if !result.status().is_success() {
      return Err(
        upstream_response(&result)
          .body(Body::empty())
          .expect("upstream headers"),
      );
    }
    let bytes =
      to_bytes(Body::from_stream(result.bytes_stream()), 8192)
        .await
        .map_err(|_| {
          api_error(StatusCode::BAD_GATEWAY, "unavailable")
        })?;
    let principal: Principal = serde_json::from_slice(&bytes)
      .map_err(|_| {
      api_error(StatusCode::BAD_GATEWAY, "unavailable")
    })?;
    if !principal.read {
      return Err(StatusCode::FORBIDDEN.into_response());
    }
    Ok(forwarded)
  }

  async fn call(
    &self,
    headers: HeaderMap,
    params: Map<String, Value>,
  ) -> Result<Value, RpcError> {
    let tool: ToolCall = args(params)?;
    let (method, path, body) =
      request_for(tool, self.max_relation_hops)?;
    let mut request =
      Request::builder().method(method).uri(path);
    *request.headers_mut().ok_or(RpcError::INVALID_PARAMS)? =
      headers;
    let request = request
      .header(header::CONTENT_TYPE, "application/json")
      .body(body)
      .map_err(|_| RpcError::INVALID_PARAMS)?;
    let response = external::routes_for("mcp")
      .with_state(self.clone())
      .oneshot(request)
      .await
      .expect("infallible document router");
    let status = response.status();
    if !status.is_success() {
      if matches!(
        status,
        StatusCode::CONFLICT | StatusCode::PAYLOAD_TOO_LARGE
      ) && let Ok(bytes) =
        to_bytes(response.into_body(), 4096).await
        && let Ok(value) =
          serde_json::from_slice::<Value>(&bytes)
      {
        match (status, value["error"].as_str()) {
          (StatusCode::CONFLICT, Some("stale_cursor")) => {
            return Ok(tool_error(
              "Document API returned HTTP 409 (stale_cursor). Retry from the first page.",
            ));
          }
          (
            StatusCode::PAYLOAD_TOO_LARGE,
            Some("traversal_too_large"),
          ) => {
            return Ok(tool_error(
              "Document API returned HTTP 413 (traversal_too_large).",
            ));
          }
          _ => {}
        }
      }
      return Ok(tool_error(&format!(
        "Document API returned HTTP {}.",
        status.as_u16()
      )));
    }
    let is_json = response
      .headers()
      .get(header::CONTENT_TYPE)
      .and_then(|x| x.to_str().ok())
      .is_some_and(|s| s.starts_with("application/json"));
    let bytes =
      to_bytes(response.into_body(), MAX_SEARCH_RESPONSE_BYTES)
        .await
        .map_err(|_| {
          RpcError(
            -32603,
            "Tool response exceeded the size limit",
          )
        })?;
    let text = std::str::from_utf8(&bytes)
      .map_err(|_| RpcError(-32603, "Invalid tool response"))?;
    let mut result =
      json!({"content":[{"type":"text","text":text}]});
    if is_json {
      let value: Value = serde_json::from_slice(&bytes)
        .map_err(|_| {
          RpcError(-32603, "Invalid tool response")
        })?;
      if value.is_object() {
        result["structuredContent"] = value;
      }
    }
    Ok(result)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use sousarc_model::external::default_max_relation_hops;

  fn request(
    name: &str,
    arguments: Value,
  ) -> Result<(Method, String, Body), RpcError> {
    let tool = serde_json::from_value(
      json!({"name":name,"arguments":arguments}),
    )
    .unwrap();
    request_for(tool, default_max_relation_hops())
  }

  #[test]
  fn advertised_node_tools_address_the_same_document_api() {
    let tools = tools_list(default_max_relation_hops());
    let tools = tools["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 8);
    assert!(tools.iter().all(|tool| tool["annotations"]["readOnlyHint"] == true));
    let h = "AAAAAAAAAAA";
    let node = "BBBBBBBBBBA";
    let (method, path, _) =
      request("get_node", json!({"handle":h,"node":node}))
        .ok()
        .unwrap();
    assert_eq!(method, Method::GET);
    assert_eq!(path, format!("/documents/{h}/nodes/{node}"));
    let (_, path, _) = request(
      "list_nodes",
      json!({"handle":h,"heading":"A&B / 交換札"}),
    )
    .ok()
    .unwrap();
    let query = path.split_once('?').unwrap().1;
    assert_eq!(
      url::form_urlencoded::parse(query.as_bytes())
        .collect::<Vec<_>>(),
      [("heading".into(), "A&B / 交換札".into())]
    );
  }

  #[test]
  fn tool_inputs_are_typed_and_bounded_to_read_operations() {
    let h = "AAAAAAAAAAA";
    assert!(
      request(
        "get_node",
        json!({"handle":h,"node":"bad/segment"})
      )
      .is_err()
    );
    assert!(
      request(
        "get_document",
        json!({"handle":h,"part":"node"})
      )
      .is_err()
    );
    assert!(
      request("edit_nodes", json!({"handle":h})).is_err()
    );
  }

  #[test]
  fn navigation_tools_require_typed_includes_and_bounded_limits()
   {
    let h = "AAAAAAAAAAA";
    let tools = tools_list(default_max_relation_hops());
    let tools = tools["tools"].as_array().unwrap();
    let relations = tools
      .iter()
      .find(|tool| tool["name"] == "list_document_relations")
      .unwrap();
    assert_eq!(
      relations["inputSchema"]["properties"]["include"]["type"],
      "array"
    );
    assert_eq!(
      relations["inputSchema"]["properties"]["relation"]["enum"],
      json!(RELATIONS)
    );
    for arguments in [
      json!({"handle":h,"relation":"hierarchy","include":"description"}),
      json!({"handle":h,"relation":"hierarchy","include":[1]}),
      json!({"handle":h,"relation":"hierarchy","include":["other"]}),
      json!({"handle":h,"relation":"hierarchy","include":["snippet","snippet"]}),
      json!({"handle":h,"relation":"hierarchy","limit":0}),
      json!({"handle":h,"relation":"hierarchy","limit":101}),
      json!({"handle":h,"relation":"hierarchy","limit":"25"}),
      json!({"handle":h,"relation":"hierarchy","path":"summary"}),
      json!({"handle":h,"relation":"unknown"}),
    ] {
      assert!(
        request("list_document_relations", arguments).is_err()
      );
    }
    assert!(
      request(
        "get_handle",
        json!({"handle":h,"include":"snippet"}),
      )
      .is_err()
    );
  }
}
