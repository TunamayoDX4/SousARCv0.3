use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
mod capacity;

use super::*;
use crate::catalog::{
  EntryRow, Namespace, WorkingEntry, WorkingVersion, advance,
  encode,
};
use async_trait::async_trait;
use axum::{
  body::{Body, to_bytes},
  http::{Method, Request as HttpRequest, header},
  response::Response,
};
use serde_json::{Value, json};
use sousarc_model::{
  Entry, Kind as EntryKind, User, Workshop,
  external::{ExternalAccess, GrantTarget, TargetKind},
};
use sousarc_ssdf::{Document, pack};
use sousarc_store::{Record, SharedStore, Store};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const SESSION: &str = "test/usage-session";
const ACCOUNT: &str = "test/usage-account";
const EXPORT: &str = "01900123-4567-7000-8000-000000000001";

// Inject a concurrent write after the reverse scan, before stable_read
// rechecks both namespace generations and the credential.
struct DuringScan {
  inner: SharedStore,
  pending: Mutex<Option<Batch>>,
}

#[async_trait]
impl Store for DuringScan {
  async fn get(
    &self,
    key: &str,
  ) -> anyhow::Result<Option<Vec<u8>>> {
    self.inner.get(key).await
  }

  async fn scan(
    &self,
    prefix: &str,
  ) -> anyhow::Result<Vec<Record>> {
    let rows = self.inner.scan(prefix).await?;
    if prefix.contains("!usage/") {
      let pending = self.pending.lock().unwrap().take();
      if let Some(batch) = pending {
        assert!(self.inner.commit(batch).await?);
      }
    }
    Ok(rows)
  }

  async fn commit_before(
    &self,
    batch: Batch,
    deadline: Option<u64>,
  ) -> anyhow::Result<bool> {
    self.inner.commit_before(batch, deadline).await
  }
}

struct Fixture {
  store: Arc<DuringScan>,
  session: ExternalAccess,
  ns: Namespace,
  workshop: Uuid,
  source: Uuid,
  _dir: tempfile::TempDir,
}

impl Fixture {
  async fn new() -> Self {
    let dir = tempfile::tempdir().unwrap();
    let owner = Uuid::now_v7();
    let f = Self {
      store: Arc::new(DuringScan {
        inner: sousarc_fjall::open(&dir.path().join("db"))
          .unwrap(),
        pending: Mutex::default(),
      }),
      ns: Namespace::Owner(owner),
      workshop: Uuid::now_v7(),
      source: Uuid::now_v7(),
      session: ExternalAccess {
        user: User {
          key: owner.to_string(),
          id: "alice".into(),
          display_name: "Alice".into(),
        },
        grant_id: "browser".into(),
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
      },
      _dir: dir,
    };
    let mut batch = Batch {
      writes: f.session.checks.clone(),
      ..Batch::default()
    };
    batch.writes.extend([
      (
        f.ns.workshop(f.workshop),
        Some(
          encode(&Workshop {
            key: f.workshop.to_string(),
            id: "w".into(),
            title: "W".into(),
          })
          .unwrap(),
        ),
      ),
      (
        f.ns.entry(f.source),
        Some(encode(&f.row(f.source, "source")).unwrap()),
      ),
      (
        format!("{}/index-format", f.ns.revision()),
        Some(b"5".to_vec()),
      ),
    ]);
    f.commit(batch).await;
    f
  }

