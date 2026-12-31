use super::*;
use crate::catalog::{
  EntryRow, Namespace, WorkingEntry, WorkingVersion, advance,
  encode,
};
use async_trait::async_trait;
use axum::{
  body::{Body, to_bytes},
  http::{Method, Request as HttpRequest},
  response::Response,
};
use serde_json::{Value, json};
use sousarc_model::{
  Entry, Kind, Scope, User, Workshop,
  external::{ExternalAccess, GrantTarget, TargetKind},
};
use sousarc_store::{Batch, Record, SharedStore, Store};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const SESSION: &str = "test/session";
const ACCOUNT: &str = "test/account";

// Apply a concurrent change after encoding, just before the final comparison.
struct DuringRead {
  inner: SharedStore,
  pending: Mutex<Option<Batch>>,
  bodies: Mutex<Vec<String>>,
  fail: Mutex<Option<String>>,
}

#[async_trait]
impl Store for DuringRead {
  async fn get(
    &self,
    key: &str,
  ) -> anyhow::Result<Option<Vec<u8>>> {
    if key.starts_with("documents/body/")
      || key.starts_with("documents/working-body/")
    {
      self.bodies.lock().unwrap().push(key.to_owned());
      if self.fail.lock().unwrap().as_deref() == Some(key) {
        anyhow::bail!("test body read failed")
      }
    }
    self.inner.get(key).await
  }

  async fn scan(
    &self,
    prefix: &str,
  ) -> anyhow::Result<Vec<Record>> {
    self.inner.scan(prefix).await
  }

  async fn commit_before(
    &self,
    batch: Batch,
    deadline: Option<u64>,
  ) -> anyhow::Result<bool> {
    if batch
      .checks
      .iter()
      .any(|(key, _)| key.starts_with("documents/revision/"))
    {
      let pending = self.pending.lock().unwrap().take();
      if let Some(update) = pending {
        assert!(self.inner.commit(update).await?);
      }
    }
    self.inner.commit_before(batch, deadline).await
  }
}

struct Fixture {
  store: Arc<DuringRead>,
  session: ExternalAccess,
  ns: Namespace,
  workshop: Uuid,
  _dir: tempfile::TempDir,
}

impl Fixture {
  async fn new() -> Self {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(DuringRead {
      inner: sousarc_fjall::open(&dir.path().join("db"))
        .unwrap(),
      pending: Mutex::default(),
      bodies: Mutex::default(),
      fail: Mutex::default(),
    });
    let owner = Uuid::now_v7();
    let ns = Namespace::Owner(owner);
    let workshop = Uuid::now_v7();
    let session = ExternalAccess {
      user: User {
        key: owner.to_string(),
        id: "alice".into(),
        display_name: "Alice".into(),
      },
      grant_id: "test-browser".into(),
      session_name: None,
      target: None,
      read: true,
      write: false,
      batch_export: false,
      images: false,
      expires_at: u64::MAX,
      public_origin: "https://example.test".into(),
      public_path: String::new(),
      checks: vec![
        (SESSION.into(), Some(vec![1])),
        (ACCOUNT.into(), Some(vec![1])),
      ],
    };
    let mut batch = Batch {
      writes: session.checks.clone(),
      ..Batch::default()
    };
    batch.writes.push((
      ns.workshop(workshop),
      Some(
        encode(&Workshop {
          key: workshop.to_string(),
          id: "w".into(),
          title: "W".into(),
        })
        .unwrap(),
      ),
    ));
    assert!(store.commit(batch).await.unwrap());
    Self {
      store,
      session,
      ns,
      workshop,
      _dir: dir,
    }
  }

  fn row(&self, key: Uuid, title: &str) -> EntryRow {
    EntryRow {
      entry: Entry {
        kind: Kind::Book,
        key: key.to_string(),
        title: title.into(),
        id: None,
        workshop: Some(self.workshop.to_string()),
        parent: None,
        scope: None,
      },
      order: 0,
      short_summary: None,
      overview_markdown: None,
    }
  }

  async fn add(
    &self,
    title: &str,
    body: Option<&Value>,
  ) -> Uuid {
    let key = Uuid::now_v7();
    let mut batch = Batch::default();
    batch.writes.push((
      self.ns.entry(key),
      Some(encode(&self.row(key, title)).unwrap()),
    ));
    if let Some(value) = body {
      batch
        .writes
        .push((self.ns.body(key), Some(pack(value))));
    }
    advance(&mut batch, self.ns);
    assert!(self.store.commit(batch).await.unwrap());
    key
  }

  async fn save(
    &self,
    key: Uuid,
    title: &str,
    body: Value,
    revision: u64,
  ) {
    let working = WorkingEntry {
      row: self.row(key, title),
      version: WorkingVersion {
        revision,
        has_working_body: true,
      },
    };
    let mut batch = Batch::default();
    batch.writes.extend([
      (
        self.ns.working_entry(key),
        Some(encode(&working).unwrap()),
      ),
      (self.ns.working_body(key), Some(pack(&body))),
    ]);
    advance(&mut batch, self.ns);
    assert!(self.store.commit(batch).await.unwrap());
  }

