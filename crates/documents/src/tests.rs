use super::{reindex, router, seed_sprites};
use crate::catalog::{
  EntryRow, Namespace, claim, encode, parse_key,
};
use anyhow::Result;
use async_trait::async_trait;
use axum::{
  Router,
  body::{Body, to_bytes},
  http::{Request, StatusCode, header},
  response::Response,
};
use serde::de::DeserializeOwned;
use serde_json::json;
use sousarc_model::{
  CollectionResponse, DocumentHeader, Entry, Hit, Kind, Scope,
  Tree, User, Workshop,
};
use sousarc_ssdf::{Document, from_mock, pack};
use sousarc_store::{
  Batch, Record, SharedStore, Store, deadline_expired,
};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use std::{
  collections::BTreeMap,
  fmt::Write,
  sync::{Arc, Mutex},
};
use tower::ServiceExt;
use uuid::Uuid;

const BOOK: &str = "01a1cdde-1b0b-7a36-8d65-29143df2e2f1";
const MONEY: &str = "01a1cdde-1b0b-7fde-8102-7cfcf0df912f";
const CULTURE: &str = "01a1cdde-1b0b-7178-8bcc-2d8234bf97f2";
const SECTION: &str = "_FbFaMe64-c";
const MAX_BYTES: usize = 128 * 1024 * 1024;

#[derive(Default)]
struct Memory(Mutex<BTreeMap<String, Vec<u8>>>);

#[async_trait]
impl Store for Memory {
  async fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
    tokio::task::yield_now().await;
    Ok(self.0.lock().unwrap().get(key).cloned())
  }

  async fn scan(&self, prefix: &str) -> Result<Vec<Record>> {
    tokio::task::yield_now().await;
    Ok(
      self
        .0
        .lock()
        .unwrap()
        .range(prefix.to_owned()..)
        .take_while(|(key, _)| key.starts_with(prefix))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect(),
    )
  }

  async fn commit_before(
    &self,
    batch: Batch,
    expires_at: Option<u64>,
  ) -> Result<bool> {
    tokio::task::yield_now().await;
    let mut rows = self.0.lock().unwrap();
    if batch
      .checks
      .iter()
      .any(|(key, value)| rows.get(key) != value.as_ref())
    {
      return Ok(false);
    }
    if deadline_expired(expires_at) {
      return Ok(false);
    }
    for (key, value) in batch.writes {
      match value {
        Some(bytes) => {
          rows.insert(key, bytes);
        }
        None => {
          rows.remove(&key);
        }
      }
    }
    Ok(true)
  }
}

// 比較前のスナップショットを確実に古くし、再読込後の判定と確定結果を検証する。
struct CommitGate {
  store: Memory,
  write_key: String,
  armed: std::sync::atomic::AtomicBool,
  reached: tokio::sync::Notify,
  resume: tokio::sync::Notify,
}

impl CommitGate {
  fn new(write_key: String) -> Arc<Self> {
    Arc::new(Self {
      store: Memory::default(),
      write_key,
      armed: true.into(),
      reached: Default::default(),
      resume: Default::default(),
    })
  }
}

#[async_trait]
impl Store for CommitGate {
  async fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
    self.store.get(key).await
  }
  async fn scan(&self, prefix: &str) -> Result<Vec<Record>> {
    self.store.scan(prefix).await
  }
  async fn commit_before(
    &self,
    batch: Batch,
    expires_at: Option<u64>,
  ) -> Result<bool> {
    if batch.writes.iter().any(|(k, _)| k == &self.write_key)
      && self
        .armed
        .swap(false, std::sync::atomic::Ordering::SeqCst)
    {
      self.reached.notify_one();
      self.resume.notified().await;
    }
    self.store.commit_before(batch, expires_at).await
  }
}

fn user(id: &str) -> User {
  User {
    key: Uuid::now_v7().to_string(),
    id: id.into(),
    display_name: id.into(),
  }
}

fn namespace(user: &User) -> Namespace {
  Namespace::Owner(parse_key(&user.key).unwrap())
}

