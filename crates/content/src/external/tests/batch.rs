use super::*;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

const PATH: &str = "/document-exports";

#[derive(Default)]
pub(super) struct Export {
  pub(super) allowed: AtomicBool,
  conflict: AtomicBool,
  requests: AtomicUsize,
  checked: AtomicUsize,
}

impl Export {
  pub(super) async fn respond(
    &self,
    path: &str,
    req: Request,
  ) -> Response {
    assert!(self.allowed.load(SeqCst));
    assert_eq!(req.method(), Method::QUERY);
    let request: Value = serde_json::from_slice(
      &to_bytes(req.into_body(), SMALL).await.unwrap(),
    )
    .unwrap();
    if path == "document-exports/check" {
      assert_eq!(request, json!({"stamp":"internal"}));
      self.checked.fetch_add(1, SeqCst);
      if self.conflict.load(SeqCst) {
        return (
          StatusCode::CONFLICT,
          Json(json!({"error":"revision_conflict"})),
        )
          .into_response();
      }
      return StatusCode::NO_CONTENT.into_response();
    }
    self.requests.fetch_add(1, SeqCst);
    let keys = if request.get("root").is_some() {
      assert_eq!(request["root"], KEY);
      json!([KEY, CHILD])
    } else {
      request["keys"].clone()
    };
    if request["strict"] == true {
      return (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({
        "error":"unresolved","diagnostics":[{"key":KEY,"node_handle":PARAGRAPH,"issue":"cycle"}]
      }))).into_response();
    }
    let mut documents = vec![];
    for key in keys.as_array().unwrap() {
      let name = if key == KEY { "Parent" } else { "Child" };
      let mut item = json!({"key":key,"title":name,"revision":"11","markdown":format!("# {name}"),"diagnostics":[]});
      if request["resolution"] == "source" {
        item["source"] = doc();
      }
      documents.push(item);
    }
    Json(json!({"stamp":"internal","resolution":request["resolution"],"documents":documents})).into_response()
  }
}

#[tokio::test]
async fn requires_permission_before_selection_and_limits_the_request()
 {
  let f = Fixture::start().await;
  let id = f.issue("grant1").await;
  let body = json!({"root_handle":id});
  let names = || async {
    let response = f.rpc("tools/list", json!({})).await;
    response["result"]["tools"]
      .as_array()
      .unwrap()
      .iter()
      .any(|t| t["name"] == "get_documents")
  };
  assert!(!names().await);
  assert_eq!(
    f.send("grant1", Method::QUERY, PATH, body.clone())
      .await
      .status(),
    StatusCode::FORBIDDEN
  );
  assert_eq!(
    f.tool("get_documents", body).await["result"]["isError"],
    true
  );
  f.a.batch.allowed.store(true, SeqCst);
  assert!(names().await);
  for input in [
    json!({}),
    json!([id]),
    json!({"handles":[]}),
    json!({"handles":[id,id]}),
    json!({"handles":[id],"root_handle":id}),
    json!({"root_handle":id,"format":"ssdf"}),
    json!({"root_handle":id,"resolution":"unknown"}),
    json!({"root_handle":id,"resolution":{"source":null}}),
    json!({"handles":[id],"resolution":{"resolved":null}}),
    json!({"root_handle":id,"session_code":"secret"}),
    json!({"root_handle":null, "handles":[id]}),
  ] {
    assert_eq!(
      f.send("grant1", Method::QUERY, PATH, input.clone())
        .await
        .status(),
      StatusCode::BAD_REQUEST
    );
    assert_eq!(
      f.tool("get_documents", input.clone()).await["error"]["code"],
      -32602
    );
  }
  assert_eq!(f.a.batch.requests.load(SeqCst), 0);
}

#[tokio::test]
async fn over_limit_selection_is_rejected_before_handle_lookup()
{
  let f = Fixture::start().await;
  f.a.batch.allowed.store(true, SeqCst);
  let handles: Vec<_> = (0
    ..=sousarc_model::external::batch::MAX_DOCUMENTS)
    .map(|n| format!("{n:010}A"))
    .collect();
  let at_limit = json!({"handles": &handles[1..]});
  let accepted =
    f.send("grant1", Method::QUERY, PATH, at_limit).await;
  assert_eq!(accepted.status(), StatusCode::NOT_FOUND);
  let input = json!({"handles": handles});
  let rejected = f
    .send("grant1", Method::QUERY, PATH, input.clone())
    .await;
  assert_eq!(rejected.status(), StatusCode::PAYLOAD_TOO_LARGE);
  assert_eq!(
    f.tool("get_documents", input).await["error"]["code"],
    -32602
  );
  assert_eq!(f.a.batch.requests.load(SeqCst), 0);
}

#[tokio::test]
async fn tree_and_ordered_exports_are_checked_after_formatting()
{
  let f = Fixture::start().await;
  f.a.batch.allowed.store(true, SeqCst);
  let id = f.issue("grant1").await;
  let child = f
    .up
    .handles
    .issue(
      OWNER.parse().unwrap(),
      CHILD.parse().unwrap(),
      now(),
    )
    .await
    .unwrap()
    .id;
  let body = json!({"root_handle":id});
  let rest = success(
    f.send("grant1", Method::QUERY, PATH, body.clone())
      .await,
  )
  .await;
  assert_eq!(rest["resolution"], "resolved");
  assert!(rest.get("stamp").is_none());
  assert_eq!(rest["documents"][1]["markdown"], "# Child");
  assert!(rest["documents"][0].get("source").is_none());
  let mcp = f
    .tool(
      "get_documents",
      json!({"handles":[child,id],"resolution":"source"}),
    )
    .await;
  let result = &mcp["result"];
  assert_eq!(result["content"][0]["text"], "# Child");
  assert_eq!(result["content"][1]["text"], "# Parent");
  let doc0 = &result["structuredContent"]["documents"][0];
  assert!(doc0.get("markdown").is_none());
  assert_eq!(doc0["source"], doc());
  assert_eq!(doc0["key"], CHILD);
  assert_eq!(f.a.batch.checked.load(SeqCst), 2);
  f.a.batch.conflict.store(true, SeqCst);
  let conflict = f
    .send("grant1", Method::QUERY, PATH, body.clone())
    .await;
  assert_eq!(conflict.status(), StatusCode::CONFLICT);
  let failed = f.tool("get_documents", body).await;
  assert_eq!(failed["result"]["isError"], true);
  assert!(!failed.to_string().contains("Parent"));
  let strict = json!({"root_handle":id,"strict":true});
  let error = f
    .send("grant1", Method::QUERY, PATH, strict.clone())
    .await;
  assert_eq!(error.status(), StatusCode::UNPROCESSABLE_ENTITY);
  let json: Value =
    serde_json::from_slice(&data(error).await).unwrap();
  assert_eq!(json["diagnostics"][0]["node_handle"], PARAGRAPH);
  let failed = f.tool("get_documents", strict).await;
  assert_eq!(failed["result"]["isError"], true);
  assert!(failed.to_string().contains(PARAGRAPH));
  assert_eq!(f.a.batch.checked.load(SeqCst), 4);
}