  async fn reject(&self, input: Value, status: StatusCode) {
    let res = self.send(input.to_string()).await;
    assert_eq!(res.status(), status);
    assert!(
      to_bytes(res.into_body(), 0).await.unwrap().is_empty()
    );
  }

  async fn send(&self, body: String) -> Response {
    self.send_with_limit(body, MAX_RESPONSE).await
  }

  async fn send_with_limit(
    &self,
    body: String,
    limit: usize,
  ) -> Response {
    let app = crate::router(self.store.clone(), limit);
    let request = HttpRequest::builder()
      .method(Method::QUERY)
      .uri("/reference-health")
      .header(header::CONTENT_TYPE, "application/json")
      .extension(self.session.user.clone())
      .extension(self.session.clone())
      .body(Body::from(body))
      .unwrap();
    let result = app.oneshot(request).await.unwrap();
    assert_eq!(
      result.headers()[header::CACHE_CONTROL],
      "no-store"
    );
    result
  }

  async fn fetch(&self, input: Value) -> Value {
    let response = self.send(input.to_string()).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
      response.headers()[header::CONTENT_TYPE],
      "application/json"
    );
    serde_json::from_slice(
      &to_bytes(response.into_body(), MAX_RESPONSE)
        .await
        .unwrap(),
    )
    .unwrap()
  }
}

const EXPORT: &str = "01900123-4567-7000-8000-000000000003";

fn pack(value: &Value) -> Vec<u8> {
  sousarc_ssdf::pack(
    &serde_json::from_value(value.clone()).unwrap(),
  )
  .unwrap()
}

fn dataset(age: &str) -> Value {
  let mut data: Value = serde_json::from_str(include_str!(
    "../../../../ssdf/tests/fixtures/table-functions.json"
  ))
  .unwrap();
  data["doc-root"]["children"][0]["body"]["rows"][1]["cols"]
    [1]["children"][0]["children"][0]["text"] = json!(age);
  data
}

fn body(children: Vec<Value>) -> Value {
  json!({"schema_version":13,"doc-root":{
    "type":"section","anchor":"Q000000000A","heading":{"level":1,"title":"Heading"},
    "children":children
  }})
}

fn block(n: usize, spec: Value) -> Value {
  json!({"type":"block_reference","key":format!("Q{n:09}A"),"ref":spec})
}

fn import(source: Uuid) -> Value {
  json!({"kind":"import","document":source,"export_id":EXPORT})
}

fn four(source: Uuid) -> Value {
  let target = json!({"kind":"table","key":"report0000A"});
  body(vec![
    json!({"type":"section","anchor":"Q000000001A","heading":{"level":2,"title":"Uses"},"children":[
      block(2,import(source)),block(9,import(source)),
      block(3,json!({"kind":"retrieve","document":source,"target":target})),
      block(4,json!({"kind":"snippet","document":source,"target":target})),
    ]}),
  ])
}

#[tokio::test]
async fn checks_each_insertion_against_the_original_book_and_rechecks_repairs()
 {
  let f = Fixture::new().await;
  let source = f.add("source", Some(&dataset("24"))).await;
  let book = f.add("book", Some(&four(source))).await;
  let query = json!({"book":book});
  assert_eq!(f.fetch(query.clone()).await["total"], 0);

  f.save(source, "new source", dataset("25"), 1).await;
  let first = f.fetch(json!({"book":book,"limit":2})).await;
  let second = f.fetch(json!({"book":book,"offset":2,"limit":2,"version":first["version"]})).await;
  assert_eq!(first["total"], 4);
  assert_eq!(first["documents"], 1);
  assert_eq!(second["unchecked"], 0);
  assert_eq!(second["version"], first["version"]);
  let items: Vec<_> = [&first, &second]
    .into_iter()
    .flat_map(|page| page["items"].as_array().unwrap())
    .collect();
  for (i, (key, kind)) in [
    (2, "import"),
    (9, "import"),
    (3, "retrieve"),
    (4, "snippet"),
  ]
  .into_iter()
  .enumerate()
  {
    let item = items[i];
    assert_eq!(item["document"], book.to_string());
    assert_eq!(item["anchor"], "Q000000001A");
    assert_eq!(item["key"], format!("Q{key:09}A"));
    assert_eq!(item["kind"], kind);
    assert_eq!(item["issue"], "formula");
    assert_eq!(item["category"], "formula");
    assert_eq!(
      item["source"],
      json!({"document":source,"title":"new source","revision":"1","anchor":"AAAAAAAAAAE","cell":"lookupCol0A"})
    );
  }
  f.save(source, "source", dataset("24"), 2).await;
  f.reject(
    json!({"book":book,"offset":2,"version":first["version"]}),
    StatusCode::CONFLICT,
  )
  .await;
  assert_eq!(f.fetch(query.clone()).await["total"], 0);
  let mut replaced = dataset("24");
  replaced["metadata"]["exports"][0]["id"] =
    json!(Uuid::now_v7());
  f.save(source, "source", replaced, 3).await;
  let page = f.fetch(query).await;
  assert_eq!(page["total"], 2);
  for item in page["items"].as_array().unwrap() {
    assert_eq!(item["category"], "broken");
    assert_eq!(item["issue"], "missing_export");
    assert_eq!(item["kind"], "import");
    assert!(item.get("source").is_none());
  }
}

