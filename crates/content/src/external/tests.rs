mod batch;
mod resolution;
use super::*;
use crate::search_cache::SnapshotCache;
use axum::{
  Json,
  body::{Body, Bytes, to_bytes},
  http::{HeaderMap, header},
};
use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use std::{
  num::NonZeroU32,
  sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
  },
};
use tower::ServiceExt;
use uuid::Uuid;

const KEY: &str = "0193dea2-2bf5-7404-bc1e-d95f336cf09d";
const CHILD: &str = "0193dea2-2bf5-7404-bc1e-d95f336cf09e";
const OWNER: &str = "0193dea2-2bf5-7404-bc1e-d95f336cf09f";
const OTHER: &str = "0193dea2-2bf5-7404-bc1e-d95f336cf090";
const PARENT: &str = "0193dea2-2bf5-7404-bc1e-d95f336cf091";
const ROOT: &str = "AAAAAAAAAAA";
const PARAGRAPH: &str = "AAAAAAAAAAE";

#[derive(Default)]
struct Authority {
  reads: AtomicUsize,
  references: resolution::Dependencies,
  batch: batch::Export,
  generation: AtomicUsize,
  hidden: AtomicBool,
  empty: AtomicBool,
  oversized: AtomicBool,
  navigation: Mutex<Vec<(String, Uri)>>,
  relation_reply: Mutex<Option<(StatusCode, Value)>>,
  writes: Mutex<Vec<(String, Value)>>,
  legacy_title: Mutex<Option<String>>,
  annotated_body: Mutex<Option<Value>>,
  image_links: Mutex<Vec<(String, Value)>>,
  image_links_conflict: AtomicBool,
  current: AtomicBool,
  session_touches: AtomicUsize,
}

fn entry(key: &str, title: &str) -> Value {
  json!({"key":key,"kind":"page","id":null,"title":title,"parent":null,"workshop":null,"scope":null})
}
fn doc() -> Value {
  json!({"schema_version":9,"doc-root":{"type":"section","anchor":ROOT,"heading":{"level":1,"title":"Title"},"children":[{"type":"paragraph","key":PARAGRAPH,"children":[]}]}})
}
fn denied() -> Response {
  (
    StatusCode::UNAUTHORIZED,
    [(header::WWW_AUTHENTICATE, "Bearer realm=\"test\"")],
    Json(json!({"error":"unauthorized"})),
  )
    .into_response()
}
fn credential<'a>(
  channel: &str,
  headers: &'a HeaderMap,
) -> Option<(&'a str, &'static str)> {
  assert!(!headers.contains_key("x-client-secret"));
  if channel == "session" {
    assert!(!headers.contains_key(header::AUTHORIZATION));
    return (headers.get("cookie")? == "s=owner"
      && headers.get("origin")? == "https://test.local"
      && headers.get("x-sousarc-csrf")? == "1")
      .then_some(("browser", OWNER));
  }
  for name in ["cookie", "x-sousarc-csrf"] {
    assert!(!headers.contains_key(name));
  }
  if headers
    .get("origin")
    .is_some_and(|v| v != "https://test.local")
  {
    return None;
  }
  let grant = headers
    .get("authorization")?
    .to_str()
    .ok()?
    .strip_prefix("Bearer ")?;
  match grant {
    "grant1" | "grant2" | "writer" | "annotated" => {
      Some((grant, OWNER))
    }
    "other" => Some((grant, OTHER)),
    _ => None,
  }
}

async fn authority(
  State(a): State<Arc<Authority>>,
  req: Request,
) -> Response {
  let path = req.uri().path().to_owned();
  if path == "/api/v1/search" {
    return Json(json!({"legacy":true})).into_response();
  }
  let (channel, resource) = path
    .strip_prefix("/internal/external/")
    .unwrap()
    .split_once('/')
    .unwrap();
  assert!(matches!(channel, "rest" | "mcp" | "session"));
  let Some((grant, owner)) = credential(channel, req.headers())
  else {
    return denied();
  };
  let grant = grant.to_owned();
  if resource == "principal" {
    return Json(json!({"user_key":owner,"public_origin":"https://test.local","grant_id":if grant == "other" { "grant1" } else { grant.as_str() },"read":grant!="writer","write":grant!="grant2","images":grant=="annotated","sessions":grant=="annotated","batch_export":a.batch.allowed.load(SeqCst)})).into_response();
  }
  if resource.starts_with("document-exports") {
    return a.batch.respond(resource, req).await;
  }
  let version = a.generation.load(SeqCst).to_string();
  let v =
    json!({"key":KEY,"version":version,"revision":version});
  if resource == "sessions/desk:YQ/position" {
    assert_eq!(grant, "annotated");
    let current = a.current.load(SeqCst).then(|| json!({
      "key":KEY,"kind":"page","title":"Current",
      "heading_id":ssdf::heading_id(KEY.parse().unwrap(), &annotation_key(4)).unwrap(),
    }));
    return Json(json!({"session_code":"desk:YQ","revision":7,"idle_seconds":60,
      "expires_at":600,"current":current,"can_back":false,"can_forward":false})).into_response();
  }
  if resource == "sessions/desk:YQ/touch" {
    assert_eq!(req.method(), Method::PATCH);
    let body = to_bytes(req.into_body(), SMALL).await.unwrap();
    assert_eq!(
      serde_json::from_slice::<Value>(&body).unwrap(),
      json!({"base_revision":7})
    );
    a.session_touches.fetch_add(1, SeqCst);
    return StatusCode::NO_CONTENT.into_response();
  }
  if resource == "resolve" {
    let bytes = to_bytes(req.into_body(), SMALL).await.unwrap();
    let locator: Locator =
      serde_json::from_slice(&bytes).unwrap();
    if locator.key.as_deref() == Some(CHILD) {
      return Json(json!({"key":CHILD,"version":version,"revision":version})).into_response();
    }
    return Json(v).into_response();
  }
  if a.hidden.load(SeqCst) {
    return (
      StatusCode::NOT_FOUND,
      Json(json!({"error":"not_found"})),
    )
      .into_response();
  }
  if resource.starts_with("documents/01900123-4567-7000-8001-")
  {
    return a.references.large(resource, req.uri());
  }
  if resource
    .starts_with(&format!("documents/{}/", resolution::SOURCE))
    || resource.starts_with(&format!(
      "documents/{}/",
      resolution::MISSING
    ))
  {
    return a
      .references
      .read(&a, resource, &grant, channel, req)
      .await;
  }
  if resource == format!("documents/{KEY}/version") {
    return Json(v).into_response();
  }
  if resource == format!("documents/{KEY}/snapshot") {
    a.reads.fetch_add(1, SeqCst);
    if a.oversized.load(SeqCst) {
      let (mut tx, rx) = tokio::io::duplex(32768);
      tokio::spawn(async move {
        use tokio::io::AsyncWriteExt;
        let _ = tx
          .write_all(&vec![
            b' ';
            snapshot::transfer_limit(SMALL) + 1
          ])
          .await;
      });
      return Body::from_stream(
        tokio_util::io::ReaderStream::new(rx),
      )
      .into_response();
    }
    let mut snapshot = v;
    snapshot["metadata"] = json!({"entry":entry(KEY,&grant),"breadcrumbs":[],"tags":[],"summary":null});
    snapshot["body"] = if a.empty.load(SeqCst) {
      Value::Null
    } else {
      a.annotated_body
        .lock()
        .unwrap()
        .clone()
        .unwrap_or_else(doc)
    };
    return Json(snapshot).into_response();
  }
  if resource == format!("documents/{KEY}/image-links") {
    assert_eq!(grant, "annotated");
    assert_eq!(req.method(), Method::QUERY);
    let body = to_bytes(req.into_body(), SMALL).await.unwrap();
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["revision"], version);
    a.image_links
      .lock()
      .unwrap()
      .push((channel.to_owned(), body.clone()));
    if a.image_links_conflict.load(SeqCst) {
      return (
        StatusCode::CONFLICT,
        Json(json!({"error":"revision_conflict"})),
      )
        .into_response();
    }
    let nodes: Vec<_> = body["nodes"]
      .as_array()
      .unwrap()
      .iter()
      .filter(|n| {
        **n == annotation_key(3) || **n == annotation_key(7)
      })
      .cloned()
      .collect();
    return Json(json!({"revision":version,"nodes":nodes}))
      .into_response();
  }
  if resource
    == format!("documents/{KEY}/images/{}", annotation_key(3))
  {
    assert_eq!(channel, "rest");
    assert_eq!(grant, "annotated");
    assert_eq!(req.method(), Method::GET);
    let data = match req.uri().query().unwrap() {
      "revision=0&variant=vision" => "preview",
      "revision=0&variant=stored" => "original",
      _ => panic!("unexpected image variant"),
    };
    return ([(header::CONTENT_TYPE, "image/png")], data)
      .into_response();
  }
  if let Some((key, operation @ ("summary" | "relations"))) =
    resource
      .strip_prefix("documents/")
      .and_then(|s| s.split_once('/'))
  {
    assert_eq!(req.method(), Method::GET);
    a.navigation
      .lock()
      .unwrap()
      .push((channel.to_owned(), req.uri().clone()));
    assert_ne!(grant, "writer");
    // This grant belongs to the same owner but cannot read this document.
    if grant == "grant2" {
      return (
        StatusCode::NOT_FOUND,
        Json(json!({"error":"not_found"})),
      )
        .into_response();
    }
    let query: std::collections::HashMap<_, _> =
      url::form_urlencoded::parse(
        req.uri().query().unwrap_or_default().as_bytes(),
      )
      .collect();
    assert!(query.keys().all(|name| matches!(
      name.as_ref(),
      "include" | "limit" | "relation" | "cursor" | "hops"
    )));
    if operation == "summary" {
      return Json(json!({
        "key":key,"revision":version,"kind":"page","title":"Current",
        "id":"written-id","summary":"One line",
        "description":{"format":"markdown","text":"**Overview**"},
        "snippet":{"type":"body_lead","text":"First line"},
      })).into_response();
    }
    if query
      .get("cursor")
      .is_some_and(|value| value == "stale")
    {
      return (
        StatusCode::CONFLICT,
        Json(json!({"error":"stale_cursor"})),
      )
        .into_response();
    }
    if let Some((status, reply)) =
      a.relation_reply.lock().unwrap().clone()
    {
      return (status, Json(reply)).into_response();
    }
    let mut page = if key == KEY {
      json!({
        "items":[{"key":CHILD,"kind":"page","title":"Child","revision":"internal",
          "summary":"One line","description":{"format":"markdown","text":"**Overview**"},
          "snippet":{"type":"body_lead","text":"First line"}}],
        "next_cursor":"next&relation=tags",
      })
    } else {
      json!({"items":[]})
    };
    if query
      .get("relation")
      .is_some_and(|value| value == "hierarchy")
    {
      page["parent"] = if key == KEY {
        json!({"key":PARENT,"kind":"book","title":"Parent"})
      } else {
        Value::Null
      };
    }
    return Json(page).into_response();
  }
  let bytes =
    to_bytes(req.into_body(), SMALL * 8).await.unwrap();
  let body: Value = serde_json::from_slice(&bytes).unwrap();
  if resource == "search" {
    if body["query"] == "child" {
      return Json(json!({"hits":[{"entry":entry(CHILD,"Child"),"field":"title","anchor":null,"snippet":"Child","score":0.75}],"node_hits":[],"incomplete":false})).into_response();
    }
    let node_hits = if body["query"] == "title" {
      json!([])
    } else {
      json!([{"document_key":KEY,"node_handle":PARAGRAPH,"snippet":"body","field":"body","score":0.5}])
    };
    return Json(json!({"hits":[{"entry":entry(KEY,"Found"),"field":"title","anchor":null,"snippet":"title","score":0.75}],"node_hits":node_hits,"incomplete":true})).into_response();
  }
  a.writes
    .lock()
    .unwrap()
    .push((resource.to_owned(), body.clone()));
  if body["base_revision"] == "stale" {
    return (
      StatusCode::CONFLICT,
      Json(json!({"error":"revision_conflict"})),
    )
      .into_response();
  }
  if resource == "pages" {
    let title = body["title"].as_str().unwrap();
    return (
      StatusCode::CREATED,
      Json(
        json!({"entry":entry(CHILD,title),"revision":"one"}),
      ),
    )
      .into_response();
  }
  if resource.ends_with("/nodes")
    && body["request_id"] == "many"
  {
    let keys: serde_json::Map<_, _> = body["operations"]
      .as_array()
      .unwrap()
      .iter()
      .map(|op| {
        (
          op["node"]["key"].as_str().unwrap().to_owned(),
          json!(PARAGRAPH),
        )
      })
      .collect();
    return Json(json!({"revision":"two","node_keys":keys}))
      .into_response();
  }
  let json = if resource.ends_with("/node-reservations") {
    json!({"temp_ids":["temp"],"expires_at":1})
  } else if resource.ends_with("/nodes") {
    json!({"revision":"two","node_keys":{"temp":ROOT}})
  } else {
    let legacy = a.legacy_title.lock().unwrap();
    let title = body["title"]
      .as_str()
      .or(legacy.as_deref())
      .unwrap_or("Updated");
    json!({"entry":entry(KEY,title),"revision":"three"})
  };
  Json(json).into_response()
}

