use super::*;
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};

const IMPORT: &str = "Q000000002A";
const CURRENT: &str = "/sessions/desk:YQ/current";

async fn sections() -> (Fixture, String) {
  let (f, id) = fixture().await;
  let mut doc = example()["body"].take();
  let children = doc["doc-root"]["children"].take();
  doc["doc-root"]["children"] = json!([
    {"type":"section","anchor":annotation_key(3),"heading":{"level":2,"title":"Repeat"},
     "children":[children[4]]},
    {"type":"section","anchor":annotation_key(4),"heading":{"level":2,"title":"Repeat"},
     "children":[children[1]]}
  ]);
  *f.a.annotated_body.lock().unwrap() = Some(doc);
  f.a.current.store(true, SeqCst);
  (f, id)
}

async fn session_tool(
  f: &Fixture,
  name: &str,
  mut args: Value,
) -> Value {
  args["session_code"] = json!("desk:YQ");
  let request = json!({
    "jsonrpc":"2.0","id":1,"method":"tools/call",
    "params":{"name":name,"arguments":args}
  });
  let reply = f
    .on(
      Router::new().route("/mcp", post(crate::mcp::rpc)),
      "annotated",
      Method::POST,
      "/mcp",
      request,
    )
    .await;
  success(reply).await["result"].take()
}

#[tokio::test]
async fn missing_selections_and_source_reads_never_fetch_dependencies()
 {
  let (f, id) = sections().await;
  let base = format!("/documents/{id}");
  let section = "section?heading=Repeat&occurrence=2";
  let node = format!("export?part=node&node={IMPORT}");
  for suffix in [
    "section?heading=Repeat&occurrence=3&format=text",
    "section?heading=Missing&format=html",
    "export?part=node&node=Q000000011A",
  ] {
    assert_eq!(
      f.get("grant1", &format!("{base}/{suffix}"))
        .await
        .status(),
      StatusCode::NOT_FOUND
    );
  }
  for suffix in
    ["export?part=metadata", "export?format=json", "metadata"]
  {
    let reply =
      f.get("grant1", &format!("{base}/{suffix}")).await;
    assert_eq!(reply.status(), StatusCode::OK);
  }
  let args = json!({"handle":id,"part":"metadata","format":"json_markdown"});
  let metadata = f.tool("get_document", args).await;
  assert_eq!(
    metadata["result"]["structuredContent"]["key"],
    KEY
  );
  let raw = success(
    f.get("grant1", &format!("{base}/{section}")).await,
  )
  .await;
  let subtree = success(
    f.get("grant1", &format!("{base}/nodes/{IMPORT}")).await,
  )
  .await;
  assert_eq!(raw["children"][0], subtree);
  assert_eq!(subtree["ref"]["document"], SOURCE);
  for (name, args, suffix, original) in [
    (
      "get_section",
      json!({"handle":id,"heading":"Repeat","occurrence":2}),
      section,
      raw,
    ),
    (
      "get_node",
      json!({"handle":id,"node":IMPORT}),
      node.as_str(),
      subtree,
    ),
  ] {
    let mut args = args;
    args["format"] = json!("json");
    assert_eq!(
      f.tool(name, args.clone()).await["result"]["structuredContent"],
      original
    );
    args["resolution"] = json!("resolved");
    assert_eq!(
      f.tool(name, args.clone()).await["error"]["code"],
      -32602
    );
    args["resolution"] = json!("source");
    for format in
      ["markdown", "text", "html", "annotated", "json_markdown"]
    {
      args["format"] = json!(format);
      let rpc = f.tool(name, args.clone()).await;
      assert!(
        rpc["result"]["content"][0]["text"]
          .as_str()
          .unwrap()
          .contains("輸入")
      );
      assert!(
        rpc["result"]["structuredContent"]
          .get("sources")
          .is_none()
      );
      if format != "json_markdown" {
        let path = format!(
          "{base}/{suffix}&format={format}&resolution=source"
        );
        let bytes = data(f.get("grant1", &path).await).await;
        assert!(
          std::str::from_utf8(&bytes).unwrap().contains("輸入")
        );
      }
    }
  }
  assert_eq!(f.a.references.probes.load(SeqCst), 0);
  assert_eq!(f.a.references.missing.load(SeqCst), 0);
}

