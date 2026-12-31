use super::*;
use axum::{Router, body::to_bytes};
use sousarc_logging::{
  Code, Event, Level, Operation, Outcome, Stage,
};
use sousarc_mcp::{SUPPORTED_VERSIONS, VERSION_HEADER};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::sync::{
  Arc,
  atomic::{AtomicUsize, Ordering::SeqCst},
};

const KEY: &str = "0193dea2-2bf5-7404-bc1e-d95f336cf09d";
const NODE: &str = "AAAAAAAAAAE";
const LIMIT: usize = MAX_SEARCH_RESPONSE_BYTES;

#[derive(Default)]
struct Authority {
  size: AtomicUsize,
  touches: AtomicUsize,
}

async fn private(
  State(state): State<Arc<Authority>>,
  req: Request,
) -> Response {
  let path = req
    .uri()
    .path()
    .strip_prefix("/internal/external/mcp/")
    .unwrap();
  let images =
    req.headers()[header::AUTHORIZATION] == "Bearer images";
  match path {
    "principal" if req.headers()[header::AUTHORIZATION] == "Bearer deleted-book" => StatusCode::NOT_FOUND.into_response(),
    "principal" => Json(json!({"user_key":KEY,"grant_id":"test","read":true,"write":false,
      "sessions":true,"images":images,"public_origin":"https://reader.example"})).into_response(),
    "resolve" => Json(json!({"key":KEY,"version":"v","revision":"0"})).into_response(),
    "sessions/read:YQ/position" => Json(json!({"session_code":"read:YQ","revision":7,"idle_seconds":60,"expires_at":600,"current":null,
      "can_back":false,"can_forward":false})).into_response(),
    "sessions/read:YQ/touch" => {
      state.touches.fetch_add(1, SeqCst);
      if req.headers()[header::AUTHORIZATION] == "Bearer expires-at-touch" {
        return (StatusCode::UNAUTHORIZED,
          [(header::WWW_AUTHENTICATE, "Bearer error=\"invalid_token\"")],
          Json(json!({"error":"invalid_token"}))).into_response();
      }
      StatusCode::NO_CONTENT.into_response()
    }
    "search" => {
      let snippet = "x".repeat(state.size.load(SeqCst));
      Json(json!({"hits":[],"node_hits":[{"document_key":KEY,"node_handle":NODE,"snippet":snippet,"field":"body","score":0.5}],"incomplete":false})).into_response()
    }
    _ => {
      assert!(images);
      assert_eq!(path,format!("documents/{KEY}/images/{NODE}"));
      match req.uri().query().unwrap() {
        "revision=0&variant=vision" => ([(header::CONTENT_TYPE,"image/jpeg")],vec![255u8,255]).into_response(),
        "revision=0&variant=stored" => ([(header::CONTENT_TYPE,"image/webp")], b"webp").into_response(),
        "revision=1&variant=stored" => ([(header::CONTENT_TYPE,"image/png")],vec![0u8;state.size.load(SeqCst)]).into_response(),
        query => {
          let code = query.strip_prefix("revision=").unwrap().split_once('&').unwrap().0.parse::<u16>().unwrap();
          let status = StatusCode::from_u16(code).unwrap();
          let error = if code == 409 {"revision_conflict"} else {"unavailable"};
          (status,Json(json!({"error":error}))).into_response()
        }
      }
    }
  }
}

struct Fixture {
  up: Upstream,
  state: Arc<Authority>,
  version: &'static str,
  server: tokio::task::JoinHandle<()>,
}
impl Drop for Fixture {
  fn drop(&mut self) {
    self.server.abort();
  }
}

impl Fixture {
  async fn new(version: &'static str) -> Self {
    let listener =
      tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let State(mut up) = crate::tests::test_upstream(
      listener.local_addr().unwrap(),
    );
    up.image_request_limit = LIMIT;
    let state = Arc::new(Authority::default());
    let app = Router::new()
      .fallback(private)
      .with_state(state.clone());
    let server = tokio::spawn(async move {
      axum::serve(listener, app).await.unwrap()
    });
    Self {
      up,
      state,
      version,
      server,
    }
  }

