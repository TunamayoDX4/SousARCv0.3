use super::*;
use axum::{Extension, extract::Path, routing::get};
use sousarc_auth::AuthConfig;
use sousarc_store::{Batch, SharedStore};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::{
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
  },
  time::{SystemTime, UNIX_EPOCH},
};

const ORIGIN: &str = "https://localhost:8443";
const COOKIE: &str = "__Host-sousarc-session";
const ALICE_TOKEN: &str =
  "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
const ALICE_HASH: &str =
  "DwBzhbb51LfusnSGBa_hqYSgo7-j8BTQnip4TOnlzRo";
const BOB_TOKEN: &str =
  "AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE";
const BOB_HASH: &str =
  "VtX6czP210fbQsI5QH5dpMMvTHnzXQkrE0_TWkAtnFw";
const BOOK: Uuid =
  uuid::uuid!("01a1cdde-1b0b-7a36-8d65-29143df2e2f1");
const OTHER_BOOK: Uuid =
  uuid::uuid!("32de82c9-e51c-4a4b-82fa-7dd3481118ad");

struct Fixture {
  store: SharedStore,
  alice: User,
  auth: Auth,
  logger: sousarc_logging::Logger,
  audit: sousarc_logging::audit::AuditHandle,
  capture: Arc<crate::test_support::Capture>,
  _data: tempfile::TempDir,
}

impl Fixture {
  async fn new() -> Self {
    let dir = tempfile::tempdir().unwrap();
    let store =
      sousarc_fjall::open(&dir.path().join("db")).unwrap();
    Self::with_store(store, dir).await
  }

  async fn with_store(
    store: SharedStore,
    dir: tempfile::TempDir,
  ) -> Self {
    let config: AuthConfig = serde_json::from_value(json!({
      "public_origin": ORIGIN, "rp_id": "localhost"
    }))
    .unwrap();
    let (logger, audit, capture) =
      crate::test_support::audit(&store, dir.path()).await;
    let auth = Auth::from_prepared_authority_observed(
      store.clone(),
      config.prepare().unwrap(),
      "host/listener-A",
      logger.clone(),
      audit.clone(),
    )
    .await
    .unwrap();
    let alice = User {
      id: "alice".into(),
      key: Uuid::now_v7().to_string(),
      display_name: "Alice".into(),
    };
    let bob = User {
      id: "bob".into(),
      key: Uuid::now_v7().to_string(),
      display_name: "Bob".into(),
    };
    let expiry = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .unwrap()
      .as_secs()
      + 3_600;
    let mut batch = Batch::default();
    for (user, hash) in [(&alice, ALICE_HASH), (&bob, BOB_HASH)]
    {
      batch.writes.extend([
        (format!("auth/account/{}", user.id), Some(json!({
          "user": user, "email": null, "generation": 0, "credentials": [], "recovery": []
        }).to_string().into_bytes())),
        (format!("auth/session/{hash}"), Some(json!({
          "id": user.id, "generation": 0, "expires": expiry
        }).to_string().into_bytes())),
      ]);
    }
    assert!(store.commit(batch).await.unwrap());
    Self {
      store,
      alice,
      auth,
      logger,
      audit,
      capture,
      _data: dir,
    }
  }

  fn app(&self, read: Router) -> Router {
    let app = Router::new()
      .nest("/api/v1/auth", self.auth.router())
      .nest("/api/v1", router(self.auth.clone(), read));
    sousarc_transport::observation::wrap(
      app,
      self.logger.clone(),
      "",
    )
  }
}

fn stub(visible: Arc<AtomicBool>) -> Router {
  Router::new()
    .route(
      "/search/books/{book}/revision",
      get(
        move |Extension(user): Extension<User>,
              Path(book): Path<Uuid>| {
          let visible = visible.clone();
          async move {
            if user.id == "alice"
              && (book == BOOK || book == OTHER_BOOK)
              && visible.load(Ordering::Relaxed)
            {
              (
                StatusCode::OK,
                Json(json!({"revision": "visible"})),
              )
            } else {
              (StatusCode::NOT_FOUND, Json(json!({})))
            }
          }
        },
      ),
    )
    .route(
      "/search",
      sousarc_transport::query::json_query(async |
        Extension(user): Extension<User>,
        Extension(access): Extension<ExternalAccess>,
        Json(input): Json<Value>
      | {
        assert_eq!(access.user, user);
        assert!(access.read && !access.checks.is_empty());
        let target = access.target.unwrap();
        assert_eq!(target.kind, sousarc_model::external::TargetKind::Book);
        assert_eq!(target.key, input["book"]);
        Json(json!({"hits": [{"user": user.id, "input": input}], "incomplete": false}))
      }),
    )
}

