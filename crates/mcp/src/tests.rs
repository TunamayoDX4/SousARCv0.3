use super::*;
use axum::{
  body::{Body, to_bytes},
  extract::Request,
  http::{HeaderValue, StatusCode, header},
  response::IntoResponse,
};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

const ORIGIN: &str = "https://books.example.test";

struct Catalog;

#[async_trait::async_trait]
impl Service for Catalog {
  type Grant = String;

  fn name(&self) -> &'static str {
    "catalog"
  }
  fn accepts_origin(&self, _: &HeaderMap) -> bool {
    true
  }
  fn public_origin<'a>(
    &'a self,
    _: &'a String,
  ) -> Option<&'a str> {
    Some(ORIGIN)
  }

  async fn authenticate(
    &self,
    headers: &HeaderMap,
  ) -> Result<String, Response> {
    match headers
      .get(header::AUTHORIZATION)
      .and_then(|h| h.to_str().ok())
    {
      Some("Bearer reader") => Ok("reader".into()),
      Some("Bearer sessions") => Ok("sessions".into()),
      Some("Bearer upstream") => {
        Err(StatusCode::BAD_GATEWAY.into_response())
      }
      Some("Bearer unavailable") => {
        Err(StatusCode::SERVICE_UNAVAILABLE.into_response())
      }
      _ => Err(StatusCode::UNAUTHORIZED.into_response()),
    }
  }

  fn tools(&self) -> Value {
    panic!("list requires the request grant")
  }
  fn tools_for(&self, grant: &String) -> Value {
    json!({"tools":[{"name":grant, "inputSchema":{"type":"object"}}]})
  }

  async fn prepare_call(
    &self,
    grant: String,
    params: Map<String, Value>,
  ) -> Result<PreparedCall, DispatchError> {
    if params
      .get("arguments")
      .is_some_and(|args| args["render_limit"] == true)
    {
      return Ok(PreparedCall {
        limit_exceeded: true,
        overflow: Some("limit"),
        ..tool_error("limit").into()
      });
    }
    Ok(self.call(grant, params).await?.into())
  }

  async fn call(
    &self,
    grant: String,
    params: Map<String, Value>,
  ) -> Result<Value, RpcError> {
    if params["name"] != grant {
      return Err(RpcError::INVALID_PARAMS);
    }
    let text = if params
      .get("arguments")
      .is_some_and(|args| args["large"] == true)
    {
      "a".repeat(MAX_SEARCH_RESPONSE_BYTES)
    } else {
      grant
    };
    Ok(json!({"content":[{"type":"text", "text":text}]}))
  }
}

fn request(token: &str, message: Value) -> Request {
  Request::post("https://books.example.test/api/v1/mcp")
    .header(header::AUTHORIZATION, format!("Bearer {token}"))
    .header(header::CONTENT_TYPE, "application/json")
    .header(
      header::ACCEPT,
      "application/json, text/event-stream",
    )
    .header(header::ORIGIN, ORIGIN)
    .body(Body::from(message.to_string()))
    .unwrap()
}

async fn rpc(token: &str, message: Value) -> Value {
  let reply = respond(&Catalog, request(token, message)).await;
  assert_eq!(reply.status(), StatusCode::OK);
  assert_eq!(
    reply.headers()[header::CONTENT_TYPE],
    "application/json"
  );
  assert!(!reply.headers().contains_key("mcp-session-id"));
  serde_json::from_slice(
    &to_bytes(reply.into_body(), MAX_SEARCH_RESPONSE_BYTES)
      .await
      .unwrap(),
  )
  .unwrap()
}