  async fn send(
    &self,
    token: &str,
    method: &str,
    params: Value,
    id: Value,
  ) -> Response {
    let message = json!({"jsonrpc":"2.0","id":id,"method":method,"params":params});
    let req =
      Request::post("https://reader.example/api/v1/mcp")
        .header(
          header::AUTHORIZATION,
          format!("Bearer {token}"),
        )
        .header(header::CONTENT_TYPE, "application/json")
        .header(VERSION_HEADER, self.version)
        .body(Body::from(message.to_string()))
        .unwrap();
    rpc(State(self.up.clone()), req).await
  }

  async fn request(
    &self,
    token: &str,
    method: &str,
    params: Value,
    id: Value,
  ) -> (Value, usize) {
    let r = self.send(token, method, params, id.clone()).await;
    assert_eq!(r.status(), StatusCode::OK);
    let bytes = to_bytes(r.into_body(), LIMIT).await.unwrap();
    let value: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(value["id"], id);
    (value, bytes.len())
  }

  async fn images(&self, method: &str, params: Value) -> Value {
    self
      .request("images", method, params, json!(u64::MAX))
      .await
      .0
  }

  async fn uri(&self) -> String {
    let reply = self.images("tools/call", json!({"name":"resolve_document","arguments":{"key":KEY,"format":"json"}})).await;
    let handle = reply["result"]["structuredContent"]["handle"]
      .as_str()
      .unwrap();
    format!(
      "sousarc://documents/{handle}/revisions/0/images/{NODE}/stored"
    )
  }
}

#[tokio::test]
async fn resources_are_grant_specific_and_respect_the_selected_representation()
 {
  for version in SUPPORTED_VERSIONS {
    let f = Fixture::new(version).await;
    for token in ["reader", "images"] {
      let enabled = token == "images";
      let (init,_) = f.request(token,"initialize",json!({"protocolVersion":version,"capabilities":{},"clientInfo":{"name":"test","version":"1"}}),json!(1)).await;
      assert_eq!(init["result"]["protocolVersion"], version);
      assert_eq!(
        init["result"]["capabilities"].get("resources"),
        enabled.then_some(&json!({}))
      );
      let (list, _) = f
        .request(token, "tools/list", json!({}), json!(2))
        .await;
      assert_eq!(
        list["result"]["tools"]
          .as_array()
          .unwrap()
          .iter()
          .any(|t| t["name"] == "asset_get"),
        enabled
      );
    }
    let uri = f.uri().await;
    for (method, params, code) in [
      ("resources/list", json!({}), -32601),
      ("resources/read", json!({"uri":uri}), -32601),
      (
        "tools/call",
        json!({"name":"asset_get","arguments":{"uri":uri}}),
        -32602,
      ),
    ] {
      let (reply, _) =
        f.request("reader", method, params, json!(3)).await;
      assert_eq!(reply["error"]["code"], code);
    }
    let list = f.images("resources/list", json!({})).await;
    assert_eq!(list["result"], json!({"resources":[]}));
    let read =
      f.images("resources/read", json!({"uri":uri})).await;
    assert_eq!(
      read["result"],
      json!({"contents":[{"uri":uri,"mimeType":"image/webp","blob":"d2VicA=="}]})
    );
    for (args, variant, mime, data) in [
      (json!({"uri":uri}), "vision", "image/jpeg", "//8="),
      (
        json!({"uri":uri.replace("/stored","/vision"),"variant":"stored"}),
        "stored",
        "image/webp",
        "d2VicA==",
      ),
    ] {
      let (logger, sink) = crate::logging_tests::capture();
      let tool = logger
        .root()
        .unwrap()
        .scope(f.images(
          "tools/call",
          json!({"name":"asset_get","arguments":args}),
        ))
        .await;
      let rows = sink.rows();
      let mut checks = rows.iter().filter(|r| {
        r.operation == Some(Operation::AccessCheck)
      });
      let check = checks.next().unwrap();
      assert_eq!(check.stage, Some(Stage::Verify));
      assert_eq!(check.outcome, Some(Outcome::Success));
      assert!(checks.next().is_none());
      assert_eq!(
        tool["result"]["content"],
        json!([{"type":"image","mimeType":mime,"data":data}])
      );
      assert_eq!(
        tool["result"]["structuredContent"]["uri"],
        uri.replace("stored", variant)
      );
      assert_eq!(tool.to_string().matches(data).count(), 1);
    }
  }
}