fn post_json(path: &str) -> axum::http::request::Builder {
  Request::post(path)
    .header(header::CONTENT_TYPE, "application/json")
}

fn browser(
  request: axum::http::request::Builder,
  cookie: &str,
) -> axum::http::request::Builder {
  request
    .header(header::ORIGIN, ORIGIN)
    .header("x-sousarc-csrf", "1")
    .header(header::COOKIE, format!("{COOKIE}={cookie}"))
}

fn mcp_post(token: &str) -> axum::http::request::Builder {
  post_json("/api/v1/mcp")
    .header(header::HOST, "localhost:8443")
    .header(
      header::ACCEPT,
      "application/json, text/event-stream",
    )
    .header(header::AUTHORIZATION, format!("Bearer {token}"))
}

async fn send(
  app: &Router,
  request: axum::http::request::Builder,
  body: impl Into<Body>,
) -> Response {
  app
    .clone()
    .oneshot(request.body(body.into()).unwrap())
    .await
    .unwrap()
}

async fn body(response: Response) -> Value {
  let bytes =
    to_bytes(response.into_body(), MAX_SEARCH_RESPONSE_BYTES)
      .await
      .unwrap();
  serde_json::from_slice(&bytes).unwrap()
}

async fn issue_grant(app: &Router) -> String {
  issue_grant_with_cookie(app, ALICE_TOKEN).await
}

async fn issue_grant_with_cookie(
  app: &Router,
  session: &str,
) -> String {
  let result = send(
    app,
    browser(post_json("/api/v1/search/delegations"), session),
    json!({"book": BOOK}).to_string(),
  )
  .await;
  assert_eq!(result.status(), StatusCode::CREATED);
  assert_eq!(
    result.headers()[header::CACHE_CONTROL],
    "no-store"
  );
  let grant = body(result).await;
  assert!(grant["expires_at"].is_u64());
  grant["token"].as_str().unwrap().into()
}

fn search_call(arguments: Value) -> String {
  json!({
    "jsonrpc": "2.0", "id": 9, "method": "tools/call",
    "params": {"name": "search", "arguments": arguments}
  })
  .to_string()
}

#[tokio::test]
async fn issue_checks_reject_before_any_reserved_grant() {
  use sousarc_logging::{Event, Outcome};
  let fixture = Fixture::new().await;
  let app = fixture.app(stub(Arc::new(AtomicBool::new(false))));
  let path = "/api/v1/search/delegations";
  let bad = json!({"book": BOOK, "extra":"private-injection"})
    .to_string();
  let denied =
    send(&app, browser(post_json(path), ALICE_TOKEN), bad)
      .await;
  assert_eq!(denied.status(), StatusCode::UNPROCESSABLE_ENTITY);
  let hidden = send(
    &app,
    browser(post_json(path), ALICE_TOKEN),
    json!({"book":BOOK}).to_string(),
  )
  .await;
  assert_eq!(hidden.status(), StatusCode::NOT_FOUND);
  while fixture.audit.deliver_once().await.unwrap().more {}
  let items = fixture.capture.0.lock().unwrap();
  for item in items.iter() {
    let line = item.full();
    assert!(!line.windows(7).any(|bytes| bytes == b"private"));
    assert!(
      !line
        .windows(ALICE_TOKEN.len())
        .any(|bytes| bytes == ALICE_TOKEN.as_bytes())
    );
    assert!(item.record().actor_hash.is_none());
  }
  let rows = items
    .iter()
    .map(|item| item.record())
    .collect::<Vec<_>>();
  assert_eq!(
    rows
      .iter()
      .filter(|r| r.event == Event::HttpResponse)
      .count(),
    2
  );
  for (op, stage) in [
    (Operation::DelegationIssue, Stage::Decode),
    (Operation::AccessCheck, Stage::Lookup),
  ] {
    let count = rows
      .iter()
      .filter(|r| {
        r.operation == Some(op)
          && r.stage == Some(stage)
          && r.outcome == Some(Outcome::Denied)
      })
      .count();
    assert_eq!(count, 1);
  }
  assert!(
    !rows
      .iter()
      .any(|r| r.operation == Some(Operation::DelegationIssue)
        && r.outcome == Some(Outcome::Success))
  );
}

