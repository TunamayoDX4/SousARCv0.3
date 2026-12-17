use super::*;
use axum::{
  Json, body::Body, http::StatusCode, response::IntoResponse,
};
use serde_json::json;
use sousarc_mcp::MAX_SEARCH_RESPONSE_BYTES;
use sousarc_model::external::default_max_relation_hops;

fn tool(name: &str, arguments: Value) -> ToolCall {
  serde_json::from_value(
    json!({"name":name,"arguments":arguments}),
  )
  .unwrap()
}

fn output(
  name: &str,
  arguments: Value,
) -> presentation::Output {
  presentation::Output::prepare(&mut tool(name, arguments))
    .ok()
    .unwrap()
}

#[test]
fn capabilities_and_target_schemas_follow_the_grant() {
  let basic = schema::tools(default_max_relation_hops(), false);
  let browsing =
    schema::tools(default_max_relation_hops(), true);
  let basic = basic["tools"].as_array().unwrap();
  let browsing = browsing["tools"].as_array().unwrap();
  assert_eq!(basic.len(), 9);
  assert_eq!(browsing.len(), 11);
  for name in [
    "search",
    "get_index",
    "get_document",
    "get_node",
    "get_section",
    "list_nodes",
    "get_handle",
    "list_document_relations",
    "resolve_document",
  ] {
    let t = basic.iter().find(|t| t["name"] == name).unwrap();
    assert_eq!(t["inputSchema"]["additionalProperties"], false);
    assert_eq!(t["annotations"]["readOnlyHint"], true);
    assert!(
      t["inputSchema"]["properties"]
        .get("session_code")
        .is_none()
    );
    let t =
      browsing.iter().find(|t| t["name"] == name).unwrap();
    assert_eq!(
      t["inputSchema"]["properties"]
        .get("session_code")
        .is_some(),
      name != "resolve_document"
    );
  }
  for name in ["manage_session", "move_cursor"] {
    assert!(!basic.iter().any(|t| t["name"] == name));
    let t =
      browsing.iter().find(|t| t["name"] == name).unwrap();
    assert_eq!(t["annotations"]["readOnlyHint"], false);
    assert_eq!(t["inputSchema"]["additionalProperties"], false);
  }
}

#[test]
fn public_dispatch_receives_only_the_underlying_format() {
  for name in ["get_document", "get_section", "get_node"] {
    for (requested, actual) in [
      (None, "markdown"),
      (Some("json_markdown"), "markdown"),
      (Some("text"), "text"),
      (Some("json"), "json"),
      (Some("html"), "html"),
    ] {
      let mut t =
        tool(name, json!({"session_code":"desk:abc"}));
      if let Some(format) = requested {
        t.arguments.insert("format".into(), json!(format));
      }
      assert!(presentation::Output::prepare(&mut t).is_ok());
      assert_eq!(t.arguments["format"], actual);
      assert_eq!(t.arguments["session_code"], "desk:abc");
    }
  }
  for name in [
    "get_index",
    "search",
    "manage_session",
    "move_cursor",
    "resolve_document",
    "get_handle",
    "list_document_relations",
    "list_nodes",
  ] {
    let mut t = tool(name, json!({"format":"markdown"}));
    assert!(presentation::Output::prepare(&mut t).is_ok());
    assert_eq!(
      t.arguments.get("format"),
      (name == "get_index").then_some(&json!("json"))
    );
    let err = presentation::Output::prepare(&mut tool(
      name,
      json!({"format":"html"}),
    ))
    .err()
    .unwrap();
    assert_eq!(err.0, -32602);
  }
}

#[test]
fn invalid_argument_combinations_are_rpc_errors() {
  for (name, args) in [
    ("resolve_document", json!({"key":"a","url":"b"})),
    ("get_section", json!({"handle":"AAAAAAAAAAA"})),
    (
      "get_section",
      json!({"session_code":"desk:abc","heading_id":"a","occurrence":1}),
    ),
    ("get_handle", json!({"include":"snippet"})),
    ("get_handle", json!({"include":["snippet","snippet"]})),
    (
      "manage_session",
      json!({"action":"create","idle_seconds":0}),
    ),
    (
      "move_cursor",
      json!({"action":"open","key":"a","handle":"h"}),
    ),
    (
      "move_cursor",
      json!({"action":"parent","heading_id":"a"}),
    ),
    (
      "list_nodes",
      json!({"handle":"AAAAAAAAAAA","heading":null}),
    ),
  ] {
    assert_eq!(
      schema::validate(&tool(name, args)).err().unwrap().0,
      -32602
    );
  }
  assert!(
    schema::validate(&tool(
      "get_section",
      json!({"session_code":"desk:abc"})
    ))
    .is_ok()
  );
}