#[tokio::test]
async fn covers_book_pages_descendants_and_book_tags_without_any_references()
 {
  let f = Fixture::new().await;
  let data = dataset("25");
  let book = f.add("book", Some(&data)).await;
  let other = f.add("outside", Some(&data)).await;
  let page = Uuid::now_v7();
  let child = Uuid::now_v7();
  let tag = Uuid::now_v7();
  let hidden = Uuid::now_v7();
  let mut batch = Batch::default();
  for (key, parent, kind) in [
    (page, book, Kind::Page),
    (child, page, Kind::Page),
    (tag, book, Kind::Tag),
    (hidden, book, Kind::Page),
  ] {
    let mut row = f.row(key, "nested");
    row.entry.kind = kind;
    row.entry.parent = Some(parent.to_string());
    if kind == Kind::Tag {
      row.entry.scope = Some(Scope::Book);
    }
    batch.writes.extend([
      (f.ns.entry(key), Some(encode(&row).unwrap())),
      (f.ns.body(key), Some(pack(&data))),
    ]);
  }
  batch.writes.push((f.ns.deletion(hidden), Some(vec![])));
  advance(&mut batch, f.ns);
  assert!(f.store.commit(batch).await.unwrap());
  let result = f.fetch(json!({"book":book})).await;
  assert_eq!(result["documents"], 4);
  assert_eq!(result["total"], 4);
  assert_eq!(result["unchecked"], 0);
  for (i, key) in
    [book, page, child, tag].into_iter().enumerate()
  {
    let item = &result["items"][i];
    assert_eq!(item["document"], key.to_string());
    assert_eq!(item["kind"], "formula");
    assert_eq!(item["key"], "lookupCol0A");
    assert_eq!(item["source"]["cell"], item["key"]);
    assert_eq!(item["source"]["document"], item["document"]);
  }
  for key in [hidden, other] {
    assert!(
      !f.store.bodies.lock().unwrap().contains(&f.ns.body(key))
    );
  }
  f.reject(json!({"book":page}), StatusCode::NOT_FOUND)
    .await;
}

#[tokio::test]
async fn distinguishes_split_blocks_empty_snippet_inline_failure_and_cycle()
 {
  let f = Fixture::new().await;
  let blocks = [1,2,3].map(|n|json!({"type":"paragraph","key":format!("P{n:09}A"),"children":[]}));
  let source =
    f.add("source", Some(&body(blocks.to_vec()))).await;
  let book = f.add("book", None).await;
  f.save(book,"working",body(vec![
    block(1,json!({"kind":"retrieve","document":source,"target":{"kind":"blocks","parent":"Q000000000A","keys":["P000000001A","P000000003A"]}})),
    block(2,json!({"kind":"snippet","document":source,"mode":"headings","query":"absent"})),
    json!({"type":"paragraph","key":"Q000000003A","children":[{"type":"inline_reference","key":"Q000000004A","ref":import(source)}]}),
    block(5,json!({"kind":"retrieve","document":book,"target":{"kind":"section","key":"Q000000000A"}})),
  ]),1).await;
  let result = f.fetch(json!({"book":book})).await;
  let items = result["items"].as_array().unwrap();
  for (n, issue, category) in [
    (1, "missing_target", "broken"),
    (2, "empty", "empty"),
    (4, "missing_export", "broken"),
    (5, "cycle", "broken"),
  ] {
    let key = format!("Q{n:09}A");
    assert!(items.iter().any(|i| i["key"] == key
      && i["issue"] == issue
      && i["category"] == category));
  }
  assert_eq!(result["unchecked"], 0);
}

#[tokio::test]
async fn rechecks_every_hop_and_never_counts_hidden_documents()
{
  let f = Fixture::new().await;
  let source = f.add("private", Some(&dataset("25"))).await;
  let middle = f.add("middle", Some(&four(source))).await;
  let query_body = body(vec![
    block(
      1,
      json!({"kind":"retrieve","document":middle,"target":{"kind":"section","key":"Q000000000A"}}),
    ),
    block(2, json!({"kind":"index","document":source})),
    block(3, json!({"kind":"index","document":Uuid::now_v7()})),
  ]);
  let book = f.add("book", Some(&query_body)).await;
  let query = json!({"book":book});
  let mut hide = Batch::default();
  hide.writes.push((f.ns.deletion(source), Some(vec![])));
  advance(&mut hide, f.ns);
  *f.store.pending.lock().unwrap() = Some(hide);
  let page = f.fetch(query.clone()).await;
  assert_eq!(page["documents"], 1);
  assert_eq!(page["unchecked"], 1);
  assert_eq!(page["total"], 3);
  assert!(!page.to_string().contains("private"));
  assert!(!page.to_string().contains(&source.to_string()));
  for item in page["items"].as_array().unwrap() {
    assert_eq!(item["category"], "unchecked");
    assert_eq!(item["issue"], "unavailable");
    assert!(item.get("source").is_none());
  }
  f.store.bodies.lock().unwrap().clear();
  assert_eq!(f.fetch(query).await, page);
  assert_eq!(
    *f.store.bodies.lock().unwrap(),
    [f.ns.body(book), f.ns.body(middle)]
  );
  for key in [source, Uuid::now_v7()] {
    f.reject(json!({"book":key}), StatusCode::NOT_FOUND)
      .await;
  }
}