#[tokio::test]
async fn selected_displays_fetch_only_visible_dependencies() {
  let (f, id) = sections().await;
  let base = format!("/documents/{id}");
  let section = "section?heading=Repeat&occurrence=2";
  let node = format!("export?part=node&node={IMPORT}");
  for (name, args, suffix) in [
    (
      "get_section",
      json!({"handle":id,"heading":"Repeat","occurrence":2}),
      section,
    ),
    (
      "get_node",
      json!({"handle":id,"node":IMPORT}),
      node.as_str(),
    ),
  ] {
    let result = f.tool(name, args.clone()).await;
    let md =
      result["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
      md.contains("隊長は青葉") && !md.contains("第一章")
    );
    assert_eq!(md.contains("Repeat"), name == "get_section");
    for (format, mime) in [
      ("markdown", MARKDOWN),
      ("text", TEXT),
      ("html", "text/html; charset=utf-8"),
      ("annotated", JSON),
    ] {
      let path = format!("{base}/{suffix}&format={format}");
      let reply = f.get("grant1", &path).await;
      assert_eq!(reply.headers()[header::CONTENT_TYPE], mime);
      let mut args = args.clone();
      args["format"] = json!(format);
      args["resolution"] = json!("resolved");
      let rpc = f.tool(name, args).await;
      let text = &rpc["result"]["content"][0]["text"];
      assert!(text.as_str().unwrap().contains("隊長は青葉"));
      if format == "annotated" {
        let view = success(reply).await;
        assert_eq!(view["diagnostics"], json!([]));
        assert_eq!(view["sources"][0]["document"], SOURCE);
        assert_eq!(
          view["sources"],
          rpc["result"]["structuredContent"]["sources"]
        );
        // MCP appends an image-link hint after the body.
        assert!(
          text
            .as_str()
            .unwrap()
            .starts_with(view["markdown"].as_str().unwrap())
        );
      } else {
        assert_eq!(
          *text,
          std::str::from_utf8(&data(reply).await).unwrap()
        );
      }
    }
  }
  assert_eq!(f.a.references.missing.load(SeqCst), 0);
}

#[tokio::test]
async fn formulas_use_the_full_snapshot_even_for_selected_nodes()
 {
  let (f, id) = fixture().await;
  *f.a.annotated_body.lock().unwrap() = Some(
    serde_json::from_str(include_str!(
      "../../../../../ssdf/tests/fixtures/body-functions.json"
    ))
    .unwrap(),
  );
  for format in
    ["markdown", "text", "html", "annotated", "json_markdown"]
  {
    let rpc = f
      .tool(
        "get_document",
        json!({"handle":id,"format":format}),
      )
      .await;
    let text =
      rpc["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
      text.contains("合計は72です。")
        && text.contains("73")
        && text.contains("74")
    );
    if format != "json_markdown" {
      let path =
        format!("/documents/{id}/export?format={format}");
      let bytes = data(f.get("grant1", &path).await).await;
      assert!(
        std::str::from_utf8(&bytes)
          .unwrap()
          .contains("合計は72です。")
      );
    }
  }
  let path = format!(
    "/documents/{id}/export?part=node&node=totalCell0A&format=text"
  );
  assert_eq!(data(f.get("grant1", &path).await).await, "73");
  let source = data(
    f.get("grant1", &format!("{path}&resolution=source"))
      .await,
  )
  .await;
  assert!(
    std::str::from_utf8(&source)
      .unwrap()
      .contains("result(")
  );
}