fn app(store: &SharedStore, max_bytes: usize) -> Router {
  Router::new()
    .nest("/api/v1", router(store.clone(), max_bytes))
}

async fn get(
  app: &Router,
  path: &str,
  user: Option<&User>,
) -> Response {
  let mut req = Request::get(format!("/api/v1{path}"))
    .header("x-user-id", "owner")
    .body(Body::empty())
    .unwrap();
  if let Some(user) = user {
    req.extensions_mut().insert(user.clone());
  }
  let res = app.clone().oneshot(req).await.unwrap();
  assert_eq!(res.headers()[header::CACHE_CONTROL], "no-store");
  res
}

async fn msgpack<T: DeserializeOwned>(res: Response) -> T {
  assert_eq!(res.status(), StatusCode::OK);
  assert_eq!(
    res.headers()[header::CONTENT_TYPE],
    "application/msgpack"
  );
  let body =
    to_bytes(res.into_body(), MAX_BYTES).await.unwrap();
  rmp_serde::from_slice(&body).unwrap()
}

async fn workshops(app: &Router, user: &User) -> Vec<Workshop> {
  msgpack(get(app, "/workshops", Some(user)).await).await
}

async fn search(
  app: &Router,
  user: &User,
  q: &str,
  workshop: Option<&str>,
) -> Vec<Hit> {
  let mut path = "/search?q=".to_owned();
  for byte in q.bytes() {
    write!(path, "%{byte:02X}").unwrap();
  }
  if let Some(workshop) = workshop {
    write!(path, "&workshop={workshop}").unwrap();
  }
  msgpack(get(app, &path, Some(user)).await).await
}

fn put(batch: &mut Batch, key: String, value: Vec<u8>) {
  batch.writes.push((key, Some(value)));
}

fn add_workshop(
  batch: &mut Batch,
  user: &User,
  title: &str,
) -> String {
  let key = Uuid::now_v7();
  let row = Workshop {
    key: key.to_string(),
    id: title.into(),
    title: title.into(),
  };
  put(
    batch,
    namespace(user).workshop(key),
    encode(&row).unwrap(),
  );
  row.key
}

fn add_entry(
  batch: &mut Batch,
  namespace: Namespace,
  entry: Entry,
  order: usize,
) {
  let key = namespace.entry(parse_key(&entry.key).unwrap());
  put(
    batch,
    key,
    encode(&EntryRow {
      entry,
      order,
      short_summary: None,
      overview_markdown: None,
    })
    .unwrap(),
  );
}

fn entry(
  kind: Kind,
  title: &str,
  workshop: Option<&str>,
) -> Entry {
  Entry {
    key: Uuid::now_v7().to_string(),
    kind,
    id: None,
    title: title.into(),
    parent: None,
    workshop: workshop.map(str::to_owned),
    scope: None,
  }
}

