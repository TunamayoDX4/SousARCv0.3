use sousarc_test_assertions::assert_eq_redacted as assert_eq;
#[path = "browser_tests.rs"]
mod browser_tests;
#[path = "management_tests.rs"]
mod management_tests;
#[path = "method_tests.rs"]
mod method_tests;
#[path = "screen_tests.rs"]
mod screen_tests;

use super::*;
use crate::{
  AuthConfig, User,
  crypto::{hash, token},
  records::{
    Account, Session, account_key, insert, session_key,
  },
  router::SESSION_COOKIE,
};
use axum::{
  body::{Body, to_bytes},
  http::Request,
};
use screen_tests::{
  assert_login, consent_nonce, result_callback,
};
use sousarc_model::external::TargetKind;
use tempfile::TempDir;
use tower::ServiceExt;
use url::{Url, form_urlencoded::Serializer};
use uuid::Uuid;

const ORIGIN: &str = "https://localhost:8443";
const CLIENT: &str = "https://tools.example.org/client.json";
const CALLBACK: &str =
  "http://127.0.0.1:8765/auth/callback?app=test";
const RESOURCE: &str = "https://localhost:8443/api/v1/external";
const BOOK: &str = "01a1cdde-1b0b-7a36-8d65-29143df2e2f1";
const VERIFIER: &str =
  "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const CHALLENGE: &str =
  "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
struct BrowserTest {
  auth: Auth,
  app: Router,
  clients: Arc<cimd::Clients>,
  cookie: String,
  second_cookie: String,
  _db: Option<TempDir>,
}
impl BrowserTest {
  async fn new() -> Self {
    let dir = tempfile::tempdir().unwrap();
    let store =
      sousarc_fjall::open(&dir.path().join("db")).unwrap();
    Self::with_store(store, Some(dir)).await
  }

  async fn with_store(
    store: sousarc_store::SharedStore,
    dir: Option<TempDir>,
  ) -> Self {
    let config: AuthConfig = serde_json::from_value(
      json!({"public_origin":ORIGIN,"rp_id":"localhost"}),
    )
    .unwrap();
    let auth = Auth::with_issuer(
      store.clone(),
      config.prepare().unwrap().with_batch_export(true),
      crate::delegations::Issuer::new(None),
    );
    Self::seed(auth, dir).await
  }

  async fn seed(auth: Auth, dir: Option<TempDir>) -> Self {
    let store = auth.0.store.clone();
    let account = Account {
      user: User {
        key: Uuid::now_v7().to_string(),
        id: "test".into(),
        display_name: "Tester".into(),
      },
      generation: 1,
      email: None,
      credentials: Vec::new(),
      recovery: Vec::new(),
    };
    let mut batch = Batch::default();
    insert(&mut batch, account_key("test"), &account).unwrap();
    let cookie = token::<32>().unwrap();
    let second_cookie = token::<32>().unwrap();
    for c in [&cookie, &second_cookie] {
      insert(
        &mut batch,
        session_key(&hash(c)),
        &Session {
          id: "test".into(),
          generation: 1,
          expires: now() + 3600,
        },
      )
      .unwrap();
    }
    assert!(store.commit(batch).await.unwrap());
    sousarc_documents::seed_sprites(
      &store,
      &account.user,
      8 * 1024 * 1024,
    )
    .await
    .unwrap();
    let state = OAuth {
      auth: auth.clone(),
      consents: Arc::default(),
      clients: Arc::default(),
    };
    let f = Self {
      auth,
      clients: state.clients.clone(),
      app: build(state),
      cookie,
      second_cookie,
      _db: dir,
    };
    f.remember(metadata());
    f
  }
  fn remember(&self, metadata: Value) {
    self
      .clients
      .remember(
        CLIENT,
        serde_json::from_value(metadata).unwrap(),
        300,
      )
      .unwrap();
  }

  // Reuse the same account, sessions and persisted grants after a move.
  fn mounted(&self, path: &str) -> Self {
    let config = serde_json::from_value(json!({
      "public_origin": ORIGIN, "public_path": path, "rp_id": "localhost"
    })).unwrap();
    let auth = Auth::unmeasured_for_test(
      self.auth.0.store.clone(),
      config,
    )
    .unwrap();
    Self {
      app: build(OAuth {
        auth: auth.clone(),
        clients: self.clients.clone(),
        consents: Arc::default(),
      }),
      auth,
      clients: self.clients.clone(),
      cookie: self.cookie.clone(),
      second_cookie: self.second_cookie.clone(),
      _db: None,
    }
  }
  fn authorize_uri(&self) -> String {
    self.authorize_uri_for(
      RESOURCE,
      Some("documents:read documents:write"),
    )
  }
  fn authorize_uri_for(
    &self,
    resource: &str,
    scope: Option<&str>,
  ) -> String {
    let mut params = vec![
      ("client_id", CLIENT),
      ("redirect_uri", CALLBACK),
      ("response_type", "code"),
      ("code_challenge_method", "S256"),
      ("code_challenge", CHALLENGE),
      ("state", "s/&"),
      ("resource", resource),
    ];
    if let Some(scope) = scope {
      params.push(("scope", scope));
    }
    format!("/oauth/authorize?{}", form(&params))
  }
  async fn call(
    &self,
    path: &str,
    params: Option<&[(&str, &str)]>,
    cookie: Option<&str>,
    origin: Option<&str>,
  ) -> (StatusCode, String) {
    self
      .call_with_limit(path, params, cookie, origin, 32 * 1024)
      .await
  }
  async fn call_with_limit(
    &self,
    path: &str,
    params: Option<&[(&str, &str)]>,
    cookie: Option<&str>,
    origin: Option<&str>,
    limit: usize,
  ) -> (StatusCode, String) {
    let mut req = Request::builder().uri(path);
    if let Some(c) = cookie {
      req = req
        .header(header::COOKIE, format!("{SESSION_COOKIE}={c}"))
    }
    if let Some(o) = origin {
      req = req.header(header::ORIGIN, o)
    }
    let body = if let Some(p) = params {
      req = req.method("POST").header(
        header::CONTENT_TYPE,
        "application/x-www-form-urlencoded",
      );
      Body::from(form(p))
    } else {
      Body::empty()
    };
    let response = self
      .app
      .clone()
      .oneshot(req.body(body).unwrap())
      .await
      .unwrap();
    assert!(
      response.headers()[header::CACHE_CONTROL] == "no-store"
    );
    assert!(
      response.headers()[header::REFERRER_POLICY]
        == "no-referrer"
    );
    let status = response.status();
    let (parts, body) = response.into_parts();
    let body = to_bytes(body, limit).await.unwrap();
    let body = String::from_utf8(body.into()).unwrap();
    if status == StatusCode::OK
      && path.starts_with("/oauth/authorize")
    {
      screen_tests::assert_style(&parts.headers, &body);
    }
    (status, body)
  }
  async fn nonce(&self) -> String {
    let (status, html) = self
      .call(
        &self.authorize_uri(),
        None,
        Some(&self.cookie),
        None,
      )
      .await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains(CLIENT));
    assert!(html.contains("文書の読み取りと書き込み"));
    consent_nonce(&html).into()
  }
  async fn authorize(&self) -> String {
    let n = self.nonce().await;
    self.approve(&n).await
  }
  async fn approve(&self, nonce: &str) -> String {
    let params = decision(nonce, BOOK);
    let (status, html) = self
      .call(
        "/oauth/authorize",
        Some(&params),
        Some(&self.cookie),
        Some(ORIGIN),
      )
      .await;
    assert_eq!(status, StatusCode::OK);
    let callback = result_callback(&html, true);
    assert!(
      callback.origin()
        == Url::parse(CALLBACK).unwrap().origin()
    );
    let params: std::collections::HashMap<_, _> =
      callback.query_pairs().collect();
    assert!(params["iss"] == self.auth.public_base());
    assert!(params["state"] == "s/&");
    assert!(params["app"] == "test");
    params["code"].to_string()
  }
  async fn exchange(
    &self,
    params: &[(&str, &str)],
  ) -> (StatusCode, Value) {
    let (status, body) = self
      .call("/oauth/token", Some(params), None, None)
      .await;
    (status, serde_json::from_str(&body).unwrap())
  }
  async fn issue(&self) -> Value {
    let code = self.authorize().await;
    let (status, result) =
      self.exchange(&exchange(&code)).await;
    assert_eq!(status, StatusCode::OK);
    result
  }
}
fn metadata() -> Value {
  json!({"client_id":CLIENT,"client_name":"Tools","redirect_uris":[CALLBACK],
    "token_endpoint_auth_method":"none","grant_types":["authorization_code","refresh_token"]})
}

