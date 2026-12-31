use super::*;
use crate::catalog::{
  WorkingEntry, WorkingVersion, advance, encode,
};
use async_trait::async_trait;
use axum::{
  body::{Body, to_bytes},
  http::{Method, Request},
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sousarc_model::Workshop;
use sousarc_store::{Batch, Record, Store};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use std::{
  sync::atomic::{AtomicBool, AtomicUsize, Ordering},
  time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::Notify;
use tower::ServiceExt;
use url::Url;

mod dependency;
mod exports;
mod images;
mod navigation;

const ORIGIN: &str = "https://reader.example.test";
const MAX_BYTES: usize = 1024 * 1024;
const GRANT_RECORD: &str = "test/grant";
const ACCOUNT_RECORD: &str = "test/account";

struct Fixture {
  store: SharedStore,
  owner: User,
  workshop: String,
  other_workshop: String,
  book: Entry,
  peer: Entry,
  outside: Entry,
  parent: Entry,
  page: Entry,
  book_tag: Entry,
  workshop_tag: Entry,
  global_tag: Entry,
  _directory: tempfile::TempDir,
}

impl Fixture {
  async fn new() -> Self {
    let directory = tempfile::tempdir().unwrap();
    let store =
      sousarc_fjall::open(&directory.path().join("documents"))
        .unwrap();
    let owner = user();
    let ns = Namespace::Owner(owner_key(&owner).unwrap());
    let mut batch = Batch::default();
    for key in [GRANT_RECORD, ACCOUNT_RECORD] {
      batch.writes.push((key.into(), Some(vec![1])));
    }
    let mut workshop = |id: &str| {
      let key = Uuid::now_v7();
      let row = Workshop {
        key: key.to_string(),
        id: id.into(),
        title: id.into(),
      };
      batch
        .writes
        .push((ns.workshop(key), Some(encode(&row).unwrap())));
      row.key
    };
    let workshop_key = workshop("workshop");
    let other_workshop = workshop("elsewhere");
    let mut local =
      |kind, id, scope, parent: Option<&Entry>| {
        let entry = entry(
          kind,
          id,
          scope,
          Some(&workshop_key),
          parent.map(|e| e.key.as_str()),
        );
        put_entry(&mut batch, ns, &entry);
        entry
      };
    let book = local(Kind::Book, "book", None, None);
    let peer = local(Kind::Book, "peer", None, None);
    let parent = local(Kind::Page, "parent", None, Some(&book));
    let page = local(Kind::Page, "ページ", None, Some(&parent));
    let book_tag = local(
      Kind::Tag,
      "booktag",
      Some(Scope::Book),
      Some(&book),
    );
    let workshop_tag = local(
      Kind::Tag,
      "workshoptag",
      Some(Scope::Workshop),
      None,
    );
    let outside = entry(
      Kind::Book,
      "outside",
      None,
      Some(&other_workshop),
      None,
    );
    put_entry(&mut batch, ns, &outside);
    let global_tag = entry(
      Kind::Tag,
      "globalcanary",
      Some(Scope::Global),
      None,
      None,
    );
    put_entry(&mut batch, Namespace::Global, &global_tag);
    for tag in [&book_tag, &workshop_tag, &global_tag] {
      batch.writes.push((
        ns.assignment(id(tag), id(&page)),
        Some(vec![1]),
      ));
    }
    batch.writes.push((
      ns.body(id(&page)),
      Some(
        sousarc_ssdf::pack(&body(&page, "first body")).unwrap(),
      ),
    ));
    advance(&mut batch, ns);
    advance(&mut batch, Namespace::Global);
    assert!(store.commit(batch).await.unwrap());
    Self {
      store,
      owner,
      workshop: workshop_key,
      other_workshop,
      book,
      peer,
      outside,
      parent,
      page,
      book_tag,
      workshop_tag,
      global_tag,
      _directory: directory,
    }
  }

  fn ns(&self) -> Namespace {
    Namespace::Owner(owner_key(&self.owner).unwrap())
  }

  fn grant(&self, kind: TargetKind) -> ExternalAccess {
    let key = match kind {
      TargetKind::Book => self.book.key.clone(),
      TargetKind::Workshop => self.workshop.clone(),
    };
    ExternalAccess {
      batch_export: false,
      images: false,
      session_name: None,
      user: self.owner.clone(),
      grant_id: "test-grant".into(),
      target: Some(GrantTarget { kind, key }),
      read: true,
      write: false,
      expires_at: u64::MAX,
      public_origin: ORIGIN.into(),
      public_path: String::new(),
      checks: vec![
        (GRANT_RECORD.into(), Some(vec![1])),
        (ACCOUNT_RECORD.into(), Some(vec![1])),
      ],
    }
  }

  fn app(&self) -> Router {
    external_read_router(self.store.clone(), MAX_BYTES, None)
  }
}

fn user() -> User {
  User {
    key: Uuid::now_v7().to_string(),
    id: "owner".into(),
    display_name: "Owner".into(),
  }
}

fn entry(
  kind: Kind,
  name: &str,
  scope: Option<Scope>,
  workshop: Option<&str>,
  parent: Option<&str>,
) -> Entry {
  Entry {
    key: Uuid::now_v7().to_string(),
    kind,
    id: Some(name.into()),
    title: name.into(),
    scope,
    workshop: workshop.map(str::to_owned),
    parent: parent.map(str::to_owned),
  }
}

fn id(entry: &Entry) -> Uuid {
  canonical_key(&entry.key).unwrap()
}

fn entry_row(entry: &Entry) -> EntryRow {
  EntryRow {
    entry: entry.clone(),
    order: 0,
    short_summary: None,
    overview_markdown: None,
  }
}

fn put_entry(batch: &mut Batch, ns: Namespace, entry: &Entry) {
  batch.writes.push((
    ns.entry(id(entry)),
    Some(encode(&entry_row(entry)).unwrap()),
  ));
}

fn body(entry: &Entry, text: &str) -> Document {
  let input = json!({
    "schema_version": 9,
    "doc-root": {
      "type": "section", "heading": {"level": 1, "title": "Heading"},
      "children": [{"type": "paragraph", "children": [{"type": "text", "text": text}]}]
    }
  });
  sousarc_ssdf::from_mock(
    &entry.key,
    &serde_json::to_vec(&input).unwrap(),
  )
  .unwrap()
}

async fn request(
  app: &Router,
  access: Option<&ExternalAccess>,
  path: &str,
  json: Option<Value>,
) -> Response {
  let method = if json.is_some() {
    Method::QUERY
  } else {
    Method::GET
  };
  let mut request = Request::builder()
    .method(method)
    .uri(path)
    .header(header::CONTENT_TYPE, "application/json")
    .body(json.map_or_else(Body::empty, |value| {
      Body::from(value.to_string())
    }))
    .unwrap();
  if let Some(access) = access {
    request.extensions_mut().insert(access.clone());
  }
  let response = app.clone().oneshot(request).await.unwrap();
  assert_eq!(
    response.headers()[header::CACHE_CONTROL],
    "no-store"
  );
  response
}

async fn read_json<T: DeserializeOwned>(
  response: Response,
) -> T {
  assert_eq!(response.status(), StatusCode::OK);
  assert_eq!(
    response.headers()[header::CONTENT_TYPE],
    "application/json"
  );
  serde_json::from_slice(
    &to_bytes(response.into_body(), MAX_BYTES).await.unwrap(),
  )
  .unwrap()
}

async fn resolve_locator(
  app: &Router,
  access: &ExternalAccess,
  locator: Value,
) -> Response {
  request(app, Some(access), "/resolve", Some(locator)).await
}

#[tokio::test]
async fn strict_locators_resolve_reader_urls_and_check_hierarchy()
 {
  let f = Fixture::new().await;
  let app = f.app();
  let access = f.grant(TargetKind::Book);
  let mut address = Url::parse(&format!("{ORIGIN}/")).unwrap();
  address
    .query_pairs_mut()
    .append_pair("read", "owner/workshop/book/parent/ページ");
  for locator in [
    json!({"url": address.as_str()}),
    json!({"url": format!("sarcdoc:{}", f.page.key)}),
    json!({"key": f.page.key, "book_key": f.book.key, "workshop_key": f.workshop, "kind": "page"}),
  ] {
    let result: DocumentVersion =
      read_json(resolve_locator(&app, &access, locator).await)
        .await;
    assert_eq!(result.key, f.page.key);
    assert_eq!(result.revision, "0");
    assert!(!result.version.is_empty());
  }
  for locator in [
    json!({"key": f.page.key, "workshop_key": f.other_workshop}),
    json!({"key": f.page.key, "book_key": f.peer.key}),
    json!({"key": f.page.key, "book_key": f.parent.key}),
    json!({"key": f.page.key, "kind": "book"}),
    json!({"url": format!("{ORIGIN}/?read=owner/workshop/peer")}),
  ] {
    assert_eq!(
      resolve_locator(&app, &access, locator).await.status(),
      StatusCode::NOT_FOUND
    );
  }
  for locator in [
    json!({"key": f.page.key.to_uppercase()}),
    json!({"key": f.page.key.replace('-', "")}),
    json!({"key": "01a1cdde-1b0b-4fde-8102-7cfcf0df912f"}),
    json!({"key": "01a1cdde-1b0b-7fde-4102-7cfcf0df912f"}),
    json!({"key": f.page.key, "book_key": "not-a-uuid"}),
    json!({"url": address.as_str(), "kind": "page"}),
    json!({"url": format!("{address}&read=duplicate")}),
    json!({"url": format!("{address}#fragment")}),
    json!({"url": format!("{ORIGIN}/a/../?read=owner/workshop/book")}),
    json!({"url": "http://reader.example.test/?read=owner/workshop/book"}),
    json!({"url": "https://other.example.test/?read=owner/workshop/book"}),
    json!({"url": "https://@reader.example.test/?read=owner/workshop/book"}),
    json!({"url": format!("sarcdoc:{}#anchor", f.page.key)}),
  ] {
    assert_eq!(
      resolve_locator(&app, &access, locator).await.status(),
      StatusCode::BAD_REQUEST
    );
  }
  let oversized = json!({"url": "x".repeat(LOCATOR_BYTES)});
  assert_eq!(
    resolve_locator(&app, &access, oversized).await.status(),
    StatusCode::PAYLOAD_TOO_LARGE
  );
}

#[tokio::test]
async fn reader_locators_require_the_exact_deployment() {
  let f = Fixture::new().await;
  let app = f.app();
  let mut access = f.grant(TargetKind::Book);
  access.public_origin = format!("{ORIGIN}:8443");
  access.public_path = "/apps/Arc".into();
  let read = "?read=owner%2Fworkshop%2Fbook";
  let base = access.public_base();
  for url in [
    format!("{base}/{read}"),
    format!("sarcdoc:{}", f.book.key),
  ] {
    let result: DocumentVersion = read_json(
      resolve_locator(&app, &access, json!({"url": url})).await,
    )
    .await;
    assert_eq!(result.key, f.book.key);
  }
  for url in [
    format!("{ORIGIN}/apps/Arc/{read}"),
    format!("{ORIGIN}:8443/{read}"),
    format!("{ORIGIN}:8443/apps/arc/{read}"),
    format!("{ORIGIN}:8443/apps/%41rc/{read}"),
    format!("{base}{read}"),
    format!("{base}0/{read}"),
    format!("{base}/apps/Arc/{read}"),
    format!("{base}//{read}"),
    format!("{base}/other/../{read}"),
    format!("{base}/%2e/{read}"),
    format!("{base}/{read}#section"),
    format!("{base}/{read}&read=x"),
    format!("{base}/?read="),
  ] {
    assert_eq!(
      resolve_locator(&app, &access, json!({"url": url}))
        .await
        .status(),
      StatusCode::BAD_REQUEST
    );
  }
  access.public_path.clear();
  assert_eq!(
    resolve_locator(
      &app,
      &access,
      json!({"url": format!("{base}/{read}")})
    )
    .await
    .status(),
    StatusCode::BAD_REQUEST
  );
}

#[tokio::test]
async fn grant_issuance_and_reads_use_current_visibility() {
  let f = Fixture::new().await;
  let app = f.app();
  let stranger = user();
  for kind in [TargetKind::Book, TargetKind::Workshop] {
    let target = f.grant(kind).target.unwrap();
    assert!(
      grant_target_visible(&f.store, &f.owner, &target)
        .await
        .unwrap()
    );
    assert!(
      !grant_target_visible(&f.store, &stranger, &target)
        .await
        .unwrap()
    );
  }
  let page_target = GrantTarget {
    kind: TargetKind::Book,
    key: f.page.key.clone(),
  };
  assert!(
    !grant_target_visible(&f.store, &f.owner, &page_target)
      .await
      .unwrap()
  );
  let mut access = f.grant(TargetKind::Book);
  let page = format!("/documents/{}/version", f.page.key);
  assert_eq!(
    request(&app, None, &page, None).await.status(),
    StatusCode::UNAUTHORIZED
  );
  access.expires_at = 0;
  assert_eq!(
    request(&app, Some(&access), &page, None).await.status(),
    StatusCode::UNAUTHORIZED
  );
  access.expires_at = u64::MAX;
  access.read = false;
  access.write = true;
  let write_only: Value = read_json(
    resolve_locator(&app, &access, json!({"key": f.page.key}))
      .await,
  )
  .await;
  assert_eq!(write_only.as_object().unwrap().len(), 3);
  assert_eq!(write_only["key"], f.page.key);
  for view in [
    "version",
    "snapshot",
    "summary",
    "relations?relation=tags",
  ] {
    let path = format!("/documents/{}/{view}", f.page.key);
    assert_eq!(
      request(&app, Some(&access), &path, None).await.status(),
      StatusCode::FORBIDDEN
    );
  }
  assert_eq!(
    resolve_locator(&app, &access, json!({"key": f.peer.key}))
      .await
      .status(),
    StatusCode::NOT_FOUND
  );
  access.read = true;
  let mut marks = Batch::default();
  marks
    .writes
    .push((f.ns().deletion(id(&f.book)), Some(vec![1])));
  advance(&mut marks, f.ns());
  assert!(f.store.commit(marks).await.unwrap());
  assert!(
    !grant_target_visible(
      &f.store,
      &f.owner,
      access.target.as_ref().unwrap()
    )
    .await
    .unwrap()
  );
  assert_eq!(
    request(&app, Some(&access), &page, None).await.status(),
    StatusCode::NOT_FOUND
  );
}

#[tokio::test]
async fn snapshot_projects_metadata_and_search_has_the_same_scope()
 {
  let f = Fixture::new().await;
  let app = f.app();
  let mut access = f.grant(TargetKind::Book);
  let snapshot_path =
    format!("/documents/{}/snapshot", f.page.key);
  let version_path =
    format!("/documents/{}/version", f.page.key);
  let data: DocumentSnapshot<Document> = read_json(
    request(&app, Some(&access), &snapshot_path, None).await,
  )
  .await;
  let version: DocumentVersion = read_json(
    request(&app, Some(&access), &version_path, None).await,
  )
  .await;
  assert_eq!(data.version.version, version.version);
  assert_eq!(data.version.revision, version.revision);
  assert_eq!(data.body, Some(body(&f.page, "first body")));
  assert!(!data.metadata.can_update_document);
  assert!(!data.metadata.can_create_child_page);
  assert_eq!(
    data.metadata.entry.parent.as_deref(),
    Some(f.parent.key.as_str())
  );
  assert!(data.metadata.entry.workshop.is_none());
  assert!(
    data
      .metadata
      .breadcrumbs
      .iter()
      .all(|crumb| crumb.segment != "workshop")
  );
  assert_eq!(data.metadata.tags.len(), 1);
  assert_eq!(data.metadata.tags[0].key, f.book_tag.key);
  assert!(data.metadata.tags[0].workshop.is_none());

  access = f.grant(TargetKind::Workshop);
  access.write = true;
  let data: DocumentSnapshot<Document> = read_json(
    request(&app, Some(&access), &snapshot_path, None).await,
  )
  .await;
  assert!(data.metadata.can_update_document);
  assert!(data.metadata.can_create_child_page);
  assert_eq!(
    data.metadata.entry.workshop.as_deref(),
    Some(f.workshop.as_str())
  );
  assert_eq!(data.metadata.tags.len(), 2);
  assert!(data.metadata.tags.contains(&f.book_tag));
  assert!(data.metadata.tags.contains(&f.workshop_tag));
  let empty = format!("/documents/{}/snapshot", f.peer.key);
  let empty: DocumentSnapshot<Document> =
    read_json(request(&app, Some(&access), &empty, None).await)
      .await;
  assert!(empty.body.is_none());
  let outside = format!("/documents/{}/version", f.outside.key);
  assert_eq!(
    request(&app, Some(&access), &outside, None)
      .await
      .status(),
    StatusCode::NOT_FOUND,
  );
  let global =
    format!("/documents/{}/snapshot", f.global_tag.key);
  assert_eq!(
    request(&app, Some(&access), &global, None)
      .await
      .status(),
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    resolve_locator(
      &app,
      &access,
      json!({"key": f.global_tag.key})
    )
    .await
    .status(),
    StatusCode::NOT_FOUND
  );
  let search_query = json!({"query": f.global_tag.title});
  let hits: Value = read_json(
    request(
      &app,
      Some(&access),
      "/search",
      Some(search_query.clone()),
    )
    .await,
  )
  .await;
  assert_eq!(hits["hits"], json!([]));
  access.target = None;
  access.write = false;
  let hits: Value = read_json(
    request(&app, Some(&access), "/search", Some(search_query))
      .await,
  )
  .await;
  assert_eq!(hits["hits"][0]["entry"]["key"], f.global_tag.key);
}

#[tokio::test]
async fn version_tracks_owner_and_global_generations_and_body_reads_are_bounded()
 {
  let f = Fixture::new().await;
  let app = f.app();
  let access = f.grant(TargetKind::Workshop);
  let version_path =
    format!("/documents/{}/version", f.page.key);
  let first: DocumentVersion = read_json(
    request(&app, Some(&access), &version_path, None).await,
  )
  .await;
  let mut owner_change = Batch::default();
  owner_change.writes.push((
    f.ns().assignment(id(&f.workshop_tag), id(&f.page)),
    None,
  ));
  advance(&mut owner_change, f.ns());
  assert!(f.store.commit(owner_change).await.unwrap());
  let second: DocumentVersion = read_json(
    request(&app, Some(&access), &version_path, None).await,
  )
  .await;
  assert_ne!(first.version, second.version);
  assert_eq!(first.revision, second.revision);
  let mut global_change = Batch::default();
  advance(&mut global_change, Namespace::Global);
  assert!(f.store.commit(global_change).await.unwrap());
  let third: DocumentVersion = read_json(
    request(&app, Some(&access), &version_path, None).await,
  )
  .await;
  assert_ne!(second.version, third.version);
  assert_eq!(second.revision, third.revision);

  let constrained =
    external_read_router(f.store.clone(), 64, None);
  let snapshot = format!("/documents/{}/snapshot", f.page.key);
  assert_eq!(
    request(&constrained, Some(&access), &snapshot, None)
      .await
      .status(),
    StatusCode::PAYLOAD_TOO_LARGE
  );
  assert_eq!(
    request(&constrained, Some(&access), &version_path, None)
      .await
      .status(),
    StatusCode::OK
  );
}

struct BodyGate {
  inner: SharedStore,
  body_key: String,
  reads: AtomicUsize,
  armed: AtomicBool,
  reached: Notify,
  release: Notify,
}

impl BodyGate {
  fn new(f: &Fixture) -> Arc<Self> {
    Arc::new(Self {
      inner: f.store.clone(),
      body_key: f.ns().body(id(&f.page)),
      reads: AtomicUsize::new(0),
      armed: true.into(),
      reached: Notify::new(),
      release: Notify::new(),
    })
  }

  async fn wait_for_read(&self) {
    tokio::time::timeout(
      Duration::from_secs(5),
      self.reached.notified(),
    )
    .await
    .expect("request reached body read");
  }
}

#[async_trait]
impl Store for BodyGate {
  async fn get(
    &self,
    key: &str,
  ) -> anyhow::Result<Option<Vec<u8>>> {
    if key == self.body_key {
      self.reads.fetch_add(1, Ordering::SeqCst);
      if self.armed.swap(false, Ordering::SeqCst) {
        self.reached.notify_one();
        self.release.notified().await;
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
    expires_at: Option<u64>,
  ) -> anyhow::Result<bool> {
    self.inner.commit_before(batch, expires_at).await
  }
}

#[tokio::test]
async fn snapshot_retries_when_body_ancestor_and_assignments_change_mid_read()
 {
  let f = Fixture::new().await;
  let gate = BodyGate::new(&f);
  let app = external_read_router(gate.clone(), MAX_BYTES, None);
  let path = format!("/documents/{}/snapshot", f.page.key);
  let access = f.grant(TargetKind::Workshop);
  let response = tokio::spawn(async move {
    request(&app, Some(&access), &path, None).await
  });
  gate.wait_for_read().await;
  let revised_body = body(&f.page, "updated body");
  let mut changes = Batch::default();
  let mut parent = f.parent.clone();
  parent.title = "updated parent".into();
  put_entry(&mut changes, f.ns(), &parent);
  let mut working_row = entry_row(&f.page);
  working_row.overview_markdown =
    Some("**Updated summary**".into());
  let working = WorkingEntry {
    row: working_row,
    version: WorkingVersion {
      revision: 1,
      has_working_body: true,
    },
  };
  changes.writes.extend([
    (
      f.ns().working_entry(id(&f.page)),
      Some(encode(&working).unwrap()),
    ),
    (
      f.ns().working_body(id(&f.page)),
      Some(sousarc_ssdf::pack(&revised_body).unwrap()),
    ),
    (
      f.ns().assignment(id(&f.workshop_tag), id(&f.page)),
      None,
    ),
  ]);
  advance(&mut changes, f.ns());
  assert!(f.store.commit(changes).await.unwrap());
  gate.release.notify_one();
  let snapshot: DocumentSnapshot<Document> =
    read_json(response.await.unwrap()).await;
  assert_eq!(snapshot.version.revision, "1");
  assert_eq!(snapshot.body, Some(revised_body));
  assert_eq!(
    snapshot.metadata.summary.as_deref(),
    Some("Updated summary")
  );
  assert!(
    snapshot
      .metadata
      .breadcrumbs
      .iter()
      .any(|crumb| crumb.entry.as_ref() == Some(&parent))
  );
  assert_eq!(snapshot.metadata.tags, vec![f.book_tag]);
}

async fn assert_unauthorized(response: Response) {
  assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
  let bytes =
    to_bytes(response.into_body(), 256).await.unwrap();
  assert_eq!(
    serde_json::from_slice::<Value>(&bytes).unwrap(),
    json!({"error":"unauthorized"})
  );
}

#[tokio::test]
async fn resolve_and_version_reject_a_changed_account() {
  let f = Fixture::new().await;
  let app = f.app();
  let access = f.grant(TargetKind::Book);
  assert!(
    f.store
      .commit(Batch {
        writes: vec![(ACCOUNT_RECORD.into(), Some(vec![2]))],
        ..Batch::default()
      })
      .await
      .unwrap()
  );

  assert_unauthorized(
    resolve_locator(&app, &access, json!({"key": f.page.key}))
      .await,
  )
  .await;
  let version = format!("/documents/{}/version", f.page.key);
  assert_unauthorized(
    request(&app, Some(&access), &version, None).await,
  )
  .await;
}

#[tokio::test]
async fn snapshot_and_search_reject_revocation_during_catalog_retry()
 {
  for (search, browser_session) in
    [(false, false), (true, false), (true, true)]
  {
    let f = Fixture::new().await;
    let gate = BodyGate::new(&f);
    let app =
      external_read_router(gate.clone(), MAX_BYTES, None);
    let mut access = f.grant(TargetKind::Book);
    if browser_session {
      access.target = None;
    }
    let (path, payload) = if search {
      (
        "/search".to_owned(),
        Some(json!({"query":"updated body"})),
      )
    } else {
      (format!("/documents/{}/snapshot", f.page.key), None)
    };
    let response = tokio::spawn(async move {
      request(&app, Some(&access), &path, payload).await
    });
    gate.wait_for_read().await;
    let mut drift = Batch::default();
    advance(&mut drift, Namespace::Global);
    assert!(f.store.commit(drift).await.unwrap());
    gate.armed.store(true, Ordering::SeqCst);
    gate.release.notify_one();

    gate.wait_for_read().await;
    assert!(
      f.store
        .commit(Batch {
          writes: vec![(GRANT_RECORD.into(), None)],
          ..Batch::default()
        })
        .await
        .unwrap()
    );
    let mut edits = Batch::default();
    edits.writes.push((
      f.ns().body(id(&f.page)),
      Some(
        sousarc_ssdf::pack(&body(&f.page, "updated body"))
          .unwrap(),
      ),
    ));
    advance(&mut edits, f.ns());
    assert!(f.store.commit(edits).await.unwrap());
    gate.release.notify_one();
    assert_unauthorized(response.await.unwrap()).await;
  }
}

#[tokio::test]
async fn snapshot_rejects_a_grant_that_expires_during_the_read()
{
  let f = Fixture::new().await;
  let gate = BodyGate::new(&f);
  let app = external_read_router(gate.clone(), MAX_BYTES, None);
  let path = format!("/documents/{}/snapshot", f.page.key);
  let mut access = f.grant(TargetKind::Workshop);
  let expires = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap()
    .as_secs()
    + 2;
  access.expires_at = expires;
  let response = tokio::spawn(async move {
    request(&app, Some(&access), &path, None).await
  });
  gate.wait_for_read().await;
  let deadline = UNIX_EPOCH + Duration::from_secs(expires);
  tokio::time::sleep(
    deadline
      .duration_since(SystemTime::now())
      .unwrap_or_default(),
  )
  .await;
  gate.release.notify_one();
  assert_unauthorized(response.await.unwrap()).await;
}