#[tokio::test]
async fn sprites_preserve_order_and_open_the_book_from_its_tag()
{
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("owner");
  seed_sprites(&store, &owner, 128 * 1024 * 1024)
    .await
    .unwrap();
  let app = app(&store, MAX_BYTES);
  let owned = workshops(&app, &owner).await;
  assert_eq!(owned.len(), 1);
  assert_eq!(owned[0].id, "sousarc");
  assert_eq!(owned[0].title, "SousARC");

  let workshop = &owned[0].key;
  let tree: Tree = msgpack(
    get(
      &app,
      &format!("/workshops/{workshop}/tree"),
      Some(&owner),
    )
    .await,
  )
  .await;
  assert_eq!(tree.workshop, owned[0]);
  assert_eq!(
    tree
      .entries
      .iter()
      .map(|row| row.id.as_deref().unwrap())
      .collect::<Vec<_>>(),
    [
      "sprites-ideas",
      "sprites-life",
      "sprites-childcare",
      "sprites-culture",
      "sprites-education",
      "sprites-technology",
      "sprites-money",
      "sprites-setting",
    ],
  );
  let book = &tree.entries[0];
  let tag = &tree.entries[7];
  assert_eq!(book.key, BOOK);
  assert_eq!(tree.entries[6].key, MONEY);
  assert_eq!(tree.entries[6].parent.as_deref(), Some(CULTURE));
  assert_eq!(tag.parent.as_deref(), Some(BOOK));
  assert_eq!(tag.scope, Some(Scope::Book));
  assert!(
    tree
      .entries
      .iter()
      .all(|row| row.workshop.as_ref() == Some(workshop))
  );

  for row in &tree.entries[..7] {
    let path = format!("/documents/{}", row.key);
    let _: Document =
      msgpack(get(&app, &path, Some(&owner)).await).await;
  }
  let res =
    get(&app, &format!("/documents/{}", tag.key), Some(&owner))
      .await;
  assert_eq!(res.status(), StatusCode::NO_CONTENT);
  assert!(
    to_bytes(res.into_body(), 1).await.unwrap().is_empty()
  );
  let related: Vec<Entry> = msgpack(
    get(
      &app,
      &format!("/tags/{}/documents", tag.key),
      Some(&owner),
    )
    .await,
  )
  .await;
  assert_eq!(related, std::slice::from_ref(book));
  let header: DocumentHeader = msgpack(
    get(
      &app,
      &format!("/document-header?key={BOOK}"),
      Some(&owner),
    )
    .await,
  )
  .await;
  assert_eq!(&header.entry, book);
  assert_eq!(header.tags, std::slice::from_ref(tag));
  assert_eq!(
    header.summary.as_deref(),
    Some("小さな精霊、スプライトの暮らしと文化の設定です。")
  );
  let nested: DocumentHeader = msgpack(get(
    &app,
    "/document-header?path=owner/sousarc/sprites-ideas/sprites-life/sprites-childcare",
    Some(&owner),
  ).await).await;
  assert_eq!(nested.entry, tree.entries[2]);
  assert_eq!(
    nested
      .breadcrumbs
      .iter()
      .filter_map(|crumb| crumb.entry.as_ref())
      .collect::<Vec<_>>(),
    vec![book, &tree.entries[1]]
  );
  assert!(nested.tags.is_empty());

  for (query, field) in
    [("交換札", "heading"), ("受け取る", "body")]
  {
    let hits =
      search(&app, &owner, query, Some(workshop)).await;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].entry.key, MONEY);
    assert_eq!(hits[0].anchor.as_deref(), Some(SECTION));
    assert_eq!(hits[0].field, field);
  }
  let hits =
    search(&app, &owner, "　ＳＰＲＩＴＥＳ－ＭＯＮ　", None)
      .await;
  assert_eq!(hits.len(), 1);
  assert_eq!(hits[0].entry.key, MONEY);
  assert_eq!(hits[0].field, "id");
  assert_eq!(hits[0].anchor, None);
  let hits = search(&app, &owner, "スプライト設定", None).await;
  assert_eq!(hits[0].field, "title");
}