fn form(p: &[(&str, &str)]) -> String {
  Serializer::new(String::new())
    .extend_pairs(p.iter().copied())
    .finish()
}
fn between<'a>(
  text: &'a str,
  start: &str,
  end: &str,
) -> &'a str {
  text
    .split_once(start)
    .unwrap()
    .1
    .split_once(end)
    .unwrap()
    .0
}
fn decision<'a>(
  nonce: &'a str,
  key: &'a str,
) -> [(&'static str, &'a str); 4] {
  [
    ("consent", nonce),
    ("decision", "allow"),
    ("kind", "book"),
    ("key", key),
  ]
}
fn exchange(code: &str) -> Vec<(&'static str, &str)> {
  vec![
    ("grant_type", "authorization_code"),
    ("client_id", CLIENT),
    ("resource", RESOURCE),
    ("code", code),
    ("redirect_uri", CALLBACK),
    ("code_verifier", VERIFIER),
  ]
}
fn refresh(token: &str) -> Vec<(&'static str, &str)> {
  vec![
    ("grant_type", "refresh_token"),
    ("client_id", CLIENT),
    ("resource", RESOURCE),
    ("refresh_token", token),
  ]
}
fn for_resource<'a>(
  mut params: Vec<(&'static str, &'a str)>,
  resource: &'a str,
) -> Vec<(&'static str, &'a str)> {
  params
    .iter_mut()
    .find(|(key, _)| *key == "resource")
    .unwrap()
    .1 = resource;
  params
}

fn bearer(v: &str) -> HeaderMap {
  let mut h = HeaderMap::new();
  h.insert(
    header::AUTHORIZATION,
    format!("Bearer {v}").parse().unwrap(),
  );
  h
}

#[tokio::test]
async fn metadata_login_consent_and_session_binding() {
  let f = BrowserTest::new().await;
  let (status, body) = f
    .call(
      "/.well-known/oauth-authorization-server",
      None,
      None,
      None,
    )
    .await;
  assert_eq!(status, 200);
  let meta: Value = serde_json::from_str(&body).unwrap();
  assert!(meta["issuer"] == ORIGIN);
  assert!(
    meta["scopes_supported"]
      == json!([READ, WRITE, IMAGES, BATCH_READ])
  );
  assert!(
    meta["token_endpoint_auth_methods_supported"]
      == json!(["none"])
  );
  assert!(
    meta["code_challenge_methods_supported"] == json!(["S256"])
  );
  for path in [REST, MCP] {
    let (_, body) = f
      .call(
        &format!("/.well-known/oauth-protected-resource{path}"),
        None,
        None,
        None,
      )
      .await;
    let resource: Value = serde_json::from_str(&body).unwrap();
    assert!(resource["resource"] == format!("{ORIGIN}{path}"));
    assert!(
      resource["scopes_supported"]
        == if path == REST {
          json!([READ, WRITE, IMAGES, BATCH_READ])
        } else {
          json!([READ, IMAGES, BATCH_READ])
        }
    );
  }
  let uri = f.authorize_uri();
  let (_, login) = f.call(&uri, None, None, None).await;
  assert_login(&login, "", &uri);
  for bad in [
    uri.replace("S256", "plain"),
    format!("{uri}&resource=elsewhere"),
    uri.replace("documents%3Awrite", "admin"),
    uri.replace("app%3Dtest", "app%3Dother"),
  ] {
    let (status, body) =
      f.call(&bad, None, Some(&f.cookie), None).await;
    assert_eq!(status, 400);
    assert!(!body.contains(CLIENT));
  }
  let n = f.nonce().await;
  let args = decision(&n, BOOK);
  for (cookie, origin) in [
    (Some(f.cookie.as_str()), Some("https://other.example")),
    (Some(&f.second_cookie), Some(ORIGIN)),
    (Some(&f.cookie), None),
  ] {
    assert_eq!(
      f.call("/oauth/authorize", Some(&args), cookie, origin)
        .await
        .0,
      403
    );
  }
  let wrong = Uuid::now_v7().to_string();
  assert_eq!(
    f.call(
      "/oauth/authorize",
      Some(&decision(&n, &wrong)),
      Some(&f.cookie),
      Some(ORIGIN)
    )
    .await
    .0,
    403
  );
  let (status, body) = f
    .call(
      "/oauth/authorize",
      Some(&[("consent", &n), ("decision", "deny")]),
      Some(&f.cookie),
      Some(ORIGIN),
    )
    .await;
  assert_eq!(status, 200);
  assert!(body.contains("error=access_denied"));
  let callback = result_callback(&body, false);
  assert_eq!(
    callback.as_str(),
    format!(
      "{CALLBACK}&{}",
      form(&[
        ("error", "access_denied"),
        ("state", "s/&"),
        ("iss", ORIGIN),
      ])
    )
  );
  assert_eq!(
    f.call(
      "/oauth/authorize",
      Some(&args),
      Some(&f.cookie),
      Some(ORIGIN)
    )
    .await
    .0,
    403
  );
  let n = f.nonce().await;
  let mut batch = Batch::default();
  batch.writes.push((session_key(&hash(&f.cookie)), None));
  assert!(f.auth.0.store.commit(batch).await.unwrap());
  assert_eq!(
    f.call(
      "/oauth/authorize",
      Some(&decision(&n, BOOK)),
      Some(&f.cookie),
      Some(ORIGIN)
    )
    .await
    .0,
    401
  );
}