async fn mcp_checks(
  fixture: &Fixture,
  app: &Router,
  bearer: &str,
  status: StatusCode,
) -> Vec<sousarc_logging::Record> {
  use sousarc_logging::Event;
  fixture.capture.0.lock().unwrap().clear();
  let ping = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
  let response = send(app, mcp_post(bearer), ping).await;
  assert_eq!(response.status(), status);
  if status == StatusCode::UNAUTHORIZED {
    assert_eq!(
      response.headers()[header::WWW_AUTHENTICATE],
      "Bearer realm=\"sousarc-mcp\""
    );
  }
  let items = fixture.capture.0.lock().unwrap();
  let mut checks = Vec::new();
  for item in items.iter() {
    for line in [Some(item.full()), item.summary()]
      .into_iter()
      .flatten()
    {
      assert!(
        !line
          .windows(bearer.len())
          .any(|bytes| bytes == bearer.as_bytes())
      );
    }
    let row = item.record();
    if row.operation == Some(Operation::AccessCheck) {
      assert_eq!(row.event, Event::SecurityOperation);
      assert!(row.actor_hash.is_none() && row.key_id.is_none());
      checks.push(row.clone());
    }
  }
  if !status.is_success() {
    let http = items
      .iter()
      .map(|item| item.record())
      .find(|row| {
        row.event == Event::HttpResponse
          && row.status == Some(status.as_u16())
      })
      .unwrap();
    assert!(
      checks.iter().all(|row| row.span_id == http.span_id)
    );
  }
  checks
}

#[tokio::test]
async fn legacy_mcp_logs_invalid_bearer_once() {
  use sousarc_logging::{Level, Outcome};
  let fixture = Fixture::new().await;
  let app = fixture.app(stub(Arc::new(AtomicBool::new(true))));
  let invalid = format!("sarc_mcp_{ALICE_TOKEN}");
  let checks = mcp_checks(
    &fixture,
    &app,
    &invalid,
    StatusCode::UNAUTHORIZED,
  )
  .await;
  assert_eq!(checks.len(), 1);
  assert_eq!(checks[0].stage, Some(Stage::Verify));
  assert_eq!(checks[0].outcome, Some(Outcome::Denied));
  assert_eq!(checks[0].level, Level::Info);
  assert_eq!(checks[0].code, Some(Code::AuthDenied));
}

#[tokio::test]
async fn legacy_mcp_logs_local_lookup_failure_once() {
  use sousarc_logging::{Level, Outcome};
  let fixture = Fixture::new().await;
  let app = fixture.app(stub(Arc::new(AtomicBool::new(true))));
  let token = issue_grant(&app).await;
  // A malformed stored lookup fails the local read.
  let entries = fixture
    .store
    .scan("auth/search-delegation/bearer/")
    .await
    .unwrap();
  assert_eq!(entries.len(), 1);
  let mut batch = Batch::default();
  batch
    .writes
    .push((entries[0].0.clone(), Some(b"{".to_vec())));
  assert!(fixture.store.commit(batch).await.unwrap());
  let checks = mcp_checks(
    &fixture,
    &app,
    &token,
    StatusCode::SERVICE_UNAVAILABLE,
  )
  .await;
  assert_eq!(checks.len(), 1);
  assert_eq!(checks[0].stage, Some(Stage::Verify));
  assert_eq!(checks[0].outcome, Some(Outcome::Failure));
  assert_eq!(checks[0].level, Level::Error);
  assert_eq!(checks[0].code, Some(Code::AuthUnavailable));
}