#[tokio::test]
async fn authentication_is_required_and_private_targets_are_indistinguishable()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("owner");
  let other = user("other");
  seed_sprites(&store, &owner, 128 * 1024 * 1024)
    .await
    .unwrap();
  let routes = app(&store, MAX_BYTES);
  let workshop = &workshops(&routes, &owner).await[0].key;
  let tree_path = format!("/workshops/{workshop}/tree");
  let tree: Tree =
    msgpack(get(&routes, &tree_path, Some(&owner)).await).await;
  let tag = &tree.entries[7].key;
  let bogus = Uuid::now_v7();
  let document_path = format!("/documents/{BOOK}");
  let header_key = format!("/document-header?key={BOOK}");
  let header_path =
    "/document-header?path=owner/sousarc/sprites-ideas";
  let tag_path = format!("/tags/{tag}/documents");
  let scoped = format!("/search?q=&workshop={workshop}");
  for path in [
    "/workshops",
    &tree_path,
    &document_path,
    &header_key,
    header_path,
    &tag_path,
    &scoped,
  ] {
    assert_eq!(
      get(&routes, path, None).await.status(),
      StatusCode::UNAUTHORIZED
    );
  }
  for path in [
    tree_path,
    document_path,
    header_key,
    header_path.into(),
    tag_path,
    scoped,
    format!("/workshops/{bogus}/tree"),
    format!("/documents/{bogus}"),
    format!("/document-header?key={bogus}"),
    format!("/tags/{bogus}/documents"),
    format!("/search?q=&workshop={bogus}"),
  ] {
    assert_eq!(
      get(&routes, &path, Some(&other)).await.status(),
      StatusCode::NOT_FOUND
    );
  }
  assert!(workshops(&routes, &other).await.is_empty());
  for path in [
    "/document-header",
    "/document-header?key=both&path=both",
  ] {
    assert_eq!(
      get(&routes, path, Some(&owner)).await.status(),
      StatusCode::BAD_REQUEST
    );
  }
  assert!(
    search(&routes, &other, "交換札", None).await.is_empty()
  );
  assert_eq!(
    get(
      &routes,
      &format!("/tags/{BOOK}/documents"),
      Some(&owner)
    )
    .await
    .status(),
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    get(
      &app(&store, 32),
      &format!("/documents/{BOOK}"),
      Some(&owner)
    )
    .await
    .status(),
    StatusCode::INTERNAL_SERVER_ERROR
  );
}