#[tokio::test]
async fn bad_params_missing_conflicting_and_oversized_images_are_distinct()
 {
  let f = Fixture::new(SUPPORTED_VERSIONS[0]).await;
  let uri = f.uri().await;
  for args in [
    json!({}),
    json!({"uri":null}),
    json!({"uri":"invalid"}),
    json!({"uri":uri,"variant":null}),
    json!({"uri":uri,"variant":{"stored":null}}),
    json!({"uri":uri,"variant":"full"}),
    json!({"uri":uri,"format":"json"}),
  ] {
    let reply = f
      .images(
        "tools/call",
        json!({"name":"asset_get","arguments":args}),
      )
      .await;
    assert_eq!(reply["error"]["code"], -32602);
  }
  for args in [
    json!({}),
    json!({"uri":null}),
    json!({"uri":"invalid"}),
    json!({"uri":uri,"variant":"stored"}),
  ] {
    let reply = f.images("resources/read", args).await;
    assert_eq!(reply["error"]["code"], -32602);
  }
  for (status, code, hint) in [
    (404, -32002, "404"),
    (409, -32001, "Reload"),
    (413, -32603, "vision"),
    (422, -32603, "stored"),
  ] {
    let link = uri.replace("/0/", &format!("/{status}/"));
    let read =
      f.images("resources/read", json!({"uri":link})).await;
    assert_eq!(read["error"]["code"], code);
    if status != 404 {
      assert!(
        read["error"]["message"]
          .as_str()
          .unwrap()
          .contains(hint)
      );
    }
    let tool = f
      .images(
        "tools/call",
        json!({"name":"asset_get","arguments":{"uri":link}}),
      )
      .await;
    assert_eq!(tool["result"]["isError"], true);
    assert!(
      tool["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains(hint)
    );
  }
  let revoked = uri.replace("/0/", "/401/");
  for (method, params) in [
    ("resources/read", json!({"uri":revoked})),
    (
      "tools/call",
      json!({"name":"asset_get","arguments":{"uri":revoked}}),
    ),
  ] {
    assert_eq!(
      f.send("images", method, params, json!(4))
        .await
        .status(),
      StatusCode::UNAUTHORIZED
    );
  }
}

#[tokio::test]
async fn resource_in_a_deleted_grant_target_is_unavailable() {
  let f = Fixture::new(SUPPORTED_VERSIONS[0]).await;
  let uri = f.uri().await;
  let (result, _) = f
    .request(
      "deleted-book",
      "resources/read",
      json!({"uri":uri}),
      json!(u64::MAX),
    )
    .await;
  assert_eq!(result["error"]["code"], -32002);
  assert!(result.get("result").is_none());
  let (tool, _) = f
    .request(
      "deleted-book",
      "tools/call",
      json!({"name":"asset_get","arguments":{"uri":uri}}),
      json!("asset"),
    )
    .await;
  assert_eq!(tool["result"]["isError"], true);
  assert_eq!(
    f.send("deleted-book", "tools/list", json!({}), json!(3))
      .await
      .status(),
    StatusCode::NOT_FOUND
  );
}

#[tokio::test]
async fn expired_session_read_keeps_the_bearer_challenge() {
  let f = Fixture::new(SUPPORTED_VERSIONS[1]).await;
  let params = json!({"name":"search","arguments":{"session_code":"read:YQ","scope":"global","query":"example","format":"json"}});
  let reply = f
    .send("expires-at-touch", "tools/call", params, json!(1))
    .await;
  assert_eq!(f.state.touches.load(SeqCst), 1);
  assert_eq!(reply.status(), StatusCode::UNAUTHORIZED);
  assert_eq!(
    reply.headers()[header::WWW_AUTHENTICATE],
    "Bearer error=\"invalid_token\""
  );
  let body = to_bytes(reply.into_body(), 1024).await.unwrap();
  assert_eq!(
    serde_json::from_slice::<Value>(&body).unwrap(),
    json!({"error":"invalid_token"})
  );
}

#[tokio::test]
async fn only_a_complete_session_response_renews_the_lease() {
  let f = Fixture::new(SUPPORTED_VERSIONS[1]).await;
  let params = json!({"name":"search","arguments":{"session_code":"read:YQ","scope":"global","query":"large","format":"json"}});
  // JSON format carries the snippet twice. Measure the fixed overhead,
  // then grow the id by one byte across the exact limit.
  let mut id = "\"".repeat(50_000);
  let (_, base) = f
    .request("images", "tools/call", params.clone(), json!(id))
    .await;
  assert_eq!(f.state.touches.load(SeqCst), 1);
  if base % 2 != 0 {
    id.push('a');
  }
  f.state.size.store((LIMIT - base) / 2, SeqCst);
  let (success, len) = f
    .request("images", "tools/call", params.clone(), json!(id))
    .await;
  assert_eq!(len, LIMIT);
  assert!(success["result"]["structuredContent"].is_object());
  assert_eq!(f.state.touches.load(SeqCst), 2);
  id.push('a');
  let (error, _) = f
    .request("images", "tools/call", params.clone(), json!(id))
    .await;
  assert!(error["result"]["isError"] == true);
  assert!(
    error["result"]["content"][0]["text"]
      .as_str()
      .unwrap()
      .contains("smaller")
  );
  assert_eq!(f.state.touches.load(SeqCst), 2);

  // Exceed the renderer's own budget before the RPC envelope is added.
  f.state.size.store(LIMIT / 2, SeqCst);
  let (logger, sink) = crate::logging_tests::capture();
  let error = logger
    .root()
    .unwrap()
    .scope(f.images("tools/call", params))
    .await;
  assert!(error["result"]["isError"] == true);
  assert_eq!(f.state.touches.load(SeqCst), 2);
  let rows = sink.rows();
  let mut results = rows.iter().filter(|r| {
    r.event == Event::ResourceOperation
      && r.operation == Some(Operation::McpCall)
  });
  let result = results.next().unwrap();
  assert!(results.next().is_none());
  assert_eq!(result.level, Level::Warn);
  assert_eq!(result.stage, Some(Stage::Body));
  assert_eq!(result.code, Some(Code::LimitExceeded));
}

#[tokio::test]
async fn base64_budget_includes_the_restored_unsigned_id_and_wrapper()
 {
  let f = Fixture::new(SUPPORTED_VERSIONS[0]).await;
  let uri = f.uri().await.replace("/0/", "/1/");
  for (method, params) in [
    ("resources/read", json!({"uri":uri})),
    (
      "tools/call",
      json!({"name":"asset_get","arguments":{"uri":uri,"variant":"stored"}}),
    ),
  ] {
    // Use a seven-digit byte count so the size metadata stays the same.
    f.state.size.store(1_500_000, SeqCst);
    let (_, base) = f
      .request(
        "images",
        method,
        params.clone(),
        json!(u64::MAX),
      )
      .await;
    let blocks = (LIMIT - base) / 4;
    let size = 1_500_000 + blocks * 3;
    f.state.size.store(size, SeqCst);
    let (success, len) = f
      .request(
        "images",
        method,
        params.clone(),
        json!(u64::MAX),
      )
      .await;
    assert_eq!(len, base + blocks * 4);
    let data = if method == "resources/read" {
      &success["result"]["contents"][0]["blob"]
    } else {
      &success["result"]["content"][0]["data"]
    };
    assert_eq!(data.as_str().unwrap().len(), size / 3 * 4);
    // One extra byte adds a quartet. With the SDK's temporary id 0 it
    // would still fit. The restored id makes it too large.
    f.state.size.store(size + 1, SeqCst);
    let error = f.images(method, params).await;
    let message = if method == "resources/read" {
      assert!(error["error"]["code"] == -32603);
      &error["error"]["message"]
    } else {
      assert!(error["result"]["isError"] == true);
      &error["result"]["content"][0]["text"]
    };
    assert!(message.as_str().unwrap().contains("vision"));
    assert!(message.as_str().unwrap().contains("REST"));
  }
}