struct Fixture {
  up: Upstream,
  a: Arc<Authority>,
  server: tokio::task::JoinHandle<()>,
}
impl Drop for Fixture {
  fn drop(&mut self) {
    self.server.abort();
  }
}
impl Fixture {
  async fn start() -> Self {
    let listener =
      tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let origin =
      format!("http://{}", listener.local_addr().unwrap());
    let a = Arc::new(Authority::default());
    let router =
      Router::new().fallback(authority).with_state(a.clone());
    let server = tokio::spawn(async move {
      axum::serve(listener, router).await.unwrap()
    });
    let up = Upstream {
      origin,
      public_path: Default::default(),
      client: reqwest::Client::builder()
        .no_proxy()
        .build()
        .unwrap(),
      document_limit: SMALL,
      image_request_limit: SMALL,
      max_relation_hops:
        sousarc_model::external::default_max_relation_hops(),
      snapshots: SnapshotCache::default(),
      handles: HandleStore::temporary(),
      dictionary: None,
    };
    Self { up, a, server }
  }
  async fn send(
    &self,
    grant: &str,
    method: Method,
    path: &str,
    body: Value,
  ) -> Response {
    self.on(routes(), grant, method, path, body).await
  }
  async fn on(
    &self,
    router: Router<Upstream>,
    grant: &str,
    method: Method,
    path: &str,
    body: Value,
  ) -> Response {
    let body = if body.is_null() {
      Body::empty()
    } else {
      Body::from(serde_json::to_vec(&body).unwrap())
    };
    let req = Request::builder()
      .method(method)
      .uri(path)
      .header("authorization", format!("Bearer {grant}"))
      .header("content-type", JSON)
      .header("origin", "https://test.local")
      .header("host", "test.local")
      .header("cookie", "s=owner")
      .header("x-sousarc-csrf", "1")
      .header("x-client-secret", "must-stay-local")
      .body(body)
      .unwrap();
    router
      .with_state(self.up.clone())
      .oneshot(req)
      .await
      .unwrap()
  }
  async fn issue(&self, grant: &str) -> String {
    let r = self
      .send(grant, Method::POST, "/handles", json!({"key":KEY}))
      .await;
    let value = success(r).await;
    assert_eq!(value["key"], KEY);
    value["handle"].as_str().unwrap().to_owned()
  }
  async fn get(&self, grant: &str, path: &str) -> Response {
    self.send(grant, Method::GET, path, Value::Null).await
  }
  async fn mcp_grant(&self, grant: &str) -> McpGrant {
    let mut headers = HeaderMap::new();
    headers.insert(
      header::AUTHORIZATION,
      format!("Bearer {grant}").parse().unwrap(),
    );
    authenticate_mcp(&self.up, &headers).await.ok().unwrap()
  }
  async fn tool(&self, name: &str, arguments: Value) -> Value {
    self
      .rpc(
        "tools/call",
        json!({"name":name,"arguments":arguments}),
      )
      .await
  }
  async fn rpc(&self, method: &str, params: Value) -> Value {
    let result = self
      .on(
        Router::new().route("/mcp", post(crate::mcp::rpc)),
        "grant1",
        Method::POST,
        "/mcp",
        json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}),
      )
      .await;
    success(result).await
  }
}
async fn data(r: Response) -> Bytes {
  to_bytes(r.into_body(), SMALL * 2).await.unwrap()
}
async fn success(r: Response) -> Value {
  assert!(r.status().is_success(), "unexpected {}", r.status());
  serde_json::from_slice(&data(r).await).unwrap()
}

#[tokio::test]
async fn concurrent_issuance_sliding_expiry_reclamation_and_restart()
 {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join("db");
  let owner = OWNER.parse().unwrap();
  let key = KEY.parse().unwrap();
  let store =
    HandleStore::new(sousarc_fjall::open(&path).unwrap());
  let (left, right) = tokio::join!(
    store.issue(owner, key, 100),
    store.issue(owner, key, 100)
  );
  let first = left.unwrap();
  assert_eq!(first.id, right.unwrap().id);
  assert_eq!(
    URL_SAFE_NO_PAD.decode(&first.id).unwrap().len(),
    8
  );
  let week = handles::LIFETIME;
  let touched = store
    .touch(owner, &first, 100 + week - 1)
    .await
    .unwrap()
    .unwrap();
  drop(store);
  let store =
    HandleStore::new(sousarc_fjall::open(&path).unwrap());
  let last = store
    .lookup(owner, &first.id, 100 + week)
    .await
    .unwrap()
    .unwrap();
  assert_eq!(last.expires_at, 100 + 2 * week - 1);
  assert_eq!(last.expires_at, touched.expires_at);
  // A concurrent refresh can already have moved the deadline further.
  assert_eq!(
    store
      .touch(owner, &first, 100 + 1)
      .await
      .unwrap()
      .unwrap()
      .expires_at,
    last.expires_at
  );
  let other: Uuid = OTHER.parse().unwrap();
  assert!(
    store
      .lookup(other, &first.id, 100 + week)
      .await
      .unwrap()
      .is_none()
  );
  assert_ne!(
    store.issue(other, key, 100 + week).await.unwrap().id,
    first.id
  );
  assert!(
    store
      .lookup(owner, &first.id, last.expires_at)
      .await
      .unwrap()
      .is_none()
  );
  assert!(
    store
      .touch(owner, &first, last.expires_at)
      .await
      .unwrap()
      .is_none()
  );
  let new =
    store.issue(owner, key, last.expires_at).await.unwrap();
  assert_ne!(new.id, first.id);
  assert!(
    store
      .touch(owner, &first, last.expires_at)
      .await
      .unwrap()
      .is_none()
  );
  // Reclamation also removed the reverse mapping; moving the test clock
  // backwards must not make the retired token usable again.
  assert!(
    store
      .lookup(owner, &first.id, 100)
      .await
      .unwrap()
      .is_none()
  );
}