#[tokio::test]
async fn tag_membership_and_assignment_follow_their_own_scopes()
{
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("owner");
  let other = user("other");
  let local = namespace(&owner);
  let mut batch = Batch::default();
  let workshop = add_workshop(&mut batch, &owner, "First");
  let second = add_workshop(&mut batch, &owner, "Second");
  let hidden = add_workshop(&mut batch, &other, "Private");
  let first_book =
    entry(Kind::Book, "対象の本", Some(&workshop));
  let peer_book =
    entry(Kind::Book, "対象の別冊", Some(&workshop));
  let second_book =
    entry(Kind::Book, "対象の別ワークショップ", Some(&second));
  let owner_book =
    entry(Kind::Book, "対象の非公開資料", Some(&hidden));
  let mut page = entry(Kind::Page, "子ページ", Some(&workshop));
  page.parent = Some(first_book.key.clone());
  let mut invalid_page =
    entry(Kind::Page, "対象の不正な所属", Some(&second));
  invalid_page.parent = Some(first_book.key.clone());
  for (row, order) in [
    (&first_book, 0),
    (&page, 1),
    (&peer_book, 3),
    (&second_book, 0),
    (&invalid_page, 1),
  ] {
    add_entry(&mut batch, local, row.clone(), order);
  }
  add_entry(
    &mut batch,
    namespace(&other),
    owner_book.clone(),
    0,
  );

  let mut global_tag = entry(Kind::Tag, "公開タグ", None);
  global_tag.scope = Some(Scope::Global);
  global_tag.id = Some("shared".into());
  add_entry(
    &mut batch,
    Namespace::Global,
    global_tag.clone(),
    0,
  );
  let global_body = json!({
    "schema_version": 9,
    "doc-root": {
      "type": "section",
      "heading": {"level": 1, "title": "公開の説明"},
      "children": [],
    },
  });
  let body = from_mock(
    &global_tag.key,
    &serde_json::to_vec(&global_body).unwrap(),
  )
  .unwrap();
  put(
    &mut batch,
    Namespace::Global.body(parse_key(&global_tag.key).unwrap()),
    pack(&body).unwrap(),
  );

  let mut workshop_tag =
    entry(Kind::Tag, "共有タグ", Some(&workshop));
  workshop_tag.scope = Some(Scope::Workshop);
  workshop_tag.id = Some("workshop-tag".into());
  add_entry(&mut batch, local, workshop_tag.clone(), 6);
  let mut book_tag =
    entry(Kind::Tag, "本のタグ", Some(&workshop));
  book_tag.scope = Some(Scope::Book);
  book_tag.id = Some("book-tag".into());
  book_tag.parent = Some(first_book.key.clone());
  add_entry(&mut batch, local, book_tag.clone(), 2);

  for tag in [&global_tag, &workshop_tag, &book_tag] {
    let prefix =
      local.assignments(parse_key(&tag.key).unwrap());
    for target in [
      &first_book,
      &page,
      &peer_book,
      &second_book,
      &owner_book,
      &invalid_page,
      tag,
    ] {
      put(
        &mut batch,
        format!("{prefix}{}", target.key),
        Vec::new(),
      );
    }
  }
  assert!(store.commit(batch).await.unwrap());
  reindex(&store, &owner, MAX_BYTES).await.unwrap();
  reindex(&store, &other, MAX_BYTES).await.unwrap();
  let app = app(&store, MAX_BYTES);

  let header: DocumentHeader = msgpack(
    get(
      &app,
      &format!(
        "/document-header?path=owner/First/@{}/@{}",
        first_book.key, page.key
      ),
      Some(&owner),
    )
    .await,
  )
  .await;
  assert_eq!(header.entry, page);
  assert_eq!(
    header.tags,
    [
      book_tag.clone(),
      workshop_tag.clone(),
      global_tag.clone()
    ]
  );
  assert_eq!(header.summary, None);
  let header: DocumentHeader = msgpack(
    get(
      &app,
      &format!("/document-header?key={}", second_book.key),
      Some(&owner),
    )
    .await,
  )
  .await;
  assert_eq!(header.tags, std::slice::from_ref(&global_tag));
  for (path, expected, requester) in [
    ("@global/shared".to_owned(), &global_tag, &other),
    (
      "owner/First/workshop-tag".to_owned(),
      &workshop_tag,
      &owner,
    ),
    (
      format!("owner/First/@{}/book-tag", first_book.key),
      &book_tag,
      &owner,
    ),
  ] {
    let header: DocumentHeader = msgpack(
      get(
        &app,
        &format!("/document-header?path={path}"),
        Some(requester),
      )
      .await,
    )
    .await;
    assert_eq!(&header.entry, expected);
    assert!(header.tags.is_empty());
  }

  for (tag, expected) in [
    (
      &global_tag,
      vec![&first_book, &page, &peer_book, &second_book],
    ),
    (&workshop_tag, vec![&first_book, &page, &peer_book]),
    (&book_tag, vec![&first_book, &page]),
  ] {
    let entries: Vec<Entry> = msgpack(
      get(
        &app,
        &format!("/tags/{}/documents", tag.key),
        Some(&owner),
      )
      .await,
    )
    .await;
    assert_eq!(entries.iter().collect::<Vec<_>>(), expected);
    let collection: CollectionResponse = msgpack(
      get(
        &app,
        &format!("/documents/{}/collection", tag.key),
        Some(&owner),
      )
      .await,
    )
    .await;
    assert_eq!(collection.order_revision, None);
    assert_eq!(collection.tag_order_revision, None);
    assert_eq!(
      collection
        .items
        .iter()
        .map(|item| &item.entry)
        .collect::<Vec<_>>(),
      expected
    );
    assert_eq!(
      collection.items[1].tags,
      [&book_tag, &workshop_tag, &global_tag].map(Clone::clone)
    );
    assert_eq!(
      collection.items[1].path,
      format!("First / {} / {}", first_book.title, page.title)
    );
  }
  let empty: Vec<Entry> = msgpack(
    get(
      &app,
      &format!("/tags/{}/documents", global_tag.key),
      Some(&other),
    )
    .await,
  )
  .await;
  assert!(empty.is_empty());
  let _: Document = msgpack(
    get(
      &app,
      &format!("/documents/{}", global_tag.key),
      Some(&other),
    )
    .await,
  )
  .await;
  assert_eq!(
    get(
      &app,
      &format!("/documents/{}", invalid_page.key),
      Some(&owner)
    )
    .await
    .status(),
    StatusCode::NOT_FOUND
  );

  let first_tree: Tree = msgpack(
    get(
      &app,
      &format!("/workshops/{workshop}/tree"),
      Some(&owner),
    )
    .await,
  )
  .await;
  assert_eq!(
    first_tree.entries,
    [
      first_book,
      page,
      book_tag,
      peer_book,
      workshop_tag,
      global_tag.clone()
    ]
  );
  let second_tree: Tree = msgpack(
    get(
      &app,
      &format!("/workshops/{second}/tree"),
      Some(&owner),
    )
    .await,
  )
  .await;
  assert_eq!(second_tree.entries, [second_book, global_tag]);
  assert_eq!(
    search(&app, &owner, "対象", Some(&workshop))
      .await
      .len(),
    2
  );
  assert_eq!(
    search(&app, &owner, "対象", Some(&second)).await.len(),
    1
  );
  assert_eq!(search(&app, &owner, "対象", None).await.len(), 3);
  assert_eq!(
    search(&app, &other, "対象", None).await[0].entry,
    owner_book
  );
  assert_eq!(
    search(&app, &other, "公開の説明", Some(&hidden))
      .await
      .len(),
    1
  );
}