#[tokio::test]
async fn rechecks_global_version_and_session_before_publishing()
{
  let mut f = Fixture::new().await;
  let book = f.add("book", Some(&dataset("25"))).await;
  let query = json!({"book":book});
  let page = f.fetch(query.clone()).await;
  let mut update = Batch::default();
  advance(&mut update, Namespace::Global);
  *f.store.pending.lock().unwrap() = Some(update);
  f.reject(
    json!({"book":book,"version":page["version"]}),
    StatusCode::CONFLICT,
  )
  .await;
  let mut revoke = Batch::default();
  revoke.writes.push((SESSION.into(), None));
  *f.store.pending.lock().unwrap() = Some(revoke);
  f.reject(query.clone(), StatusCode::UNAUTHORIZED).await;
  f.store.bodies.lock().unwrap().clear();
  f.reject(query.clone(), StatusCode::UNAUTHORIZED).await;
  f.session.target = Some(GrantTarget {
    kind: TargetKind::Book,
    key: book.to_string(),
  });
  f.reject(query.clone(), StatusCode::FORBIDDEN).await;
  f.session.target = None;
  f.session.read = false;
  f.reject(query.clone(), StatusCode::FORBIDDEN).await;
  f.session.read = true;
  f.session.checks.clear();
  f.reject(query, StatusCode::FORBIDDEN).await;
  assert!(f.store.bodies.lock().unwrap().is_empty());
}

