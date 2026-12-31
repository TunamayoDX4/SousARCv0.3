use super::*;
use axum::{
  Json, body::Body, http::StatusCode, response::IntoResponse,
};
use serde_json::json;
use sousarc_mcp::MAX_SEARCH_RESPONSE_BYTES;
use sousarc_model::external::default_max_relation_hops;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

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
  let basic =
    schema::tools(default_max_relation_hops(), false, false);
  let browsing =
    schema::tools(default_max_relation_hops(), true, false);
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
    assert!(err.0 == -32602);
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
    assert!(
      schema::validate(&tool(name, args)).err().unwrap().0
        == -32602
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
    .unwrap()
    .result;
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
      .unwrap()
      .result;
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
    .render("get_section",text.into_response()).await.ok().unwrap().result;
  assert_eq!(result["content"][0]["text"], text);
  assert_eq!(
    result["structuredContent"],
    json!({"session_code":"desk:abc","heading_id":"heading"})
  );
  let result = output("get_document", json!({}))
    .render("get_document", text.into_response())
    .await
    .ok()
    .unwrap()
    .result;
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
    .unwrap()
    .result;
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
    .unwrap()
    .result;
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
  .unwrap()
  .result;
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
    .unwrap()
    .result;
  assert!(error["isError"] == true);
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
  assert!(result.limit_exceeded);
  let result = result.result;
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
    public_path: Default::default(),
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
    .unwrap()
    .result;
  let text = result["content"][0]["text"].as_str().unwrap();
  assert!(text.contains("1 of 51 headings"));
  assert!(text.contains(r"One \[Page\]"));
  assert!(text.contains(href));
  assert!(text.contains("Next cursor: `continue`"));
  assert_eq!(result["structuredContent"], index);
}

mod resources;

#[test]
fn annotated_inputs_are_exclusive_to_body_reads() {
  let schema =
    schema::tools(default_max_relation_hops(), true, true);
  for tool in schema["tools"].as_array().unwrap() {
    let name = tool["name"].as_str().unwrap();
    let props = &tool["inputSchema"]["properties"];
    if name == "asset_get" {
      assert_eq!(
        tool["inputSchema"]["required"],
        json!(["uri"])
      );
      assert_eq!(props["variant"]["default"], "vision");
      assert_eq!(props.as_object().unwrap().len(), 2);
      continue;
    }
    let body = matches!(
      name,
      "get_document" | "get_node" | "get_section"
    );
    assert_eq!(
      props["format"]["enum"]
        .as_array()
        .unwrap()
        .contains(&json!("annotated")),
      body
    );
    for arg in
      ["expand_collapses", "images", "expected_revision"]
    {
      assert_eq!(props.get(arg).is_some(), body);
    }
  }
  for name in ["get_document", "get_section", "get_node"] {
    let args = json!({"format":"annotated","session_code":"reader:YQ","expand_collapses":false,
      "images":"links","expected_revision":"0"});
    let mut request = tool(name, args.clone());
    assert!(schema::validate(&request).is_ok());
    assert!(
      presentation::Output::prepare(&mut request).is_ok()
    );
    assert_eq!(Value::Object(request.arguments), args);
  }
  for (name, args) in [
    ("get_index", json!({"format":"annotated"})),
    ("get_document", json!({"format":{"annotated":null}})),
    (
      "get_document",
      json!({"format":"annotated","part":"metadata"}),
    ),
    ("get_document", json!({"format":"json","images":"none"})),
    ("get_node", json!({"expand_collapses":false})),
    (
      "get_section",
      json!({"heading":"title","expected_revision":"1"}),
    ),
    (
      "get_document",
      json!({"format":"annotated","expected_revision":"01"}),
    ),
    (
      "get_document",
      json!({"format":"annotated","expected_revision":1}),
    ),
    (
      "get_document",
      json!({"format":"annotated","expand_collapses":"true"}),
    ),
    (
      "get_document",
      json!({"format":"annotated","images":"all"}),
    ),
  ] {
    assert!(
      schema::validate(&tool(name, args)).err().unwrap().0
        == -32602
    );
  }
}