#[tokio::test]
async fn reindex_checks_long_suffixes_and_replaces_stale_rows_atomically()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("owner");
  let local = namespace(&owner);
  let mut batch = Batch::default();
  let workshop = add_workshop(&mut batch, &owner, "sousarc");
  let head = format!("/\0\x01／{}", "あ".repeat(2000));
  let title = format!("{head}甲");
  let first = entry(Kind::Book, &title, Some(&workshop));
  let second =
    entry(Kind::Book, &format!("{head}乙"), Some(&workshop));
  add_entry(&mut batch, local, first.clone(), 0);
  add_entry(&mut batch, local, second, 1);
  assert!(store.commit(batch).await.unwrap());
  reindex(&store, &owner, MAX_BYTES).await.unwrap();
  let original = store.scan(&local.index()).await.unwrap();
  assert_eq!(original.len(), 2);
  assert!(original.iter().all(|(key, _)| key.len() < 700));

  let app = app(&store, MAX_BYTES);
  assert_eq!(search(&app, &owner, &head, None).await.len(), 2);
  assert_eq!(
    search(&app, &owner, &title, None).await[0].entry,
    first
  );
  assert!(
    search(&app, &owner, &format!("{head}丙"), None)
      .await
      .is_empty()
  );

  let stale = format!("{}stale", local.index());
  let body_key = local.body(parse_key(&first.key).unwrap());
  let batch = Batch {
    checks: Vec::new(),
    writes: vec![
      (stale, Some(vec![1])),
      (original[0].0.clone(), None),
      (body_key.clone(), Some(b"invalid zstd".to_vec())),
    ],
  };
  assert!(store.commit(batch).await.unwrap());
  let damaged = store.scan(&local.index()).await.unwrap();
  assert!(reindex(&store, &owner, MAX_BYTES).await.is_err());
  assert_eq!(
    store.scan(&local.index()).await.unwrap(),
    damaged
  );
  let batch = Batch {
    checks: Vec::new(),
    writes: vec![(body_key, None)],
  };
  assert!(store.commit(batch).await.unwrap());
  let (left, right) = tokio::join!(
    reindex(&store, &owner, MAX_BYTES),
    reindex(&store, &owner, MAX_BYTES)
  );
  left.unwrap();
  right.unwrap();
  assert_eq!(
    store.scan(&local.index()).await.unwrap(),
    original
  );
}