#[tokio::test]
async fn legacy_mcp_distinguishes_credentials_from_book_visibility()
 {
  use sousarc_logging::Outcome;
  let fixture = Fixture::new().await;
  let visible = Arc::new(AtomicBool::new(true));
  let app = fixture.app(stub(visible.clone()));
  let token = issue_grant(&app).await;
  for (status, outcome) in [
    (StatusCode::OK, Outcome::Success),
    (StatusCode::NOT_FOUND, Outcome::Denied),
  ] {
    visible.store(status == StatusCode::OK, Ordering::Relaxed);
    let checks =
      mcp_checks(&fixture, &app, &token, status).await;
    assert_eq!(checks.len(), 2);
    assert_eq!(checks[0].stage, Some(Stage::Verify));
    assert_eq!(checks[0].outcome, Some(Outcome::Success));
    assert_eq!(checks[1].stage, Some(Stage::Lookup));
    assert_eq!(checks[1].outcome, Some(outcome));
  }
}

#[tokio::test]
async fn delegation_requires_browser_session_and_rechecks_book_and_logout()
 {
  let fixture = Fixture::new().await;
  let visible = Arc::new(AtomicBool::new(true));
  let app = fixture.app(stub(visible.clone()));
  let issue_path = "/api/v1/search/delegations";
  let scope = json!({"book": BOOK}).to_string();
  let ping =
    json!({"jsonrpc": "2.0", "id": 1, "method": "ping"})
      .to_string();

  let no_csrf = post_json(issue_path)
    .header(header::ORIGIN, ORIGIN)
    .header(header::COOKIE, format!("{COOKIE}={ALICE_TOKEN}"));
  assert_eq!(
    send(&app, no_csrf, scope.clone()).await.status(),
    StatusCode::FORBIDDEN
  );

  let cross_origin = post_json(issue_path)
    .header(header::ORIGIN, "https://other.example")
    .header("x-sousarc-csrf", "1")
    .header(header::COOKIE, format!("{COOKIE}={ALICE_TOKEN}"));
  assert_eq!(
    send(&app, cross_origin, scope.clone()).await.status(),
    StatusCode::FORBIDDEN
  );

  let inaccessible = send(
    &app,
    browser(post_json(issue_path), BOB_TOKEN),
    scope.clone(),
  )
  .await;
  assert_eq!(inaccessible.status(), StatusCode::NOT_FOUND);

  let token = issue_grant(&app).await;
  let no_cookie = post_json(issue_path)
    .header(header::ORIGIN, ORIGIN)
    .header("x-sousarc-csrf", "1")
    .header(header::AUTHORIZATION, format!("Bearer {token}"));
  assert_eq!(
    send(&app, no_cookie, scope).await.status(),
    StatusCode::UNAUTHORIZED
  );
  let use_cookie = send(
    &app,
    browser(post_json("/api/v1/mcp"), ALICE_TOKEN),
    ping.clone(),
  )
  .await;
  assert_eq!(use_cookie.status(), StatusCode::UNAUTHORIZED);
  assert_eq!(
    use_cookie.headers()[header::WWW_AUTHENTICATE],
    "Bearer realm=\"sousarc-mcp\""
  );

  assert_eq!(
    send(&app, mcp_post(ALICE_TOKEN), ping.clone())
      .await
      .status(),
    StatusCode::UNAUTHORIZED
  );
  assert_eq!(
    send(
      &app,
      mcp_post(&token).header(
        header::AUTHORIZATION,
        format!("Bearer {token}")
      ),
      ping.clone()
    )
    .await
    .status(),
    StatusCode::UNAUTHORIZED
  );
  assert_eq!(
    send(
      &app,
      mcp_post(&token)
        .header(header::ORIGIN, "https://other.example"),
      ping.clone()
    )
    .await
    .status(),
    StatusCode::FORBIDDEN
  );

  let with_bob_cookie = mcp_post(&token)
    .header(header::COOKIE, format!("{COOKIE}={BOB_TOKEN}"));
  assert_eq!(
    send(&app, with_bob_cookie, ping.clone()).await.status(),
    StatusCode::OK
  );
  visible.store(false, Ordering::Relaxed);
  assert_eq!(
    send(&app, mcp_post(&token), ping.clone())
      .await
      .status(),
    StatusCode::NOT_FOUND
  );
  visible.store(true, Ordering::Relaxed);
  assert_eq!(
    send(
      &app,
      browser(post_json("/api/v1/auth/logout"), ALICE_TOKEN),
      "{}"
    )
    .await
    .status(),
    StatusCode::OK
  );
  assert_eq!(
    send(&app, mcp_post(&token), ping).await.status(),
    StatusCode::UNAUTHORIZED
  );
}