#[tokio::test]
async fn mounted_discovery_login_and_consent() {
  let root = BrowserTest::new().await;
  let f = root.mounted("/apps/arc");
  let issuer = format!("{ORIGIN}/apps/arc");
  let (status, body) = f
    .call(
      "/.well-known/oauth-authorization-server",
      None,
      None,
      None,
    )
    .await;
  assert_eq!(status, 200);
  let meta: Value = serde_json::from_str(&body).unwrap();
  assert!(meta["issuer"] == issuer);
  for (key, endpoint) in [
    ("authorization_endpoint", "authorize"),
    ("token_endpoint", "token"),
    ("revocation_endpoint", "revoke"),
  ] {
    assert!(meta[key] == format!("{issuer}/oauth/{endpoint}"));
  }
  for path in [REST, MCP] {
    let (_, body) = f
      .call(
        &format!("/.well-known/oauth-protected-resource{path}"),
        None,
        None,
        None,
      )
      .await;
    let resource: Value = serde_json::from_str(&body).unwrap();
    assert!(resource["resource"] == format!("{issuer}{path}"));
    assert!(
      resource["authorization_servers"] == json!([issuer])
    );
  }
  let uri =
    f.authorize_uri_for(&format!("{issuer}{MCP}"), Some(READ));
  let (_, login) = f.call(&uri, None, None, None).await;
  let return_to = format!("/apps/arc{uri}");
  assert_login(&login, "/apps/arc", &return_to);

  let (_, page) =
    f.call(&uri, None, Some(&f.cookie), None).await;
  assert!(
    page.contains(r#"action="/apps/arc/oauth/authorize""#)
  );
  assert!(
    page.contains("MCP　<bdi>/apps/arc/api/v1/mcp</bdi>")
  );
  assert!(page.contains("文書の読み取り"));
  assert!(!page.contains("書き込み"));
  let nonce = consent_nonce(&page);
  let deny = [
    ("consent", nonce),
    ("decision", "deny"),
    ("kind", "book"),
    ("key", ""),
  ];
  assert_eq!(
    f.call(
      "/oauth/authorize",
      Some(&deny),
      Some(&f.cookie),
      Some(&issuer)
    )
    .await
    .0,
    403
  );
  let (status, html) = f
    .call(
      "/oauth/authorize",
      Some(&deny),
      Some(&f.cookie),
      Some(ORIGIN),
    )
    .await;
  assert_eq!(status, 200);
  let callback = result_callback(&html, false);
  assert!(
    callback
      .as_str()
      .starts_with(&format!("{CALLBACK}&error=access_denied&"))
  );
  assert!(
    callback
      .query_pairs()
      .any(|(k, v)| k == "iss" && v == issuer)
  );

  for wrong in [
    format!("{ORIGIN}{MCP}"),
    format!("{ORIGIN}/apps/arc2{MCP}"),
    format!("{ORIGIN}/apps/Arc{MCP}"),
    format!("{issuer}{MCP}/"),
    format!("{issuer}{MCP}?extra"),
    format!("{issuer}{REST}/search"),
  ] {
    let bad = f.authorize_uri_for(&wrong, Some(READ));
    let (status, body) = f.call(&bad, None, None, None).await;
    assert_eq!(status, 400);
    assert!(
      serde_json::from_str::<Value>(&body).unwrap()["error"]
        == "invalid_target"
    );
  }
}

#[tokio::test]
async fn mounted_grants_bind_code_refresh_and_access_to_the_public_resource()
 {
  let root = BrowserTest::new().await;
  let f = root.mounted("/sousarcv3");
  let moved = root.mounted("/sousarcv30");
  let issuer = format!("{ORIGIN}/sousarcv3");
  assert!(f.auth.public_base() == issuer);
  let old = root.issue().await;
  let h = bearer(old["access_token"].as_str().unwrap());
  assert_eq!(
    f.auth.oauth_access(&h, REST).await.unwrap_err(),
    401
  );
  for (path, other) in [(MCP, REST), (REST, MCP)] {
    let target = format!("{issuer}{path}");
    let uri = f.authorize_uri_for(&target, Some(READ));
    let (_, page) =
      f.call(&uri, None, Some(&f.cookie), None).await;
    let code = f.approve(consent_nonce(&page)).await;
    let rejected = [
      (&f, format!("{ORIGIN}{path}"), "invalid_target"),
      (&f, format!("{issuer}{other}"), "invalid_grant"),
      (&root, target.clone(), "invalid_target"),
      (&root, format!("{ORIGIN}{path}"), "invalid_grant"),
      (
        &moved,
        format!("{ORIGIN}/sousarcv30{path}"),
        "invalid_grant",
      ),
    ];
    for (server, wrong, expected) in &rejected {
      let result = server
        .exchange(&for_resource(exchange(&code), wrong))
        .await;
      assert!(result.1["error"] == *expected);
    }
    let (status, pair) = f
      .exchange(&for_resource(exchange(&code), &target))
      .await;
    assert_eq!(status, 200);
    let h = bearer(pair["access_token"].as_str().unwrap());
    let access = f.auth.oauth_access(&h, path).await.unwrap();
    assert!(access.public_origin == ORIGIN);
    assert!(access.public_path == "/sousarcv3");
    assert_eq!(
      f.auth.oauth_access(&h, other).await.unwrap_err(),
      401
    );
    assert_eq!(
      root.auth.oauth_access(&h, path).await.unwrap_err(),
      401
    );
    assert_eq!(
      moved.auth.oauth_access(&h, path).await.unwrap_err(),
      401
    );
    let raw = pair["refresh_token"].as_str().unwrap();
    for (server, wrong, expected) in &rejected {
      let result = server
        .exchange(&for_resource(refresh(raw), wrong))
        .await;
      assert!(result.1["error"] == *expected);
    }
    let (status, renewed) =
      f.exchange(&for_resource(refresh(raw), &target)).await;
    assert_eq!(status, 200);
    assert!(f.auth.oauth_access(&h, path).await.is_err());
    let token = renewed["access_token"].as_str().unwrap();
    let h = bearer(token);
    assert!(f.auth.oauth_access(&h, path).await.is_ok());
    let revoke = [("client_id", CLIENT), ("token", token)];
    assert_eq!(
      f.call("/oauth/revoke", Some(&revoke), None, None)
        .await
        .0,
      200
    );
    assert_eq!(
      f.auth.oauth_access(&h, path).await.unwrap_err(),
      401
    );
  }
}

#[tokio::test]
async fn code_pkce_client_resource_once_and_revocation_guards()
{
  let f = BrowserTest::new().await;
  let code = f.authorize().await;
  let args = exchange(&code);
  for (key, wrong) in [
    ("client_id", "https://other.example/app"),
    ("resource", "https://localhost:8443/api/v1/mcp"),
    ("redirect_uri", "https://wrong.example/cb"),
    ("code_verifier", CHALLENGE),
  ] {
    let mut p = args.clone();
    p.iter_mut().find(|(k, _)| *k == key).unwrap().1 = wrong;
    assert_eq!(f.exchange(&p).await.0, 400);
  }
  let (a, b) =
    tokio::join!(f.exchange(&args), f.exchange(&args));
  let (ok, other) = if a.0 == 200 { (a, b) } else { (b, a) };
  assert_eq!(ok.0, 200);
  assert!(other.1["error"] == "invalid_grant");
  let replayed = bearer(ok.1["access_token"].as_str().unwrap());
  assert!(f.auth.oauth_access(&replayed, REST).await.is_err());
  let fresh = f.issue().await;
  let h = bearer(fresh["access_token"].as_str().unwrap());
  let access = f.auth.oauth_access(&h, REST).await.unwrap();
  let spaced = bearer(&format!(
    " {}",
    fresh["access_token"].as_str().unwrap()
  ));
  assert!(
    f.auth
      .oauth_access(&spaced, REST)
      .await
      .unwrap()
      .grant_id
      == access.grant_id
  );
  assert!(access.read && access.write && !access.images);
  assert!(access.session_name.is_none());
  assert!(
    access.target.as_ref().unwrap().kind == TargetKind::Book
  );
  assert!(access.target.unwrap().key == BOOK);
  assert!(access.expires_at > now());
  assert_eq!(
    f.auth.oauth_access(&h, MCP).await.unwrap_err(),
    401
  );
  assert!(
    f.auth
      .oauth_access(
        &bearer(fresh["refresh_token"].as_str().unwrap()),
        REST
      )
      .await
      .is_err()
  );
  let mut dup = h.clone();
  dup.append(
    header::AUTHORIZATION,
    h[header::AUTHORIZATION].clone(),
  );
  assert!(f.auth.oauth_access(&dup, REST).await.is_err());
  let batch = Batch {
    checks: access.checks,
    writes: vec![],
  };
  assert!(
    f.auth
      .0
      .store
      .commit_before(batch.clone(), Some(access.expires_at))
      .await
      .unwrap()
  );
  let revoke = [
    ("token", fresh["access_token"].as_str().unwrap()),
    ("client_id", CLIENT),
  ];
  assert_eq!(
    f.call("/oauth/revoke", Some(&revoke), None, None)
      .await
      .0,
    200
  );
  assert!(f.auth.oauth_access(&h, REST).await.is_err());
  assert!(
    !f.auth
      .0
      .store
      .commit_before(batch, Some(access.expires_at))
      .await
      .unwrap()
  );
}

#[tokio::test]
async fn rotation_replay_and_generation_invalidation() {
  let f = BrowserTest::new().await;
  let pair = f.issue().await;
  let raw = pair["refresh_token"].as_str().unwrap();
  let mut p = refresh(raw);
  p.push(("scope", "documents:read"));
  let (status, next) = f.exchange(&p).await;
  assert_eq!(status, 200);
  assert!(pair["refresh_token"] != next["refresh_token"]);
  let h = bearer(next["access_token"].as_str().unwrap());
  let access = f.auth.oauth_access(&h, REST).await.unwrap();
  assert!(access.read && !access.write && !access.images);
  let mut expanded =
    refresh(next["refresh_token"].as_str().unwrap());
  expanded.push(("scope", "documents:write"));
  assert!(
    f.exchange(&expanded).await.1["error"] == "invalid_scope"
  );
  assert!(f.exchange(&p).await.1["error"] == "invalid_grant");
  assert!(f.auth.oauth_access(&h, REST).await.is_err());
  assert!(
    f.exchange(&refresh(
      next["refresh_token"].as_str().unwrap()
    ))
    .await
    .1["error"]
      == "invalid_grant"
  );

  let pair = f.issue().await;
  let h = bearer(pair["access_token"].as_str().unwrap());
  let guard = f.auth.oauth_access(&h, REST).await.unwrap();
  let old =
    load::<Account>(&f.auth.0.store, account_key("test"))
      .await
      .unwrap()
      .unwrap();
  let mut changed = old.value.clone();
  changed.generation += 1;
  let mut batch = Batch::default();
  old.replace(&mut batch, &changed).unwrap();
  assert!(f.auth.0.store.commit(batch).await.unwrap());
  assert!(f.auth.oauth_access(&h, REST).await.is_err());
  assert!(
    !f.auth
      .0
      .store
      .commit(Batch {
        checks: guard.checks,
        writes: vec![]
      })
      .await
      .unwrap()
  );
  assert!(
    f.exchange(&refresh(
      pair["refresh_token"].as_str().unwrap()
    ))
    .await
    .1["error"]
      == "invalid_grant"
  );
}

#[tokio::test]
async fn concurrent_refresh_invalidates_winning_family() {
  let f = BrowserTest::new().await;
  let pair = f.issue().await;
  let p = refresh(pair["refresh_token"].as_str().unwrap());
  let (a, b) = tokio::join!(f.exchange(&p), f.exchange(&p));
  let (ok, other) = if a.0 == 200 { (a, b) } else { (b, a) };
  assert_eq!(ok.0, 200);
  assert!(other.1["error"] == "invalid_grant");
  assert!(
    f.auth
      .oauth_access(
        &bearer(ok.1["access_token"].as_str().unwrap()),
        REST
      )
      .await
      .is_err()
  );
}

#[tokio::test]
async fn token_endpoint_rejects_client_credentials_and_wrong_media()
 {
  let f = BrowserTest::new().await;
  let body = form(&[
    ("grant_type", "refresh_token"),
    ("resource", RESOURCE),
    ("client_id", CLIENT),
    ("refresh_token", "unissued"),
  ]);
  for (media, authorization, field, expected) in [
    ("application/json", None, "", "invalid_request"),
    (
      "application/x-www-form-urlencoded-extra",
      None,
      "",
      "invalid_request",
    ),
    (
      "application/x-www-form-urlencoded",
      Some("Basic ignored"),
      "",
      "invalid_client",
    ),
    (
      "application/x-www-form-urlencoded",
      None,
      "&client_secret=ignored",
      "invalid_client",
    ),
    (
      "application/x-www-form-urlencoded",
      None,
      "&client_assertion_type=ignored",
      "invalid_client",
    ),
  ] {
    let mut req = Request::post("/oauth/token")
      .header(header::CONTENT_TYPE, media);
    if let Some(value) = authorization {
      req = req.header(header::AUTHORIZATION, value);
    }
    let response = f
      .app
      .clone()
      .oneshot(
        req.body(Body::from(format!("{body}{field}"))).unwrap(),
      )
      .await
      .unwrap();
    assert!(response.status().is_client_error());
    let bytes =
      to_bytes(response.into_body(), 256).await.unwrap();
    assert!(
      serde_json::from_slice::<Value>(&bytes).unwrap()
        == json!({"error":expected})
    );
  }
}

#[tokio::test]
async fn tokens_survive_restart_and_expire_at_stored_deadlines()
{
  let f = BrowserTest::new().await;
  let pair = f.issue().await;
  let h = bearer(pair["access_token"].as_str().unwrap());
  let config = serde_json::from_value(
    json!({"public_origin":ORIGIN,"rp_id":"localhost"}),
  )
  .unwrap();
  let restarted =
    Auth::unmeasured_for_test(f.auth.0.store.clone(), config)
      .unwrap();
  let live = restarted.oauth_access(&h, REST).await.unwrap();
  let grant_key = live
    .checks
    .iter()
    .find(|(k, _)| k.starts_with("auth/oauth/grant/"))
    .unwrap()
    .0
    .clone();
  let mut grant: Value = serde_json::from_slice(
    &f.auth.0.store.get(&grant_key).await.unwrap().unwrap(),
  )
  .unwrap();
  grant["access_expires"] = json!(now());
  let mut batch = Batch::default();
  batch.writes.push((
    grant_key.clone(),
    Some(serde_json::to_vec(&grant).unwrap()),
  ));
  assert!(f.auth.0.store.commit(batch).await.unwrap());
  assert!(restarted.oauth_access(&h, REST).await.is_err());
  grant["expires"] = json!(now());
  let mut batch = Batch::default();
  batch.writes.push((
    grant_key,
    Some(serde_json::to_vec(&grant).unwrap()),
  ));
  assert!(f.auth.0.store.commit(batch).await.unwrap());
  assert!(
    f.exchange(&refresh(
      pair["refresh_token"].as_str().unwrap()
    ))
    .await
    .1["error"]
      == "invalid_grant"
  );
  let code = f.authorize().await;
  let key = format!("auth/oauth/code/{}", hash(&code));
  let mut record: Value = serde_json::from_slice(
    &f.auth.0.store.get(&key).await.unwrap().unwrap(),
  )
  .unwrap();
  record["expires"] = json!(now());
  let mut batch = Batch::default();
  batch
    .writes
    .push((key, Some(serde_json::to_vec(&record).unwrap())));
  assert!(f.auth.0.store.commit(batch).await.unwrap());
  assert!(
    f.exchange(&exchange(&code)).await.1["error"]
      == "invalid_grant"
  );
}

#[tokio::test]
async fn scope_declaration_limits_consent_exchange_and_rotation()
 {
  let f = BrowserTest::new().await;
  let pending = f.authorize().await;
  let pair = f.issue().await;
  let refresh_token = pair["refresh_token"].as_str().unwrap();
  let mut restricted = metadata();
  restricted["scope"] = json!("documents:read another-service");
  f.remember(restricted);

  let (status, body) = f
    .call(&f.authorize_uri(), None, Some(&f.cookie), None)
    .await;
  assert_eq!(status, 400);
  assert!(
    serde_json::from_str::<Value>(&body).unwrap()["error"]
      == "invalid_scope"
  );
  assert!(
    f.exchange(&exchange(&pending)).await.1["error"]
      == "invalid_scope"
  );
  assert!(
    f.exchange(&refresh(refresh_token)).await.1["error"]
      == "invalid_scope"
  );
  let mut narrow = refresh(refresh_token);
  narrow.push(("scope", READ));
  let (status, rotated) = f.exchange(&narrow).await;
  assert_eq!(status, 200);
  assert!(rotated["scope"] == READ);
  let uri = f.authorize_uri().replace("+documents%3Awrite", "");
  assert_eq!(
    f.call(&uri, None, Some(&f.cookie), None).await.0,
    200
  );
}

#[tokio::test]
async fn renewal_needs_declaration_at_consent_and_exchange() {
  let f = BrowserTest::new().await;
  let body = f
    .call(&f.authorize_uri(), None, Some(&f.cookie), None)
    .await
    .1;
  assert!(body.contains("最長30日間"));
  let renewable = f.authorize().await;
  let pair = f.issue().await;

  let mut code_only = metadata();
  code_only.as_object_mut().unwrap().remove("grant_types");
  f.remember(code_only);
  let body = f
    .call(&f.authorize_uri(), None, Some(&f.cookie), None)
    .await
    .1;
  assert!(!body.contains("継続アクセス"));
  assert!(!body.contains("最長30日間"));
  let code_only = f.authorize().await;
  let (status, access) =
    f.exchange(&exchange(&renewable)).await;
  assert_eq!(status, 200);
  assert!(access.get("refresh_token").is_none());
  assert!(
    f.exchange(&refresh(
      pair["refresh_token"].as_str().unwrap()
    ))
    .await
    .1["error"]
      == "invalid_client"
  );

  f.remember(metadata());
  let (status, access) =
    f.exchange(&exchange(&code_only)).await;
  assert_eq!(status, 200);
  assert!(access.get("refresh_token").is_none());
}

#[tokio::test]
async fn loopback_code_binds_the_port_used_for_consent() {
  let f = BrowserTest::new().await;
  let registered = "http://127.0.0.1/auth/callback?app=test";
  let mut native = metadata();
  native["redirect_uris"] = json!([registered]);
  f.remember(native);
  let code = f.authorize().await;
  let mut wrong_port = exchange(&code);
  wrong_port
    .iter_mut()
    .find(|(k, _)| *k == "redirect_uri")
    .unwrap()
    .1 = registered;
  assert!(
    f.exchange(&wrong_port).await.1["error"] == "invalid_grant"
  );
  let (status, pair) = f.exchange(&exchange(&code)).await;
  assert_eq!(status, 200);
  assert_eq!(
    f.exchange(&refresh(
      pair["refresh_token"].as_str().unwrap()
    ))
    .await
    .0,
    200
  );
}

#[tokio::test]
async fn mcp_grants_are_read_only_and_audience_bound() {
  let f = BrowserTest::new().await;
  let uri = f.authorize_uri().replace("external", "mcp");
  let (status, body) =
    f.call(&uri, None, Some(&f.cookie), None).await;
  assert_eq!(status, 400);
  assert!(
    serde_json::from_str::<Value>(&body).unwrap()["error"]
      == "invalid_scope"
  );
  let uri = uri.replace("+documents%3Awrite", "");
  let (status, page) =
    f.call(&uri, None, Some(&f.cookie), None).await;
  assert_eq!(status, 200);
  let nonce = consent_nonce(&page);
  let code = f.approve(nonce).await;
  let mut p = exchange(&code);
  p.iter_mut().find(|(k, _)| *k == "resource").unwrap().1 =
    "https://localhost:8443/api/v1/mcp";
  let (status, pair) = f.exchange(&p).await;
  assert_eq!(status, 200);
  let h = bearer(pair["access_token"].as_str().unwrap());
  let grant = f.auth.oauth_access(&h, MCP).await.unwrap();
  assert!(grant.read && !grant.write && !grant.images);
  assert!(f.auth.oauth_access(&h, REST).await.is_err());
  let page = management_tests::manage(
    &f,
    Request::get("/integrations"),
    Some(&f.cookie),
  )
  .await
  .1;
  assert_eq!(page["total"], 1);
  assert!(
    page["items"][0]["resource"] == format!("{ORIGIN}{MCP}")
  );
  assert!(page["items"][0]["write"] == false);
  let revoked = management_tests::revoke_integrations(
    &f,
    json!({"all":true,"revision":page["revision"]}),
  )
  .await;
  assert!(revoked == (StatusCode::OK, json!({"revoked":1})));
  assert!(f.auth.oauth_access(&h, MCP).await.is_err());
}

#[tokio::test]
async fn image_scope_requires_document_read_and_is_audience_bound()
 {
  let f = BrowserTest::new().await;
  let mcp_resource = format!("{ORIGIN}{MCP}");
  for (resource, path, other, scope) in [
    (
      RESOURCE,
      REST,
      MCP,
      "documents:read documents:write images:read",
    ),
    (
      mcp_resource.as_str(),
      MCP,
      REST,
      "documents:read images:read",
    ),
  ] {
    for invalid in [IMAGES, "documents:write images:read"] {
      let uri = f.authorize_uri_for(resource, Some(invalid));
      let (status, body) =
        f.call(&uri, None, Some(&f.cookie), None).await;
      assert_eq!(status, 400);
      assert!(
        serde_json::from_str::<Value>(&body).unwrap()["error"]
          == "invalid_scope"
      );
    }
    let uri = f.authorize_uri_for(resource, Some(scope));
    let (status, page) =
      f.call(&uri, None, Some(&f.cookie), None).await;
    assert_eq!(status, 200);
    assert!(page.contains("画像の読み取り（原本・縮小版）"));
    let code = f.approve(consent_nonce(&page)).await;
    // The code cannot be exchanged with an injected scope or a different audience.
    let mut params = exchange(&code);
    params
      .iter_mut()
      .find(|(k, _)| *k == "resource")
      .unwrap()
      .1 = if path == REST {
      &mcp_resource
    } else {
      RESOURCE
    };
    assert!(
      f.exchange(&params).await.1["error"] == "invalid_grant"
    );
    params
      .iter_mut()
      .find(|(k, _)| *k == "resource")
      .unwrap()
      .1 = resource;
    params.push(("scope", READ));
    assert!(
      f.exchange(&params).await.1["error"] == "invalid_request"
    );
    params.pop();
    let (status, pair) = f.exchange(&params).await;
    assert_eq!(status, 200);
    assert!(pair["scope"] == scope);
    let h = bearer(pair["access_token"].as_str().unwrap());
    let access = f.auth.oauth_access(&h, path).await.unwrap();
    assert!(
      access.read && access.images && !access.batch_export
    );
    assert!(access.write == (path == REST));
    assert!(f.auth.oauth_access(&h, other).await.is_err());
    let id = access.grant_id.strip_prefix("oauth:").unwrap();
    let detail_path = format!("/integrations/oauth/{id}");
    for (endpoint, list_key) in
      [("/oauth-grants", "grants"), ("/integrations", "items")]
    {
      let (status, rows) = management_tests::manage(
        &f,
        Request::get(endpoint),
        Some(&f.cookie),
      )
      .await;
      assert_eq!(status, 200);
      let row = rows[list_key]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == id)
        .unwrap();
      assert!(row["images"] == true);
    }
    let (_, detail) = management_tests::manage(
      &f,
      Request::get(&detail_path),
      Some(&f.cookie),
    )
    .await;
    assert!(detail["images"] == true);

    let mut rotate =
      refresh(pair["refresh_token"].as_str().unwrap());
    rotate
      .iter_mut()
      .find(|(k, _)| *k == "resource")
      .unwrap()
      .1 = if path == REST {
      &mcp_resource
    } else {
      RESOURCE
    };
    assert!(
      f.exchange(&rotate).await.1["error"] == "invalid_grant"
    );
    rotate
      .iter_mut()
      .find(|(k, _)| *k == "resource")
      .unwrap()
      .1 = resource;
    // An omitted scope retains the approved image permission.
    let (status, retained) = f.exchange(&rotate).await;
    assert_eq!(status, 200);
    assert!(retained["scope"] == scope);
    let h = bearer(retained["access_token"].as_str().unwrap());
    let guard = f.auth.oauth_access(&h, path).await.unwrap();
    assert!(guard.images);
    assert!(
      !f.auth
        .0
        .store
        .commit(Batch {
          checks: access.checks,
          writes: vec![]
        })
        .await
        .unwrap()
    );

    let mut rotate =
      refresh(retained["refresh_token"].as_str().unwrap());
    rotate
      .iter_mut()
      .find(|(k, _)| *k == "resource")
      .unwrap()
      .1 = resource;
    rotate.push(("scope", IMAGES));
    assert!(
      f.exchange(&rotate).await.1["error"] == "invalid_scope"
    );
    rotate.last_mut().unwrap().1 = READ;
    let (status, narrowed) = f.exchange(&rotate).await;
    assert_eq!(status, 200);
    assert!(narrowed["scope"] == READ);
    assert!(
      !f.auth
        .0
        .store
        .commit(Batch {
          checks: guard.checks,
          writes: vec![]
        })
        .await
        .unwrap()
    );
    let h = bearer(narrowed["access_token"].as_str().unwrap());
    assert!(
      !f.auth.oauth_access(&h, path).await.unwrap().images
    );
    let mut rotate =
      refresh(narrowed["refresh_token"].as_str().unwrap());
    rotate
      .iter_mut()
      .find(|(k, _)| *k == "resource")
      .unwrap()
      .1 = resource;
    rotate.push(("scope", "documents:read images:read"));
    assert!(
      f.exchange(&rotate).await.1["error"] == "invalid_scope"
    );
    let (_, detail) = management_tests::manage(
      &f,
      Request::get(&detail_path),
      Some(&f.cookie),
    )
    .await;
    assert!(detail["images"] == false);
    for (endpoint, list_key) in
      [("/oauth-grants", "grants"), ("/integrations", "items")]
    {
      let (_, rows) = management_tests::manage(
        &f,
        Request::get(endpoint),
        Some(&f.cookie),
      )
      .await;
      let row = rows[list_key]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == id)
        .unwrap();
      assert!(row["images"] == false);
    }
    let revoked = management_tests::revoke_integrations(
      &f,
      json!({"items":[{"kind":"oauth","id":id}]}),
    )
    .await;
    assert!(revoked == (StatusCode::OK, json!({"revoked":1})));
    assert!(f.auth.oauth_access(&h, path).await.is_err());
    assert!(
      f.exchange(&rotate).await.1["error"] == "invalid_grant"
    );
  }
}