#[tokio::test]
async fn concurrent_seed_is_idempotent_and_rejects_other_owners_without_partial_writes()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("owner");
  let other = user("other");

  let (left, right, rebuilt) = tokio::join!(
    seed_sprites(&store, &owner, 128 * 1024 * 1024),
    seed_sprites(&store, &owner, 128 * 1024 * 1024),
    reindex(&store, &owner, MAX_BYTES),
  );
  left.unwrap();
  right.unwrap();
  rebuilt.unwrap();

  let before = store.scan("documents/").await.unwrap();
  assert!(reindex(&store, &owner, 32).await.is_err());
  seed_sprites(&store, &owner, 128 * 1024 * 1024)
    .await
    .unwrap();
  reindex(&store, &owner, MAX_BYTES).await.unwrap();
  assert!(
    seed_sprites(&store, &other, 128 * 1024 * 1024)
      .await
      .is_err()
  );
  assert_eq!(store.scan("documents/").await.unwrap(), before);
  assert_eq!(
    store
      .get(&claim(parse_key(BOOK).unwrap()))
      .await
      .unwrap()
      .unwrap(),
    parse_key(&owner.key).unwrap().as_bytes()
  );
  let app = app(&store, MAX_BYTES);
  assert_eq!(workshops(&app, &owner).await.len(), 1);
  assert_eq!(
    search(&app, &owner, "sprites-", None).await.len(),
    8
  );
}

#[tokio::test]
async fn fresh_keys_allow_independent_samples_for_multiple_owners()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("owner");
  let other = user("other");
  seed_sprites(&store, &owner, MAX_BYTES).await.unwrap();
  super::seed_sprites_with_fresh_keys(
    &store, &other, MAX_BYTES, true,
  )
  .await
  .unwrap();
  let before = store.scan("documents/").await.unwrap();
  super::seed_sprites_with_fresh_keys(
    &store, &other, MAX_BYTES, true,
  )
  .await
  .unwrap();
  assert_eq!(store.scan("documents/").await.unwrap(), before);

  let routes = app(&store, MAX_BYTES);
  let other_workshop = &workshops(&routes, &other).await[0].key;
  let tree: Tree = msgpack(
    get(
      &routes,
      &format!("/workshops/{other_workshop}/tree"),
      Some(&other),
    )
    .await,
  )
  .await;
  assert_eq!(tree.entries.len(), 8);
  assert_ne!(tree.entries[0].key, BOOK);
  assert_eq!(
    tree.entries[6].parent.as_deref(),
    Some(tree.entries[3].key.as_str())
  );
  assert_eq!(
    tree.entries[7].parent.as_deref(),
    Some(tree.entries[0].key.as_str())
  );
  for row in &tree.entries[..7] {
    let _: Document = msgpack(
      get(
        &routes,
        &format!("/documents/{}", row.key),
        Some(&other),
      )
      .await,
    )
    .await;
  }
  let hits =
    search(&routes, &other, "受け取る", Some(other_workshop))
      .await;
  assert_eq!(hits.len(), 1);
  assert_eq!(hits[0].entry.key, tree.entries[6].key);
  assert!(hits[0].anchor.is_some());
  assert_eq!(
    get(
      &routes,
      &format!("/documents/{}", tree.entries[0].key),
      Some(&owner)
    )
    .await
    .status(),
    StatusCode::NOT_FOUND
  );
}

#[tokio::test]
async fn seed_checks_the_expanded_limit_before_writing_any_records()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("owner");
  assert!(seed_sprites(&store, &owner, 1).await.is_err());
  assert!(store.scan("documents/").await.unwrap().is_empty());
  seed_sprites(&store, &owner, 128 * 1024 * 1024)
    .await
    .unwrap();
  let seeded = store.scan("documents/").await.unwrap();
  assert!(seed_sprites(&store, &owner, 1).await.is_err());
  assert_eq!(store.scan("documents/").await.unwrap(), seeded);
}

#[path = "tests_editor.rs"]
mod editor;

#[path = "tests_collection.rs"]
mod collection;

#[path = "tests_editor_tags.rs"]
mod editor_tags;

#[path = "tests_order.rs"]
mod order;

#[path = "tests_move.rs"]
mod page_moves;

#[path = "tests_move_entries.rs"]
mod entry_moves;

#[path = "tests_library.rs"]
mod library;
#[path = "tests_portable.rs"]
mod portable;

#[path = "tests_search.rs"]
mod search_api;

#[path = "mutations/external_edit/tests.rs"]
mod external_writes;