#[tokio::test]
async fn mixed_listings_keep_machine_json_and_escape_authored_text()
 {
  let v = json!({"items":[{"handle":"a_b-c123456","title":"[unsafe](url)\n# hi","hop":2}],"next_cursor":"page`2"});
  let result = output("list_document_relations", json!({}))
    .render(
      "list_document_relations",
      Json(v.clone()).into_response(),
    )
    .await
    .ok()
    .unwrap();
  assert_eq!(result["structuredContent"], v);
  let text = result["content"][0]["text"].as_str().unwrap();
  assert!(text.contains(r"\[unsafe\]\(url\) \# hi"));
  assert!(text.contains("`a_b-c123456`"));
  assert!(text.contains("Next cursor: `` page`2 ``"));
  assert!(!text.contains("\"items\":"));
  let plain =
    output("list_document_relations", json!({"format":"text"}))
      .render(
        "list_document_relations",
        Json(v).into_response(),
      )
      .await
      .ok()
      .unwrap();
  assert!(plain.get("structuredContent").is_none());
  assert!(
    plain["content"][0]["text"]
      .as_str()
      .unwrap()
      .contains("[unsafe](url) # hi")
  );
}

#[tokio::test]
async fn mixed_prose_has_the_requested_identifiers_and_markdown()
 {
  let text = "## Heading\n\nA paragraph.";
  let result = output("get_section",json!({"session_code":"desk:abc","heading_id":"heading","format":"json_markdown"}))
    .render("get_section",text.into_response()).await.ok().unwrap();
  assert_eq!(result["content"][0]["text"], text);
  assert_eq!(
    result["structuredContent"],
    json!({"session_code":"desk:abc","heading_id":"heading"})
  );
  let result = output("get_document", json!({}))
    .render("get_document", text.into_response())
    .await
    .ok()
    .unwrap();
  assert!(result.get("structuredContent").is_none());
  assert_eq!(result["content"][0]["text"], text);
}

#[tokio::test]
async fn search_and_history_render_usable_handles_and_status() {
  let search = json!({"hits":[{"entry":{"title":"Page"},"document_handle":"DOCUMENT123","snippet":"start"}],
    "node_hits":[{"document_handle":"DOCUMENT123","node_handle":"NODEHANDLE1","snippet":"match"}],"incomplete":true});
  let result = output("search", json!({}))
    .render("search", Json(search.clone()).into_response())
    .await
    .ok()
    .unwrap();
  let text = result["content"][0]["text"].as_str().unwrap();
  for s in [
    "Page",
    "start",
    "match",
    "DOCUMENT123",
    "NODEHANDLE1",
    "incomplete",
  ] {
    assert!(text.contains(s));
  }
  assert_eq!(result["structuredContent"], search);
  let cursor = json!({"session_code":"desk:abc","revision":5,"can_back":true,"can_forward":false,
    "current":{"title":"Here","handle":"handle1","node_handle":"node1","snippet":{"text":"Preview"}}});
  let result = output("move_cursor", json!({}))
    .render("move_cursor", Json(cursor.clone()).into_response())
    .await
    .ok()
    .unwrap();
  let text = result["content"][0]["text"].as_str().unwrap();
  for s in [
    "desk:abc",
    "revision 5",
    "can_back true",
    "can_forward false",
    "Here",
    "handle1",
    "node1",
    "Preview",
  ] {
    assert!(text.contains(s));
  }
  assert_eq!(result["structuredContent"], cursor);
  let closed = output(
    "manage_session",
    json!({"action":"close","session_code":"desk:abc"}),
  )
  .render(
    "manage_session",
    StatusCode::NO_CONTENT.into_response(),
  )
  .await
  .ok()
  .unwrap();
  assert_eq!(
    closed["structuredContent"],
    json!({"session_code":"desk:abc","closed":true})
  );
}