#[tokio::test]
async fn cache_requires_current_scope_and_version_on_every_read()
 {
  let f = Fixture::start().await;
  let id = f.issue("grant1").await;
  let path = format!("/documents/{id}/metadata");
  assert_eq!(
    success(f.get("grant1", &path).await).await["entry"]["title"],
    "grant1"
  );
  assert_eq!(
    success(f.get("grant1", &path).await).await["revision"],
    "0"
  );
  assert_eq!(f.a.reads.load(SeqCst), 1);
  assert_eq!(
    success(f.get("grant2", &path).await).await["entry"]["title"],
    "grant2"
  );
  assert_eq!(f.a.reads.load(SeqCst), 2);
  f.a.generation.fetch_add(1, SeqCst);
  assert_eq!(
    success(f.get("grant2", &path).await).await["revision"],
    "1"
  );
  assert_eq!(
    f.get("other", &path).await.status(),
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    success(f.get("grant1", &path).await).await["entry"]["title"],
    "grant1"
  );
  let other_handle = f.issue("other").await;
  let other_metadata =
    format!("/documents/{other_handle}/metadata");
  assert_eq!(
    success(f.get("other", &other_metadata).await).await["entry"]
      ["title"],
    "other"
  );
  let foreign_origin = Request::get(&path)
    .header("authorization", "Bearer grant1")
    .header("origin", "https://other")
    .body(Body::empty())
    .unwrap();
  assert_eq!(
    routes()
      .with_state(f.up.clone())
      .oneshot(foreign_origin)
      .await
      .unwrap()
      .status(),
    StatusCode::UNAUTHORIZED
  );
  let revoked = f.get("revoked", &path).await;
  assert_eq!(revoked.status(), StatusCode::UNAUTHORIZED);
  assert!(
    revoked.headers().contains_key(header::WWW_AUTHENTICATE)
  );
  f.a.hidden.store(true, SeqCst);
  assert_eq!(
    f.get("grant2", &path).await.status(),
    StatusCode::NOT_FOUND
  );
  f.server.abort();
  assert_eq!(
    f.get("grant2", &path).await.status(),
    StatusCode::BAD_GATEWAY
  );
}

#[tokio::test]
async fn handles_refresh_only_after_successful_use_and_replies_are_bounded()
 {
  let f = Fixture::start().await;
  let owner = OWNER.parse().unwrap();
  let key = KEY.parse().unwrap();
  let h = f
    .up
    .handles
    .issue(owner, key, now() - 100)
    .await
    .unwrap();
  let path = format!("/documents/{}/metadata", h.id);
  f.a.hidden.store(true, SeqCst);
  assert_eq!(
    f.get("grant1", &path).await.status(),
    StatusCode::NOT_FOUND
  );
  f.a.hidden.store(false, SeqCst);
  f.a.oversized.store(true, SeqCst);
  let too_large = f.get("grant1", &path).await;
  assert_eq!(too_large.status(), StatusCode::BAD_GATEWAY);
  assert_eq!(
    serde_json::from_slice::<Value>(&data(too_large).await)
      .unwrap()["error"],
    "response_too_large"
  );
  assert_eq!(
    f.up
      .handles
      .lookup(owner, &h.id, now())
      .await
      .unwrap()
      .unwrap()
      .expires_at,
    h.expires_at
  );
  f.a.oversized.store(false, SeqCst);
  assert!(f.get("grant1", &path).await.status().is_success());
  assert!(
    f.up
      .handles
      .lookup(owner, &h.id, now())
      .await
      .unwrap()
      .unwrap()
      .expires_at
      > h.expires_at
  );
}

#[tokio::test]
async fn v12_external_reads_keep_both_languages_and_only_authored_data()
 {
  let f = Fixture::start().await;
  let mut body = doc();
  body["schema_version"] = json!(12);
  body["doc-root"]["children"] = json!([{
    "type":"table","header":{"metadata":{"key":"report0000A"},"settings":{}},
    "body":{"rows":[{"type":"table_row","key":"Cell000029A","cols":[
      {"type":"function_cell","key":"legacyRef0A","formula":{"language_version":1,"source":"1 + 2"}},
      {"type":"function_cell","key":"lookupRow0A","formula":{"language_version":2,"source":" 1 + 2 "}}
    ]}]}
  }]);
  *f.a.annotated_body.lock().unwrap() = Some(body.clone());
  let id = f.issue("grant1").await;
  let base = format!("/documents/{id}");
  let bytes =
    data(f.get("grant1", &format!("{base}/ssdf")).await).await;
  let ssdf: sousarc_ssdf::Document =
    sousarc_ssdf::decode_named(&bytes).unwrap();
  assert_eq!(json!(ssdf), body);
  let cell = success(
    f.get("grant1", &format!("{base}/nodes/lookupRow0A"))
      .await,
  )
  .await;
  assert_eq!(
    cell,
    body["doc-root"]["children"][0]["body"]["rows"][0]["cols"]
      [1]
  );
  let export = success(
    f.get("grant1", &format!("{base}/export?format=json"))
      .await,
  )
  .await;
  assert_eq!(export["body"], body);
}

#[tokio::test]
async fn ssdf_nodes_exports_and_bodyless_document_use_one_snapshot()
 {
  let f = Fixture::start().await;
  let id = f.issue("grant1").await;
  for path in [
    format!("/ssdf?key={KEY}"),
    format!("/documents/{id}/ssdf"),
  ] {
    let r = f.get("grant1", &path).await;
    assert_eq!(
      r.headers()[header::CONTENT_TYPE],
      "application/msgpack"
    );
    let ssdf: sousarc_ssdf::Document =
      sousarc_ssdf::decode_named(&data(r).await).unwrap();
    assert_eq!(json!(ssdf), doc());
  }
  let base = format!("/documents/{id}");
  let nodes = success(
    f.get("grant1", &format!("{base}/nodes?heading=Title"))
      .await,
  )
  .await;
  assert_eq!(nodes["nodes"][1]["node_handle"], PARAGRAPH);
  let tree = success(
    f.get("grant1", &format!("{base}/nodes/{PARAGRAPH}"))
      .await,
  )
  .await;
  assert_eq!(tree["key"], PARAGRAPH);
  assert_eq!(
    success(
      f.get(
        "grant1",
        &format!(
          "{base}/export?part=node&format=json&node={PARAGRAPH}"
        )
      )
      .await
    )
    .await,
    tree
  );
  assert_eq!(
    success(
      f.get(
        "grant1",
        &format!("{base}/export?part=document&format=json")
      )
      .await
    )
    .await["body"],
    doc()
  );
  assert_eq!(
    f.get("grant1", &format!("{base}/export?part=node"))
      .await
      .status(),
    StatusCode::BAD_REQUEST
  );
  assert_eq!(f.a.reads.load(SeqCst), 1);
  f.a.empty.store(true, SeqCst);
  f.a.generation.fetch_add(1, SeqCst);
  assert_eq!(
    f.get("grant1", &format!("{base}/ssdf")).await.status(),
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    success(f.get("grant1", &format!("{base}/nodes")).await)
      .await["nodes"],
    json!([])
  );
  assert_eq!(
    success(f.get("grant1", &format!("{base}/index")).await)
      .await,
    json!({"items": [], "total": 0})
  );
  assert_eq!(
    f.get("grant1", &format!("{base}/nodes/{ROOT}"))
      .await
      .status(),
    StatusCode::NOT_FOUND
  );
}

#[tokio::test]
async fn scoped_search_handles_and_cookie_opt_in_use_separate_authority_channels()
 {
  let f = Fixture::start().await;
  let owner = OWNER.parse().unwrap();
  let lease = f
    .up
    .handles
    .issue(owner, KEY.parse().unwrap(), now() - 120)
    .await
    .unwrap();
  let id = lease.id;
  let mcp = success(
    f.on(
      routes_for("mcp"),
      "grant1",
      Method::QUERY,
      "/search",
      json!({"query":"body"}),
    )
    .await,
  )
  .await;
  assert_eq!(mcp["incomplete"], true);
  assert_eq!(mcp["hits"][0]["document_handle"], id);
  assert_eq!(
    mcp["node_hits"][0],
    json!({"document_key":KEY,"document_handle":id,"node_handle":PARAGRAPH,"snippet":"body","field":"body","score":0.5})
  );
  let browser = || {
    Router::new().route(
      "/api/v1/search",
      sousarc_transport::query::get_and_json_query(
        proxy,
        browser_search,
      ),
    )
  };
  let read = |q: &'static str| {
    f.on(
      browser(),
      "revoked",
      Method::QUERY,
      q,
      json!({"query":"title"}),
    )
  };
  assert_eq!(
    success(read("/api/v1/search").await).await,
    json!({"legacy":true})
  );
  assert_eq!(
    success(read("/api/v1/search?include_handles=false").await)
      .await,
    json!({"legacy":true})
  );
  let opt =
    success(read("/api/v1/search?include_handles=true").await)
      .await;
  assert_eq!(opt["hits"][0]["document_handle"], id);
  assert_eq!(opt["node_hits"], json!([]));
  assert_eq!(
    f.up
      .handles
      .lookup(owner, &id, now())
      .await
      .unwrap()
      .unwrap()
      .expires_at,
    lease.expires_at
  );
  let req = Request::builder()
    .method(Method::QUERY)
    .uri("/api/v1/search?include_handles=true")
    .header("cookie", "s=owner")
    .header("origin", "https://other")
    .header("content-type", JSON)
    .body(Body::from("{}"))
    .unwrap();
  assert_eq!(
    browser()
      .with_state(f.up.clone())
      .oneshot(req)
      .await
      .unwrap()
      .status(),
    StatusCode::UNAUTHORIZED
  );
}