#[tokio::test]
async fn image_scope_obeys_client_ceiling_at_consent_exchange_and_refresh()
 {
  let f = BrowserTest::new().await;
  let scope = "documents:read images:read";
  let uri = f.authorize_uri_for(RESOURCE, Some(scope));
  let mut allowed = metadata();
  allowed["scope"] = json!(scope);
  f.remember(allowed.clone());
  let (_, page) =
    f.call(&uri, None, Some(&f.cookie), None).await;
  let code = f.approve(consent_nonce(&page)).await;
  let (_, page) =
    f.call(&uri, None, Some(&f.cookie), None).await;
  let pending = f.approve(consent_nonce(&page)).await;
  let (status, pair) = f.exchange(&exchange(&code)).await;
  assert_eq!(status, 200);
  let h = bearer(pair["access_token"].as_str().unwrap());
  assert!(f.auth.oauth_access(&h, REST).await.unwrap().images);

  let mut restricted = metadata();
  restricted["scope"] = json!(READ);
  f.remember(restricted);
  let (status, body) =
    f.call(&uri, None, Some(&f.cookie), None).await;
  assert_eq!(status, 400);
  assert!(
    serde_json::from_str::<Value>(&body).unwrap()["error"]
      == "invalid_scope"
  );
  assert!(
    f.exchange(&exchange(&pending)).await.1["error"]
      == "invalid_scope"
  );
  let mut rotate =
    refresh(pair["refresh_token"].as_str().unwrap());
  assert!(
    f.exchange(&rotate).await.1["error"] == "invalid_scope"
  );
  rotate.push(("scope", READ));
  let (status, pair) = f.exchange(&rotate).await;
  assert_eq!(status, 200);
  assert!(pair["scope"] == READ);
  f.remember(allowed);
  let mut rotate =
    refresh(pair["refresh_token"].as_str().unwrap());
  rotate.push(("scope", scope));
  assert!(
    f.exchange(&rotate).await.1["error"] == "invalid_scope"
  );

  // Explicit image grants can also be revoked before narrowing.
  let (status, pair) = f.exchange(&exchange(&pending)).await;
  assert_eq!(status, 200);
  let h = bearer(pair["access_token"].as_str().unwrap());
  let guard = f.auth.oauth_access(&h, REST).await.unwrap();
  assert!(guard.images);
  let revoke = [
    ("client_id", CLIENT),
    ("token", pair["refresh_token"].as_str().unwrap()),
  ];
  assert_eq!(
    f.call("/oauth/revoke", Some(&revoke), None, None)
      .await
      .0,
    200
  );
  assert!(f.auth.oauth_access(&h, REST).await.is_err());
  assert!(
    !f.auth
      .0
      .store
      .commit(Batch {
        checks: guard.checks,
        writes: vec![]
      })
      .await
      .unwrap()
  );
}