#[tokio::test]
async fn scoped_reads_keep_image_origins_and_identifiers_and_respect_the_grant()
 {
  let (f, id) = sections().await;
  let section = success(
    f.get(
      "annotated",
      &format!(
        "{CURRENT}/section?format=annotated&images=links"
      ),
    )
    .await,
  )
  .await;
  let uri = section["images"][0]["uri"].as_str().unwrap();
  assert!(uri.ends_with(&format!(
    "/images/{IMAGE}?revision=7&variant=vision"
  )));
  assert!(!uri.contains(&id));
  let args = json!({"node":IMPORT,"format":"annotated","images":"links"});
  let result = session_tool(&f, "get_node", args).await;
  let link = result["content"][1]["uri"].as_str().unwrap();
  assert!(
    link.ends_with(&format!(
      "/revisions/7/images/{IMAGE}/vision"
    ))
  );
  assert_eq!(
    result["structuredContent"]["sources"],
    section["sources"]
  );
  let focused = session_tool(
    &f,
    "get_section",
    json!({"format":"json_markdown"}),
  )
  .await;
  let heading =
    ssdf::heading_id(KEY.parse().unwrap(), &annotation_key(4))
      .unwrap();
  assert_eq!(
    focused["structuredContent"]["heading_id"],
    json!(heading)
  );
  assert_eq!(focused["structuredContent"]["handle"], id);
  assert_eq!(focused["structuredContent"]["key"], KEY);
  assert_eq!(focused["structuredContent"]["revision"], "0");
  assert!(
    focused["content"][0]["text"]
      .as_str()
      .unwrap()
      .contains("隊長は青葉")
  );
  let args = json!({"handle":id,"node":IMPORT,"format":"json_markdown","resolution":"resolved"});
  let selected = session_tool(&f, "get_node", args).await;
  assert_eq!(selected["structuredContent"]["node"], IMPORT);
  let path =
    format!("{CURRENT}/export?part=node&node={IMPORT}");
  assert_eq!(
    selected["content"][0]["text"],
    std::str::from_utf8(
      &data(f.get("annotated", &path).await).await
    )
    .unwrap()
  );
  assert_eq!(f.a.session_touches.load(SeqCst), 5);
  assert_eq!(f.a.references.missing.load(SeqCst), 0);

  let path = format!(
    "/documents/{id}/export?part=node&node={IMPORT}&format=annotated&images=links"
  );
  let denied = success(f.get("grant2", &path).await).await;
  assert_eq!(
    denied["diagnostics"],
    json!([{"node_handle":IMPORT,"issue":"unavailable"}])
  );
  for field in ["sources", "images"] {
    assert_eq!(denied[field], json!([]));
  }
  assert!(!denied.to_string().contains(SOURCE));
  assert_eq!(f.a.image_links.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn failed_final_checks_never_commit_a_session_read() {
  let (f, id) = sections().await;
  *f.a.references.change.lock().unwrap() = Some(Change::Source);
  let result =
    session_tool(&f, "get_section", json!({"format":"text"}))
      .await;
  assert_eq!(result["isError"], true);
  assert!(result.to_string().contains("revision_conflict"));
  assert!(!result.to_string().contains("隊長は青葉"));
  f.a.references.probes.store(0, SeqCst);
  *f.a.references.change.lock().unwrap() =
    Some(Change::Revoked);
  let reply = f
    .get(
      "annotated",
      &format!(
        "{CURRENT}/export?part=node&node={IMPORT}&format=html"
      ),
    )
    .await;
  assert_eq!(reply.status(), StatusCode::UNAUTHORIZED);
  assert_eq!(f.a.references.probes.load(SeqCst), 2);
  *f.a.references.change.lock().unwrap() = None;

  let grant = f.mcp_grant("annotated").await;
  let mut reply = invoke(
    &grant,
    "get_node",
    json!({"handle":id,"node":IMPORT,"session_code":"desk:YQ"}),
  )
  .await
  .ok()
  .unwrap();
  assert!(reply.status().is_success());
  // Reclaim the old lease between presentation and final authorization.
  let replacement = f
    .up
    .handles
    .issue(
      OWNER.parse().unwrap(),
      KEY.parse().unwrap(),
      now() + handles::LIFETIME,
    )
    .await
    .unwrap();
  assert_ne!(id, replacement.id);
  let read =
    reply.extensions_mut().remove::<PendingRead>().unwrap();
  let pending = reply
    .extensions_mut()
    .remove::<PendingSessionRead>()
    .unwrap();
  let error = grant
    .finish_read(Some(read), Some(pending))
    .await
    .err()
    .unwrap();
  assert_eq!(
    error.into_response().status(),
    StatusCode::NOT_FOUND
  );
  assert_eq!(f.a.session_touches.load(SeqCst), 0);
}