#[tokio::test]
async fn navigation_reuses_handles_across_rest_search_resolve_and_mcp()
 {
  let f = Fixture::start().await;
  let source = f.issue("grant1").await;
  let relations_path = format!("/documents/{source}/relations");
  let page = success(f.get(
    "grant1",
    &format!("{relations_path}?relation=hierarchy&limit=1&include=description"),
  ).await).await;
  let child = page["items"][0]["handle"].as_str().unwrap();
  let parent = page["parent"]["handle"].as_str().unwrap();
  assert_ne!(child, source);
  assert_ne!(parent, child);
  assert_eq!(
    page,
    json!({
      "parent":{"handle":parent,"kind":"book","title":"Parent"},
      "items":[{"handle":child,"kind":"page","title":"Child","summary":"One line",
        "description":{"format":"markdown","text":"**Overview**"}}],
      "next_cursor":"next&relation=tags",
    })
  );
  let parentless = success(
    f.get(
      "grant1",
      &format!(
        "/documents/{child}/relations?relation=hierarchy"
      ),
    )
    .await,
  )
  .await;
  assert_eq!(parentless, json!({"parent":null,"items":[]}));
  let search = success(
    f.send(
      "grant1",
      Method::QUERY,
      "/search",
      json!({"query":"child"}),
    )
    .await,
  )
  .await;
  assert_eq!(search["hits"][0]["document_handle"], child);
  let resolved =
    f.tool("resolve_document", json!({"key":CHILD})).await;
  assert_eq!(
    resolved["result"]["structuredContent"]["handle"],
    child
  );

  let list = f.tool(
    "list_document_relations",
    json!({"handle":source,"relation":"incoming_links","include":["snippet"],
      "limit":100,"cursor":page["next_cursor"]}),
  ).await;
  assert_eq!(
    list["result"]["structuredContent"],
    json!({
      "items":[{"handle":child,"kind":"page","title":"Child","summary":"One line",
        "snippet":{"type":"body_lead","text":"First line"}}],
      "next_cursor":"next&relation=tags",
    })
  );
  let rest = success(
    f.get(
      "grant1",
      &format!("/handles/{child}?include=description,snippet"),
    )
    .await,
  )
  .await;
  let mcp = f.tool(
    "get_handle",
    json!({"handle":child,"include":["description","snippet"]}),
  ).await;
  let summary = &mcp["result"]["structuredContent"];
  assert_eq!(summary["handle"], child);
  assert_eq!(summary["document"], rest["document"]);
  assert_eq!(
    summary["document"],
    json!({
      "key":CHILD,"revision":"0","kind":"page","title":"Current",
      "id":"written-id","summary":"One line",
      "description":{"format":"markdown","text":"**Overview**"},
      "snippet":{"type":"body_lead","text":"First line"},
    })
  );
  let stored = f
    .up
    .handles
    .lookup(OWNER.parse().unwrap(), child, now())
    .await
    .unwrap()
    .unwrap();
  assert_eq!(summary["expires_at"], stored.expires_at);
  let calls = f.a.navigation.lock().unwrap();
  assert_eq!(calls[2].0, "mcp");
  assert_eq!(
    calls[2].1.path(),
    format!("/internal/external/mcp/documents/{KEY}/relations")
  );
  assert_eq!(
    url::form_urlencoded::parse(
      calls[2].1.query().unwrap().as_bytes()
    )
    .collect::<Vec<_>>(),
    [
      ("relation".into(), "incoming_links".into()),
      ("limit".into(), "100".into()),
      ("cursor".into(), "next&relation=tags".into()),
      ("include".into(), "snippet".into()),
    ]
  );
  assert_eq!(
    calls[4].1.path(),
    format!("/internal/external/mcp/documents/{CHILD}/summary")
  );
}

#[tokio::test]
async fn navigation_rejects_bad_queries_and_stale_or_inaccessible_handles_without_touching()
 {
  let f = Fixture::start().await;
  let owner = OWNER.parse().unwrap();
  let key = KEY.parse().unwrap();
  let handle = f
    .up
    .handles
    .issue(owner, key, now() - 120)
    .await
    .unwrap();
  let summary = format!("/handles/{}", handle.id);
  let relations = format!("/documents/{}/relations", handle.id);
  for path in [
    format!("{summary}?include=unknown"),
    format!("{summary}?include=description,description"),
    format!("{summary}?path=other"),
    format!("{relations}?relation=hierarchy&limit=0"),
    format!("{relations}?relation=hierarchy&limit=101"),
    format!("{relations}?relation=unknown"),
  ] {
    assert_eq!(
      f.get("grant1", &path).await.status(),
      StatusCode::BAD_REQUEST
    );
  }
  assert_eq!(
    f.get("other", &summary).await.status(),
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    f.get("writer", &summary).await.status(),
    StatusCode::FORBIDDEN
  );
  assert!(f.a.navigation.lock().unwrap().is_empty());
  assert_eq!(
    f.get("grant2", &summary).await.status(),
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    f.get("grant2", &format!("{relations}?relation=hierarchy"))
      .await
      .status(),
    StatusCode::NOT_FOUND
  );
  let stale = f
    .get(
      "grant1",
      &format!("{relations}?relation=hierarchy&cursor=stale"),
    )
    .await;
  assert_eq!(stale.status(), StatusCode::CONFLICT);
  assert_eq!(
    serde_json::from_slice::<Value>(&data(stale).await)
      .unwrap(),
    json!({"error":"stale_cursor"})
  );
  let stale_tool = f.tool("list_document_relations", json!({
    "handle":handle.id,"relation":"hierarchy","cursor":"stale",
  })).await;
  assert_eq!(stale_tool["result"]["isError"], true);
  assert!(
    stale_tool["result"]["content"][0]["text"]
      .as_str()
      .unwrap()
      .contains("stale_cursor")
  );
  let stored = f
    .up
    .handles
    .lookup(owner, &handle.id, now())
    .await
    .unwrap()
    .unwrap();
  assert_eq!(stored.expires_at, handle.expires_at);

  let result = success(f.get("grant1", &summary).await).await;
  assert_eq!(result["handle"], handle.id);
  assert_eq!(
    result["document"],
    json!({
      "key":KEY,"revision":"0","kind":"page","title":"Current",
      "id":"written-id","summary":"One line",
    })
  );
  let stored = f
    .up
    .handles
    .lookup(owner, &handle.id, now())
    .await
    .unwrap()
    .unwrap();
  assert_eq!(result["expires_at"], stored.expires_at);
  assert!(stored.expires_at > handle.expires_at);

  let expired = f
    .up
    .handles
    .issue(
      owner,
      CHILD.parse().unwrap(),
      now() - handles::LIFETIME,
    )
    .await
    .unwrap();
  assert_eq!(
    f.get("grant1", &format!("/handles/{}", expired.id))
      .await
      .status(),
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    f.get(
      "grant1",
      &format!(
        "/documents/{}/relations?relation=hierarchy",
        expired.id
      )
    )
    .await
    .status(),
    StatusCode::NOT_FOUND
  );
  assert!(
    f.up
      .handles
      .lookup(owner, &expired.id, now())
      .await
      .unwrap()
      .is_none()
  );
}

#[tokio::test]
async fn navigation_hop_ranges_match_between_rest_and_mcp() {
  let mut f = Fixture::start().await;
  f.up.max_relation_hops = NonZeroU32::new(12).unwrap();
  let source = f.issue("grant1").await;
  let base =
    format!("/documents/{source}/relations?relation=hierarchy");
  let legacy = success(f.get("grant1", &base).await).await;
  for hops in ["1", "1..=1"] {
    let response =
      f.get("grant1", &format!("{base}&hops={hops}")).await;
    assert_eq!(success(response).await, legacy);
  }
  for hops in [json!(1), json!({"min":1,"max":1})] {
    let reply = f.tool(
      "list_document_relations",
      json!({"handle":source,"relation":"hierarchy","hops":hops}),
    ).await;
    assert_eq!(reply["result"]["structuredContent"], legacy);
  }
  assert!(f.a.navigation.lock().unwrap().iter().all(
    |(_, uri)| { uri.query() == Some("relation=hierarchy") }
  ));

  let description =
    json!({"format":"markdown","text":"**Overview**"});
  *f.a.relation_reply.lock().unwrap() = Some((
    StatusCode::OK,
    json!({
      "ancestors":[{"key":PARENT,"hop":2,"kind":"book","title":"Ancestor"}],
      "items":[{"key":CHILD,"hop":12,"kind":"page","title":"Descendant",
        "description":description,"snippet":{"type":"body_lead","text":"Hidden projection"}}],
      "next_cursor":"next&relation=tags",
    }),
  ));
  let rest = success(
    f.get(
      "grant1",
      &format!(
        "{base}&hops=2..%3D12&limit=2&include=description"
      ),
    )
    .await,
  )
  .await;
  assert_eq!(
    rest,
    json!({
      "ancestors":[{"handle":legacy["parent"]["handle"],"hop":2,"kind":"book","title":"Ancestor"}],
      "items":[{"handle":legacy["items"][0]["handle"],"hop":12,"kind":"page","title":"Descendant",
        "description":description}],
      "next_cursor":"next&relation=tags",
    }),
  );
  let mcp = f.tool(
    "list_document_relations",
    json!({"handle":source,"relation":"hierarchy","hops":{"min":2,"max":12},
      "limit":2,"include":["description"]}),
  ).await;
  assert_eq!(mcp["result"]["structuredContent"], rest);
  let calls = f.a.navigation.lock().unwrap();
  let [rest, mcp] = &calls[calls.len() - 2..] else {
    unreachable!()
  };
  assert_eq!(rest.0, "rest");
  assert_eq!(mcp.0, "mcp");
  assert_eq!(
    rest.1.query(),
    Some(
      "relation=hierarchy&hops=2..%3D12&limit=2&include=description"
    )
  );
  assert_eq!(mcp.1.query(), rest.1.query());
}