#[tokio::test]
async fn legacy_oauth_code_and_indexed_grant_cannot_gain_image_or_batch_scope()
 {
  let f = BrowserTest::new().await;
  let uri = f.authorize_uri_for(RESOURCE, None);
  let (status, page) =
    f.call(&uri, None, Some(&f.cookie), None).await;
  assert_eq!(status, 200);
  assert!(!page.contains("画像の読み取り"));
  assert!(!page.contains("文書の一括取得"));
  let code = f.approve(consent_nonce(&page)).await;
  let store = &f.auth.0.store;
  let mut batch = Batch::default();
  for (key, raw) in
    store.scan("auth/oauth/code/").await.unwrap()
  {
    let mut legacy: Value =
      serde_json::from_slice(&raw).unwrap();
    let scopes =
      legacy["auth"]["scopes"].as_object_mut().unwrap();
    scopes.remove("images");
    scopes.remove("batch_export");
    batch
      .writes
      .push((key, Some(serde_json::to_vec(&legacy).unwrap())));
  }
  assert!(store.commit(batch).await.unwrap());
  let (status, pair) = f.exchange(&exchange(&code)).await;
  assert_eq!(status, 200);
  assert!(pair["scope"] == READ);
  management_tests::manage(
    &f,
    Request::get("/integrations"),
    Some(&f.cookie),
  )
  .await;
  let mut batch = Batch::default();
  for prefix in [
    grants::GRANT_PREFIX,
    grants::OWNER_PREFIX,
    "auth/integrations/owner/",
  ] {
    for (key, raw) in store.scan(prefix).await.unwrap() {
      let mut legacy: Value =
        serde_json::from_slice(&raw).unwrap();
      let scope = match prefix {
        grants::GRANT_PREFIX => &mut legacy["scopes"],
        grants::OWNER_PREFIX => &mut legacy,
        _ => &mut legacy["item"],
      };
      scope.as_object_mut().unwrap().remove("images");
      scope.as_object_mut().unwrap().remove("batch_export");
      batch.writes.push((
        key,
        Some(serde_json::to_vec(&legacy).unwrap()),
      ));
    }
  }
  assert!(store.commit(batch).await.unwrap());
  let h = bearer(pair["access_token"].as_str().unwrap());
  let access = f.auth.oauth_access(&h, REST).await.unwrap();
  assert!(
    access.read && !access.images && !access.batch_export
  );
  let id = access.grant_id.strip_prefix("oauth:").unwrap();
  for (endpoint, list_key) in
    [("/oauth-grants", "grants"), ("/integrations", "items")]
  {
    let (_, rows) = management_tests::manage(
      &f,
      Request::get(endpoint),
      Some(&f.cookie),
    )
    .await;
    assert!(rows[list_key][0]["images"] == false);
    assert!(rows[list_key][0]["batch_export"] == false);
  }
  let (_, detail) = management_tests::manage(
    &f,
    Request::get(format!("/integrations/oauth/{id}")),
    Some(&f.cookie),
  )
  .await;
  assert!(detail["images"] == false);
  let mut rotate =
    refresh(pair["refresh_token"].as_str().unwrap());
  rotate.push(("scope", "documents:read images:read"));
  assert!(
    f.exchange(&rotate).await.1["error"] == "invalid_scope"
  );
  rotate.last_mut().unwrap().1 =
    "documents:read documents:batch-read";
  assert!(
    f.exchange(&rotate).await.1["error"] == "invalid_scope"
  );
  rotate.pop();
  let (status, next) = f.exchange(&rotate).await;
  assert_eq!(status, 200);
  assert!(next["scope"] == READ);
  let h = bearer(next["access_token"].as_str().unwrap());
  assert!(!f.auth.oauth_access(&h, REST).await.unwrap().images);
}

