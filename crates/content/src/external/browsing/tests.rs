use super::*;
use axum::{Json, body::Body, extract::State};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const CODE: &str = "reader-._~:QkM";
const KEY: &str = "0193dea2-2bf5-7404-bc1e-d95f336cf09d";
const OWNER: &str = "0193dea2-2bf5-7404-bc1e-d95f336cf09e";

#[test]
fn request_parsing_preserves_fields_and_rejects_ambiguous_inputs()
 {
  for code in ["a:YQ", CODE] {
    assert_eq!(
      session_path(code).ok(),
      Some(format!("/sessions/{code}"))
    );
  }
  for code in [
    "",
    ":",
    ":a",
    "a:",
    "a:b:c",
    "a:b",
    "a b:c",
    "a:%2f",
    "../else:x",
    "a:x?y",
    "a:x#y",
  ] {
    assert!(session_path(code).is_err(), "{code}");
  }
  for input in [
    r#"{"query":"first","query":"second"}"#,
    r#"{"scope":"subtree","scope":"global"}"#,
    r#"{"query":"found","root":"foreign"}"#,
    r#"{"scope":" document"}"#,
    r#"{"scope":null}"#,
    "[]",
    "null",
  ] {
    assert!(
      object::<ScopedRequest>(input.as_bytes()).is_err(),
      "{input}"
    );
  }
  let parsed = object::<ScopedRequest>(br#"{"condition":{"term":"book"},"limit":7,"scope":"document"}"#).ok().unwrap();
  assert!(matches!(parsed.scope, BrowseScope::Document));
  assert!(parsed.search.condition.is_some());
  assert_eq!(parsed.search.limit, Some(7));
  assert!(matches!(
    object::<ScopedRequest>(b"{}").ok().unwrap().scope,
    BrowseScope::Subtree
  ));
  for query in [
    "a",
    "a=",
    "a=x&",
    "a=1&%61=2",
    "a=%",
    "a=%2G",
    "a=%ff",
    "a=x%00",
    "=x",
  ] {
    assert!(
      validate_query(&format!("/?{query}").parse().unwrap())
        .is_err(),
      "{query}"
    );
  }
  assert!(
    validate_query(
      &"/?heading=+Read+this+&cursor=a%26b".parse().unwrap()
    )
    .is_ok()
  );
}

#[derive(Default)]
struct Authority {
  current: bool,
  stale: bool,
  calls: Vec<(Method, String, Value)>,
}

type Shared = Arc<Mutex<Authority>>;

async fn authority(
  State(state): State<Shared>,
  req: Request,
) -> Response {
  let method = req.method().clone();
  let pat = req
    .headers()
    .get(header::AUTHORIZATION)
    .unwrap()
    .clone();
  let uri = req.uri().clone();
  let path = uri
    .path()
    .strip_prefix("/internal/external/rest/")
    .or_else(|| {
      uri.path().strip_prefix("/internal/external/mcp/")
    })
    .unwrap();
  let body =
    to_bytes(req.into_body(), SMALL * 2).await.unwrap();
  let body: Value = if body.is_empty() {
    Value::Null
  } else {
    serde_json::from_slice(&body).unwrap()
  };
  if path == "principal" {
    return Json(json!({"grant_id":"grant","user_key":OWNER,"public_origin":"https://test.local","read":true,"write":false,"sessions": pat != "Bearer disabled"})).into_response();
  }
  let mut state = state.lock().unwrap();
  state.calls.push((
    method.clone(),
    uri.path_and_query().unwrap().to_string(),
    body.clone(),
  ));
  if pat != "Bearer enabled" {
    return (
      StatusCode::NOT_FOUND,
      Json(json!({"error":"not_found"})),
    )
      .into_response();
  }
  const ROOT: &str = "AAAAAAAAAAA";
  let heading = sousarc_ssdf::external::heading_id(
    KEY.parse().unwrap(),
    ROOT,
  )
  .unwrap();
  let position = json!({"heading_id":heading,"key":KEY,"kind":"page","title":"Visible","handle":"internal-handle","snippet":{"type":"body_lead","text":"Intro"}});
  let session = json!({
    "session_code":CODE,"revision":4,"idle_seconds":60,"expires_at":600,"current":state.current.then_some(position),
    "can_back":false,"can_forward":false,"internal_history":["secret"],
  });
  if path == "sessions" && method == Method::GET {
    return Json(json!({"sessions":[session]})).into_response();
  }
  if path.ends_with("/touch") {
    assert_eq!(body, json!({"base_revision":4}));
    if state.stale {
      return (
        StatusCode::CONFLICT,
        Json(json!({"error":"revision_conflict"})),
      )
        .into_response();
    }
    return StatusCode::NO_CONTENT.into_response();
  }
  if method == Method::DELETE {
    return StatusCode::NO_CONTENT.into_response();
  }
  if path.starts_with("sessions") {
    return Json(session).into_response();
  }
  if path.ends_with("/summary") {
    assert_eq!(uri.query(), Some("include=snippet"));
    return Json(json!({"key":KEY,"revision":"r","kind":"page","title":"Visible","snippet":{"type":"body_lead","text":"Intro"}})).into_response();
  }
  if path == format!("documents/{KEY}/version") {
    return Json(
      json!({"key":KEY,"revision":"r","version":"v"}),
    )
    .into_response();
  }
  if path == format!("documents/{KEY}/snapshot") {
    return Json(json!({
      "key":KEY,"revision":"r","version":"v",
      "metadata":{"entry":{"key":KEY,"kind":"page","title":"Visible"},"breadcrumbs":[],"tags":[]},
      "body":{"schema_version":9,"doc-root":{"type":"section","anchor":ROOT,"heading":{"level":1,"title":"Focused section"},
        "children":[{"type":"paragraph","key":"AAAAAAAAAAE","children":[]}]}}
    })).into_response();
  }
  if path == format!("documents/{KEY}/relations") {
    return Json(json!({"items":[]})).into_response();
  }
  if path == "search" {
    assert_eq!(method, Method::QUERY);
    assert!(body.get("scope").is_none());
    if body["query"] == "invalid" {
      return (
        StatusCode::BAD_REQUEST,
        Json(json!({"error":"invalid_request"})),
      )
        .into_response();
    }
    let snippet = if body["query"] == "large" {
      "x".repeat(LIMIT / 2 + 1)
    } else {
      "Intro".to_owned()
    };
    return Json(json!({"hits":[],"node_hits":[{"document_key":KEY,"node_handle":"AAAAAAAAAAE","snippet":snippet,"field":"body","score":0.5}],"incomplete":false})).into_response();
  }
  StatusCode::NOT_FOUND.into_response()
}

struct Fixture {
  state: Shared,
  app: Router,
  server: tokio::task::JoinHandle<()>,
}

impl Drop for Fixture {
  fn drop(&mut self) {
    self.server.abort();
  }
}

impl Fixture {
  async fn start() -> Self {
    let state = Shared::default();
    let listener =
      tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let up = Upstream {
      public_path: Default::default(),
      origin: format!(
        "http://{}",
        listener.local_addr().unwrap()
      ),
      client: reqwest::Client::builder()
        .no_proxy()
        .build()
        .unwrap(),
      document_limit: SMALL,
      image_request_limit: SMALL,
      max_relation_hops:
        sousarc_model::external::default_max_relation_hops(),
      handles: super::super::HandleStore::temporary(),
      snapshots: Default::default(),
      dictionary: None,
    };
    let upstream = Router::new()
      .fallback(authority)
      .with_state(state.clone());
    let server = tokio::spawn(async move {
      axum::serve(listener, upstream).await.unwrap()
    });
    Self {
      state,
      app: super::super::routes()
        .route("/mcp", axum::routing::post(crate::mcp::rpc))
        .with_state(up),
      server,
    }
  }
  async fn send(
    &self,
    method: Method,
    path: &str,
    body: Value,
    token: &str,
  ) -> (StatusCode, Value) {
    let req = Request::builder()
      .uri(path.replace("{code}", CODE))
      .method(method)
      .header(header::AUTHORIZATION, format!("Bearer {token}"))
      .header(header::CONTENT_TYPE, JSON)
      .header(header::HOST, "test.local")
      .body(if body.is_null() {
        Body::empty()
      } else {
        Body::from(body.to_string())
      })
      .unwrap();
    let response = self.app.clone().oneshot(req).await.unwrap();
    let status = response.status();
    let bytes =
      to_bytes(response.into_body(), SMALL).await.unwrap();
    (
      status,
      if bytes.is_empty() {
        Value::Null
      } else {
        serde_json::from_slice(&bytes).unwrap()
      },
    )
  }
  fn touches(&self) -> usize {
    self
      .state
      .lock()
      .unwrap()
      .calls
      .iter()
      .filter(|(_, p, _)| p.ends_with("/touch"))
      .count()
  }
}

#[tokio::test]
async fn management_and_cursor_bind_to_the_grant_and_translate_document_handles()
 {
  let f = Fixture::start().await;
  const S: &str = "/sessions/{code}";
  const C: &str = "/sessions/{code}/cursor";
  let empty = f
    .send(Method::POST, "/sessions", Value::Null, "enabled")
    .await;
  assert_eq!(empty.0, StatusCode::OK);
  assert!(empty.1["current"].is_null());
  f.state.lock().unwrap().current = true;
  let list = f
    .send(Method::GET, "/sessions", Value::Null, "enabled")
    .await;
  let session = &list.1["sessions"][0];
  let handle = session["current"]["handle"].as_str().unwrap();
  assert_eq!(handle.len(), 11);
  assert_eq!(session["current"]["key"], KEY);
  assert!(session.get("internal_history").is_none());
  let status =
    f.send(Method::GET, S, Value::Null, "enabled").await;
  assert_eq!(&status.1, session);
  let open =
    json!({"action":"open","handle":handle,"base_revision":4});
  assert_eq!(
    f.send(Method::PATCH, C, open.clone(), "enabled")
      .await
      .0,
    StatusCode::OK
  );
  assert_eq!(
    f.state.lock().unwrap().calls.last().unwrap().2,
    json!({"action":"open","base_revision":4,"key":KEY})
  );
  for token in ["foreign", "disabled"] {
    let status = if token == "foreign" {
      StatusCode::NOT_FOUND
    } else {
      StatusCode::FORBIDDEN
    };
    let before = f.state.lock().unwrap().calls.len();
    assert_eq!(
      f.send(Method::PATCH, C, open.clone(), token).await.0,
      status
    );
    if token == "disabled" {
      assert_eq!(f.state.lock().unwrap().calls.len(), before);
    }
  }
  assert_eq!(f.send(Method::PATCH,C,json!({"action":"back","handle":handle,"base_revision":4}),"enabled").await.0,StatusCode::BAD_REQUEST);
  assert_eq!(
    f.send(Method::DELETE, S, Value::Null, "enabled").await,
    (StatusCode::NO_CONTENT, Value::Null)
  );
  assert_eq!(f.touches(), 0);
}

#[tokio::test]
async fn scoped_search_and_current_read_commit_the_prepared_revision_only_on_success()
 {
  let f = Fixture::start().await;
  const SEARCH: &str = "/sessions/{code}/search";
  const CURRENT: &str = "/sessions/{code}/current";
  assert_eq!(
    f.send(
      Method::QUERY,
      SEARCH,
      json!({"query":"found"}),
      "enabled"
    )
    .await
    .0,
    StatusCode::CONFLICT
  );
  assert_eq!(
    f.send(Method::GET, CURRENT, Value::Null, "enabled")
      .await
      .0,
    StatusCode::CONFLICT
  );
  assert_eq!(f.touches(), 0);
  let global = f
    .send(
      Method::QUERY,
      SEARCH,
      json!({"query":"found","scope":"global"}),
      "enabled",
    )
    .await;
  assert_eq!(global.0, StatusCode::OK);
  let handle = &global.1["node_hits"][0]["document_handle"];
  assert!(handle.is_string());
  f.state.lock().unwrap().current = true;
  for (body, scope) in [
    (json!({"query":"found"}), "subtree"),
    (json!({"query":"found","scope":"document"}), "document"),
  ] {
    let reply =
      f.send(Method::QUERY, SEARCH, body, "enabled").await;
    assert_eq!(reply, global);
    let state = f.state.lock().unwrap();
    let tail = &state.calls[state.calls.len() - 3..];
    assert!(tail[0].1.ends_with("/position"));
    assert!(
      tail[1].1.ends_with(&format!(
        "/search?scope={scope}&root={KEY}"
      ))
    );
    assert!(tail[2].1.ends_with("/touch"));
  }
  let current = f
    .send(Method::GET, CURRENT, Value::Null, "enabled")
    .await;
  assert_eq!(current.0, StatusCode::OK);
  assert_eq!(&current.1["handle"], handle);
  assert_eq!(current.1["document"]["snippet"]["text"], "Intro");
  assert_eq!(f.touches(), 4);
  assert_eq!(
    f.send(
      Method::QUERY,
      SEARCH,
      json!({"query":"invalid"}),
      "enabled"
    )
    .await
    .0,
    StatusCode::BAD_REQUEST
  );
  assert_eq!(f.touches(), 4);
  f.state.lock().unwrap().stale = true;
  let stale = f
    .send(Method::GET, CURRENT, Value::Null, "enabled")
    .await;
  assert_eq!(
    stale,
    (
      StatusCode::CONFLICT,
      json!({"error":"revision_conflict"})
    )
  );
}

#[tokio::test]
async fn aliases_read_the_focused_document_and_reject_malformed_selectors_before_renewing()
 {
  let f = Fixture::start().await;
  f.state.lock().unwrap().current = true;
  let read = |suffix: &str| {
    let path = format!("/sessions/{{code}}/current/{suffix}");
    let fixture = &f;
    async move {
      fixture
        .send(Method::GET, &path, Value::Null, "enabled")
        .await
    }
  };
  let section = read("section").await;
  assert_eq!(section.0, StatusCode::OK, "{:?}", section.1);
  assert_eq!(section.1["heading"]["title"], "Focused section");
  let index = read("index").await;
  assert_eq!(index.1["items"][0]["node_handle"], "AAAAAAAAAAA");
  let node = read("nodes/AAAAAAAAAAE").await;
  assert_eq!(node.1["type"], "paragraph");
  for suffix in [
    "nodes",
    "relations?relation=siblings",
    "export?format=json",
  ] {
    assert_eq!(
      read(suffix).await.0,
      StatusCode::OK,
      "{suffix}"
    );
  }
  let touches = f.touches();
  for suffix in [
    "nodes/AAAAAAAAAAE?extra=true",
    "index?levels=1&levels=2",
    "section?heading=+",
    "section?heading=%ff",
  ] {
    assert_eq!(
      read(suffix).await.0,
      StatusCode::BAD_REQUEST,
      "{suffix}"
    );
  }
  assert_eq!(
    f.send(
      Method::DELETE,
      "/sessions/{code}",
      json!({"base_revision":0}),
      "enabled"
    )
    .await
    .0,
    StatusCode::BAD_REQUEST
  );
  assert_eq!(f.touches(), touches);
}

#[tokio::test]
async fn mcp_renews_the_session_after_its_selected_format_fits()
{
  let f = Fixture::start().await;
  let query = |term: &str| {
    json!({
      "jsonrpc": "2.0", "id": 1, "method":"tools/call",
      "params": {"name":"search","arguments":{
        "session_code":CODE, "scope":"global", "format":"json", "query":term
      }}
    })
  };
  let (status, large) = f
    .send(Method::POST, "/mcp", query("large"), "enabled")
    .await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(large["result"]["isError"], true);
  assert_eq!(f.touches(), 0);
  let (_, small) = f
    .send(Method::POST, "/mcp", query("found"), "enabled")
    .await;
  assert_eq!(
    small["result"]["structuredContent"]["node_hits"][0]["document_key"],
    KEY
  );
  assert_eq!(f.touches(), 1);
}
