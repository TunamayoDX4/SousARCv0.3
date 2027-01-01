use sousarc_logging::{
  EmitFailure, Level, Logger, LoggingSettings, Prepared,
  Service, Sink,
};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub(super) struct Capture(Mutex<Vec<Prepared>>);

impl Sink for Capture {
  fn try_submit(
    &self,
    item: Prepared,
  ) -> Result<(), EmitFailure> {
    self.0.lock().unwrap().push(item);
    Ok(())
  }
}

pub(super) fn capture() -> (Logger, Arc<Capture>) {
  let sink = Arc::new(Capture::default());
  let mut settings =
    LoggingSettings::for_service(Service::Content);
  settings.level = Level::Trace;
  settings.connection_level = Level::Trace;
  settings.db_level = Level::Trace;
  (
    Logger::new(Service::Content, settings, sink.clone())
      .unwrap(),
    sink,
  )
}

use crate::{Upstream, router, tests::test_upstream};
use axum::{
  Router,
  body::{Body, to_bytes},
  extract::{Request, State},
  http::{HeaderMap, Method, StatusCode, header},
};
use sousarc_layout::{Layout, Role};
use sousarc_logging::{
  Code, Event, Operation, Outcome, PARENT_HEADER,
  REQUEST_HEADER, Record, Stage, TRACE_HEADER,
};
use sousarc_transport::observation;
use std::collections::HashSet;
use tokio::{
  io::{AsyncReadExt, AsyncWriteExt},
  net::TcpListener,
};
use tower::ServiceExt;

const PRIVATE: &str = "PRIVATE_CANARY_k13";
const OWNER: &str = "0193dea2-2bf5-7404-bc1e-d95f336cf09f";
const FORGED: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const MOUNT: &str = "/apps/arc";

impl Capture {
  pub(super) fn rows(&self) -> Vec<Record> {
    let rows = self.0.lock().unwrap();
    rows
      .iter()
      .map(|item| {
        for bytes in
          std::iter::once(item.full()).chain(item.summary())
        {
          let row =
            Record::from_line(bytes).expect("invalid JSONL");
          assert!(
            row.actor_hash.is_none() && row.key_id.is_none()
          );
          assert!(row.trace_id.as_str() != FORGED);
          for value in [PRIVATE, OWNER, FORGED] {
            assert!(
              !bytes
                .windows(value.len())
                .any(|window| window == value.as_bytes())
            );
          }
        }
        if item.record().category.is_audit() {
          assert!(item.summary().is_none());
        }
        item.record().clone()
      })
      .collect()
  }
}

fn app(up: Upstream, logger: Logger) -> Router {
  let dir = tempfile::tempdir().unwrap();
  let layout = Layout::new(dir.path(), Role::Content);
  let mount = up.public_path.clone();
  observation::wrap(router(&layout, up), logger, &mount)
}

async fn authority(routes: Router) -> Upstream {
  let listener =
    TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
  let State(mut up) =
    test_upstream(listener.local_addr().unwrap());
  up.public_path = MOUNT.into();
  tokio::spawn(async move {
    axum::serve(listener, routes).await.unwrap()
  });
  up
}

fn input(method: Method, path: &str, body: Body) -> Request {
  Request::builder()
    .method(method)
    .uri(format!("{MOUNT}{path}"))
    .header(TRACE_HEADER, FORGED)
    .header(TRACE_HEADER, FORGED)
    .header(PARENT_HEADER, "aaaaaaaaaaaaaaaa")
    .header(REQUEST_HEADER, FORGED)
    .header("traceparent", PRIVATE)
    .header("tracestate", PRIVATE)
    .header("baggage", PRIVATE)
    .header(header::COOKIE, PRIVATE)
    .header(header::CONTENT_TYPE, "application/json")
    .header(header::AUTHORIZATION, "Bearer PRIVATE_CANARY_k13")
    .body(body)
    .unwrap()
}

fn inquiry(headers: &HeaderMap) -> &str {
  assert_eq!(headers[header::CACHE_CONTROL], "no-store");
  assert!(
    !headers.contains_key(TRACE_HEADER)
      && !headers.contains_key(PARENT_HEADER)
  );
  assert_eq!(headers.get_all(REQUEST_HEADER).iter().count(), 1);
  headers[REQUEST_HEADER]
    .to_str()
    .expect("invalid inquiry id")
}

fn event(rows: &[Record], event: Event) -> &Record {
  let mut matching =
    rows.iter().filter(|row| row.event == event);
  let row = matching.next().expect("missing event");
  assert!(matching.next().is_none(), "duplicate event");
  row
}