#[tokio::test]
async fn batch_scope_requires_consent_read_and_client_support()
{
  let f = BrowserTest::new().await;
  let off = Auth::unmeasured_for_test(
    f.auth.0.store.clone(),
    serde_json::from_value(
      json!({"public_origin":ORIGIN,"rp_id":"localhost"}),
    )
    .unwrap(),
  )
  .unwrap();
  let mcp = format!("{ORIGIN}{MCP}");
  for (resource, path, scope) in [
    (
      RESOURCE,
      REST,
      "documents:read documents:write images:read documents:batch-read",
    ),
    (mcp.as_str(), MCP, "documents:read documents:batch-read"),
  ] {
    let mut allowed = metadata();
    allowed["scope"] = json!(scope);
    f.remember(allowed.clone());
    for invalid in
      [BATCH_READ, "documents:write documents:batch-read"]
    {
      let uri = f.authorize_uri_for(resource, Some(invalid));
      let (status, body) =
        f.call(&uri, None, Some(&f.cookie), None).await;
      assert_eq!(status, 400);
      assert!(
        serde_json::from_str::<Value>(&body).unwrap()["error"]
          == "invalid_scope"
      );
    }
    let uri = f.authorize_uri_for(resource, Some(scope));
    let (status, page) =
      f.call(&uri, None, Some(&f.cookie), None).await;
    assert_eq!(status, 200);
    assert!(page.contains("文書の一括取得"));
    let code = f.approve(consent_nonce(&page)).await;
    let params = for_resource(exchange(&code), resource);

    let mut restricted = metadata();
    restricted["scope"] = json!(
      scope.strip_suffix(" documents:batch-read").unwrap()
    );
    f.remember(restricted.clone());
    let (status, body) =
      f.call(&uri, None, Some(&f.cookie), None).await;
    assert_eq!(status, 400);
    assert!(
      serde_json::from_str::<Value>(&body).unwrap()["error"]
        == "invalid_scope"
    );
    assert!(
      f.exchange(&params).await.1["error"] == "invalid_scope"
    );
    f.remember(allowed.clone());
    let (status, pair) = f.exchange(&params).await;
    assert_eq!(status, 200);
    assert!(pair["scope"] == scope);
    let headers =
      bearer(pair["access_token"].as_str().unwrap());
    let access =
      f.auth.oauth_access(&headers, path).await.unwrap();
    assert!(access.batch_export && access.read);
    assert!(access.images == (path == REST));
    let disabled =
      off.oauth_access(&headers, path).await.unwrap();
    assert!(disabled.read && !disabled.batch_export);
    let id = access.grant_id.strip_prefix("oauth:").unwrap();
    let detail_path = format!("/integrations/oauth/{id}");
    let (_, detail) = management_tests::manage(
      &f,
      Request::get(&detail_path),
      Some(&f.cookie),
    )
    .await;
    assert!(detail["batch_export"] == true);

    let rotate = for_resource(
      refresh(pair["refresh_token"].as_str().unwrap()),
      resource,
    );
    let (status, retained) = f.exchange(&rotate).await;
    assert_eq!(status, 200);
    assert!(retained["scope"] == scope);
    let mut rotate = for_resource(
      refresh(retained["refresh_token"].as_str().unwrap()),
      resource,
    );
    f.remember(restricted);
    assert!(
      f.exchange(&rotate).await.1["error"] == "invalid_scope"
    );
    rotate.push(("scope", READ));
    let (status, narrowed) = f.exchange(&rotate).await;
    assert_eq!(status, 200);
    assert!(narrowed["scope"] == READ);
    let headers =
      bearer(narrowed["access_token"].as_str().unwrap());
    assert!(
      !f.auth
        .oauth_access(&headers, path)
        .await
        .unwrap()
        .batch_export
    );
    let (_, detail) = management_tests::manage(
      &f,
      Request::get(&detail_path),
      Some(&f.cookie),
    )
    .await;
    assert!(detail["batch_export"] == false);
    f.remember(allowed);
    let mut rotate = for_resource(
      refresh(narrowed["refresh_token"].as_str().unwrap()),
      resource,
    );
    rotate
      .push(("scope", "documents:read documents:batch-read"));
    assert!(
      f.exchange(&rotate).await.1["error"] == "invalid_scope"
    );
  }
}