#[tokio::test]
async fn navigation_hops_follow_the_configured_limit_and_protocol_types()
 {
  let mut f = Fixture::start().await;
  f.up.max_relation_hops = NonZeroU32::new(3).unwrap();
  let source = f.issue("grant1").await;
  let base = format!(
    "/documents/{source}/relations?relation=outgoing_links"
  );
  let tools = f.rpc("tools/list", json!({})).await;
  let list_relations = tools["result"]["tools"]
    .as_array()
    .unwrap()
    .iter()
    .find(|tool| tool["name"] == "list_document_relations")
    .unwrap();
  let schema =
    &list_relations["inputSchema"]["properties"]["hops"];
  assert_eq!(schema["default"], 1);
  assert_eq!(schema["oneOf"][0]["maximum"], 3);
  assert_eq!(
    schema["oneOf"][1]["properties"]["min"]["maximum"],
    3
  );
  assert_eq!(
    schema["oneOf"][1]["properties"]["max"]["maximum"],
    3
  );

  for value in [
    "",
    "0",
    "-1",
    "%2B1",
    "1.5",
    "1..3",
    "3..=2",
    "1..=4",
    "4",
    "4294967296",
    "%7B%22min%22%3A1%2C%22max%22%3A2%7D",
    "1&hops=2",
  ] {
    let reply =
      f.get("grant1", &format!("{base}&hops={value}")).await;
    assert_eq!(
      reply.status(),
      StatusCode::BAD_REQUEST,
      "{value}"
    );
  }
  for value in [
    Value::Null,
    json!(0),
    json!(-1),
    json!(1.5),
    json!(4),
    json!(4294967296u64),
    json!("2"),
    json!("1..=3"),
    json!({"min":3,"max":2}),
    json!({"min":1,"max":4}),
    json!({"min":1}),
    json!({"min":"1","max":2}),
    json!({"min":1,"max":2,"extra":true}),
  ] {
    let reply = f.tool(
      "list_document_relations",
      json!({"handle":source,"relation":"outgoing_links","hops":value}),
    ).await;
    assert_eq!(reply["error"]["code"], -32602, "{value}");
  }
  assert!(f.a.navigation.lock().unwrap().is_empty());

  *f.a.relation_reply.lock().unwrap() = Some((
    StatusCode::OK,
    json!({"items":[{"key":CHILD,"hop":3,"kind":"page","title":"Child"}]}),
  ));
  let rest =
    success(f.get("grant1", &format!("{base}&hops=3")).await)
      .await;
  let mcp = f.tool(
    "list_document_relations",
    json!({"handle":source,"relation":"outgoing_links","hops":3}),
  ).await;
  assert_eq!(mcp["result"]["structuredContent"], rest);
  assert_eq!(rest["items"][0]["hop"], 3);
  assert_eq!(rest.as_object().unwrap().len(), 1);
}

#[tokio::test]
async fn children_require_one_hop_and_page_results() {
  let f = Fixture::start().await;
  let source = f.issue("grant1").await;
  let path =
    format!("/documents/{source}/relations?relation=children");

  let reply = f.get("grant1", &format!("{path}&hops=2")).await;
  assert_eq!(reply.status(), StatusCode::BAD_REQUEST);
  let reply = f
    .tool(
      "list_document_relations",
      json!({"handle":source,"relation":"children","hops":2}),
    )
    .await;
  assert_eq!(reply["error"]["code"], -32602);
  assert!(f.a.navigation.lock().unwrap().is_empty());

  *f.a.relation_reply.lock().unwrap() = Some((
    StatusCode::OK,
    json!({"items":[{"key":CHILD,"kind":"tag","title":"Tag"}]}),
  ));
  let reply = f.get("grant1", &path).await;
  assert_eq!(reply.status(), StatusCode::BAD_GATEWAY);

  *f.a.relation_reply.lock().unwrap() = Some((
    StatusCode::OK,
    json!({"items":[{"key":CHILD,"kind":"page","title":"Child"}]}),
  ));
  let rest = success(f.get("grant1", &path).await).await;
  let mcp = f
    .tool(
      "list_document_relations",
      json!({"handle":source,"relation":"children"}),
    )
    .await;
  assert_eq!(mcp["result"]["structuredContent"], rest);
  assert_eq!(rest["items"][0]["kind"], "page");
}

#[tokio::test]
async fn navigation_checks_authority_shape_before_updating_handle_leases()
 {
  let f = Fixture::start().await;
  let owner = OWNER.parse().unwrap();
  let source = f
    .up
    .handles
    .issue(owner, KEY.parse().unwrap(), now() - 120)
    .await
    .unwrap();
  let child = f
    .up
    .handles
    .issue(owner, CHILD.parse().unwrap(), now() - 120)
    .await
    .unwrap();
  let base = format!("/documents/{}/relations", source.id);
  let hierarchy = "relation=hierarchy&hops=2..=4";
  let links = "relation=outgoing_links&hops=2..=4";
  let at = |key: &str, hop: u32| json!({"key":key,"hop":hop,"kind":"page","title":"Result"});
  let at_two = at(CHILD, 2);
  let at_three = at(PARENT, 3);
  let legacy_item =
    json!({"key":CHILD,"kind":"page","title":"Result"});
  for (query, page) in [
    (links, json!({"items":[legacy_item]})),
    (links, json!({"items":[at(CHILD, 0)]})),
    (links, json!({"items":[at(CHILD, 1)]})),
    (links, json!({"items":[at(CHILD, 5)]})),
    (links, json!({"items":[at_two,at(KEY, 3)]})),
    (links, json!({"items":[at_three,at_two]})),
    (links, json!({"parent":null,"items":[at_two]})),
    (links, json!({"ancestors":[],"items":[at_two]})),
    (hierarchy, json!({"items":[at_two]})),
    (hierarchy, json!({"ancestors":null,"items":[at_two]})),
    (
      hierarchy,
      json!({"ancestors":[],"parent":null,"items":[at_two]}),
    ),
    (
      hierarchy,
      json!({"ancestors":[at_three,at_two],"items":[]}),
    ),
    (
      hierarchy,
      json!({"ancestors":[at(PARENT, 2),at_two],"items":[]}),
    ),
    (
      hierarchy,
      json!({"ancestors":[at_two],"items":[at(CHILD, 3)]}),
    ),
    (
      "relation=hierarchy&hops=2..=4&limit=1",
      json!({"ancestors":[at_three],"items":[at_two]}),
    ),
    ("relation=hierarchy", json!({"items":[legacy_item]})),
    (
      "relation=outgoing_links",
      json!({"items":[at(CHILD, 1)]}),
    ),
    ("relation=siblings&hops=2", json!({"items":[at_two]})),
  ] {
    *f.a.relation_reply.lock().unwrap() =
      Some((StatusCode::OK, page.clone()));
    let response =
      f.get("grant1", &format!("{base}?{query}")).await;
    assert_eq!(
      response.status(),
      StatusCode::BAD_GATEWAY,
      "{query}: {page}"
    );
  }

  let error = json!({"error":"traversal_too_large"});
  *f.a.relation_reply.lock().unwrap() =
    Some((StatusCode::PAYLOAD_TOO_LARGE, error.clone()));
  let rest = f.get("grant1", &format!("{base}?{links}")).await;
  assert_eq!(rest.status(), StatusCode::PAYLOAD_TOO_LARGE);
  assert_eq!(
    serde_json::from_slice::<Value>(&data(rest).await).unwrap(),
    error
  );
  let mcp = f.tool(
    "list_document_relations",
    json!({"handle":source.id,"relation":"outgoing_links","hops":{"min":2,"max":4}}),
  ).await;
  assert_eq!(mcp["result"]["isError"], true);
  assert!(
    mcp["result"]["content"][0]["text"]
      .as_str()
      .unwrap()
      .contains("traversal_too_large")
  );
  for handle in [&source, &child] {
    let stored = f
      .up
      .handles
      .lookup(owner, &handle.id, now())
      .await
      .unwrap()
      .unwrap();
    assert_eq!(stored.expires_at, handle.expires_at);
  }
  *f.a.relation_reply.lock().unwrap() =
    Some((StatusCode::OK, json!({"items":[at_two]})));
  let reply =
    success(f.get("grant1", &format!("{base}?{links}")).await)
      .await;
  assert_eq!(reply["items"][0]["handle"], child.id);
  for (handle, renewed) in [(&source, false), (&child, true)] {
    let stored = f
      .up
      .handles
      .lookup(owner, &handle.id, now())
      .await
      .unwrap()
      .unwrap();
    assert_eq!(stored.expires_at > handle.expires_at, renewed);
  }
  let earlier = now() - 120;
  let parent = f
    .up
    .handles
    .issue(owner, PARENT.parse().unwrap(), earlier)
    .await
    .unwrap();
  assert_eq!(parent.expires_at, earlier + handles::LIFETIME);
}