#[tokio::test]
async fn annotated_result_preserves_metadata_and_links_each_available_insertion_once()
 {
  let mut data = json!({"handle":"AAAAAAAAAAA","revision":"7","markdown":"## One unique heading",
    "styles":[{"type":"text_color","node_handle":"AAAAAAAAAAE","color":"#0066cc","targets":["AAAAAAAAAAI","AAAAAAAAAAM"]}],
    "collapses":[{"node_handle":"AAAAAAAAAAQ","title":"Details","default_close":true,"omitted":true}],
    "images":[], "sources":[], "diagnostics":[]});
  for node in ["AAAAAAAAAAU", "AAAAAAAAAAY", "AAAAAAAAAAc"] {
    let mut image = json!({"node_handle":node,"type":"image","alt":"same image","element_description":"",
      "image_key":"0193dea2-2bf5-7404-bc1e-d95f336cf09d"});
    if node != "AAAAAAAAAAY" {
      let uri = format!(
        "sousarc://documents/AAAAAAAAAAA/revisions/7/images/{node}"
      );
      image["uri"] = json!(format!("{uri}/vision"));
      image["stored_uri"] = json!(format!("{uri}/stored"));
    }
    data["images"].as_array_mut().unwrap().push(image);
  }
  let result = output(
    "get_document",
    json!({"format":"annotated","images":"links"}),
  )
  .render("get_document", Json(&data).into_response())
  .await
  .ok()
  .unwrap()
  .result;
  data.as_object_mut().unwrap().remove("markdown");
  assert_eq!(result["structuredContent"], data);
  let content = result["content"].as_array().unwrap();
  assert_eq!(content.len(), 3);
  let text = content[0]["text"].as_str().unwrap();
  for s in [
    "One unique heading",
    "text_color",
    "#0066cc",
    "AAAAAAAAAAI",
    "AAAAAAAAAAM",
    "asset_get",
  ] {
    assert!(text.contains(s));
  }
  assert_eq!(
    result.to_string().matches("One unique heading").count(),
    1
  );
  for (link, index) in content[1..].iter().zip([0, 2]) {
    assert_eq!(link["type"], "resource_link");
    assert_eq!(link["uri"], data["images"][index]["uri"]);
    assert!(text.contains(link["uri"].as_str().unwrap()));
  }
  let error =
    output("get_document", json!({"format":"annotated"}))
      .render(
        "get_document",
        (
          StatusCode::CONFLICT,
          Json(json!({"error":"revision_conflict"})),
        )
          .into_response(),
      )
      .await
      .ok()
      .unwrap()
      .result;
  assert!(error["isError"] == true);
  assert!(
    error["content"][0]["text"]
      .as_str()
      .unwrap()
      .contains("Reload")
  );
  assert!(
    output("get_document", json!({"format":"annotated"}))
      .render("get_document", Json(data).into_response())
      .await
      .is_err()
  );
}

#[tokio::test]
async fn annotated_provenance_is_exclusive_to_resolved_documents()
 {
  let mut data = json!({"handle":"AAAAAAAAAAA","revision":"1","markdown":"display",
    "styles":[],"collapses":[],"images":[],"sources":[],"diagnostics":[]});
  let render = |resolution: &'static str, value: Value| async move {
    output(
      "get_document",
      json!({"resolution":resolution,"format":"annotated"}),
    )
    .render("get_document", Json(value).into_response())
    .await
  };
  assert!(render("source", data.clone()).await.is_err());
  assert!(render("resolved", data.clone()).await.is_ok());
  data["diagnostics"] = json!([{"issue":"unavailable","node_handle":"AAAAAAAAAAE","title":"private"}]);
  assert!(render("resolved", data.clone()).await.is_err());
  data.as_object_mut().unwrap().remove("sources");
  assert!(render("resolved", data).await.is_err());
}