#[cfg(unix)]
mod audited {
  use super::*;
  use crate::observation_tests::{
    AuditFixture, FaultStore, operation, verified,
  };
  use sousarc_logging::{Code, Outcome, Relation, Stage};
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;
  use std::sync::atomic::Ordering::SeqCst;

  #[tokio::test]
  async fn consent_conflict_retries_one_batch_and_reuse_revokes_once()
   {
    let store = Arc::new(FaultStore::default());
    let config = serde_json::from_value(
      json!({"public_origin":ORIGIN,"rp_id":"localhost"}),
    )
    .unwrap();
    let fixture =
      AuditFixture::new(store.clone(), config).await;
    let f = BrowserTest::seed(fixture.auth.clone(), None).await;
    let nonce = f.nonce().await;
    store.conflict.store(true, SeqCst);
    let code = f.approve(&nonce).await;
    assert_eq!(store.commits.load(SeqCst), 2);
    let replay = f
      .call(
        "/oauth/authorize",
        Some(&decision(&nonce, BOOK)),
        Some(&f.cookie),
        Some(ORIGIN),
      )
      .await;
    assert_eq!(replay.0, 403);
    let (status, pair) = f.exchange(&exchange(&code)).await;
    assert_eq!(status, 200);
    let refresh_value = pair["refresh_token"].as_str().unwrap();
    let (status, renewed) =
      f.exchange(&refresh(refresh_value)).await;
    assert_eq!(status, 200);
    assert_eq!(
      f.exchange(&refresh(refresh_value)).await.0,
      400
    );
    assert_eq!(f.exchange(&exchange(&code)).await.0, 400);
    let access = renewed["access_token"].as_str().unwrap();
    assert!(
      f.auth
        .oauth_access(&bearer(access), REST)
        .await
        .is_err()
    );
    let invalid = [("client_id", CLIENT), ("token", access)];
    assert_eq!(
      f.call("/oauth/revoke", Some(&invalid), None, None)
        .await
        .0,
      200
    );
    let rows = fixture.rows().await;
    let consent = operation(&rows, Operation::OauthConsent);
    assert_eq!(consent.len(), 2);
    assert_eq!(
      consent
        .iter()
        .filter(|r| r.actor_hash.is_some())
        .count(),
      1
    );
    let reuse = operation(&rows, Operation::OauthReuse);
    assert_eq!(reuse.len(), 1);
    assert_eq!(reuse[0].outcome, Some(Outcome::Success));
    assert!(reuse[0].actor_hash.is_none());
    for op in
      [Operation::OauthExchange, Operation::OauthRefresh]
    {
      let attempts = operation(&rows, op);
      assert_eq!(attempts.len(), 2);
      assert!(attempts.iter().all(|r| r.actor_hash.is_none()));
      assert!(
        attempts
          .iter()
          .any(|r| r.outcome == Some(Outcome::Success))
      );
      let denied = attempts
        .iter()
        .find(|r| r.outcome == Some(Outcome::Denied))
        .unwrap();
      assert!(denied.code == Some(Code::ReplayDetected));
      if op == Operation::OauthRefresh {
        assert!(denied.refs.as_ref().unwrap().iter().any(
          |link| {
            link.relation == Relation::CausedBy
              && link.log_event_id == reuse[0].log_event_id
          }
        ));
      }
    }
    let revoked = operation(&rows, Operation::OauthRevoke);
    assert_eq!(revoked.len(), 1);
    assert_eq!(revoked[0].stage, Some(Stage::Unchanged));
    assert!(revoked[0].actor_hash.is_none());
    fixture.check_private(&[
      &nonce,
      &code,
      refresh_value,
      access,
      CLIENT,
      CALLBACK,
      BOOK,
      &f.cookie,
      VERIFIER,
    ]);
  }

