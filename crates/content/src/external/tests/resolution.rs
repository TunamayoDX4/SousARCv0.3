use super::*;
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
mod budget;
mod selection;

pub(super) const SOURCE: &str =
  "01900123-4567-7000-8000-000000000002";
pub(super) const MISSING: &str =
  "01900123-4567-7000-8000-000000000003";
const IMAGE: &str = "Q000000016A";

fn example() -> Value {
  serde_json::from_str(include_str!(
    "../../../../ssdf/tests/fixtures/references.json"
  ))
  .unwrap()
}

#[derive(Clone, Copy)]
enum Change {
  Source,
  Root,
  Hidden,
  Revoked,
}

#[derive(Default)]
pub(super) struct Dependencies {
  probes: AtomicUsize,
  missing: AtomicUsize,
  reads: Mutex<Vec<(usize, usize, usize)>>,
  change: Mutex<Option<Change>>,
}

impl Dependencies {
  pub(super) async fn read(
    &self,
    a: &Authority,
    resource: &str,
    grant: &str,
    channel: &str,
    req: Request,
  ) -> Response {
    if resource == format!("documents/{MISSING}/version") {
      self.missing.fetch_add(1, SeqCst);
      return StatusCode::NOT_FOUND.into_response();
    }
    let mut v =
      json!({"key":SOURCE,"version":"one","revision":"7"});
    if resource == format!("documents/{SOURCE}/version") {
      let n = self.probes.fetch_add(1, SeqCst);
      if grant == "grant2" {
        return StatusCode::FORBIDDEN.into_response();
      }
      if n > 0
        && let Some(change) = *self.change.lock().unwrap()
      {
        match change {
          Change::Source => v["version"] = json!("two"),
          Change::Root => {
            a.generation.fetch_add(1, SeqCst);
          }
          Change::Revoked => return denied(),
          Change::Hidden => {
            return StatusCode::NOT_FOUND.into_response();
          }
        }
      }
      return Json(v).into_response();
    }
    assert_ne!(grant, "grant2");
    if resource == format!("documents/{SOURCE}/dependency") {
      let mut source = example()["sources"][0].take();
      let children = source["body"]["doc-root"]["children"][0]
        ["children"]
        .as_array_mut()
        .unwrap();
      let mut image =
        annotated_doc()["doc-root"]["children"][1].take();
      image["key"] = json!(IMAGE);
      children.insert(1, image);
      return Json((&source["title"], &source["body"]))
        .into_response();
    }
    assert_eq!(
      resource,
      format!("documents/{SOURCE}/image-links")
    );
    assert_eq!(grant, "annotated");
    assert_eq!(req.method(), Method::QUERY);
    let body: Value = serde_json::from_slice(
      &to_bytes(req.into_body(), SMALL).await.unwrap(),
    )
    .unwrap();
    assert_eq!(body, json!({"revision":"7","nodes":[IMAGE]}));
    a.image_links
      .lock()
      .unwrap()
      .push((channel.into(), body.clone()));
    Json(body).into_response()
  }
}

async fn fixture() -> (Fixture, String) {
  let f = Fixture::start().await;
  *f.a.annotated_body.lock().unwrap() =
    Some(example()["body"].take());
  let id = f.issue("grant1").await;
  (f, id)
}