#[tokio::test]
async fn domain_failures_and_encoded_output_limit_are_tool_errors()
 {
  let error = output("get_index", json!({}))
    .render(
      "get_index",
      (
        StatusCode::CONFLICT,
        Json(json!({"error":"stale_cursor"})),
      )
        .into_response(),
    )
    .await
    .ok()
    .unwrap();
  assert_eq!(error["isError"], true);
  assert!(
    error["content"][0]["text"]
      .as_str()
      .unwrap()
      .contains("409 (stale_cursor)")
  );
  let text = "\"".repeat(MAX_SEARCH_RESPONSE_BYTES / 2);
  let response = Response::new(Body::from(text));
  let result = output("get_document", json!({}))
    .render("get_document", response)
    .await
    .ok()
    .unwrap();
  assert_eq!(result["isError"], true);
  assert!(result.get("structuredContent").is_none());
}

#[tokio::test]
async fn only_an_authority_validated_session_grant_enables_browsing()
 {
  use axum::{Router, routing::get};
  let listener =
    tokio::net::TcpListener::bind(("127.0.0.1", 0))
      .await
      .unwrap();
  let origin =
    format!("http://{}", listener.local_addr().unwrap());
  let authority = Router::new().route("/internal/external/mcp/principal", get(|headers: HeaderMap| async move {
    assert!(headers.get("cookie").is_none());
    assert!(headers.get("x-sessions").is_none());
    let credential = headers[header::AUTHORIZATION].to_str().unwrap();
    if credential == "Bearer denied" { return StatusCode::UNAUTHORIZED.into_response(); }
    Json(json!({"user_key":"01999e72-a8b4-7f71-8ad6-50848068fb52","grant_id":"verified","write":false,"read":credential != "Bearer writeonly","sessions":credential == "Bearer reader-with-sessions","public_origin":"https://reader.example"})).into_response()
  }));
  let server = tokio::spawn(async move {
    axum::serve(listener, authority).await.unwrap()
  });
  let up = Upstream {
    origin,
    client: reqwest::Client::builder()
      .no_proxy()
      .build()
      .unwrap(),
    document_limit: 128 * 1024,
    image_request_limit: 128 * 1024,
    max_relation_hops: default_max_relation_hops(),
    snapshots: crate::SnapshotCache::default(),
    handles: external::HandleStore::temporary(),
    dictionary: None,
  };
  let mut headers = HeaderMap::new();
  headers
    .insert(header::COOKIE, "sessions=true".parse().unwrap());
  headers.insert("x-sessions", "true".parse().unwrap());
  for (token, expected) in [
    ("Bearer denied", StatusCode::UNAUTHORIZED),
    ("Bearer writeonly", StatusCode::FORBIDDEN),
  ] {
    headers
      .insert(header::AUTHORIZATION, token.parse().unwrap());
    assert_eq!(
      up.authenticate(&headers).await.err().unwrap().status(),
      expected
    );
  }
  for (token, count) in [
    ("Bearer reader", 9),
    ("Bearer reader-with-sessions", 11),
  ] {
    headers
      .insert(header::AUTHORIZATION, token.parse().unwrap());
    let grant = up.authenticate(&headers).await.ok().unwrap();
    assert_eq!(
      up.tools_for(&grant)["tools"].as_array().unwrap().len(),
      count
    );
    assert_eq!(
      up.public_origin(&grant),
      Some("https://reader.example")
    );
    if count == 9 {
      let params = json!({"name":"manage_session","arguments":{"action":"list"}});
      let reply = up
        .call(grant, params.as_object().unwrap().clone())
        .await
        .ok()
        .unwrap();
      assert_eq!(reply["isError"], true);
      assert!(
        reply["content"][0]["text"]
          .as_str()
          .unwrap()
          .contains("403")
      );
    }
  }
  server.abort();
}

#[tokio::test]
async fn index_contains_navigable_markdown_and_the_full_machine_page()
 {
  let href =
    "sarcdoc:01999e72-a8b4-7f71-8ad6-50848068fb52#AAAAAAAAAAA";
  let index = json!({"items":[{"heading_id":"6030117b-b28d-5da2-93ca-e52dabaefab7","parent_id":null,
    "level":1,"depth":0,"title":"One [Page]","node_handle":"AAAAAAAAAAA","href":href}],"total":51,"next_cursor":"continue"});
  let result = output("get_index", json!({}))
    .render("get_index", Json(index.clone()).into_response())
    .await
    .ok()
    .unwrap();
  let text = result["content"][0]["text"].as_str().unwrap();
  assert!(text.contains("1 of 51 headings"));
  assert!(text.contains(r"One \[Page\]"));
  assert!(text.contains(href));
  assert!(text.contains("Next cursor: `continue`"));
  assert_eq!(result["structuredContent"], index);
}