#[tokio::test]
async fn one_public_trace_per_request_even_when_reusing_a_connection()
 {
  let received = Arc::new(Mutex::new(Vec::new()));
  let copy = received.clone();
  let routes = Router::new().fallback(move |req: Request| {
    let copy = copy.clone();
    async move {
      let headers = req.headers();
      for name in [TRACE_HEADER, PARENT_HEADER] {
        assert_eq!(headers.get_all(name).iter().count(), 1);
      }
      for name in
        [REQUEST_HEADER, "traceparent", "tracestate", "baggage"]
      {
        assert!(!headers.contains_key(name));
      }
      copy.lock().unwrap().push((
        headers[TRACE_HEADER].clone(),
        headers[PARENT_HEADER].clone(),
      ));
      (
        [(TRACE_HEADER, FORGED), (REQUEST_HEADER, FORGED)],
        PRIVATE,
      )
    }
  });
  let (logger, sink) = capture();
  let mut up = authority(routes).await;
  up.client = reqwest::Client::builder()
    .no_proxy()
    .connector_layer(crate::relay::ObserveConnection)
    .build()
    .unwrap();
  let app = app(up, logger);
  let mut ids = HashSet::new();
  for method in [Method::QUERY, Method::QUERY] {
    let reply = app
      .clone()
      .oneshot(input(
        method,
        "/api/v1/document-exports",
        Body::from(PRIVATE),
      ))
      .await
      .unwrap();
    assert!(ids.insert(inquiry(reply.headers()).to_owned()));
    assert!(
      to_bytes(reply.into_body(), 100).await.unwrap()
        == PRIVATE
    );
  }
  let rows = sink.rows();
  let sent = received.lock().unwrap();
  assert_eq!(sent.len(), 2);
  for (trace, span) in sent.iter() {
    let trace = trace.to_str().unwrap();
    assert!(ids.contains(trace));
    let own: Vec<_> = rows
      .iter()
      .filter(|row| row.trace_id.as_str() == trace)
      .cloned()
      .collect();
    let public = event(&own, Event::HttpResponse);
    let send = event(&own, Event::UpstreamRequest);
    let body = event(&own, Event::UpstreamBody);
    assert_eq!(
      public.method,
      Some(sousarc_logging::Method::Query)
    );
    assert_eq!(send.parent_span_id, Some(public.span_id));
    assert!(send.span_id.as_str() == span.to_str().unwrap());
    assert_eq!(body.span_id, send.span_id);
    assert_eq!(body.outcome, Some(Outcome::Success));
    assert_eq!(
      event(&own, Event::ResourceOperation).operation,
      Some(Operation::DocumentExport)
    );
  }
  let connections: Vec<_> = rows
    .iter()
    .filter(|r| r.event == Event::ConnectionTls)
    .collect();
  assert_eq!(connections.len(), 2);
  assert_eq!(connections[0].stage, Some(Stage::Attempt));
  assert_eq!(connections[1].outcome, Some(Outcome::Success));
  assert_eq!(
    connections[0].connection_id,
    connections[1].connection_id
  );
  assert!(!ids.contains(connections[0].trace_id.as_str()));
}