#[tokio::test]
async fn resolved_is_default_and_source_does_not_follow_references()
 {
  let (f, id) = fixture().await;
  let base = format!("/documents/{id}/export");
  let source = data(
    f.get("grant1", &format!("{base}?resolution=source"))
      .await,
  )
  .await;
  let source = std::str::from_utf8(&source).unwrap();
  assert!(
    source.contains("輸入") && !source.contains("隊長は青葉")
  );
  let raw = f.tool("get_document", json!({"handle":id,"format":"annotated","resolution":"source"})).await;
  assert!(
    raw["result"]["structuredContent"]
      .get("sources")
      .is_none()
  );
  assert!(
    raw["result"]["content"][0]["text"]
      .as_str()
      .unwrap()
      .contains("取寄")
  );
  assert_eq!(f.a.references.probes.load(SeqCst), 0);

  let dir = tempfile::tempdir().unwrap();
  let reply = crate::router(
    &crate::Layout::new(dir.path(), crate::Role::Content),
    f.up.clone(),
  )
  .oneshot(
    Request::get(format!("/api/v1/external{base}"))
      .header(header::AUTHORIZATION, "Bearer grant1")
      .body(Body::empty())
      .unwrap(),
  )
  .await
  .unwrap();
  assert_eq!(reply.status(), StatusCode::OK);
  assert_eq!(
    reply.headers()[header::CACHE_CONTROL],
    "no-store"
  );
  assert_eq!(reply.headers()[header::CONTENT_TYPE], MARKDOWN);
  let md =
    String::from_utf8(data(reply).await.to_vec()).unwrap();
  assert_eq!(md.matches("隊長は青葉").count(), 2);
  assert!(md.contains("設定資料") && md.contains("港"));
  assert!(md.contains(&format!("sarcdoc:{KEY}#Q000000000A")));
  assert!(
    md.contains("参照先を利用できません")
      && !md.contains(MISSING)
  );
  assert_eq!(f.a.references.probes.load(SeqCst), 2);
  let result = f
    .tool(
      "get_document",
      json!({"handle":id,"resolution":"resolved"}),
    )
    .await;
  assert_eq!(result["result"]["content"][0]["text"], md);
  assert_eq!(f.a.references.probes.load(SeqCst), 4);

  let path = format!(
    "{base}?resolution=resolved&format=annotated&images=links"
  );
  let view = success(f.get("grant1", &path).await).await;
  assert_eq!(view["sources"].as_array().unwrap().len(), 4);
  assert_eq!(
    view["sources"][1],
    json!({"node_handle":"Q000000002A","document":SOURCE,"title":"設定資料","anchor":"Q000000011A"})
  );
  assert_eq!(
    view["diagnostics"],
    json!([{"node_handle":"Q000000005A","issue":"unavailable"}])
  );
  assert!(!view.to_string().contains(MISSING));
  assert!(view["images"][0].get("uri").is_none());
  let rpc = f.tool("get_document",json!({"handle":id,"resolution":"resolved","format":"annotated","images":"links"})).await;
  for field in
    ["sources", "diagnostics", "images", "handle", "revision"]
  {
    assert_eq!(
      rpc["result"]["structuredContent"][field],
      view[field]
    );
  }
  assert!(
    rpc["result"]["content"][0]["text"]
      .as_str()
      .unwrap()
      .contains("隊長は青葉")
  );
  assert!(f.a.image_links.lock().unwrap().is_empty());
  let denied = success(f.get("grant2", &path).await).await;
  assert_eq!(denied["sources"].as_array().unwrap().len(), 1);
  assert_eq!(denied["images"], json!([]));
  assert_eq!(
    denied["diagnostics"].as_array().unwrap().len(),
    4
  );
  for d in denied["diagnostics"].as_array().unwrap() {
    assert_eq!(d["issue"], "unavailable");
  }
  for private in [
    SOURCE,
    MISSING,
    "設定資料",
    "隊長は青葉",
    "Visible image",
  ] {
    assert!(!denied.to_string().contains(private));
  }
}