#[tokio::test]
async fn rpc_lifecycle_shapes_and_scope_errors() {
  let fixture = Fixture::new().await;
  let app = fixture.app(stub(Arc::new(AtomicBool::new(true))));
  let token = issue_grant(&app).await;
  let initialize = json!({
    "jsonrpc": "2.0", "id": "init", "method": "initialize",
    "params": {"protocolVersion": "unsupported", "capabilities": {},
      "clientInfo": {"name": "test", "version": "1.0"}}
  });
  let reply = body(
    send(&app, mcp_post(&token), initialize.to_string()).await,
  )
  .await;
  assert_eq!(reply["id"], "init");
  assert_eq!(
    reply["result"]["protocolVersion"],
    SUPPORTED_VERSIONS[0]
  );
  assert_eq!(
    reply["result"]["capabilities"],
    json!({"tools": {}})
  );
  let reply = send(
    &app,
    mcp_post(&token),
    r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
  )
  .await;
  assert_eq!(reply.status(), StatusCode::ACCEPTED);
  assert!(
    to_bytes(reply.into_body(), 0).await.unwrap().is_empty()
  );
  let reply = body(
    send(
      &app,
      mcp_post(&token),
      r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
    )
    .await,
  )
  .await;
  assert_eq!(reply["result"], search_tools());
  let tool = &reply["result"]["tools"][0];
  assert_eq!(tool["name"], "search");
  assert_eq!(
    tool["inputSchema"]["properties"]["resolution"]["enum"],
    json!(["source", "resolved"])
  );
  assert!(
    tool["inputSchema"]["properties"].get("book").is_none()
  );
  assert!(
    tool["inputSchema"]["properties"]
      .get("workshop")
      .is_none()
  );
  assert_eq!(
    tool["inputSchema"]["properties"]["context"]["type"],
    "object"
  );

  for (input, code) in [
    ("{", -32700),
    (r#"["2.0","ping",1]"#, -32600),
    (r#"[{"jsonrpc":"2.0","method":"ping","id":1}]"#, -32600),
    (r#"{"jsonrpc":"1.0","id":3,"method":"ping"}"#, -32600),
    (r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#, -32600),
    (r#"{"jsonrpc":"2.0","id":2.5,"method":"ping"}"#, -32600),
    (
      r#"{"jsonrpc":"2.0","id":3,"id":4,"method":"ping"}"#,
      -32600,
    ),
    (
      r#"{"jsonrpc":"2.0","id":3,"method":"ping","params":[]}"#,
      -32600,
    ),
    (r#"{"jsonrpc":"2.0","id":3,"method":"unknown"}"#, -32601),
    (
      r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"unknown"}}"#,
      -32602,
    ),
    (
      r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"search","arguments":[]}}"#,
      -32602,
    ),
  ] {
    let reply =
      body(send(&app, mcp_post(&token), input).await).await;
    assert_eq!(reply["error"]["code"], code);
  }

  let unsupported_header =
    mcp_post(&token).header(VERSION_HEADER, "unsupported");
  assert_eq!(
    send(
      &app,
      unsupported_header,
      r#"{"jsonrpc":"2.0","id":4,"method":"ping"}"#
    )
    .await
    .status(),
    StatusCode::BAD_REQUEST
  );

  let second_book = send(
    &app,
    browser(
      post_json("/api/v1/search/delegations"),
      ALICE_TOKEN,
    ),
    json!({"book": OTHER_BOOK}).to_string(),
  )
  .await;
  assert_eq!(second_book.status(), StatusCode::CREATED);
  for args in [
    json!({"book": OTHER_BOOK, "query": "sprite"}),
    json!({"book": BOOK, "query": "sprite"}),
    json!({"book": null, "query": "sprite"}),
    json!({"workshop": null, "query": "sprite"}),
    json!({"workshop": Uuid::now_v7(), "query": "sprite"}),
  ] {
    let reply = body(
      send(&app, mcp_post(&token), search_call(args)).await,
    )
    .await;
    assert_eq!(reply["result"]["isError"], true);
    assert!(reply["result"].get("structuredContent").is_none());
  }

  let context = json!({
    "active_documents": [OTHER_BOOK], "anchor_page": null, "weights": {"parent": 9, "link": 0}
  });
  let reply = body(
    send(
      &app,
      mcp_post(&token),
      search_call(
        json!({"query": "sprite", "context": context, "resolution": "resolved"}),
      ),
    )
    .await,
  )
  .await;
  assert_eq!(
    reply["result"]["structuredContent"]["hits"][0],
    json!({
      "user": "alice", "input": {"book": BOOK, "query": "sprite", "context": context, "resolution": "resolved"}
    })
  );
}

#[tokio::test]
async fn mcp_matches_document_search_for_the_delegated_book() {
  let fixture = Fixture::new().await;
  let max_bytes = 128 * 1024 * 1024;
  sousarc_documents::seed_sprites(
    &fixture.store,
    &fixture.alice,
    max_bytes,
  )
  .await
  .unwrap();
  let read =
    sousarc_documents::router(fixture.store.clone(), max_bytes);
  let app = fixture.app(read.clone());
  let token = issue_grant(&app).await;

  let arguments = json!({
    "condition": {"and":[{"term":"スプライト"},{"not":{"term":"教育"}}]},
    "fields": ["title"], "methods": {"partial": 1}, "kinds": ["page"],
    "sort": "tree", "limit": 5, "explain": true
  });
  let mut scoped = arguments.clone();
  scoped["book"] = json!(BOOK);
  let direct = send(
    &read,
    Request::builder()
      .method("QUERY")
      .uri("/search")
      .header(header::CONTENT_TYPE, "application/json")
      .extension(fixture.alice.clone()),
    scoped.to_string(),
  )
  .await;
  assert_eq!(direct.status(), StatusCode::OK);
  let direct = body(direct).await;
  let hits = direct["hits"].as_array().unwrap();
  assert!(!hits.is_empty());
  assert!(hits[0]["evidence"].is_array());

  let response =
    send(&app, mcp_post(&token), search_call(arguments)).await;
  assert_eq!(response.status(), StatusCode::OK);
  let response = body(response).await;
  let result = &response["result"];
  assert_eq!(result["structuredContent"], direct);
  let fallback: Value = serde_json::from_str(
    result["content"][0]["text"].as_str().unwrap(),
  )
  .unwrap();
  assert_eq!(fallback, direct);

  let inaccessible = send(
    &app,
    browser(post_json("/api/v1/search/delegations"), BOB_TOKEN),
    json!({"book": BOOK}).to_string(),
  )
  .await;
  assert_eq!(inaccessible.status(), StatusCode::NOT_FOUND);

  // Revoke after the transport has authenticated the bearer. The final
  // stable read must reject the captured grant even for a visible Book.
  let service = Mcp {
    auth: fixture.auth.clone(),
    read,
  };
  let request = mcp_post(&token).body(Body::empty()).unwrap();
  let grant =
    service.authenticate(request.headers()).await.unwrap();
  let revoke = browser(
    post_json("/api/v1/auth/integrations/revoke"),
    ALICE_TOKEN,
  );
  let item =
    json!({"kind":"mcp_delegation", "id":grant.0.grant_id});
  assert_eq!(
    body(
      send(&app, revoke, json!({"items":[item]}).to_string())
        .await
    )
    .await,
    json!({"revoked":1})
  );
  let params = json!({
    "name":"search",
    "arguments":{"query":"スプライト","resolution":"resolved"}
  });
  let failure = service
    .call(grant, serde_json::from_value(params).unwrap())
    .await
    .unwrap_err();
  assert_eq!(failure.0, RpcError::SEARCH_FAILED.0);
}

#[tokio::test]
async fn integration_revocation_session_loss_and_restart_end_search_delegations()
 {
  verify_delegation_management(Fixture::new().await).await;
}

#[tokio::test]
#[ignore = "requires a disposable PostgreSQL database in SOUSARC_TEST_POSTGRES_URL"]
async fn postgres_delegation_management_across_issuers() {
  let url = std::env::var("SOUSARC_TEST_POSTGRES_URL").unwrap();
  let store = sousarc_postgres::open(&url).await.unwrap();
  assert!(store.scan("auth/").await.unwrap().is_empty());
  verify_delegation_management(
    Fixture::with_store(store, tempfile::tempdir().unwrap())
      .await,
  )
  .await;
}

async fn verify_delegation_management(fixture: Fixture) {
  let read = stub(Arc::new(AtomicBool::new(true)));
  let app = fixture.app(read.clone());
  let list = "/api/v1/auth/integrations";
  let revoke = "/api/v1/auth/integrations/revoke";
  let token = issue_grant(&app).await;
  let request = || browser(Request::get(list), ALICE_TOKEN);
  let page = body(send(&app, request(), "").await).await;
  assert_eq!(page["total"], 1);
  let row = &page["items"][0];
  assert_eq!(row["kind"], "mcp_delegation");
  assert_eq!(row["read"], true);
  assert_eq!(row["write"], false);
  assert_eq!(row["target"], json!({"kind":"book","key":BOOK}));
  let id =
    Uuid::parse_str(row["id"].as_str().unwrap()).unwrap();
  assert_eq!(id.get_version_num(), 7);
  let serialized = page.to_string();
  for private in [
    &token,
    ALICE_HASH,
    ALICE_TOKEN,
    "digest",
    "session_hash",
    "process",
  ] {
    assert!(!serialized.contains(private));
  }
  let detail = format!("{list}/mcp_delegation/{id}");
  assert_eq!(
    body(
      send(
        &app,
        browser(Request::get(&detail), ALICE_TOKEN),
        ""
      )
      .await
    )
    .await,
    *row
  );

  let peer_app = |identity: &'static str| {
    let store = fixture.store.clone();
    let logger = fixture.logger.clone();
    let audit = fixture.audit.clone();
    let read = read.clone();
    async move {
      let config: AuthConfig = serde_json::from_value(
        json!({"public_origin":ORIGIN, "rp_id":"localhost"}),
      )
      .unwrap();
      let auth = Auth::from_prepared_authority_observed(
        store,
        config.prepare().unwrap(),
        identity,
        logger,
        audit,
      )
      .await
      .unwrap();
      Router::new()
        .nest("/api/v1/auth", auth.router())
        .nest("/api/v1", router(auth, read))
    }
  };
  let other_app = peer_app("host/listener-B").await;
  assert_eq!(
    body(send(&other_app, request(), "").await).await,
    page
  );
  assert_eq!(
    body(
      send(
        &other_app,
        browser(Request::get(&detail), ALICE_TOKEN),
        ""
      )
      .await
    )
    .await,
    *row
  );
  let call = search_call(json!({"query":"test"}));
  assert_eq!(
    send(&other_app, mcp_post(&token), call.clone())
      .await
      .status(),
    401
  );
  assert_eq!(
    body(
      send(
        &other_app,
        browser(post_json(revoke), ALICE_TOKEN),
        json!({"items":[{"kind":"mcp_delegation","id":id}]})
          .to_string()
      )
      .await
    )
    .await,
    json!({"revoked":1})
  );
  assert_eq!(
    send(&app, mcp_post(&token), call.clone())
      .await
      .status(),
    401
  );
  assert_eq!(
    body(send(&app, request(), "").await).await["total"],
    0
  );

  // Both listeners can issue grants. The confirmation on B covers A as well.
  let issued_a = issue_grant(&app).await;
  let issued_b = issue_grant(&other_app).await;
  let shared =
    body(send(&other_app, request(), "").await).await;
  assert_eq!(shared["total"], 2);
  let all = json!({"all":true,"revision":shared["revision"]});
  assert_eq!(
    body(
      send(
        &other_app,
        browser(post_json(revoke), ALICE_TOKEN),
        all.to_string()
      )
      .await
    )
    .await,
    json!({"revoked":2})
  );
  assert_eq!(
    send(&app, mcp_post(&issued_a), call.clone())
      .await
      .status(),
    401
  );
  assert_eq!(
    send(&other_app, mcp_post(&issued_b), call.clone())
      .await
      .status(),
    401
  );
  // A second session of the owner can see a grant disappear on logout.
  let other_session = format!("auth/session/{BOB_HASH}");
  let raw = fixture
    .store
    .get(&format!("auth/session/{ALICE_HASH}"))
    .await
    .unwrap();
  assert!(
    fixture
      .store
      .commit(Batch {
        writes: vec![(other_session, raw)],
        ..Default::default()
      })
      .await
      .unwrap()
  );
  let second = issue_grant(&app).await;
  let page = body(
    send(&app, browser(Request::get(list), BOB_TOKEN), "")
      .await,
  )
  .await;
  assert_eq!(page["total"], 1);
  let logout =
    browser(post_json("/api/v1/auth/logout"), ALICE_TOKEN);
  assert!(send(&app, logout, "{}").await.status().is_success());
  assert_eq!(
    body(
      send(&app, browser(Request::get(list), BOB_TOKEN), "")
        .await
    )
    .await["total"],
    0
  );
  assert_eq!(
    send(
      &app,
      browser(post_json(revoke), BOB_TOKEN),
      json!({"all":true,"revision":page["revision"]})
        .to_string()
    )
    .await
    .status(),
    409
  );
  assert_eq!(
    send(&app, mcp_post(&second), call).await.status(),
    401
  );
  // Replace A using the same listener identity. B retains its own grant.
  let live_a = issue_grant_with_cookie(&app, BOB_TOKEN).await;
  let live_b =
    issue_grant_with_cookie(&other_app, BOB_TOKEN).await;
  let list_survivors =
    || browser(Request::get(list), BOB_TOKEN);
  let before =
    body(send(&other_app, list_survivors(), "").await).await;
  assert_eq!(before["total"], 2);
  let restarted = peer_app("host/listener-A").await;
  let after =
    body(send(&restarted, list_survivors(), "").await).await;
  assert_eq!(after["total"], 1);
  assert_eq!(
    body(send(&other_app, list_survivors(), "").await).await,
    after
  );
  assert_eq!(
    send(
      &other_app,
      browser(post_json(revoke), BOB_TOKEN),
      json!({"all":true,"revision":before["revision"]})
        .to_string()
    )
    .await
    .status(),
    409
  );
  let ping =
    json!({"jsonrpc":"2.0","id":1,"method":"ping"}).to_string();
  assert_eq!(
    send(&restarted, mcp_post(&live_a), ping.clone())
      .await
      .status(),
    401
  );
  assert_eq!(
    send(&app, mcp_post(&live_a), ping.clone())
      .await
      .status(),
    401
  );
  assert_eq!(
    send(&other_app, mcp_post(&live_b), ping).await.status(),
    200
  );
}

#[tokio::test]
async fn legacy_bearer_is_rechecked_after_the_last_body_frame()
{
  use tokio::io::AsyncWriteExt;
  use tokio_util::io::ReaderStream;

  let fixture = Fixture::new().await;
  let app = fixture.app(stub(Arc::new(AtomicBool::new(true))));
  let token = issue_grant(&app).await;
  let (mut writer, reader) = tokio::io::duplex(4);
  let request = mcp_post(&token)
    .body(Body::from_stream(ReaderStream::new(reader)))
    .unwrap();
  let pending = tokio::spawn(app.clone().oneshot(request));
  // The write exceeds the pipe capacity, so the request is already reading.
  writer
    .write_all(br#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#)
    .await
    .unwrap();
  let revoked = send(
    &app,
    browser(post_json("/api/v1/auth/logout"), ALICE_TOKEN),
    "{}",
  )
  .await;
  assert_eq!(revoked.status(), StatusCode::OK);
  writer.shutdown().await.unwrap();
  let response = pending.await.unwrap().unwrap();
  assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
  assert!(
    response
      .headers()
      .contains_key(header::WWW_AUTHENTICATE)
  );
}

#[tokio::test]
async fn streamed_request_limit_includes_every_frame() {
  use tokio_util::io::ReaderStream;

  let fixture = Fixture::new().await;
  let app = fixture.app(stub(Arc::new(AtomicBool::new(true))));
  let token = issue_grant(&app).await;
  for (size, status) in [
    (MAX_REQUEST_BYTES, StatusCode::OK),
    (MAX_REQUEST_BYTES + 1, StatusCode::PAYLOAD_TOO_LARGE),
  ] {
    let mut payload =
      br#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#.to_vec();
    payload.resize(size, b' ');
    let stream = ReaderStream::with_capacity(
      std::io::Cursor::new(payload),
      2048,
    );
    assert_eq!(
      send(&app, mcp_post(&token), Body::from_stream(stream))
        .await
        .status(),
      status
    );
  }
}