  fn row(&self, key: Uuid, title: &str) -> EntryRow {
    EntryRow {
      entry: Entry {
        kind: EntryKind::Book,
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

  async fn commit(&self, mut batch: Batch) {
    advance(&mut batch, self.ns);
    assert!(self.store.commit(batch).await.unwrap());
  }

  fn consumer(
    &self,
    batch: &mut Batch,
    title: &str,
    body: &Document,
  ) -> Uuid {
    let key = Uuid::now_v7();
    batch.writes.extend([
      (
        self.ns.entry(key),
        Some(encode(&self.row(key, title)).unwrap()),
      ),
      (self.ns.body(key), Some(pack(body).unwrap())),
    ]);
    key
  }

  async fn send(&self, body: String) -> Response {
    let request = HttpRequest::builder()
      .method(Method::QUERY)
      .uri("/reference-usages")
      .header(header::CONTENT_TYPE, "application/json")
      .extension(self.session.user.clone())
      .extension(self.session.clone())
      .body(Body::from(body))
      .unwrap();
    let response =
      crate::router(self.store.clone(), 1024 * 1024)
        .oneshot(request)
        .await
        .unwrap();
    assert_eq!(
      response.headers()[header::CACHE_CONTROL],
      "no-store"
    );
    response
  }

  async fn fetch(&self, request: Value) -> Value {
    let res = self.send(request.to_string()).await;
    assert_eq!(res.status(), StatusCode::OK);
    serde_json::from_slice(
      &to_bytes(res.into_body(), 1024 * 1024).await.unwrap(),
    )
    .unwrap()
  }

  async fn reject(&self, request: Value, status: StatusCode) {
    let res = self.send(request.to_string()).await;
    assert_eq!(res.status(), status);
    assert!(
      to_bytes(res.into_body(), 0).await.unwrap().is_empty()
    );
  }
}

fn body(source: Uuid, other: Uuid) -> Document {
  let import = json!({"kind":"import","document":source,"export_id":EXPORT});
  serde_json::from_value(json!({
    "schema_version":13,"doc-root":{"type":"section","anchor":"AAAAAAAAAAE","heading":{"level":1,"title":"A"},"children":[
      {"type":"block_reference","key":"AAAAAAAAAAI","ref":import},
      {"type":"block_reference","key":"AAAAAAAAAAM","ref":{"kind":"index","document":source}},
      {"type":"block_reference","key":"AAAAAAAAAAQ","ref":{"kind":"snippet","document":source}},
      {"type":"block_reference","key":"AAAAAAAAAAU","ref":{"kind":"import","document":other,"export_id":EXPORT}},
      {"type":"section","anchor":"AAAAAAAAAAY","heading":{"level":2,"title":"B"},"children":[
        {"type":"paragraph","key":"AAAAAAAAAAc","children":[
          {"type":"inline_reference","key":"AAAAAAAAAAg","ref":import},
          {"type":"inline_reference","key":"AAAAAAAAAAk","ref":{"kind":"retrieve","document":source,
            "target":{"kind":"cell","table":"AAAAAAAAAAE","key":"AAAAAAAAAAI"}}}
        ]}
      ]}
    ]}
  })).unwrap()
}

#[tokio::test]
async fn backfill_counts_only_visible_direct_uses() {
  let f = Fixture::new().await;
  let mut batch = Batch::default();
  let other = f.consumer(
    &mut batch,
    "other",
    &Document::empty_with_title("other").unwrap(),
  );
  let original = body(f.source, other);
  let consumer = f.consumer(&mut batch, "readable", &original);
  let hidden = f.consumer(&mut batch, "secret", &original);
  f.commit(batch).await;
  let query = json!({"document":f.source});
  // Rebuild from format 5, then leave a stale posting behind deliberately.
  let before = f.fetch(query.clone()).await;
  assert_eq!(before["total"], 6);
  assert_eq!(before["documents"], 2);
  assert_eq!(
    before["exports"],
    json!([{"export_id":EXPORT,"total":4,"documents":2}])
  );
  let mut hide = Batch::default();
  hide.writes.push((f.ns.deletion(hidden), Some(vec![])));
  advance(&mut hide, f.ns);
  *f.store.pending.lock().unwrap() = Some(hide);
  let visible = f.fetch(query.clone()).await;
  assert_eq!(visible["total"], 3);
  assert_eq!(visible["documents"], 1);
  assert_eq!(visible["imports"], 2);
  assert_eq!(visible["retrieves"], 1);
  assert_eq!(
    visible["exports"],
    json!([{"export_id":EXPORT,"documents":1,"total":2}])
  );
  assert!(!visible.to_string().contains("secret"));
  assert!(!visible.to_string().contains(&hidden.to_string()));
  let version = &visible["version"];
  assert_ne!(version, &before["version"]);
  f.reject(
    json!({
      "document":f.source,"version":before["version"],"offset":1
    }),
    StatusCode::CONFLICT,
  )
  .await;
  for (offset, anchor, key) in [
    (0, "AAAAAAAAAAE", "AAAAAAAAAAI"),
    (1, "AAAAAAAAAAY", "AAAAAAAAAAg"),
  ] {
    let page = f
      .fetch(json!({
        "document":f.source,"version":version,
        "export_id":EXPORT,"offset":offset,"limit":1
      }))
      .await;
    assert_eq!(page["total"], 2);
    assert_eq!(page["documents"], 1);
    assert_eq!(page["retrieves"], 0);
    assert_eq!(
      page["items"],
      json!([{
        "document":consumer,"revision":"0","title":"readable","document_total":2,
        "anchor":anchor,"key":key,"kind":"import","export_id":EXPORT
      }])
    );
  }
  let by_kind = f
    .fetch(json!({"document":f.source,"kind":"retrieve"}))
    .await;
  assert_eq!(by_kind["exports"], json!([]));
  assert_eq!(
    by_kind["items"],
    json!([{
      "document":consumer,"revision":"0","title":"readable","document_total":1,
      "anchor":"AAAAAAAAAAY","key":"AAAAAAAAAAk","kind":"retrieve","target_kind":"cell","target_key":"AAAAAAAAAAI"
    }])
  );
  // The same export UUID in a different document has an independent posting.
  let second = f
    .fetch(json!({"document":other,"export_id":EXPORT}))
    .await;
  assert_eq!(second["total"], 1);
  assert_eq!(second["items"][0]["key"], "AAAAAAAAAAU");
  let absent = f
    .fetch(
      json!({"document":f.source,"export_id":Uuid::now_v7()}),
    )
    .await;
  assert_eq!(absent["total"], 0);
}

#[tokio::test]
async fn replacement_and_rebuild_agree_after_detach_and_copy() {
  let f = Fixture::new().await;
  let other = Uuid::now_v7();
  let original = body(f.source, other);
  let mut batch = Batch::default();
  let consumer = f.consumer(&mut batch, "first", &original);
  f.commit(batch).await;
  let query = json!({"document":f.source});
  let old = f.fetch(query.clone()).await;
  let row = f.row(consumer, "first");
  let empty = Document::empty_with_title("detached").unwrap();
  let mut batch = Batch::default();
  let working = WorkingEntry {
    row: row.clone(),
    version: WorkingVersion {
      revision: 1,
      has_working_body: true,
    },
  };
  batch.writes.extend([
    (
      f.ns.working_entry(consumer),
      Some(encode(&working).unwrap()),
    ),
    (f.ns.working_body(consumer), Some(pack(&empty).unwrap())),
  ]);
  batch.writes.extend(
    index::replacement(
      f.ns,
      consumer,
      Some(&row),
      Some(&original),
      &row,
      Some(&empty),
    )
    .unwrap(),
  );
  let copy = f.consumer(&mut batch, "copy", &original);
  batch.writes.extend(
    index::replacement(
      f.ns,
      copy,
      None,
      None,
      &f.row(copy, "copy"),
      Some(&original),
    )
    .unwrap(),
  );
  f.commit(batch).await;
  f.reject(
    json!({"document":f.source,"version":old["version"]}),
    StatusCode::CONFLICT,
  )
  .await;
  let new = f.fetch(query.clone()).await;
  assert_eq!(new["total"], 3);
  assert!(
    new["items"]
      .as_array()
      .unwrap()
      .iter()
      .all(|item| item["document"] == copy.to_string())
  );
  crate::reindex(&f.store.inner, &f.session.user, 1024 * 1024)
    .await
    .unwrap();
  assert_eq!(new, f.fetch(query).await);
}

#[tokio::test]
async fn rechecks_source_session_scope_and_version() {
  let mut f = Fixture::new().await;
  let query = json!({"document":f.source});
  let page = f.fetch(query.clone()).await;
  let check =
    json!({"document":f.source,"version":page["version"]});
  let mut update = Batch::default();
  advance(&mut update, Namespace::Global);
  *f.store.pending.lock().unwrap() = Some(update);
  f.reject(check, StatusCode::CONFLICT).await;
  let mut hide = Batch::default();
  hide
    .writes
    .push((f.ns.deletion(f.source), Some(vec![])));
  advance(&mut hide, f.ns);
  *f.store.pending.lock().unwrap() = Some(hide);
  f.reject(query.clone(), StatusCode::NOT_FOUND).await;
  f.reject(
    json!({"document":Uuid::now_v7()}),
    StatusCode::NOT_FOUND,
  )
  .await;
  f.session.target = Some(GrantTarget {
    kind: TargetKind::Book,
    key: f.source.to_string(),
  });
  f.reject(query.clone(), StatusCode::FORBIDDEN).await;
  f.session.target = None;
  f.session.checks.clear();
  f.reject(query, StatusCode::FORBIDDEN).await;
  for key in [SESSION, ACCOUNT] {
    let f = Fixture::new().await;
    let mut revoke = Batch::default();
    revoke.writes.push((key.into(), None));
    *f.store.pending.lock().unwrap() = Some(revoke);
    f.reject(
      json!({"document":f.source}),
      StatusCode::UNAUTHORIZED,
    )
    .await;
  }
}

#[tokio::test]
async fn rejects_invalid_filters_and_ambiguous_payloads() {
  let f = Fixture::new().await;
  let key = f.source;
  for invalid in [
    json!([key]),
    json!({}),
    json!({"document":key,"extra":true}),
    json!({"document":key,"view":null}),
    json!({"document":key,"view":"unknown"}),
    json!({"document":key,"view":"exports","offset":0}),
    json!({"document":key,"view":"exports","kind":"import"}),
    json!({"document":key,"view":"exports","export_id":EXPORT}),
    json!({"document":key,"view":"exports","after":EXPORT}),
    json!({"document":key,"view":"exports","after":"bad","version":"v"}),
    json!({"document":key,"view":"exports","search":"文".repeat(129)}),
    json!({"document":key,"view":"locations","search":""}),
    json!({"document":key,"after":EXPORT,"version":"v"}),
    json!({"document":key.simple().to_string()}),
    json!({"document":key,"export_id":"bad"}),
    json!({"document":key,"export_id":EXPORT,"kind":"retrieve"}),
    json!({"document":key,"kind":"snippet"}),
    json!({"document":key,"kind":null}),
    json!({"document":key,"kind":{"import":null}}),
    json!({"document":key,"limit":0}),
    json!({"document":key,"limit":101}),
    json!({"document":key,"offset":-1}),
    json!({"document":key,"version":null}),
  ] {
    f.reject(invalid, StatusCode::BAD_REQUEST).await;
  }
  assert_eq!(
    f.send(format!(
      r#"{{"document":"{key}","document":"{key}"}}"#
    ))
    .await
    .status(),
    StatusCode::BAD_REQUEST
  );
  assert_eq!(
    f.send(" ".repeat(8193)).await.status(),
    StatusCode::PAYLOAD_TOO_LARGE
  );
}

#[tokio::test]
async fn pages_span_books_and_store_scan_boundaries() {
  let f = Fixture::new().await;
  let original = body(f.source, Uuid::now_v7());
  let mut batch = Batch::default();
  let mut books = Vec::new();
  for n in 0..66 {
    books.push(f.consumer(
      &mut batch,
      &format!("Book {n}"),
      &original,
    ));
  }
  f.commit(batch).await;
  books.sort_unstable_by(|a, b| b.cmp(a));
  let first = f
    .fetch(json!({
      "document":f.source,"kind":"import","limit":100
    }))
    .await;
  let last = f
    .fetch(json!({
      "document":f.source,"kind":"import","limit":100,
      "version":first["version"],"offset":100
    }))
    .await;
  assert_eq!(first["total"], 132);
  assert_eq!(last["documents"], 66);
  assert_eq!(first["items"].as_array().unwrap().len(), 100);
  assert_eq!(last["items"].as_array().unwrap().len(), 32);
  let actual: Vec<_> = [&first, &last]
    .into_iter()
    .flat_map(|page| page["items"].as_array().unwrap())
    .map(|item| {
      (
        item["document"].as_str().unwrap(),
        item["key"].as_str().unwrap(),
      )
    })
    .collect();
  let (pairs, rest) = actual.as_chunks::<2>();
  assert!(rest.is_empty());
  for (&pair, book) in pairs.iter().zip(books) {
    let key = book.to_string();
    assert_eq!(
      pair,
      [
        (key.as_str(), "AAAAAAAAAAI"),
        (key.as_str(), "AAAAAAAAAAg")
      ]
    );
  }
}

#[tokio::test]
async fn a_shared_source_does_not_expose_another_owner() {
  let f = Fixture::new().await;
  let mut other = Fixture::new().await;
  other.store = f.store.clone();
  let global = Uuid::now_v7();
  let mut row = f.row(global, "shared");
  row.entry.kind = EntryKind::Tag;
  row.entry.scope = Some(sousarc_model::Scope::Global);
  row.entry.workshop = None;
  let mut batch = Batch::default();
  batch.writes.push((
    Namespace::Global.entry(global),
    Some(encode(&row).unwrap()),
  ));
  advance(&mut batch, Namespace::Global);
  f.consumer(&mut batch, "private", &body(global, f.source));
  f.commit(batch).await;
  let request = json!({"document":global});
  let visible = f.fetch(request.clone()).await;
  assert_eq!(visible["total"], 3);
  let result = other.fetch(request).await;
  assert_eq!(result["total"], 0);
  assert_eq!(result["documents"], 0);
  assert_eq!(result["items"], json!([]));
  assert_eq!(result["exports"], json!([]));
  other
    .reject(json!({"document":f.source}), StatusCode::NOT_FOUND)
    .await;
}