#[tokio::test]
async fn rejects_ambiguous_or_oversized_requests_before_reading()
 {
  let f = Fixture::new().await;
  let key = f.add("book", None).await;
  for bad in [
    json!([key]),
    json!({}),
    json!({"book":key,"extra":1}),
    json!({"book":key.simple().to_string()}),
    json!({"book":key,"limit":null}),
    json!({"book":key,"limit":0}),
    json!({"book":key,"limit":101}),
    json!({"book":key,"version":null}),
    json!({"book":key,"offset":-1}),
  ] {
    f.reject(bad, StatusCode::BAD_REQUEST).await;
  }
  assert_eq!(
    f.send(format!(r#"{{"book":"{key}","book":"{key}"}}"#))
      .await
      .status(),
    StatusCode::BAD_REQUEST
  );
  assert_eq!(
    f.send(" ".repeat(8193)).await.status(),
    StatusCode::PAYLOAD_TOO_LARGE
  );
  assert!(f.store.bodies.lock().unwrap().is_empty());
}

#[tokio::test]
async fn marks_transient_failures_as_unchecked_and_invalidates_the_page_on_recovery()
 {
  let f = Fixture::new().await;
  let source = f.add("private", Some(&dataset("24"))).await;
  let book = f.add("book", Some(&four(source))).await;
  *f.store.fail.lock().unwrap() = Some(f.ns.body(source));
  let query = json!({"book":book});
  let result = f.fetch(query.clone()).await;
  assert_eq!(result["unchecked"], 1);
  assert_eq!(result["total"], 4);
  for item in result["items"].as_array().unwrap() {
    assert_eq!(item["issue"], "unavailable");
    assert_eq!(item["category"], "unchecked");
    assert!(item.get("source").is_none());
  }
  *f.store.fail.lock().unwrap() = None;
  f.reject(
    json!({"book":book,"version":result["version"]}),
    StatusCode::CONFLICT,
  )
  .await;
  assert_eq!(f.fetch(query).await["total"], 0);
}

#[tokio::test]
async fn large_root_uses_the_book_budget_and_keeps_the_dependency_limit()
 {
  let f = Fixture::new().await;
  let mut data = dataset("25");
  // A compressible paragraph puts this saved body just above the
  // dependency limit. Its unreferenced formula still fits the Book scan.
  data["doc-root"]["children"].as_array_mut().unwrap().push(json!({
    "type":"paragraph","key":"Q000000001A","children":[
      {"type":"text","key":"Q000000002A","text":"x".repeat(sousarc_ssdf::resolution::MAX_BYTES)}
    ]
  }));
  let book = f.add("large", Some(&data)).await;
  let consumer = f
    .add("consumer", Some(&body(vec![block(1, import(book))])))
    .await;
  // The same body a second time exceeds the total 32 MiB allowance.
  let page = Uuid::now_v7();
  let mut row = f.row(page, "page");
  row.entry.kind = Kind::Page;
  row.entry.parent = Some(book.to_string());
  let mut batch = Batch::default();
  batch.writes.extend([
    (f.ns.entry(page), Some(encode(&row).unwrap())),
    (f.ns.body(page), Some(pack(&data))),
  ]);
  advance(&mut batch, f.ns);
  assert!(f.store.commit(batch).await.unwrap());
  drop(data);
  for key in [book, consumer] {
    let response = f
      .send_with_limit(
        json!({"book":key}).to_string(),
        32 * 1024 * 1024,
      )
      .await;
    assert_eq!(response.status(), StatusCode::OK);
    let result: Value = serde_json::from_slice(
      &to_bytes(response.into_body(), MAX_RESPONSE)
        .await
        .unwrap(),
    )
    .unwrap();
    assert_eq!(result["total"], 1);
    assert_eq!(result["unchecked"], 1);
    let item = &result["items"][0];
    assert_eq!(item["document"], key.to_string());
    if key == book {
      assert_eq!(result["documents"], 2);
      assert_eq!(item["issue"], "formula");
      assert_eq!(item["source"]["cell"], "lookupCol0A");
    } else {
      assert_eq!(result["documents"], 1);
      assert_eq!(item["issue"], "limit");
      assert_eq!(item["category"], "unchecked");
    }
  }
}

#[tokio::test]
async fn limits_dependency_bytes_and_reports_uninspected_roots()
{
  let f = Fixture::new().await;
  let source = f.add("large", Some(&dataset("25"))).await;
  let book = f.add("book", Some(&four(source))).await;
  for (limit, total) in [(1024, 4), (16, 0)] {
    let response = f
      .send_with_limit(json!({"book":book}).to_string(), limit)
      .await;
    assert_eq!(response.status(), StatusCode::OK);
    let result: Value = serde_json::from_slice(
      &to_bytes(response.into_body(), MAX_RESPONSE)
        .await
        .unwrap(),
    )
    .unwrap();
    assert_eq!(result["documents"], 1);
    assert_eq!(result["unchecked"], 1);
    assert_eq!(result["total"], total);
    for item in result["items"].as_array().unwrap() {
      assert_eq!(item["issue"], "limit");
      assert_eq!(item["category"], "unchecked");
    }
  }
}

#[tokio::test]
async fn limits_work_across_roots_and_counts_the_remaining_visible_documents()
 {
  let f = Fixture::new().await;
  let book = f.add("book", None).await;
  let mut batch = Batch::default();
  for _ in 0..scan::MAX_VISITS + 1 {
    let key = Uuid::now_v7();
    let mut row = f.row(key, "page");
    row.entry.kind = Kind::Page;
    row.entry.parent = Some(book.to_string());
    batch
      .writes
      .push((f.ns.entry(key), Some(encode(&row).unwrap())));
  }
  advance(&mut batch, f.ns);
  assert!(f.store.commit(batch).await.unwrap());
  let result = f.fetch(json!({"book":book})).await;
  assert_eq!(result["documents"], scan::MAX_VISITS + 2);
  assert_eq!(result["unchecked"], 2);
  assert_eq!(result["total"], 0);
  assert_eq!(
    f.store.bodies.lock().unwrap().len(),
    scan::MAX_VISITS
  );
}

#[tokio::test]
async fn tracks_body_outputs_and_function_cells_individually_across_repairs()
 {
  let f = Fixture::new().await;
  let mut data: Value = serde_json::from_str(include_str!(
    "../../../../ssdf/tests/fixtures/body-functions.json"
  ))
  .unwrap();
  let book = f.add("統計", Some(&data)).await;
  let query = json!({"book":book});
  assert_eq!(f.fetch(query.clone()).await["total"], 0);
  let heading =
    "/doc-root/children/2/body/rows/0/cols/1/children/0/text";
  *data.pointer_mut(heading).unwrap() = json!("年齢（歳）");
  f.save(book, "統計", data.clone(), 1).await;
  let failed = f.fetch(query.clone()).await;
  assert_eq!(failed["total"], 3);
  assert_eq!(failed["unchecked"], 0);
  for key in ["output0000A", "totalCell0A", "output0001A"] {
    let item = failed["items"]
      .as_array()
      .unwrap()
      .iter()
      .find(|item| item["key"] == key)
      .unwrap();
    assert_eq!(item["kind"], "formula");
    assert_eq!(item["category"], "formula");
    assert_eq!(item["anchor"], "AAAAAAAAAAE");
    assert_eq!(item["source"]["cell"], key);
  }
  *data.pointer_mut(heading).unwrap() = json!("年齢");
  f.save(book, "統計", data, 2).await;
  assert_eq!(f.fetch(query).await["total"], 0);
}

#[tokio::test]
async fn keeps_distinct_cells_at_one_insertion_and_caps_large_pages()
 {
  let f = Fixture::new().await;
  let mut data = dataset("25");
  data["doc-root"]["children"][0]["body"]["rows"][2]["cols"]
    [0]["children"][0]["text"] = json!("Beryl");
  let title = "\u{0001}".repeat(5000);
  let source = f.add(&title, Some(&data)).await;
  let book = f
    .add(
      &title,
      Some(&body(
        (1..=51).map(|i| block(i, import(source))).collect(),
      )),
    )
    .await;
  let first = f.fetch(json!({"book":book,"limit":100})).await;
  assert_eq!(first["total"], 102);
  assert_eq!(first["items"].as_array().unwrap().len(), 100);
  assert_ne!(
    first["items"][0]["source"]["cell"],
    first["items"][1]["source"]["cell"]
  );
  assert_eq!(
    first["items"][0]["key"],
    first["items"][1]["key"]
  );
  let last = f.fetch(json!({"book":book,"offset":100,"limit":100,"version":first["version"]})).await;
  assert_eq!(last["items"].as_array().unwrap().len(), 2);
  assert_eq!(last["items"][0]["key"], "Q000000051A");
}

#[tokio::test]
async fn late_inline_formula_dependency_is_authorized_even_outside_the_selected_cell()
 {
  let f = Fixture::new().await;
  let hidden = f.add("private", Some(&dataset("25"))).await;
  let mut batch = Batch::default();
  batch.writes.push((f.ns.deletion(hidden), Some(vec![])));
  advance(&mut batch, f.ns);
  assert!(f.store.commit(batch).await.unwrap());
  let source = f.add("source", Some(&body(vec![json!({
    "type":"table","header":{"metadata":{"key":"report0000A"},"settings":{}},
    "body":{"rows":[{"type":"table_row","key":"Cell000001A","cols":[
      {"type":"table_cell","key":"Cell000002A","children":[
        {"type":"inline_reference","key":"Cell000003A","ref":import(hidden)}
      ]},
      {"type":"function_cell","key":"Cell000004A","formula":{"language_version":1,"source":"cell_ref(self, 0, 0).number() + 1"}}
    ]}]}
  })]))).await;
  let book = f.add("book",Some(&body(vec![json!({
    "type":"paragraph","key":"Q000000001A","children":[
      {"type":"inline_reference","key":"Q000000002A","ref":{"kind":"retrieve","document":source,
        "target":{"kind":"cell","table":"report0000A","key":"Cell000004A"}}}
    ]
  })]))).await;
  let page = f.fetch(json!({"book":book})).await;
  assert_eq!(page["total"], 1);
  assert_eq!(page["unchecked"], 1);
  let item = &page["items"][0];
  assert_eq!(item["issue"], "unavailable");
  assert_eq!(item["category"], "unchecked");
  assert_eq!(item["key"], "Q000000002A");
  assert_eq!(item["source"]["document"], source.to_string());
  assert_eq!(item["source"]["cell"], "Cell000004A");
  assert!(!page.to_string().contains(&hidden.to_string()));
  assert!(!page.to_string().contains("private"));
  assert_eq!(
    *f.store.bodies.lock().unwrap(),
    [f.ns.body(book), f.ns.body(source)]
  );
}

fn link(n: usize, href: String) -> Value {
  json!({"type":"link","key":format!("L{n:09}A"),"href":href,
    "children":[{"type":"text","key":format!("T{n:09}A"),"text":"参照先"}]})
}

#[tokio::test]
async fn inspects_each_authored_link_in_order_and_rechecks_its_revision()
 {
  let f = Fixture::new().await;
  let source = f.add("source", Some(&body(vec![
    json!({"type":"paragraph","key":"former0000A","children":[]}),
    json!({"type":"table","header":{"metadata":{"key":"people0000A"},"settings":{}},
      "body":{"rows":[{"type":"table_row","key":"row0000000A","cols":[
        {"type":"table_cell","key":"cell000000A","children":[]}
      ]}]}}),
  ]))).await;
  let whole = format!("sarcdoc:{source}");
  let missing = format!("{whole}#former0000A");
  let book = f.add("book", None).await;
  let mut draft = body(vec![
    json!({"type":"section","anchor":"Q000000001A","heading":{"level":2,"title":"Links"},"children":[
      {"type":"paragraph","key":"P000000001A","children":[
        {"type":"strong","key":"S000000001A","children":[link(1,missing.clone())]},
        link(2,missing.clone()), link(3,whole.clone()), link(4,format!("{whole}#people0000A")),
        link(5,format!("sarcdoc:{book}#Q000000001A")),link(6,"https://example.test/".into())
      ]},
      {"type":"table","header":{"metadata":{"key":"table00000A"},"settings":{}},
        "body":{"rows":[{"type":"table_row","key":"row0000000A","cols":[
          {"type":"table_cell","key":"cell000000A","children":[link(7,format!("{whole}#cell000000A"))]}
        ]}]}}
    ]}),
    block(
      8,
      json!({"kind":"retrieve","document":source,"target":{"kind":"blocks","parent":"Q000000000A","keys":["former0000A"]}}),
    ),
  ]);
  draft["metadata"] = json!({"links":[{"href":missing}]});
  f.save(book, "book", draft.clone(), 1).await;
  let query = json!({"book":book});
  let page = f.fetch(query.clone()).await;
  assert_eq!(page["total"], 3);
  assert_eq!(page["unchecked"], 0);
  assert_eq!(
    *f.store.bodies.lock().unwrap(),
    [f.ns.working_body(book), f.ns.body(source)]
  );
  for (i, n) in [1, 2, 7].into_iter().enumerate() {
    let item = &page["items"][i];
    assert_eq!(item["kind"], "link");
    assert_eq!(item["category"], "broken");
    assert_eq!(item["issue"], "missing_target");
    assert_eq!(item["revision"], "1");
    assert_eq!(item["anchor"], "Q000000001A");
    assert_eq!(item["key"], format!("L{n:09}A"));
    assert!(item.get("source").is_none());
  }
  let next = f.fetch(json!({"book":book,"limit":1,"offset":1,"version":page["version"]})).await;
  assert_eq!(next["items"], json!([page["items"][1]]));
  draft["doc-root"]["children"][0]["children"][1]["body"]["rows"]
    [0]["cols"][0]["children"][0]["href"] = json!(whole);
  for (revision, path, count) in [
    (2, "/doc-root/children/0/children/0/children/1/href", 1),
    (
      3,
      "/doc-root/children/0/children/0/children/0/children/0/href",
      0,
    ),
  ] {
    *draft.pointer_mut(path).unwrap() =
      json!(format!("{whole}#Q000000000A"));
    f.save(book, "book", draft.clone(), revision).await;
    let result = f.fetch(query.clone()).await;
    assert_eq!(result["total"], count);
    assert_eq!(result["unchecked"], 0);
    if count == 1 {
      assert_eq!(result["items"][0]["key"], "L000000001A");
    }
  }
  f.reject(
    json!({"book":book,"version":page["version"]}),
    StatusCode::CONFLICT,
  )
  .await;
}

#[tokio::test]
async fn links_hide_unreadable_destinations_and_separate_invalid_addresses()
 {
  let f = Fixture::new().await;
  let hidden = f.add("private", Some(&dataset("24"))).await;
  let absent = Uuid::now_v7();
  let empty = f.add("empty", None).await;
  let payload = body(vec![
    json!({"type":"paragraph","key":"P000000001A","children":[
      link(1,format!("sarcdoc:{hidden}")),link(2,format!("sarcdoc:{absent}")),
      link(3,format!("sarcdoc:{hidden}#AAAAAAAAAAE")),link(4,format!("sarcdoc:{absent}#AAAAAAAAAAE")),
      link(5,format!("sarcdoc:{empty}")),link(6,format!("sarcdoc:{empty}#AAAAAAAAAAE")),
      link(7,format!("sarcdoc:{}",Uuid::nil()))
    ]}),
  ]);
  let book = f.add("book", Some(&payload)).await;
  let mut hide = Batch::default();
  hide.writes.push((f.ns.deletion(hidden), Some(vec![])));
  advance(&mut hide, f.ns);
  *f.store.pending.lock().unwrap() = Some(hide);
  let query = json!({"book":book});
  let page = f.fetch(query.clone()).await;
  assert_eq!(page["total"], 6);
  assert_eq!(page["unchecked"], 1);
  assert_eq!(page["documents"], 1);
  for value in [
    "private".to_owned(),
    hidden.to_string(),
    absent.to_string(),
  ] {
    assert!(!page.to_string().contains(&value));
  }
  for item in &page["items"].as_array().unwrap()[..4] {
    assert_eq!(item["issue"], "unavailable");
    assert_eq!(item["category"], "unchecked");
    assert_eq!(item["message"], page["items"][0]["message"]);
  }
  assert_eq!(page["items"][4]["issue"], "missing_target");
  assert_eq!(page["items"][5]["issue"], "invalid_link");
  f.store.bodies.lock().unwrap().clear();
  assert_eq!(f.fetch(query).await, page);
  assert_eq!(
    *f.store.bodies.lock().unwrap(),
    [f.ns.body(book), f.ns.body(empty)]
  );
}

#[tokio::test]
async fn link_checks_share_limits_and_invalidate_transient_results()
 {
  let f = Fixture::new().await;
  let source = f.add("large", Some(&dataset("24"))).await;
  let href = format!("sarcdoc:{source}#people0000A");
  let mut payload = body(vec![
    json!({"type":"paragraph","key":"P000000001A","children":[
      link(1,href.clone()),link(2,href),link(3,format!("sarcdoc:{source}"))
    ]}),
  ]);
  payload["schema_version"] = json!(9);
  let book = f.add("book", Some(&payload)).await;
  let query = json!({"book":book});
  let response =
    f.send_with_limit(query.to_string(), 1024).await;
  let limited: Value = serde_json::from_slice(
    &to_bytes(response.into_body(), MAX_RESPONSE)
      .await
      .unwrap(),
  )
  .unwrap();
  assert_eq!(limited["unchecked"], 1);
  assert_eq!(limited["total"], 2);
  for item in limited["items"].as_array().unwrap() {
    assert_eq!(item["category"], "unchecked");
    assert_eq!(item["issue"], "limit");
  }
  *f.store.fail.lock().unwrap() = Some(f.ns.body(source));
  let page = f.fetch(query.clone()).await;
  assert_eq!(page["total"], 2);
  assert_eq!(page["items"][0]["issue"], "unavailable");
  *f.store.fail.lock().unwrap() = None;
  f.reject(
    json!({"book":book,"version":page["version"]}),
    StatusCode::CONFLICT,
  )
  .await;
  assert_eq!(f.fetch(query).await["total"], 0);
}

#[tokio::test]
async fn document_only_links_share_the_book_visit_budget_without_loading_bodies()
 {
  let f = Fixture::new().await;
  let mut sites: Vec<_> = (0..scan::MAX_VISITS - 1)
    .map(|n| link(n, format!("sarcdoc:{}", Uuid::now_v7())))
    .collect();
  let target = f.add("target", Some(&dataset("24"))).await;
  sites
    .push(link(scan::MAX_VISITS, format!("sarcdoc:{target}")));
  let payload = body(vec![
    json!({"type":"paragraph","key":"P000000001A","children":sites}),
  ]);
  let book = f.add("book", Some(&payload)).await;
  let page = f
    .fetch(json!({"book":book,"offset":scan::MAX_VISITS - 2}))
    .await;
  assert_eq!(page["total"], scan::MAX_VISITS);
  assert_eq!(page["items"][0]["issue"], "unavailable");
  assert_eq!(page["items"][1]["issue"], "limit");
  assert_eq!(page["unchecked"], 1);
  assert_eq!(
    *f.store.bodies.lock().unwrap(),
    [f.ns.body(book)]
  );
}

#[tokio::test]
async fn malformed_link_does_not_consume_the_remaining_book_budget()
 {
  let f = Fixture::new().await;
  let book = f.add("book", None).await;
  let page = Uuid::now_v7();
  let mut row = f.row(page, "page");
  row.entry.kind = Kind::Page;
  row.entry.parent = Some(book.to_string());

  // A single raw Zstd block lets the fixture bypass normal write validation.
  let paragraph = |sites: Vec<Value>| {
    body(vec![json!({
      "type":"paragraph","key":"P000000001A","children":sites
    })])
  };
  let raw = rmp_serde::to_vec_named(&paragraph(vec![link(
    1,
    "sarcdoc:broken".into(),
  )]))
  .unwrap();
  let size = raw.len() as u32;
  let mut packed = vec![0x28, 0xb5, 0x2f, 0xfd, 0xa0];
  packed.extend(size.to_le_bytes());
  packed.extend(&((size << 3) | 1).to_le_bytes()[..3]);
  packed.extend(raw);
  let missing = link(2, format!("sarcdoc:{page}#P000000001A"));
  let mut batch = Batch::default();
  batch.writes.extend([
    (f.ns.body(book), Some(packed)),
    (f.ns.entry(page), Some(encode(&row).unwrap())),
    (f.ns.body(page), Some(pack(&paragraph(vec![missing])))),
  ]);
  advance(&mut batch, f.ns);
  assert!(f.store.commit(batch).await.unwrap());
  let response = f
    .send_with_limit(
      json!({"book":book}).to_string(),
      128 * 1024 * 1024,
    )
    .await;
  let result: Value = serde_json::from_slice(
    &to_bytes(response.into_body(), MAX_RESPONSE)
      .await
      .unwrap(),
  )
  .unwrap();
  assert_eq!(result["items"][0]["issue"], "invalid_link");
  assert_eq!(result["unchecked"], 1);
  assert_eq!(result["total"], 2);
  assert_eq!(result["items"][1]["issue"], "missing_target");
  assert_eq!(result["items"][1]["document"], page.to_string());
}

#[tokio::test]
async fn links_and_references_count_each_target_once_per_root()
{
  let f = Fixture::new().await;
  let source = f.add("source", Some(&dataset("24"))).await;
  // Leave one slot after the Book, its import and unrelated documents.
  // A whole-document link followed by an anchor in the same document
  // must fit, as must a link back to the import.
  let target = f.add("target", Some(&dataset("25"))).await;
  let mut batch = Batch::default();
  let mut sites = Vec::new();
  for n in 0..scan::MAX_VISITS - 3 {
    let key = Uuid::now_v7();
    batch.writes.push((
      f.ns.entry(key),
      Some(encode(&f.row(key, "other")).unwrap()),
    ));
    sites.push(link(n, format!("sarcdoc:{key}")));
  }
  advance(&mut batch, f.ns);
  assert!(f.store.commit(batch).await.unwrap());
  sites.push(link(
    scan::MAX_VISITS - 2,
    format!("sarcdoc:{target}"),
  ));
  sites.push(link(
    scan::MAX_VISITS - 1,
    format!("sarcdoc:{target}#people0000A"),
  ));
  sites
    .push(link(scan::MAX_VISITS, format!("sarcdoc:{source}")));
  let payload = body(vec![
    block(1, import(source)),
    json!({"type":"paragraph","key":"P000000001A","children":sites}),
  ]);
  let book = f.add("book", Some(&payload)).await;
  let page = f.fetch(json!({"book":book})).await;
  assert_eq!(page["total"], 0);
  assert_eq!(page["unchecked"], 0);
  assert_eq!(
    *f.store.bodies.lock().unwrap(),
    [f.ns.body(book), f.ns.body(source), f.ns.body(target)]
  );
}

mod causes;