  #[tokio::test]
  async fn consent_is_consumed_even_when_audit_rejects_issuance()
   {
    let dir = tempfile::tempdir().unwrap();
    let store =
      sousarc_fjall::open(&dir.path().join("db")).unwrap();
    let config = serde_json::from_value(
      json!({"public_origin":ORIGIN,"rp_id":"localhost"}),
    )
    .unwrap();
    let fixture =
      AuditFixture::new(store.clone(), config).await;
    let f =
      BrowserTest::seed(fixture.auth.clone(), Some(dir)).await;
    let nonce = f.nonce().await;
    fixture.lose_keys();
    for status in [503, 403] {
      let result = f
        .call(
          "/oauth/authorize",
          Some(&decision(&nonce, BOOK)),
          Some(&f.cookie),
          Some(ORIGIN),
        )
        .await;
      assert!(result.0 == status);
    }
    assert!(
      store.scan("auth/oauth/code/").await.unwrap().is_empty()
    );
    let rows = fixture.rows().await;
    assert!(
      operation(&rows, Operation::OauthConsent)
        .iter()
        .all(|r| r.actor_hash.is_none()
          && r.outcome != Some(Outcome::Success))
    );
    fixture.check_private(&[&nonce, &f.cookie, CLIENT]);
  }

  #[tokio::test]
  async fn owner_revoke_and_code_replay_use_distinct_attribution()
   {
    let store = Arc::new(FaultStore::default());
    let config = serde_json::from_value(
      json!({"public_origin":ORIGIN,"rp_id":"localhost"}),
    )
    .unwrap();
    let fixture = AuditFixture::new(store, config).await;
    let f = BrowserTest::seed(fixture.auth.clone(), None).await;
    let code = f.authorize().await;
    assert_eq!(f.exchange(&exchange(&code)).await.0, 200);
    assert_eq!(f.exchange(&exchange(&code)).await.0, 400);
    let token = f.issue().await;
    let access = f
      .auth
      .oauth_access(
        &bearer(token["access_token"].as_str().unwrap()),
        REST,
      )
      .await
      .unwrap();
    let id = access.grant_id.strip_prefix("oauth:").unwrap();
    let request =
      Request::delete(format!("/oauth-grants/{id}"))
        .header(header::ORIGIN, ORIGIN)
        .header("x-sousarc-csrf", "1");
    assert_eq!(
      management_tests::manage(&f, request, Some(&f.cookie))
        .await
        .0,
      204
    );
    let rows = fixture.rows().await;
    assert!(
      operation(&rows, Operation::OauthReuse)[0]
        .actor_hash
        .is_none()
    );
    let owner = verified(&rows, Operation::OauthRevoke);
    assert!(
      operation(&rows, Operation::OauthConsent)
        .iter()
        .all(|r| r.actor_hash == owner.actor_hash)
    );
    fixture.check_private(&[
      &code,
      id,
      &f.cookie,
      &access.user.key,
    ]);
  }
}

#[cfg(unix)]
#[tokio::test]
#[ignore = "requires a disposable PostgreSQL schema in SOUSARC_TEST_POSTGRES_URL"]
async fn postgres_audited_consent_and_replay() {
  use crate::observation_tests::{
    AuditFixture, operation, verified,
  };
  let url = std::env::var("SOUSARC_TEST_POSTGRES_URL").unwrap();
  let store = sousarc_postgres::open(&url)
    .await
    .unwrap_or_else(|_| panic!("test database unavailable"));
  let config = serde_json::from_value(
    json!({"public_origin":ORIGIN,"rp_id":"localhost"}),
  )
  .unwrap();
  let fixture = AuditFixture::new(store, config).await;
  let f = BrowserTest::seed(fixture.auth.clone(), None).await;
  let code = f.authorize().await;
  assert_eq!(f.exchange(&exchange(&code)).await.0, 200);
  assert_eq!(f.exchange(&exchange(&code)).await.0, 400);
  let rows = fixture.rows().await;
  verified(&rows, Operation::OauthConsent);
  assert_eq!(operation(&rows, Operation::OauthReuse).len(), 1);
  assert_eq!(
    operation(&rows, Operation::OauthExchange).len(),
    2
  );
  fixture.check_private(&[&code, &f.cookie, CLIENT, CALLBACK]);
}