#[tokio::test]
async fn recovery_has_no_forwarded_ids_or_individual_results() {
  let routes =
    Router::new().fallback(|req: Request| async move {
      assert!(!req.headers().contains_key(TRACE_HEADER));
      assert!(!req.headers().contains_key(PARENT_HEADER));
      (
        StatusCode::SERVICE_UNAVAILABLE,
        [(REQUEST_HEADER, FORGED)],
        PRIVATE,
      )
    });
  let (logger, sink) = capture();
  let app = app(authority(routes).await, logger.clone());
  for path in [
    "/api/v1/auth/recovery/start",
    "/api/v1/auth/recovery/email",
  ] {
    let reply = app
      .clone()
      .oneshot(input(Method::POST, path, Body::from(PRIVATE)))
      .await
      .unwrap();
    assert_eq!(reply.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert!(!reply.headers().contains_key(REQUEST_HEADER));
    let _ = to_bytes(reply.into_body(), 100).await.unwrap();
  }
  let rows = sink.rows();
  assert_eq!(rows.len(), 2);
  for row in &rows {
    assert_eq!(row.event, Event::SecurityOperation);
    assert_eq!(row.stage, Some(Stage::Start));
    assert_eq!(row.outcome, Some(Outcome::Unknown));
    assert!(
      row.refs.is_none()
        && row.duration_ms.is_none()
        && row.status.is_none()
    );
  }
  logger.flush_recovery_failures();
  logger.flush_recovery_failures();
  let summary = sink.rows();
  let job = event(&summary, Event::JobRun);
  assert_eq!(
    job.operation,
    Some(Operation::AuthRecoverySummary)
  );
  assert!(rows.iter().all(|r| r.trace_id != job.trace_id));
}

#[tokio::test]
async fn missing_reply_after_dispatch_leaves_login_unknown() {
  let listener =
    TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
  let State(mut up) =
    test_upstream(listener.local_addr().unwrap());
  up.public_path = MOUNT.into();
  let peer = tokio::spawn(async move {
    let (mut socket, _) = listener.accept().await.unwrap();
    let mut bytes = [0; 4096];
    let mut read = 0;
    while !bytes[..read]
      .windows(PRIVATE.len())
      .any(|b| b == PRIVATE.as_bytes())
    {
      let n = socket.read(&mut bytes[read..]).await.unwrap();
      assert!(n > 0);
      read += n;
    }
    socket.shutdown().await.unwrap();
  });
  let (logger, sink) = capture();
  let app = app(up, logger);
  let reply = app
    .oneshot(input(
      Method::POST,
      "/api/v1/auth/login/finish",
      Body::from(PRIVATE),
    ))
    .await
    .unwrap();
  assert_eq!(reply.status(), StatusCode::BAD_GATEWAY);
  let _ = inquiry(reply.headers());
  peer.await.unwrap();
  let rows = sink.rows();
  let request = event(&rows, Event::UpstreamRequest);
  assert_eq!(request.outcome, Some(Outcome::Failure));
  assert_eq!(request.stage, Some(Stage::Receive));
  assert_eq!(request.code, Some(Code::UpstreamTransport));
  let operation = event(&rows, Event::SecurityOperation);
  assert_eq!(operation.operation, Some(Operation::LoginFinish));
  assert_eq!(operation.outcome, Some(Outcome::Unknown));
  for row in [operation, event(&rows, Event::HttpResponse)] {
    assert!(
      row
        .refs
        .as_ref()
        .unwrap()
        .iter()
        .any(|r| r.log_event_id == request.log_event_id)
    );
  }
}

#[tokio::test]
async fn upstream_error_status_is_a_received_response_and_account_is_unknown()
 {
  let routes = Router::new().fallback(|| async {
    (StatusCode::SERVICE_UNAVAILABLE, PRIVATE)
  });
  let (logger, sink) = capture();
  let app = app(authority(routes).await, logger);
  let reply = app
    .oneshot(input(
      Method::POST,
      "/api/v1/auth/profile",
      Body::from(PRIVATE),
    ))
    .await
    .unwrap();
  assert_eq!(reply.status(), StatusCode::SERVICE_UNAVAILABLE);
  assert!(
    !reply.headers().contains_key("x-sousarc-upstream-error")
  );
  let _ = to_bytes(reply.into_body(), 1024).await.unwrap();
  let rows = sink.rows();
  let request = event(&rows, Event::UpstreamRequest);
  assert_eq!(request.status, Some(503));
  assert_eq!(request.outcome, Some(Outcome::Success));
  assert_eq!(
    event(&rows, Event::AccountOperation).outcome,
    Some(Outcome::Unknown)
  );
  assert_eq!(
    event(&rows, Event::UpstreamBody).outcome,
    Some(Outcome::Success)
  );
}

#[tokio::test]
async fn image_and_tree_changes_are_classified_before_body_limits()
 {
  use Operation::*;
  for (suffix, expected) in [
    ("images/{key}/metadata", ImageUpdate),
    ("images/{key}/delete", ImageDelete),
    ("workshops/{key}/tree/reorder", DocumentMove),
    ("workshops/{key}/tree/move-page", DocumentMove),
  ] {
    let path =
      format!("/api/v1/{}", suffix.replace("{key}", PRIVATE));
    let up = authority(
      Router::new()
        .fallback(|| async { StatusCode::NO_CONTENT }),
    )
    .await;
    let (logger, sink) = capture();
    let app = app(up, logger);
    for too_large in [false, true] {
      let from = sink.rows().len();
      let body = if too_large {
        Body::from(vec![0_u8; crate::SMALL_REQUEST_LIMIT + 1])
      } else {
        Body::from(PRIVATE)
      };
      let response = app
        .clone()
        .oneshot(input(Method::POST, &path, body))
        .await
        .unwrap();
      let rows = &sink.rows()[from..];
      let row = event(rows, Event::ResourceOperation);
      assert_eq!(row.operation, Some(expected));
      assert_eq!(
        row.trace_id.as_str(),
        inquiry(response.headers())
      );
      if too_large {
        assert_eq!(
          response.status(),
          StatusCode::PAYLOAD_TOO_LARGE
        );
        assert_eq!(row.code, Some(Code::LimitExceeded));
        assert_eq!(row.stage, Some(Stage::Body));
        assert_eq!(row.level, Level::Info);
        assert_eq!(row.outcome, Some(Outcome::Denied));
        assert!(
          !rows
            .iter()
            .any(|r| r.event == Event::UpstreamRequest)
        );
      } else {
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        assert_eq!(row.level, Level::Debug);
        assert_eq!(row.stage, Some(Stage::Headers));
        assert_eq!(row.outcome, Some(Outcome::Unknown));
        let send = event(rows, Event::UpstreamRequest);
        assert_eq!(send.operation, Some(expected));
        assert_eq!(send.trace_id, row.trace_id);
        assert_ne!(send.span_id, row.span_id);
      }
    }
  }
}

#[test]
fn resource_routes_require_one_member_and_an_exact_action() {
  use crate::operations::{proxy, upstream};
  for path in [
    "/api/v1/images//metadata",
    "/api/v1/images/a/delete/",
    "/api/v1/images/a/b/metadata",
    "/api/v1/workshops/a/tree/reorder/",
    "/api/v1/workshops/a/b/tree/move-page",
    "/api/v1/workshops//tree/move-entries",
    "/api/v1/documents//edit",
  ] {
    assert_eq!(proxy(&Method::POST, path), None);
    assert_eq!(upstream(&Method::POST, path), Operation::Api);
  }
  for method in [Method::GET, Method::HEAD] {
    for path in [
      "/api/v1/images",
      "/api/v1/images/a",
      "/api/v1/images/a/metadata",
    ] {
      assert_eq!(
        proxy(&method, path),
        Some(Operation::ImageFetch)
      );
    }
    assert_eq!(proxy(&method, "/api/v1/images/a/delete"), None);
  }
}

#[tokio::test]
async fn local_rejections_and_static_responses_do_not_send() {
  let (logger, sink) = capture();
  let State(mut up) =
    test_upstream("127.0.0.1:1".parse().unwrap());
  up.public_path = MOUNT.into();
  let app = app(up, logger);
  for (path, method, status, id) in [
    ("/assets/missing.js", Method::GET, 404, false),
    ("", Method::GET, 308, false),
    ("/api/v1/external/missing", Method::GET, 404, true),
    ("/api/v1/external/handles", Method::GET, 405, true),
    ("/api/v1/document-exports", Method::OPTIONS, 204, true),
    ("/api/v1/document-exports", Method::POST, 405, true),
    ("/api/v1/images", Method::POST, 413, true),
    ("/api/v1/mcp", Method::POST, 400, true),
  ] {
    let mut req = input(method, path, Body::empty());
    if path == "/api/v1/mcp" {
      req.headers_mut().insert(
        header::AUTHORIZATION,
        "Bearer sarc_mcp_test".parse().unwrap(),
      );
    }
    if status == 413 {
      req.headers_mut().insert(
        header::CONTENT_LENGTH,
        "99999999".parse().unwrap(),
      );
    }
    let reply = app.clone().oneshot(req).await.unwrap();
    assert_eq!(reply.status().as_u16(), status);
    assert_eq!(
      reply.headers().contains_key(REQUEST_HEADER),
      id
    );
    if id {
      let _ = inquiry(reply.headers());
    }
  }
  let rows = sink.rows();
  assert_eq!(
    rows
      .iter()
      .filter(|r| r.event == Event::HttpResponse)
      .count(),
    8
  );
  assert!(
    !rows.iter().any(|r| r.event == Event::UpstreamRequest)
  );
}

#[tokio::test]
async fn a_truncated_stream_or_a_dropped_body_has_one_terminal_result()
 {
  for dropped in [false, true] {
    let listener =
      TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let State(mut up) =
      test_upstream(listener.local_addr().unwrap());
    up.public_path = MOUNT.into();
    let peer = tokio::spawn(async move {
      let (mut socket, _) = listener.accept().await.unwrap();
      let mut request = [0; 2048];
      assert!(socket.read(&mut request).await.unwrap() > 0);
      socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1024\r\n\r\nPRIVATE_CANARY_k13").await.unwrap();
    });
    let (logger, sink) = capture();
    let reply = app(up, logger)
      .oneshot(input(
        Method::GET,
        "/api/v1/pages",
        Body::empty(),
      ))
      .await
      .unwrap();
    assert_eq!(reply.status(), StatusCode::OK);
    if dropped {
      drop(reply);
    } else {
      assert!(to_bytes(reply.into_body(), 2048).await.is_err());
    }
    peer.await.unwrap();
    let rows = sink.rows();
    let result = event(&rows, Event::UpstreamBody);
    assert_eq!(
      result.outcome,
      Some(if dropped {
        Outcome::Unknown
      } else {
        Outcome::Failure
      })
    );
    assert_eq!(
      event(&rows, Event::UpstreamRequest).outcome,
      Some(Outcome::Success)
    );
  }
}

#[tokio::test]
async fn external_json_and_image_have_distinct_children_and_one_public_result()
 {
  use axum::{Json, response::IntoResponse};
  use serde_json::json;
  let sent = Arc::new(Mutex::new(Vec::new()));
  let copy = sent.clone();
  let routes = Router::new().fallback(move |req: Request| {
    let copy = copy.clone();
    async move {
      let headers = req.headers();
      copy.lock().unwrap().push((headers[TRACE_HEADER].clone(), headers[PARENT_HEADER].clone()));
      if req.uri().path().ends_with("/principal") {
        return Json(json!({"user_key": OWNER, "grant_id": PRIVATE, "read":true, "write":false,"images":true})).into_response();
      }
      ([(header::CONTENT_TYPE, "image/png")], b"png").into_response()
    }
  });
  let up = authority(routes).await;
  let handle = crate::external::test_handle(&up, OWNER).await;
  let (logger, sink) = capture();
  let app = app(up, logger);
  let path = format!(
    "/api/v1/external/documents/{handle}/images/AAAAAAAAAAE?revision=0&variant=vision"
  );
  let reply = app
    .oneshot(input(Method::GET, &path, Body::empty()))
    .await
    .unwrap();
  assert_eq!(reply.status(), StatusCode::OK);
  let inquiry = inquiry(reply.headers()).to_owned();
  assert!(
    to_bytes(reply.into_body(), 100).await.unwrap() == "png"
  );
  let rows = sink.rows();
  let public = event(&rows, Event::HttpResponse);
  let requests: Vec<_> = rows
    .iter()
    .filter(|r| r.event == Event::UpstreamRequest)
    .collect();
  assert_eq!(requests.len(), 2);
  assert_eq!(
    requests[0].operation,
    Some(Operation::ExternalJson)
  );
  assert_eq!(
    requests[1].operation,
    Some(Operation::ExternalImage)
  );
  assert!(requests[0].span_id != requests[1].span_id);
  let sent = sent.lock().unwrap();
  assert_eq!(sent.len(), 2);
  for (request, (trace, span)) in
    requests.iter().zip(sent.iter())
  {
    assert!(
      trace == &inquiry && span == request.span_id.as_str()
    );
    assert_eq!(request.parent_span_id, Some(public.span_id));
    assert_eq!(
      rows
        .iter()
        .filter(|r| r.event == Event::UpstreamBody
          && r.span_id == request.span_id)
        .count(),
      1
    );
  }
  assert_eq!(
    rows
      .iter()
      .filter(|r| r.operation == Some(Operation::ImageFetch))
      .count(),
    1
  );
}

async fn read_only_mcp() -> (Router, Arc<Capture>) {
  use axum::{Json, response::IntoResponse};
  let routes = Router::new().fallback(|req: Request| async move {
    if req.uri().path().ends_with("/principal") {
      return Json(serde_json::json!({"user_key":OWNER,"grant_id":PRIVATE,"read":true,"write":false,"public_origin":"https://example.test"})).into_response();
    }
    (StatusCode::OK, PRIVATE).into_response()
  });
  let (logger, sink) = capture();
  (app(authority(routes).await, logger), sink)
}

fn mcp_request(params: serde_json::Value) -> Request {
  let mut req = input(
    Method::POST,
    "/api/v1/mcp",
    Body::from(
      serde_json::json!({
        "jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": params,
      })
      .to_string(),
    ),
  );
  req
    .headers_mut()
    .insert(header::HOST, "example.test".parse().unwrap());
  req.headers_mut().insert(
    header::ACCEPT,
    "application/json, text/event-stream".parse().unwrap(),
  );
  req
}

#[tokio::test]
async fn legacy_and_current_mcp_have_distinct_observation_boundaries()
 {
  let (app, sink) = read_only_mcp().await;
  for legacy in [true, false] {
    let mut req = mcp_request(serde_json::json!({}));
    if legacy {
      req.headers_mut().insert(
        header::AUTHORIZATION,
        "Bearer sarc_mcp_test".parse().unwrap(),
      );
    }
    let reply = app.clone().oneshot(req).await.unwrap();
    assert_eq!(reply.status(), StatusCode::OK);
    let trace = inquiry(reply.headers()).to_owned();
    let bytes =
      to_bytes(reply.into_body(), 4096).await.unwrap();
    if !legacy {
      assert!(
        serde_json::from_slice::<serde_json::Value>(&bytes)
          .unwrap()
          .get("error")
          .is_some()
      );
    }
    let rows: Vec<_> = sink
      .rows()
      .into_iter()
      .filter(|r| r.trace_id.as_str() == trace)
      .collect();
    let send = event(&rows, Event::UpstreamRequest);
    assert_eq!(
      send.operation,
      Some(if legacy {
        Operation::McpCall
      } else {
        Operation::ExternalJson
      })
    );
    let op = event(&rows, Event::ResourceOperation);
    assert_eq!(op.operation, Some(Operation::McpCall));
    assert_eq!(
      op.outcome,
      Some(if legacy {
        Outcome::Unknown
      } else {
        Outcome::Denied
      })
    );
  }
}

#[tokio::test]
async fn mcp_tool_denial_is_distinct_from_authentication() {
  use serde_json::json;
  let (app, sink) = read_only_mcp().await;
  for params in [
    json!({"name":"manage_session","arguments":{"action":"create"}}),
    json!({"name":"get_documents","arguments":{"handles":[PRIVATE]}}),
    json!({"name":"asset_get","arguments":{"uri":"sousarc://documents/AAAAAAAAAAA/revisions/0/images/AAAAAAAAAAE/vision"}}),
  ] {
    let asset = params["name"] == "asset_get";
    let reply =
      app.clone().oneshot(mcp_request(params)).await.unwrap();
    assert_eq!(reply.status(), StatusCode::OK);
    let trace = inquiry(reply.headers()).to_owned();
    let body = to_bytes(reply.into_body(), 4096).await.unwrap();
    let rpc: serde_json::Value =
      serde_json::from_slice(&body).unwrap();
    if asset {
      assert_eq!(rpc["error"]["code"], -32602);
    } else {
      assert_eq!(rpc["result"]["isError"], true);
    }
    let checks: Vec<_> = sink
      .rows()
      .into_iter()
      .filter(|r| {
        r.trace_id.as_str() == trace && r.category.is_audit()
      })
      .collect();
    assert_eq!(checks.len(), 2);
    assert!(
      checks
        .iter()
        .all(|r| r.operation == Some(Operation::AccessCheck))
    );
    assert!(
      checks.iter().any(|r| r.stage == Some(Stage::Verify)
        && r.outcome == Some(Outcome::Success)
        && r.code.is_none())
    );
    assert!(
      checks.iter().any(|r| r.stage == Some(Stage::Dispatch)
        && r.outcome == Some(Outcome::Denied)
        && r.code == Some(Code::AuthRejected))
    );
  }
}

#[tokio::test]
async fn cache_revalidation_has_a_separate_send_and_fallback() {
  let listener =
    TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
  let State(mut up) =
    test_upstream(listener.local_addr().unwrap());
  up.public_path = MOUNT.into();
  let initial = r#"{"revision":"1","documents":[]}"#;
  let updated = r#"{"revision":"2","documents":[]}"#;
  let peer = tokio::spawn(async move {
    // Close each connection so only the final probe has a short body.
    for (body, truncated) in [
      (initial, false),
      (r#"{"revision":"1"}"#, false),
      (r#"{"revision":"2"}"#, false),
      (updated, false),
      (PRIVATE, false),
      (updated, false),
      (PRIVATE, true),
      (updated, false),
    ] {
      let (mut socket, _) = listener.accept().await.unwrap();
      let mut request = [0; 2048];
      assert!(socket.read(&mut request).await.unwrap() > 0);
      let size = body.len() + usize::from(truncated);
      let response = format!(
        "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {size}\r\n\r\n{body}"
      );
      socket.write_all(response.as_bytes()).await.unwrap();
    }
  });
  let (logger, sink) = capture();
  let app = app(up, logger);
  let path = "/api/v1/search/books/018eeff1-39c3-7001-aaf2-03cd27945b02/snapshot";
  for (stage, snapshot) in [
    (None, initial),
    (Some(Stage::Reused), initial),
    (Some(Stage::Verify), updated),
    (Some(Stage::Decode), updated),
    (Some(Stage::Read), updated),
  ] {
    let reply = app
      .clone()
      .oneshot(input(Method::GET, path, Body::empty()))
      .await
      .unwrap();
    assert_eq!(reply.status(), StatusCode::OK);
    let trace = inquiry(reply.headers()).to_owned();
    assert_eq!(
      to_bytes(reply.into_body(), 100).await.unwrap(),
      snapshot
    );
    let rows: Vec<_> = sink
      .rows()
      .into_iter()
      .filter(|r| r.trace_id.as_str() == trace)
      .collect();
    let sends: Vec<_> = rows
      .iter()
      .filter(|r| r.event == Event::UpstreamRequest)
      .collect();
    let mut cache = rows.iter().filter(|r| {
      r.event == Event::ResourceOperation
        && r.operation == Some(Operation::SearchSnapshot)
        && r.stage != Some(Stage::Headers)
    });
    let Some(stage) = stage else {
      assert_eq!(sends.len(), 1);
      assert_eq!(
        sends[0].operation,
        Some(Operation::SearchSnapshot)
      );
      assert!(cache.next().is_none());
      continue;
    };
    assert_eq!(
      sends[0].operation,
      Some(Operation::SearchAuthorize)
    );
    if stage == Stage::Reused {
      assert_eq!(sends.len(), 1);
    } else {
      assert_eq!(sends.len(), 2);
      assert_eq!(
        sends[1].operation,
        Some(Operation::SearchSnapshot)
      );
      assert_ne!(sends[0].span_id, sends[1].span_id);
    }
    let row = cache.next().unwrap();
    assert!(cache.next().is_none());
    assert_eq!(row.stage, Some(stage));
    if matches!(stage, Stage::Read | Stage::Decode) {
      assert_eq!(row.level, Level::Warn);
      assert_eq!(row.outcome, Some(Outcome::Failure));
      assert_eq!(row.code, Some(Code::CacheInvalid));
    } else {
      assert_eq!(row.level, Level::Debug);
      assert_eq!(row.outcome, Some(Outcome::Success));
      assert_eq!(row.code, None);
    }
  }
  peer.await.unwrap();
}

#[tokio::test]
async fn concurrent_requests_keep_their_own_headers_and_normal_reads_below_info()
 {
  let routes =
    Router::new().fallback(|req: Request| async move {
      let headers = req.headers();
      format!(
        "{}:{}",
        headers[TRACE_HEADER].to_str().unwrap(),
        headers[PARENT_HEADER].to_str().unwrap()
      )
    });
  let (logger, sink) = capture();
  let app = app(authority(routes).await, logger);
  let mut jobs = tokio::task::JoinSet::new();
  for _ in 0..512 {
    let app = app.clone();
    jobs.spawn(async move {
      let response = app
        .oneshot(input(
          Method::GET,
          "/api/v1/auth/options",
          Body::empty(),
        ))
        .await
        .unwrap();
      assert_eq!(response.status(), StatusCode::OK);
      let trace = inquiry(response.headers()).to_owned();
      let bytes =
        to_bytes(response.into_body(), 100).await.unwrap();
      assert!(bytes.starts_with(trace.as_bytes()));
      (trace, bytes)
    });
  }
  let mut seen = HashSet::new();
  let mut replies = std::collections::HashMap::new();
  while let Some(result) = jobs.join_next().await {
    let (trace, body) = result.unwrap();
    assert!(seen.insert(trace.clone()));
    replies.insert(trace, body);
  }
  assert_eq!(seen.len(), 512);
  let rows = sink.rows();
  assert!(rows.iter().all(|r| r.level >= Level::Debug));
  let sends = rows
    .iter()
    .filter(|r| r.event == Event::UpstreamRequest);
  for send in sends {
    let body = replies.remove(send.trace_id.as_str()).unwrap();
    assert!(body.ends_with(send.span_id.as_str().as_bytes()));
  }
  assert!(replies.is_empty());
}

#[tokio::test]
async fn denied_permission_ends_locally_before_the_write() {
  use axum::Json;
  let routes = Router::new().fallback(|req: Request| async move {
    assert!(req.uri().path().ends_with("/principal"));
    Json(serde_json::json!({"user_key":OWNER,"grant_id":PRIVATE,"read":true,"write":false}))
  });
  let (logger, sink) = capture();
  let app = app(authority(routes).await, logger);
  let reply = app
    .oneshot(input(
      Method::POST,
      "/api/v1/external/pages",
      Body::from(PRIVATE),
    ))
    .await
    .unwrap();
  assert_eq!(reply.status(), StatusCode::FORBIDDEN);
  let _ = inquiry(reply.headers());
  let rows = sink.rows();
  let access = event(&rows, Event::SecurityOperation);
  assert_eq!(access.operation, Some(Operation::AccessCheck));
  assert_eq!(access.outcome, Some(Outcome::Denied));
  assert_eq!(
    event(&rows, Event::UpstreamRequest).operation,
    Some(Operation::ExternalJson)
  );
  assert!(
    rows
      .iter()
      .all(|r| r.operation != Some(Operation::DocumentCreate))
  );
}

#[tokio::test]
async fn signed_out_probe_is_not_a_denied_protected_operation()
{
  const ME: &str = "/api/v1/auth/me";
  let unauthorized = StatusCode::UNAUTHORIZED;
  for (method, path, status, access_denied) in [
    (Method::GET, ME, unauthorized, false),
    (Method::HEAD, ME, unauthorized, false),
    (Method::GET, ME, StatusCode::FORBIDDEN, true),
    (Method::POST, ME, unauthorized, true),
    (Method::GET, "/api/v1/auth/me/other", unauthorized, true),
    (Method::GET, "/api/v1/pages", unauthorized, true),
  ] {
    let routes = Router::new()
      .fallback(move || async move { (status, PRIVATE) });
    let (logger, sink) = capture();
    let reply = app(authority(routes).await, logger)
      .oneshot(input(method, path, Body::empty()))
      .await
      .unwrap();
    assert_eq!(reply.status(), status);
    let _ = to_bytes(reply.into_body(), 1024).await.unwrap();
    let rows = sink.rows();
    let public = event(&rows, Event::HttpResponse);
    assert_eq!(public.status, Some(status.as_u16()));
    assert_eq!(public.level, Level::Info);
    let send = event(&rows, Event::UpstreamRequest);
    assert_eq!(send.status, public.status);
    assert_eq!(send.trace_id, public.trace_id);
    if access_denied {
      let access = event(&rows, Event::SecurityOperation);
      assert_eq!(
        access.operation,
        Some(Operation::AccessCheck)
      );
      assert_eq!(access.outcome, Some(Outcome::Denied));
      assert_eq!(access.code, Some(Code::AuthRejected));
    } else {
      assert_eq!(send.operation, Some(Operation::AuthMe));
      assert!(rows.iter().all(|r| !r.category.is_audit()));
    }
  }
}

#[tokio::test]
async fn local_authorization_failures_keep_an_independent_inquiry_and_audit()
 {
  let State(mut up) =
    test_upstream("127.0.0.1:0".parse().unwrap());
  up.public_path = MOUNT.into();
  let (logger, sink) = capture();
  let service = app(up, logger);
  let send = |accept, oversized| {
    let body = if oversized {
      Body::from(vec![0; crate::SMALL_REQUEST_LIMIT + 1])
    } else {
      Body::empty()
    };
    let mut req = input(
      Method::POST,
      &format!("/oauth/authorize?state={PRIVATE}"),
      body,
    );
    req.headers_mut().insert(header::ACCEPT, accept);
    service.clone().oneshot(req)
  };
  let (first, second, machine) = tokio::join!(
    send("text/html".parse().unwrap(), true),
    send("text/html".parse().unwrap(), false),
    send("application/json".parse().unwrap(), true),
  );
  let mut ids = HashSet::new();
  for (reply, status, html) in [
    (first, 413, true),
    (second, 502, true),
    (machine, 413, false),
  ] {
    let reply = reply.unwrap();
    assert_eq!(reply.status(), status);
    let id = inquiry(reply.headers()).to_owned();
    assert_ne!(id, FORGED);
    assert!(ids.insert(id.clone()));
    let bytes =
      to_bytes(reply.into_body(), 32 * 1024).await.unwrap();
    let text = std::str::from_utf8(&bytes).unwrap();
    assert_eq!(text.contains(&id), html);
    assert!(!text.contains(PRIVATE) && !text.contains(FORGED));
    let rows = sink.rows();
    let events: Vec<_> = rows
      .iter()
      .filter(|r| {
        r.trace_id.as_str() == id
          && r.operation == Some(Operation::OauthConsent)
      })
      .collect();
    assert_eq!(events.len(), 1);
    if status == 413 {
      assert_eq!(events[0].stage, Some(Stage::Body));
      assert_eq!(events[0].code, Some(Code::LimitExceeded));
      assert_eq!(events[0].outcome, Some(Outcome::Denied));
    } else {
      assert_eq!(events[0].outcome, Some(Outcome::Unknown));
    }
  }
}