#[tokio::test]
async fn write_only_handles_translate_public_operations_and_preserve_conflicts()
 {
  let f = Fixture::start().await;
  let id = f.issue("writer").await;
  let base = format!("/documents/{id}");
  assert_eq!(
    f.get("writer", &format!("{base}/metadata"))
      .await
      .status(),
    StatusCode::FORBIDDEN
  );
  let page = json!({"parent_handle":id,"request_id":"create","title":"Created","body":doc()});
  let denied = f
    .send("grant2", Method::POST, "/pages", page.clone())
    .await;
  assert_eq!(denied.status(), StatusCode::FORBIDDEN);
  assert!(f.a.writes.lock().unwrap().is_empty());
  let r = f
    .send("writer", Method::POST, "/pages", page.clone())
    .await;
  assert_eq!(r.status(), StatusCode::CREATED);
  let created = success(r).await;
  assert_ne!(created["document_handle"], id);
  let key: Uuid = CHILD.parse().unwrap();
  assert_eq!(
    f.up
      .handles
      .lookup(
        OWNER.parse().unwrap(),
        created["document_handle"].as_str().unwrap(),
        now()
      )
      .await
      .unwrap()
      .unwrap()
      .key,
    key
  );
  let forwarded = &f.a.writes.lock().unwrap()[0].1.clone();
  assert_eq!(forwarded["parent_key"], KEY);
  assert!(forwarded.get("parent_handle").is_none());
  let mut bypass = page;
  bypass["parent_key"] = json!(CHILD);
  assert_eq!(
    f.send("writer", Method::POST, "/pages", bypass)
      .await
      .status(),
    StatusCode::BAD_REQUEST
  );
  for (method, suffix, body, field) in [
    (
      Method::POST,
      "/node-reservations",
      json!({"request_id":"reserve","count":1}),
      "temp_ids",
    ),
    (
      Method::PATCH,
      "/nodes",
      json!({"request_id":"edit","base_revision":"one","operations":[]}),
      "node_keys",
    ),
    (
      Method::PATCH,
      "",
      json!({"request_id":"patch","base_revision":"two","title":"Updated"}),
      "revision",
    ),
  ] {
    let r = success(
      f.send(
        "writer",
        method,
        &format!("{base}{suffix}"),
        body.clone(),
      )
      .await,
    )
    .await;
    assert!(r.get(field).is_some());
    assert_eq!(
      f.a.writes.lock().unwrap().last().unwrap(),
      &(format!("documents/{KEY}{suffix}"), body)
    );
  }
  let conflict = f
    .send(
      "writer",
      Method::PATCH,
      &base,
      json!({"base_revision":"stale"}),
    )
    .await;
  assert_eq!(conflict.status(), StatusCode::CONFLICT);
  assert_eq!(
    serde_json::from_slice::<Value>(&data(conflict).await)
      .unwrap()["error"],
    "revision_conflict"
  );
  let large = f
    .send(
      "writer",
      Method::PATCH,
      &base,
      json!({"title":"a".repeat(SMALL)}),
    )
    .await;
  assert_eq!(large.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn long_create_and_patch_receipts_cross_the_adapter() {
  let mut f = Fixture::start().await;
  f.up.document_limit = 2 * SMALL;
  let handle = f.issue("writer").await;
  let title = "\0文\"".repeat(13_000);
  let create = json!({
    "parent_handle":handle, "request_id":"long-create", "title":title, "body":doc()
  });
  let first = f
    .send("writer", Method::POST, "/pages", create.clone())
    .await;
  assert_eq!(first.status(), StatusCode::CREATED);
  let bytes = data(first).await;
  assert!(bytes.len() > SMALL);
  let authority_receipt: sousarc_model::SaveReceipt =
    serde_json::from_slice(&bytes).unwrap();
  assert_eq!(
    bytes.len()
      - serde_json::to_vec(&authority_receipt).unwrap().len(),
    sousarc_model::external::mutation_receipt_limit(
      f.up.document_limit
    ) - sousarc_model::external::created_page_receipt_limit(
      f.up.document_limit
    )
  );
  let first: Value = serde_json::from_slice(&bytes).unwrap();
  assert_eq!(first["entry"]["title"], title);
  assert_eq!(
    first["document_handle"].as_str().unwrap().len(),
    11
  );
  assert_eq!(
    success(
      f.send("writer", Method::POST, "/pages", create).await
    )
    .await,
    first
  );

  *f.a.legacy_title.lock().unwrap() = Some(title.clone());
  let patch = json!({"request_id":"legacy-patch","base_revision":"two","short_summary":"small"});
  let path = format!("/documents/{handle}");
  let reply = f
    .send("writer", Method::PATCH, &path, patch.clone())
    .await;
  assert_eq!(reply.status(), StatusCode::OK);
  let bytes = data(reply).await;
  assert!(bytes.len() > SMALL);
  let reply: Value = serde_json::from_slice(&bytes).unwrap();
  assert_eq!(reply["entry"]["title"], title);
  assert_eq!(
    success(
      f.send("writer", Method::PATCH, &path, patch).await
    )
    .await,
    reply
  );
}

#[tokio::test]
async fn edit_reply_allows_large_reserved_key_mappings() {
  let mut f = Fixture::start().await;
  f.up.document_limit = 8 * SMALL;
  let handle = f.issue("writer").await;
  let operations: Vec<_> = (0..2500).map(|i| json!({
    "op":"insert", "target":ROOT,"position":"last_child",
    "node":{"type":"paragraph","key":format!("{}-{i}","r".repeat(45)),"children":[]}
  })).collect();
  let body = json!({"request_id":"many","base_revision":"one","operations":operations});
  let reply = f
    .send(
      "writer",
      Method::PATCH,
      &format!("/documents/{handle}/nodes"),
      body,
    )
    .await;
  assert_eq!(reply.status(), StatusCode::OK);
  let bytes = data(reply).await;
  assert!(bytes.len() > SMALL);
  let receipt: Value = serde_json::from_slice(&bytes).unwrap();
  assert_eq!(
    receipt["node_keys"].as_object().unwrap().len(),
    2500
  );
}

fn annotation_key(n: u64) -> String {
  URL_SAFE_NO_PAD.encode(n.to_be_bytes())
}

fn annotated_doc() -> Value {
  let k = annotation_key;
  let image = |n: u64, alt: &str| {
    json!({
      "type":"image", "key":k(n), "image_key":CHILD,
      "viewer_enabled":true, "thumbnail":{"width":"24px"},
      "alt":alt, "element_description":"Example image"
    })
  };
  json!({"schema_version":9,"doc-root":{"type":"section","anchor":ROOT,
  "heading":{"level":1,"title":"Title"},"children":[
    {"type":"paragraph","key":PARAGRAPH,"children":[
      {"type":"text_color","key":k(2),"color":"#3366cc","children":[
        {"type":"text","key":k(11),"text":"Outside section"}
      ]}
    ]},
    image(3,"Visible image"),
    {"type":"section","anchor":k(4),"heading":{"level":2,"title":"Repeat"},"children":[
      image(5,"Unavailable image"),
      {"type":"collapse","key":k(6),"title":"More","default_close":false,"children":[
        image(7,"Closed image"),
        {"type":"collapse","key":k(8),"title":"Nested","default_close":true,"children":[
          image(9,"Nested image")
        ]}
      ]}
    ]},
    {"type":"section","anchor":k(10),"heading":{"level":2,"title":"Repeat"},"children":[
      {"type":"paragraph","key":k(12),"children":[{"type":"text","key":k(13),"text":"Second section"}]}
    ]}
  ]}})
}

async fn invoke(
  grant: &McpGrant,
  name: &str,
  arguments: Value,
) -> std::result::Result<Response, sousarc_mcp::RpcError> {
  invoke_mcp(
    grant,
    name,
    arguments.as_object().unwrap().clone(),
  )
  .await
}

#[tokio::test]
async fn mounted_image_links_round_trip_and_keep_mcp_uris() {
  let mut f = Fixture::start().await;
  f.up.public_path = "/apps/arc".into();
  *f.a.annotated_body.lock().unwrap() = Some(annotated_doc());
  let id = f.issue("annotated").await;
  let node = annotation_key(3);
  let dir = tempfile::tempdir().unwrap();
  let layout =
    crate::Layout::new(dir.path(), crate::Role::Content);
  let app = crate::router(&layout, f.up.clone());
  let get = |uri: &str| {
    let req = Request::get(uri)
      .header(header::AUTHORIZATION, "Bearer annotated")
      .header("x-forwarded-prefix", "/other")
      .body(Body::empty())
      .unwrap();
    app.clone().oneshot(req)
  };
  let base =
    format!("/apps/arc/api/v1/external/documents/{id}");
  let path =
    format!("{base}/export?format=annotated&images=links");
  let view = success(get(&path).await.unwrap()).await;
  let grant = f.mcp_grant("annotated").await;
  let mcp = success(invoke(&grant, "get_document",
    json!({"handle":id,"format":"annotated","images":"links"}))
    .await.ok().unwrap()).await;
  for (field, variant, expected) in [
    ("uri", "vision", "preview"),
    ("stored_uri", "stored", "original"),
  ] {
    let uri = view["images"][0][field].as_str().unwrap();
    assert_eq!(
      uri,
      format!(
        "{base}/images/{node}?revision=0&variant={variant}"
      )
    );
    let r = get(uri).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(r.headers()[header::CONTENT_TYPE], "image/png");
    assert_eq!(data(r).await, expected);
    assert_eq!(
      mcp["images"][0][field],
      format!(
        "sousarc://documents/{id}/revisions/0/images/{node}/{variant}"
      )
    );
  }
}

#[tokio::test]
async fn mounted_mcp_checks_host_and_origin_without_path() {
  let mut f = Fixture::start().await;
  f.up.public_path = "/apps/arc".into();
  let dir = tempfile::tempdir().unwrap();
  let layout =
    crate::Layout::new(dir.path(), crate::Role::Content);
  let app = crate::router(&layout, f.up.clone());
  for (host, origin, status) in [
    ("test.local", "https://test.local", StatusCode::OK),
    (
      "test.local:444",
      "https://test.local",
      StatusCode::FORBIDDEN,
    ),
    (
      "other.local",
      "https://test.local",
      StatusCode::FORBIDDEN,
    ),
    (
      "test.local",
      "https://test.local/apps/arc",
      StatusCode::UNAUTHORIZED,
    ),
  ] {
    let req = Request::post(format!("https://{host}/apps/arc/api/v1/mcp"))
      .header(header::ORIGIN, origin)
      .header(header::AUTHORIZATION, "Bearer grant1")
      .header(header::CONTENT_TYPE, JSON)
      .body(Body::from(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}"#))
      .unwrap();
    let r = app.clone().oneshot(req).await.unwrap();
    assert_eq!(r.status(), status, "{host} {origin}");
  }
}

#[tokio::test]
async fn annotated_reading_selects_body_and_authorized_image_links_in_both_channels()
 {
  let f = Fixture::start().await;
  *f.a.annotated_body.lock().unwrap() = Some(annotated_doc());
  let id = f.issue("annotated").await;
  let base = format!("/documents/{id}");
  let read = |suffix: &str, token: &'static str| {
    let path = format!("{base}/{suffix}");
    let f = &f;
    async move { success(f.get(token, &path).await).await }
  };
  let metadata =
    read("export?format=annotated", "annotated").await;
  assert_eq!(metadata.as_object().unwrap().len(), 8);
  assert_eq!(metadata["sources"], json!([]));
  assert_eq!(metadata["diagnostics"], json!([]));
  assert_eq!(metadata["handle"], id);
  assert_eq!(metadata["revision"], "0");
  assert_eq!(
    metadata["styles"],
    json!([{"node_handle":annotation_key(2),"type":"text_color","color":"#3366cc","targets":[annotation_key(11)]}])
  );
  assert_eq!(
    metadata["collapses"],
    json!([{"node_handle":annotation_key(6),"title":"More","default_close":false,"omitted":true}])
  );
  assert_eq!(metadata["images"].as_array().unwrap().len(), 2);
  assert_eq!(
    metadata["images"][0],
    json!({"node_handle":annotation_key(3),"type":"image","image_key":CHILD,"alt":"Visible image","element_description":"Example image"})
  );
  assert!(!metadata.to_string().contains("Closed image"));
  assert!(!metadata.to_string().contains("Nested image"));
  assert!(f.a.image_links.lock().unwrap().is_empty());
  assert_eq!(
    read("export?format=annotated&images=links", "grant1")
      .await,
    metadata
  );
  assert!(f.a.image_links.lock().unwrap().is_empty());
  let no_images =
    read("export?format=annotated&images=none", "annotated")
      .await;
  assert_eq!(no_images["images"], json!([]));
  assert!(
    no_images["markdown"]
      .as_str()
      .unwrap()
      .contains("Visible image")
  );
  assert!(
    !no_images["markdown"]
      .as_str()
      .unwrap()
      .contains(&annotation_key(3))
  );

  let links = read(
    "export?format=annotated&images=links&expected_revision=0",
    "annotated",
  )
  .await;
  let node = annotation_key(3);
  assert_eq!(
    links["images"][0]["uri"],
    format!(
      "/api/v1/external/documents/{id}/images/{node}?revision=0&variant=vision"
    )
  );
  assert_eq!(
    links["images"][0]["stored_uri"],
    format!(
      "/api/v1/external/documents/{id}/images/{node}?revision=0&variant=stored"
    )
  );
  assert_eq!(links["images"][1], metadata["images"][1]);
  assert_eq!(
    f.a.image_links.lock().unwrap().as_slice(),
    &[(
      "rest".into(),
      json!({"revision":"0","nodes":[annotation_key(3),annotation_key(5)]})
    )]
  );

  let grant = f.mcp_grant("annotated").await;
  let mcp = success(invoke(&grant, "get_document", json!({"handle":id,"format":"annotated","images":"links","expected_revision":"0"})).await.ok().unwrap()).await;
  let mut expected = links.clone();
  expected["images"][0]["uri"] = json!(format!(
    "sousarc://documents/{id}/revisions/0/images/{node}/vision"
  ));
  expected["images"][0]["stored_uri"] = json!(format!(
    "sousarc://documents/{id}/revisions/0/images/{node}/stored"
  ));
  assert_eq!(mcp, expected);
  assert_eq!(f.a.image_links.lock().unwrap()[1].0, "mcp");

  let selected = read(
    &format!(
      "export?format=annotated&part=node&node={}&images=links",
      annotation_key(6)
    ),
    "annotated",
  )
  .await;
  assert_eq!(selected["images"].as_array().unwrap().len(), 1);
  assert_eq!(
    selected["images"][0]["node_handle"],
    annotation_key(7)
  );
  assert_eq!(selected["collapses"][0]["omitted"], false);
  assert_eq!(selected["collapses"][1]["omitted"], true);
  assert_eq!(selected["styles"], json!([]));
  let mcp_node = success(invoke(&grant, "get_node", json!({"handle":id,"node":annotation_key(6),"format":"annotated","expand_collapses":true})).await.ok().unwrap()).await;
  assert_eq!(mcp_node["images"].as_array().unwrap().len(), 2);
  assert!(
    mcp_node["collapses"]
      .as_array()
      .unwrap()
      .iter()
      .all(|c| c["omitted"] == false)
  );
  assert_eq!(mcp_node, read(&format!("export?format=annotated&part=node&node={}&expand_collapses=true", annotation_key(6)), "annotated").await);
  let inherited = read(
    &format!(
      "export?format=annotated&part=node&node={}",
      annotation_key(11)
    ),
    "annotated",
  )
  .await;
  assert_eq!(inherited["styles"], metadata["styles"]);
  assert_eq!(inherited["images"], json!([]));

  let first = read(
    "section?format=annotated&heading=Repeat",
    "annotated",
  )
  .await;
  assert_eq!(first["images"].as_array().unwrap().len(), 1);
  assert!(
    !first["markdown"]
      .as_str()
      .unwrap()
      .contains("Outside section")
  );
  let heading_id =
    ssdf::heading_id(KEY.parse().unwrap(), &annotation_key(4))
      .unwrap();
  assert_eq!(
    first,
    read(
      &format!(
        "section?format=annotated&heading_id={heading_id}"
      ),
      "annotated"
    )
    .await
  );
  assert_eq!(first, success(invoke(&grant,"get_section",json!({"handle":id,"format":"annotated","heading_id":heading_id})).await.ok().unwrap()).await);
  let second = read(
    "section?format=annotated&heading=Repeat&occurrence=2",
    "annotated",
  )
  .await;
  assert!(
    second["markdown"]
      .as_str()
      .unwrap()
      .contains("Second section")
  );
  assert_eq!(second["images"], json!([]));
  assert_eq!(second, success(invoke(&grant,"get_section",json!({"handle":id,"format":"annotated","heading":"Repeat","occurrence":2})).await.ok().unwrap()).await);

  // Earlier node and export forms still carry the original subtree.
  let original =
    read(&format!("nodes/{}", annotation_key(6)), "annotated")
      .await;
  assert_eq!(original["type"], "collapse");
  assert_eq!(original["children"][0]["key"], annotation_key(7));
  assert_eq!(original, success(invoke(&grant,"get_node",json!({"handle":id,"node":annotation_key(6),"format":"json"})).await.ok().unwrap()).await);
  assert_eq!(
    original,
    read(
      &format!(
        "export?part=node&format=json&node={}",
        annotation_key(6)
      ),
      "annotated"
    )
    .await
  );
}

#[tokio::test]
async fn annotated_rejects_invalid_arguments_and_checks_revision_only_for_visible_documents()
 {
  let f = Fixture::start().await;
  let owner = OWNER.parse().unwrap();
  let handle = f
    .up
    .handles
    .issue(owner, KEY.parse().unwrap(), now() - 120)
    .await
    .unwrap();
  let id = &handle.id;
  let base = format!("/documents/{id}");
  for suffix in [
    "export?format=annotated&part=metadata",
    "export?format=annotated&part=node",
    "export?format=annotated&part=node&node=invalid",
    "export?format=annotated&part=node&node=AAAAAAAAAAB",
    "export?format=annotated&node=AAAAAAAAAAA",
    "export?format=annotated&part=other",
    "export?format=annotated&expand_collapses=1",
    "export?format=annotated&expand_collapses=false&expand_collapses=true",
    "export?format=annotated&images=other",
    "export?format=annotated&images=",
    "export?format=annotated&images=%ff",
    "export?format=annotated&unknown=0",
    "export?format=annotated&expected_revision=",
    "export?format=annotated&expected_revision=%2B1",
    "export?format=annotated&expected_revision=-1",
    "export?format=annotated&expected_revision=01",
    "export?format=annotated&expected_revision=18446744073709551616",
    "export?format=json&expand_collapses=false",
    "export?images=metadata",
    "export?expected_revision=0",
    "section?format=annotated",
    "section?format=annotated&heading=Title&occurrence=0",
    "section?format=annotated&occurrence=1",
    "section?format=annotated&heading=%ff",
    "section?format=annotated&heading_id=bad",
    "section?format=annotated&heading=Title&heading_id=00000000-0000-0000-0000-000000000000",
    "section?format=annotated&occurrence=1&heading_id=00000000-0000-0000-0000-000000000000",
    "section?heading=Title&images=none",
  ] {
    let reply =
      f.get("grant1", &format!("{base}/{suffix}")).await;
    assert_eq!(
      reply.status(),
      StatusCode::BAD_REQUEST,
      "{suffix}"
    );
  }
  let grant = f.mcp_grant("grant1").await;
  for (name, arguments) in [
    (
      "get_document",
      json!({"format":"annotated","part":"metadata"}),
    ),
    (
      "get_document",
      json!({"format":"annotated","part":"node","node":ROOT}),
    ),
    (
      "get_document",
      json!({"format":"annotated","expand_collapses":"true"}),
    ),
    (
      "get_document",
      json!({"format":"annotated","expand_collapses":null}),
    ),
    (
      "get_document",
      json!({"format":"annotated","images":true}),
    ),
    (
      "get_document",
      json!({"format":"annotated","images":null}),
    ),
    (
      "get_document",
      json!({"format":"annotated","expected_revision":0}),
    ),
    (
      "get_document",
      json!({"format":"annotated","expected_revision":null}),
    ),
    (
      "get_document",
      json!({"format":"annotated","expected_revision":"01"}),
    ),
    (
      "get_document",
      json!({"format":"annotated","expected_revision":"18446744073709551616"}),
    ),
    (
      "get_document",
      json!({"format":"json","expand_collapses":false}),
    ),
    (
      "get_node",
      json!({"format":"annotated","node":"AAAAAAAAAAB"}),
    ),
    (
      "get_node",
      json!({"format":"annotated","node":ROOT,"part":"node"}),
    ),
    ("get_node", json!({"format":"annotated"})),
    (
      "get_node",
      json!({"format":"markdown","node":ROOT,"images":"none"}),
    ),
    ("get_section", json!({"format":"annotated"})),
    (
      "get_section",
      json!({"format":"annotated","heading":"Title","occurrence":"1"}),
    ),
    (
      "get_section",
      json!({"format":"annotated","heading":"Title","occurrence":0}),
    ),
    (
      "get_section",
      json!({"format":"annotated","heading":"Title","heading_id":KEY}),
    ),
    (
      "get_section",
      json!({"format":"annotated","heading_id":KEY,"occurrence":1}),
    ),
    (
      "get_section",
      json!({"format":"annotated","heading_id":"bad"}),
    ),
    (
      "get_section",
      json!({"format":"json","heading":"Title","expected_revision":"0"}),
    ),
  ] {
    let mut arguments = arguments;
    arguments["handle"] = json!(id);
    let reply = invoke(&grant, name, arguments.clone()).await;
    assert_eq!(
      reply.err().map(|e| e.0),
      Some(-32602),
      "{name}: {arguments}"
    );
  }
  assert_eq!(f.a.reads.load(SeqCst), 0);
  let stale = format!(
    "{base}/export?format=annotated&expected_revision=1"
  );
  let reply = f.get("grant1", &stale).await;
  assert_eq!(reply.status(), StatusCode::CONFLICT);
  assert_eq!(
    serde_json::from_slice::<Value>(&data(reply).await)
      .unwrap(),
    json!({"error":"revision_conflict"})
  );
  let reply = invoke(&grant, "get_document", json!({"handle":id,"format":"annotated","expected_revision":"1"})).await.ok().unwrap();
  assert_eq!(reply.status(), StatusCode::CONFLICT);
  assert_eq!(
    f.get("other", &stale).await.status(),
    StatusCode::NOT_FOUND
  );
  f.a.hidden.store(true, SeqCst);
  assert_eq!(
    f.get("grant1", &stale).await.status(),
    StatusCode::NOT_FOUND
  );
  f.a.hidden.store(false, SeqCst);
  for suffix in [
    "section?format=annotated&heading=Missing",
    "section?format=annotated&heading=Title&occurrence=2",
    "export?format=annotated&part=node&node=AAAAAAAAAAI",
  ] {
    assert_eq!(
      f.get("grant1", &format!("{base}/{suffix}"))
        .await
        .status(),
      StatusCode::NOT_FOUND
    );
  }
  assert_eq!(
    f.up
      .handles
      .lookup(owner, id, now())
      .await
      .unwrap()
      .unwrap()
      .expires_at,
    handle.expires_at
  );
  f.a.generation.fetch_add(1, SeqCst);
  assert_eq!(
    success(f.get("grant1", &stale).await).await["revision"],
    "1"
  );
  f.a.empty.store(true, SeqCst);
  f.a.generation.fetch_add(1, SeqCst);
  let empty = success(
    f.get(
      "grant1",
      &format!(
        "{base}/export?format=annotated&expected_revision=2"
      ),
    )
    .await,
  )
  .await;
  assert_eq!(
    empty,
    json!({"handle":id,"revision":"2","markdown":"","styles":[],"collapses":[],"images":[],"sources":[],"diagnostics":[]})
  );
  for suffix in [
    "section?format=annotated&heading=Title",
    "export?format=annotated&part=node&node=AAAAAAAAAAA",
  ] {
    assert_eq!(
      f.get("grant1", &format!("{base}/{suffix}"))
        .await
        .status(),
      StatusCode::NOT_FOUND
    );
  }
}

#[tokio::test]
async fn annotated_current_reads_focus_and_only_commit_successful_session_reads()
 {
  let f = Fixture::start().await;
  *f.a.annotated_body.lock().unwrap() = Some(annotated_doc());
  let grant = f.mcp_grant("annotated").await;
  let base = "/sessions/desk:YQ/current";
  let get = |suffix: &str| {
    let path = format!("{base}/{suffix}");
    let f = &f;
    async move { f.get("annotated", &path).await }
  };
  assert_eq!(
    get("section?format=annotated").await.status(),
    StatusCode::CONFLICT
  );
  f.a.current.store(true, SeqCst);
  for suffix in [
    "section?format=annotated&occurrence=1",
    "export?format=annotated&part=metadata",
    "export?format=annotated&expected_revision=1",
    "section?format=annotated&heading=Missing",
  ] {
    assert!(
      !get(suffix).await.status().is_success(),
      "{suffix}"
    );
  }
  f.a.image_links_conflict.store(true, SeqCst);
  assert_eq!(
    get("section?format=annotated&images=links")
      .await
      .status(),
    StatusCode::CONFLICT
  );
  f.a.image_links_conflict.store(false, SeqCst);
  assert_eq!(f.a.session_touches.load(SeqCst), 0);
  let focused =
    success(get("section?format=annotated").await).await;
  assert!(
    !focused["markdown"]
      .as_str()
      .unwrap()
      .contains("Outside section")
  );
  assert_eq!(
    focused["images"][0]["node_handle"],
    annotation_key(5)
  );
  let whole =
    success(get("export?format=annotated").await).await;
  assert!(
    whole["markdown"]
      .as_str()
      .unwrap()
      .contains("Outside section")
  );
  assert_eq!(whole["handle"], focused["handle"]);
  assert_eq!(
    success(get("section").await).await["anchor"],
    annotation_key(4)
  );
  assert_eq!(
    success(get(&format!("nodes/{}", annotation_key(6))).await)
      .await["type"],
    "collapse"
  );
  assert_eq!(f.a.session_touches.load(SeqCst), 4);
  let stale = invoke(&grant,"get_section",json!({"session_code":"desk:YQ","format":"annotated","expected_revision":"1"})).await.ok().unwrap();
  assert_eq!(stale.status(), StatusCode::CONFLICT);
  assert!(
    stale.extensions().get::<PendingSessionRead>().is_none()
  );
  let invalid = invoke(&grant,"get_section",json!({"session_code":"desk:YQ","format":"annotated","occurrence":1})).await;
  assert_eq!(invalid.err().map(|e| e.0), Some(-32602));
  let reply = invoke(&grant,"get_section",json!({"session_code":"desk:YQ","format":"annotated","expected_revision":"0"})).await.ok().unwrap();
  let read =
    reply.extensions().get::<PendingRead>().unwrap().clone();
  let pending = reply
    .extensions()
    .get::<PendingSessionRead>()
    .unwrap()
    .clone();
  assert_eq!(success(reply).await, focused);
  assert_eq!(f.a.session_touches.load(SeqCst), 4);
  grant
    .finish_read(Some(read), Some(pending))
    .await
    .ok()
    .unwrap();
  assert_eq!(f.a.session_touches.load(SeqCst), 5);
}