#[tokio::test]
async fn logged_rpc_outcomes_are_independent_of_http_status() {
  use sousarc_logging::{
    Category, Code, EmitFailure, Level, Logger,
    LoggingSettings, Operation, Outcome, Prepared, Projection,
    Record, Service as Role, Sink, Stage,
  };
  use std::sync::{Arc, Mutex};
  #[derive(Default)]
  struct Capture(Mutex<Vec<Record>>);
  impl Sink for Capture {
    fn try_submit(
      &self,
      item: Prepared,
    ) -> Result<(), EmitFailure> {
      for bytes in [Some(item.full()), item.summary()]
        .into_iter()
        .flatten()
      {
        assert!(
          !bytes
            .windows(11)
            .any(|window| window == b"K09_PRIVATE")
        );
        let row = Record::from_line(bytes).unwrap();
        assert!(row.actor_hash.is_none());
        self.0.lock().unwrap().push(row);
      }
      Ok(())
    }
  }
  let sink = Arc::new(Capture::default());
  let mut settings =
    LoggingSettings::for_service(Role::Content);
  settings.level = Level::Trace;
  let logger =
    Logger::new(Role::Content, settings, sink.clone()).unwrap();
  logger.root().unwrap().scope(async {
    let input = json!({"jsonrpc":"2.0","id":"K09_PRIVATE_rpc","method":"tools/call","params":{"name":"K09_PRIVATE_tool"}});
    assert_eq!(respond(&Catalog, request("K09_PRIVATE_bearer", input.clone())).await.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(respond(&Catalog, request("upstream", input.clone())).await.status(), StatusCode::BAD_GATEWAY);
    assert_eq!(respond(&Catalog, request("unavailable", input.clone())).await.status(), StatusCode::SERVICE_UNAVAILABLE);
    let reply = rpc("reader", input).await;
    assert_eq!(reply["error"]["code"], -32602);
    let reply = rpc("reader", json!({"jsonrpc":"2.0","id":2,"method":"tools/list"})).await;
    assert!(reply["result"]["tools"].is_array());
    let reply = rpc("reader", json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"reader","arguments":{"large":true}}})).await;
    assert_eq!(reply["error"]["code"], -32603);
    let reply = rpc("reader", json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"reader","arguments":{"render_limit":true}}})).await;
    assert_eq!(reply["result"]["isError"], true);
  }).await;
  let rows = sink.0.lock().unwrap();
  assert!(
    rows
      .iter()
      .all(|row| row.projection == Projection::Full)
  );
  let failures = rows
    .iter()
    .filter(|row| {
      row.category == Category::UserSecurityOps
        && row.level == Level::Error
    })
    .collect::<Vec<_>>();
  assert_eq!(failures.len(), 2);
  for row in failures {
    assert_eq!(row.operation, Some(Operation::AccessCheck));
    assert_eq!(row.stage, Some(Stage::Verify));
    assert_eq!(row.outcome, Some(Outcome::Unknown));
    assert_eq!(row.code, Some(Code::UpstreamTransport));
  }
  assert!(
    rows
      .iter()
      .any(|row| row.category == Category::UserSecurityOps
        && row.outcome == Some(Outcome::Denied))
  );
  let calls = rows
    .iter()
    .filter(|row| row.operation == Some(Operation::McpCall))
    .collect::<Vec<_>>();
  assert_eq!(calls.len(), 3);
  assert_eq!(calls[0].code, Some(Code::RpcFailed));
  for row in &calls[1..] {
    assert_eq!(row.code, Some(Code::LimitExceeded));
    assert_eq!(row.stage, Some(Stage::Body));
    assert_eq!(row.level, Level::Warn);
  }
  assert!(
    rows
      .iter()
      .any(|row| row.operation == Some(Operation::McpList)
        && row.outcome == Some(Outcome::Success))
  );
}

#[tokio::test]
async fn independent_posts_use_the_authenticated_grant_and_preserve_ids()
 {
  for (token, id) in
    [("reader", json!("001")), ("sessions", json!(u64::MAX))]
  {
    let list = rpc(
      token,
      json!({"jsonrpc":"2.0","id":id,"method":"tools/list"}),
    )
    .await;
    assert_eq!(list["id"], id);
    assert_eq!(list["result"]["tools"][0]["name"], token);
    let call = rpc(token, json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":token}})).await;
    assert_eq!(call["result"]["content"][0]["text"], token);
    assert_eq!(call["id"], id);
  }
  let denied = rpc("reader", json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"sessions"}})).await;
  assert_eq!(denied["error"]["code"], -32602);
}

#[tokio::test]
async fn sdk_accepts_only_the_configured_public_host_and_browser_origin()
 {
  for (name, value) in [
    (header::HOST, "attacker.test"),
    (header::HOST, "books.example.test:8080"),
    (header::ORIGIN, "https://other.test"),
    (header::ORIGIN, "https://books.example.test:8080"),
  ] {
    let mut req = request(
      "reader",
      json!({"jsonrpc":"2.0","id":1,"method":"ping"}),
    );
    req
      .headers_mut()
      .insert(name, HeaderValue::from_static(value));
    assert_eq!(
      respond(&Catalog, req).await.status(),
      StatusCode::FORBIDDEN
    );
  }
  let init = rpc("reader", json!({"jsonrpc":"2.0","id":"init","method":"initialize",
    "params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"client","version":"1"}}})).await;
  assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
  assert_eq!(init["result"]["serverInfo"]["name"], "catalog");
}

#[tokio::test]
async fn encoded_tool_response_fits_the_response_budget() {
  let reply = rpc(
    "reader",
    json!({"jsonrpc":"2.0","id":-1,"method":"tools/call",
    "params":{"name":"reader","arguments":{"large":true}}}),
  )
  .await;
  assert_eq!(reply["id"], -1);
  assert_eq!(reply["error"]["code"], -32603);
}

#[tokio::test]
async fn tools_only_services_cannot_expose_resources() {
  for version in SUPPORTED_VERSIONS {
    let reply = rpc("reader", json!({"jsonrpc":"2.0","id":1,"method":"initialize",
      "params":{"protocolVersion":version,"capabilities":{},"clientInfo":{"name":"test","version":"1"}}})).await;
    assert_eq!(
      reply["result"]["capabilities"],
      json!({"tools":{}})
    );
    for (method, params) in [
      ("resources/list", json!({})),
      ("resources/read", json!({"uri":"sousarc://example"})),
      ("resources/templates/list", json!({})),
    ] {
      let reply = rpc("reader", json!({"jsonrpc":"2.0","id":u64::MAX,"method":method,"params":params})).await;
      assert_eq!(reply["id"], u64::MAX);
      assert_eq!(reply["error"]["code"], -32601);
    }
  }
}