#[tokio::test]
async fn repeated_images_use_only_the_original_handle_revision_and_insertion()
 {
  let (f, id) = fixture().await;
  let mut doc = example()["body"].take();
  let children =
    doc["doc-root"]["children"].as_array_mut().unwrap();
  let mut copy = children[1].clone();
  copy["key"] = json!("Q000000006A");
  children.push(copy);
  *f.a.annotated_body.lock().unwrap() = Some(doc);
  let path = format!(
    "/documents/{id}/export?format=annotated&resolution=resolved&images=links"
  );
  let view = success(f.get("annotated", &path).await).await;
  let source = f
    .up
    .handles
    .issue(
      OWNER.parse().unwrap(),
      SOURCE.parse().unwrap(),
      now(),
    )
    .await
    .unwrap()
    .id;
  assert_ne!(source, id);
  let images = view["images"].as_array().unwrap();
  assert_eq!(images.len(), 2);
  assert_ne!(
    images[0]["node_handle"],
    images[1]["node_handle"]
  );
  for image in images {
    assert_ne!(image["node_handle"], IMAGE);
    assert_eq!(
      image["uri"],
      format!(
        "/api/v1/external/documents/{source}/images/{IMAGE}?revision=7&variant=vision"
      )
    );
    assert_eq!(
      image["stored_uri"],
      format!(
        "/api/v1/external/documents/{source}/images/{IMAGE}?revision=7&variant=stored"
      )
    );
  }
  let result = success(f.on(Router::new().route("/mcp",post(crate::mcp::rpc)), "annotated",Method::POST,"/mcp",
    json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_document","arguments":{"handle":id,"resolution":"resolved","format":"annotated","images":"links"}}})).await).await;
  let uri = format!(
    "sousarc://documents/{source}/revisions/7/images/{IMAGE}/vision"
  );
  assert_eq!(
    result["result"]["structuredContent"]["images"][1]["uri"],
    uri
  );
  assert_eq!(result["result"]["content"][1]["uri"], uri);
  assert_eq!(f.a.image_links.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn final_checks_discard_stale_or_revoked_content() {
  for (changed, status) in [
    (Change::Source, StatusCode::CONFLICT),
    (Change::Root, StatusCode::CONFLICT),
    (Change::Hidden, StatusCode::NOT_FOUND),
    (Change::Revoked, StatusCode::UNAUTHORIZED),
  ] {
    let (f, id) = fixture().await;
    *f.a.references.change.lock().unwrap() = Some(changed);
    let reply = f
      .get(
        "grant1",
        &format!("/documents/{id}/export?resolution=resolved"),
      )
      .await;
    assert_eq!(reply.status(), status);
    assert!(
      !std::str::from_utf8(&data(reply).await)
        .unwrap()
        .contains("隊長は青葉")
    );
  }
  let (f, id) = fixture().await;
  *f.a.references.change.lock().unwrap() = Some(Change::Source);
  let reply = f.tool("get_document",json!({"handle":id,"resolution":"resolved","format":"annotated"})).await;
  assert_eq!(reply["result"]["isError"], true);
  assert!(reply.to_string().contains("revision_conflict"));
  assert!(!reply.to_string().contains("隊長は青葉"));
}

#[tokio::test]
async fn resolution_rejects_structural_binary_and_write_requests_before_reading()
 {
  let (f, id) = fixture().await;
  for query in [
    "resolution=unknown",
    "resolution=source&resolution=resolved",
    "resolution=resolved&part=metadata",
    "resolution=resolved&part=node&node=Q000000001A&format=json",
    "resolution=resolved&node=Q000000001A",
    "resolution=resolved&format=json",
    "resolution=resolved&format=json_markdown",
    "resolution=resolved&format=ssdf",
    "resolution=resolved&images=links",
  ] {
    let path = format!("/documents/{id}/export?{query}");
    assert_eq!(
      f.get("grant1", &path).await.status(),
      StatusCode::BAD_REQUEST
    );
  }
  for path in [
    format!("/ssdf?key={KEY}&resolution=resolved"),
    format!("/documents/{id}/ssdf?resolution=resolved"),
    format!("/documents/{id}/metadata?resolution=resolved"),
    format!(
      "/documents/{id}/section?heading=Title&format=json&resolution=resolved"
    ),
    format!("/documents/{id}/nodes/{ROOT}?resolution=resolved"),
    format!(
      "/documents/{id}/section?heading=Title&resolution=resolved"
    ),
  ] {
    assert_eq!(
      f.get("grant1", &path).await.status(),
      StatusCode::BAD_REQUEST
    );
  }
  for suffix in [
    "section?resolution=resolved",
    "export?part=metadata&resolution=resolved",
    "export?part=node&node=Q000000002A&format=json&resolution=resolved",
  ] {
    let path = format!("/sessions/desk:YQ/current/{suffix}");
    assert_eq!(
      f.get("annotated", &path).await.status(),
      StatusCode::BAD_REQUEST
    );
  }
  for suffix in ["", "/nodes"] {
    let path =
      format!("/documents/{id}{suffix}?resolution=resolved");
    assert_eq!(
      f.send("grant1", Method::PATCH, &path, json!({}))
        .await
        .status(),
      StatusCode::BAD_REQUEST
    );
  }
  assert!(f.a.writes.lock().unwrap().is_empty());
  for extra in [
    json!({"part":"metadata"}),
    json!({"node":ROOT}),
    json!({"format":"ssdf"}),
    json!({"format":"json"}),
    json!({"resolution":null}),
    json!({"resolution":{"resolved":null}}),
  ] {
    let mut args = json!({"handle":id,"resolution":"resolved"});
    args
      .as_object_mut()
      .unwrap()
      .extend(extra.as_object().unwrap().clone());
    let reply = f.tool("get_document", args).await;
    assert_eq!(reply["error"]["code"], -32602);
  }
  assert_eq!(f.a.reads.load(SeqCst), 0);
  assert_eq!(f.a.references.probes.load(SeqCst), 0);
}

#[tokio::test]
async fn resolution_discovery_and_unsaved_documents() {
  let (f, id) = fixture().await;
  let tools = f.rpc("tools/list", json!({})).await;
  let tools = tools["result"]["tools"].as_array().unwrap();
  let schema = |name: &str| {
    &tools.iter().find(|t| t["name"] == name).unwrap()["inputSchema"]
  };
  for name in ["get_document", "get_section", "get_node"] {
    let schema = schema(name);
    assert_eq!(
      schema["properties"]["resolution"]["enum"],
      json!(["source", "resolved"])
    );
    assert_eq!(
      schema["properties"]["resolution"]["default"],
      "resolved"
    );
    assert_eq!(
      schema["allOf"][0]["then"]["properties"]["format"]["enum"],
      json!([
        "markdown",
        "text",
        "html",
        "annotated",
        "json_markdown"
      ])
    );
  }
  assert_eq!(
    schema("search")["properties"]["resolution"]["default"],
    "source"
  );
  f.a.empty.store(true, SeqCst);
  let body = f.tool("get_document",json!({"handle":id,"resolution":"resolved","format":"annotated"})).await;
  assert_eq!(body["result"]["content"][0]["text"], "");
  for field in ["images", "sources", "diagnostics"] {
    assert_eq!(
      body["result"]["structuredContent"][field],
      json!([])
    );
  }
  let base = format!("/documents/{id}/export");
  assert_eq!(
    data(f.get("grant1", &base).await).await,
    data(
      f.get("grant1", &format!("{base}?resolution=resolved"))
        .await
    )
    .await
  );
  assert_eq!(f.a.references.probes.load(SeqCst), 0);
}

#[tokio::test]
async fn collapsed_references_only_read_and_report_visible_sources()
 {
  let (f, id) = fixture().await;
  let mut root = example()["body"].take();
  let children = root["doc-root"]["children"].take();
  root["doc-root"]["children"] = json!([{
    "type":"collapse","key":annotation_key(9),"title":"詳細",
    "default_close":false,"children":children
  }]);
  *f.a.annotated_body.lock().unwrap() = Some(root);
  let base =
    format!("/documents/{id}/export?resolution=resolved");
  for open in [false, true] {
    let path = format!(
      "{base}&format=annotated&expand_collapses={open}"
    );
    let view = success(f.get("grant1", &path).await).await;
    let rpc = f.tool("get_document",json!({
      "handle":id,"resolution":"resolved","format":"annotated","expand_collapses":open
    })).await;
    for field in ["sources", "diagnostics"] {
      assert_eq!(
        rpc["result"]["structuredContent"][field],
        view[field]
      );
      assert_eq!(
        view[field].as_array().unwrap().is_empty(),
        !open
      );
    }
    for text in
      [SOURCE, "設定資料", "隊長は青葉", "unavailable"]
    {
      assert_eq!(view.to_string().contains(text), open);
      assert_eq!(rpc.to_string().contains(text), open);
    }
    assert_eq!(
      f.a.references.probes.load(SeqCst),
      if open { 4 } else { 0 }
    );
    assert_eq!(
      f.a.references.missing.load(SeqCst),
      if open { 2 } else { 0 }
    );
  }
  let md = data(f.get("grant1", &base).await).await;
  assert!(
    std::str::from_utf8(&md).unwrap().contains("隊長は青葉")
  );
  assert_eq!(f.a.references.probes.load(SeqCst), 6);
}
