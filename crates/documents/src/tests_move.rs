use super::{
  editor::{header, post, sample_body, writer_app},
  order::{ids, member, tree},
  *,
};
use sousarc_model::{
  CreatePage, EditSnapshot, MovePage, MovePageConflict,
  MovePageReceipt, PagePlacement, SaveReceipt, UpdateDocument,
};

struct Books {
  owner: User,
  workshop: String,
  left: Entry,
  root: Entry,
  child: Entry,
  right: Entry,
  anchor: Entry,
}

impl Books {
  fn new(batch: &mut Batch) -> Self {
    let owner = user("owner");
    let workshop = add_workshop(batch, &owner, "workshop");
    let mut ordinal = 0;
    let mut add = |kind, parent: Option<&Entry>, id: &str| {
      let mut row = member(kind, Some(&workshop), parent, id);
      row.id = Some(id.into());
      add_entry(batch, namespace(&owner), row.clone(), ordinal);
      ordinal += 1;
      row
    };
    let left = add(Kind::Book, None, "left");
    let root = add(Kind::Page, Some(&left), "root");
    let child = add(Kind::Page, Some(&root), "child");
    let right = add(Kind::Book, None, "right");
    let anchor = add(Kind::Page, Some(&right), "anchor");
    Self {
      owner,
      workshop,
      left,
      root,
      child,
      right,
      anchor,
    }
  }

  fn request(&self) -> MovePage {
    MovePage {
      source_key: self.root.key.clone(),
      source_parent_key: self.left.key.clone(),
      destination_parent_key: self.right.key.clone(),
      placement: PagePlacement::Before,
      anchor_key: Some(self.anchor.key.clone()),
      source_revision: "0".into(),
      destination_revision: "0".into(),
    }
  }

  fn endpoint(&self) -> String {
    format!("/workshops/{}/tree/move-page", self.workshop)
  }
}

fn key(entry: &Entry) -> Uuid {
  parse_key(&entry.key).unwrap()
}

fn version<'a>(tree: &'a Tree, parent: &Entry) -> &'a str {
  tree
    .order_versions
    .iter()
    .find(|g| {
      g.kind == Kind::Page
        && g.parent.as_ref() == Some(&parent.key)
    })
    .unwrap()
    .revision
    .as_str()
}

async fn tagged(
  routes: &Router,
  user: &User,
  tag: &Entry,
) -> Vec<Entry> {
  msgpack(
    get(
      routes,
      &format!("/tags/{}/documents", tag.key),
      Some(user),
    )
    .await,
  )
  .await
}

async fn empty_conflict(response: Response) {
  assert_eq!(response.status(), StatusCode::CONFLICT);
  assert!(
    to_bytes(response.into_body(), 0)
      .await
      .unwrap()
      .is_empty()
  );
}

#[tokio::test]
async fn legacy_tree_move_preserves_documents_and_restores_tag_assignments_after_reopen()
 {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join("documents");
  verify_persisted_move(|| async {
    sousarc_fjall::open(&path).unwrap()
  })
  .await;
}

#[tokio::test]
#[ignore = "requires a dedicated SOUSARC_TEST_POSTGRES_URL schema"]
async fn persisted_page_move_on_postgres() {
  let url = std::env::var("SOUSARC_TEST_POSTGRES_URL").unwrap();
  verify_persisted_move(|| async {
    sousarc_postgres::open(&url).await.unwrap()
  })
  .await;
}

async fn verify_persisted_move<
  F: Future<Output = SharedStore>,
>(
  open: impl Fn() -> F,
) {
  let store = open().await;
  let mut batch = Batch::default();
  let b = Books::new(&mut batch);
  let owner = &b.owner;
  let ns = namespace(owner);
  let old =
    member(Kind::Tag, Some(&b.workshop), Some(&b.left), "old");
  let new =
    member(Kind::Tag, Some(&b.workshop), Some(&b.right), "new");
  let local =
    member(Kind::Tag, Some(&b.workshop), None, "local");
  let global = member(Kind::Tag, None, None, "global");
  for tag in [&old, &new, &local, &global] {
    add_entry(
      &mut batch,
      if tag == &global {
        Namespace::Global
      } else {
        ns
      },
      tag.clone(),
      20,
    );
    for page in [&b.root, &b.child] {
      put(
        &mut batch,
        ns.assignment(key(tag), key(page)),
        vec![],
      );
    }
  }
  put(
    &mut batch,
    ns.body(key(&b.root)),
    pack(&sample_body("published")).unwrap(),
  );
  assert!(store.commit(batch).await.unwrap());
  reindex(&store, owner, MAX_BYTES).await.unwrap();
  let app = writer_app(&store, MAX_BYTES);
  let edit_path = format!("/documents/{}/edit", b.root.key);
  let update = UpdateDocument {
    request_id: "draft".into(),
    base_revision: "0".into(),
    title: Some("Working title".into()),
    body: Some(sample_body("Working text")),
  };
  let saved: SaveReceipt =
    msgpack(post(&app, &edit_path, Some(owner), &update).await)
      .await;
  let source_path =
    "/document-header?path=owner/workshop/left/root/child";
  let new_path =
    "/document-header?path=owner/workshop/right/root/child";
  let original: DocumentHeader =
    msgpack(get(&app, source_path, Some(owner)).await).await;
  assert_eq!(original.entry, b.child);
  assert_eq!(
    ids(&tagged(&app, owner, &old).await),
    [&b.root.key, &b.child.key]
  );
  assert!(tagged(&app, owner, &new).await.is_empty());
  let before = store.scan("").await.unwrap();
  let request = b.request();
  let endpoint = b.endpoint();
  let receipt: serde_json::Value =
    msgpack(post(&app, &endpoint, Some(owner), &request).await)
      .await;
  assert_eq!(
    receipt,
    json!({"suspended_tags":[
      {"page_key":b.root.key,"tag_key":old.key},
      {"page_key":b.child.key,"tag_key":old.key}
    ]})
  );
  // ドラフト、公開行・本文、検索索引、フック、付与先はバイト単位で保存する。
  let after = store.scan("").await.unwrap();
  let unchanged = |rows: Vec<Record>| {
    rows
      .into_iter()
      .filter(|(key, _)| {
        key != &ns.revision()
          && !key.contains("/parent/")
          && !key.contains("/order/")
      })
      .collect::<Vec<_>>()
  };
  assert_eq!(unchanged(before), unchanged(after.clone()));
  empty_conflict(
    post(&app, &endpoint, Some(owner), &request).await,
  )
  .await;
  assert_eq!(after, store.scan("").await.unwrap());
  drop(app);
  drop(store);

  let store = open().await;
  let app = writer_app(&store, MAX_BYTES);
  let moved = tree(&app, owner, &b.workshop).await;
  assert_eq!(
    ids(&moved.entries),
    [
      &b.left, &old, &b.right, &b.root, &b.child, &b.anchor,
      &new, &local, &global
    ]
    .map(|e| e.key.as_str())
  );
  assert_eq!(moved.order_versions.len(), 2);
  assert_ne!(version(&moved, &b.left), "0");
  assert_ne!(version(&moved, &b.right), "0");
  assert_eq!(
    get(&app, source_path, Some(owner)).await.status(),
    StatusCode::NOT_FOUND
  );
  let found: DocumentHeader =
    msgpack(get(&app, new_path, Some(owner)).await).await;
  assert_eq!(found.entry, b.child);
  assert_eq!(
    found.breadcrumbs[2].entry.as_ref(),
    Some(&b.right)
  );
  for page in [&b.root, &b.child] {
    let h = header(&app, owner, &page.key).await;
    assert!(
      h.tags.contains(&local)
        && h.tags.contains(&global)
        && h.tags.contains(&new)
    );
    assert!(!h.tags.contains(&old));
  }
  assert!(tagged(&app, owner, &old).await.is_empty());
  assert_eq!(
    ids(&tagged(&app, owner, &new).await),
    [&b.root.key, &b.child.key]
  );
  reindex(&store, owner, MAX_BYTES).await.unwrap();
  let snapshot: EditSnapshot<Document> =
    msgpack(get(&app, &edit_path, Some(owner)).await).await;
  assert_eq!(snapshot.entry.key, b.root.key);
  assert_eq!(snapshot.entry.title, saved.entry.title);
  assert_eq!(
    snapshot.entry.parent.as_ref(),
    Some(&b.right.key)
  );
  assert_eq!(snapshot.revision, saved.revision);
  assert_eq!(snapshot.body, update.body);
  let reader: Document = msgpack(
    get(
      &app,
      &format!("/documents/{}", b.root.key),
      Some(owner),
    )
    .await,
  )
  .await;
  assert_eq!(Some(reader), update.body);
  let hits =
    search(&app, owner, "working text", Some(&b.workshop))
      .await;
  assert_eq!(hits.len(), 1);
  assert_eq!(hits[0].entry, snapshot.entry);
  assert!(hits[0].anchor.is_some());
  let rename = UpdateDocument::<Document> {
    request_id: "after-move".into(),
    base_revision: saved.revision,
    title: Some("Another title".into()),
    body: None,
  };
  let saved: SaveReceipt =
    msgpack(post(&app, &edit_path, Some(owner), &rename).await)
      .await;
  assert_eq!(saved.entry.parent.as_ref(), Some(&b.right.key));
  let mut back = MovePage {
    destination_parent_key: b.left.key.clone(),
    source_parent_key: b.right.key.clone(),
    anchor_key: None,
    placement: PagePlacement::Last,
    source_revision: version(&moved, &b.right).into(),
    ..request
  };
  // 空になったグループも初期版による移動を拒否する。
  empty_conflict(
    post(&app, &endpoint, Some(owner), &back).await,
  )
  .await;
  back.destination_revision = version(&moved, &b.left).into();
  let restored: MovePageReceipt =
    msgpack(post(&app, &endpoint, Some(owner), &back).await)
      .await;
  assert_eq!(restored.suspended_tags.len(), 2);
  assert!(
    restored
      .suspended_tags
      .iter()
      .all(|t| t.tag_key == new.key)
  );
  assert_eq!(
    ids(&tagged(&app, owner, &old).await),
    [&b.root.key, &b.child.key]
  );
  assert!(tagged(&app, owner, &new).await.is_empty());
  assert_eq!(
    get(&app, source_path, Some(owner)).await.status(),
    StatusCode::OK
  );
}

#[tokio::test]
async fn reports_every_book_namespace_collision_without_writes()
{
  let store: SharedStore = Arc::new(Memory::default());
  let mut batch = Batch::default();
  let b = Books::new(&mut batch);
  let ns = namespace(&b.owner);
  let mut add = |kind, parent: &Entry, id: &str| {
    let mut e =
      member(kind, Some(&b.workshop), Some(parent), id);
    e.id = Some(id.into());
    add_entry(&mut batch, ns, e.clone(), 10);
    e
  };
  // 衝突対象は移動先Book自身・子孫Page・Book Tag、および旧データ内の重複。
  let deep = add(Kind::Page, &b.child, "right");
  add(Kind::Page, &deep, "anchor");
  add(Kind::Tag, &b.right, "child");
  add(Kind::Page, &b.anchor, "root");
  add(Kind::Page, &deep, "legacy");
  add(Kind::Page, &deep, "legacy");
  assert!(store.commit(batch).await.unwrap());
  let before = store.scan("").await.unwrap();
  let app = writer_app(&store, MAX_BYTES);
  let response =
    post(&app, &b.endpoint(), Some(&b.owner), &b.request())
      .await;
  assert_eq!(response.status(), StatusCode::CONFLICT);
  assert_eq!(
    response.headers()[header::CONTENT_TYPE],
    "application/msgpack"
  );
  let bytes =
    to_bytes(response.into_body(), 4096).await.unwrap();
  let payload: serde_json::Value =
    rmp_serde::from_slice(&bytes).unwrap();
  assert_eq!(
    payload,
    json!({"conflicts":[{"id":"anchor"},{"id":"child"},{"id":"legacy"},{"id":"right"},{"id":"root"}]})
  );
  assert_eq!(before, store.scan("").await.unwrap());
}

#[tokio::test]
async fn move_validates_authority_hierarchy_and_message_before_writing()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let mut batch = Batch::default();
  let b = Books::new(&mut batch);
  let ns = namespace(&b.owner);
  let tag =
    member(Kind::Tag, Some(&b.workshop), Some(&b.left), "tag");
  add_entry(&mut batch, ns, tag.clone(), 10);
  let global = member(Kind::Tag, None, None, "global");
  add_entry(&mut batch, Namespace::Global, global.clone(), 10);
  let other_ws = add_workshop(&mut batch, &b.owner, "other");
  let other_book =
    member(Kind::Book, Some(&other_ws), None, "other");
  add_entry(&mut batch, ns, other_book.clone(), 10);
  let stranger = user("stranger");
  let private_ws =
    add_workshop(&mut batch, &stranger, "private");
  let private =
    member(Kind::Book, Some(&private_ws), None, "private");
  add_entry(
    &mut batch,
    namespace(&stranger),
    private.clone(),
    0,
  );
  assert!(store.commit(batch).await.unwrap());
  let before = store.scan("").await.unwrap();
  let app = writer_app(&store, MAX_BYTES);
  let req = b.request();
  let endpoint = b.endpoint();
  let owner = Some(&b.owner);
  assert_eq!(
    post(&app, &endpoint, None, &req).await.status(),
    StatusCode::UNAUTHORIZED
  );
  assert_eq!(
    post(&app, &endpoint, Some(&stranger), &req)
      .await
      .status(),
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    post(
      &app,
      &format!("/workshops/{other_ws}/tree/move-page"),
      owner,
      &req
    )
    .await
    .status(),
    StatusCode::NOT_FOUND
  );
  for (field, value, expected) in [
    ("source_key", json!(b.left.key), StatusCode::BAD_REQUEST),
    ("source_key", json!(tag.key), StatusCode::BAD_REQUEST),
    ("source_key", json!(global.key), StatusCode::FORBIDDEN),
    (
      "source_key",
      json!(Uuid::now_v7().to_string()),
      StatusCode::NOT_FOUND,
    ),
    (
      "source_parent_key",
      json!(b.right.key),
      StatusCode::CONFLICT,
    ),
    (
      "source_parent_key",
      json!(private.key),
      StatusCode::NOT_FOUND,
    ),
    (
      "destination_parent_key",
      json!(tag.key),
      StatusCode::BAD_REQUEST,
    ),
    (
      "destination_parent_key",
      json!(b.root.key),
      StatusCode::BAD_REQUEST,
    ),
    (
      "destination_parent_key",
      json!(other_book.key),
      StatusCode::NOT_FOUND,
    ),
    (
      "destination_parent_key",
      json!(private.key),
      StatusCode::NOT_FOUND,
    ),
    (
      "anchor_key",
      json!(b.child.key),
      StatusCode::BAD_REQUEST,
    ),
    ("anchor_key", json!(global.key), StatusCode::FORBIDDEN),
    (
      "anchor_key",
      json!(b.right.key),
      StatusCode::BAD_REQUEST,
    ),
    ("anchor_key", json!("invalid"), StatusCode::NOT_FOUND),
    ("anchor_key", json!(null), StatusCode::BAD_REQUEST),
    ("placement", json!("last"), StatusCode::BAD_REQUEST),
    ("placement", json!("unknown"), StatusCode::BAD_REQUEST),
    ("placement", json!(1), StatusCode::BAD_REQUEST),
    ("unknown", json!(1), StatusCode::BAD_REQUEST),
    ("source_revision", json!("stale"), StatusCode::CONFLICT),
    (
      "destination_revision",
      json!("stale"),
      StatusCode::CONFLICT,
    ),
  ] {
    let mut wire = serde_json::to_value(&req).unwrap();
    wire[field] = value;
    let result = post(&app, &endpoint, owner, &wire).await;
    assert_eq!(result.status(), expected, "{field}");
    if expected == StatusCode::CONFLICT {
      empty_conflict(result).await;
    }
  }
  for field in [
    "source_parent_key",
    "destination_parent_key",
    "source_revision",
    "destination_revision",
    "anchor_key",
  ] {
    let mut wire = serde_json::to_value(&req).unwrap();
    wire.as_object_mut().unwrap().remove(field);
    if field == "anchor_key" {
      wire["placement"] = json!("last");
    }
    assert_eq!(
      post(&app, &endpoint, owner, &wire).await.status(),
      StatusCode::BAD_REQUEST
    );
  }
  for (media, bytes, expected) in [
    (
      "application/json",
      encode(&req).unwrap(),
      StatusCode::UNSUPPORTED_MEDIA_TYPE,
    ),
    (
      "application/msgpack",
      rmp_serde::to_vec(&req).unwrap(),
      StatusCode::BAD_REQUEST,
    ),
    (
      "application/msgpack",
      [encode(&req).unwrap(), vec![0xc0]].concat(),
      StatusCode::BAD_REQUEST,
    ),
    (
      "application/msgpack",
      vec![0; 4097],
      StatusCode::PAYLOAD_TOO_LARGE,
    ),
  ] {
    let mut request =
      Request::post(format!("/api/v1{endpoint}"))
        .header(header::CONTENT_TYPE, media)
        .body(Body::from(bytes))
        .unwrap();
    request.extensions_mut().insert(b.owner.clone());
    assert_eq!(
      app.clone().oneshot(request).await.unwrap().status(),
      expected
    );
  }
  assert_eq!(before, store.scan("").await.unwrap());
}

#[tokio::test]
async fn deep_cycle_and_simultaneous_opposite_moves_cannot_detach_a_subtree()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let mut batch = Batch::default();
  let b = Books::new(&mut batch);
  let mut deepest = b.child.clone();
  for i in 0..2048 {
    deepest = member(
      Kind::Page,
      Some(&b.workshop),
      Some(&deepest),
      "deep",
    );
    add_entry(
      &mut batch,
      namespace(&b.owner),
      deepest.clone(),
      i + 10,
    );
  }
  assert!(store.commit(batch).await.unwrap());
  let app = writer_app(&store, MAX_BYTES);
  let endpoint = b.endpoint();
  let owner = Some(&b.owner);
  let mut forward = MovePage {
    destination_parent_key: deepest.key.clone(),
    anchor_key: None,
    placement: PagePlacement::Last,
    ..b.request()
  };
  assert_eq!(
    post(&app, &endpoint, owner, &forward).await.status(),
    StatusCode::BAD_REQUEST
  );
  forward.destination_parent_key = b.anchor.key.clone();
  let reverse = MovePage {
    source_key: b.anchor.key.clone(),
    source_parent_key: b.right.key.clone(),
    destination_parent_key: b.root.key.clone(),
    ..forward.clone()
  };
  let (a, z) = tokio::join!(
    post(&app, &endpoint, owner, &forward),
    post(&app, &endpoint, owner, &reverse)
  );
  let mut statuses = [a.status(), z.status()];
  statuses.sort();
  assert_eq!(
    statuses,
    [StatusCode::OK, StatusCode::BAD_REQUEST]
  );
  let final_tree = tree(&app, &b.owner, &b.workshop).await;
  assert_eq!(final_tree.entries.len(), 2053);
  assert_eq!(final_tree.order_versions.len(), 2);
}

#[tokio::test]
async fn same_book_placements_keep_ids_and_change_only_the_affected_orders()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let mut batch = Batch::default();
  let b = Books::new(&mut batch);
  let page = member(
    Kind::Page,
    Some(&b.workshop),
    Some(&b.left),
    "sibling",
  );
  let peer =
    member(Kind::Page, Some(&b.workshop), Some(&page), "peer");
  add_entry(&mut batch, namespace(&b.owner), page.clone(), 10);
  add_entry(&mut batch, namespace(&b.owner), peer.clone(), 11);
  assert!(store.commit(batch).await.unwrap());
  let app = writer_app(&store, MAX_BYTES);
  let endpoint = b.endpoint();
  let owner = Some(&b.owner);
  let mut input = MovePage {
    destination_parent_key: page.key.clone(),
    anchor_key: Some(peer.key.clone()),
    placement: PagePlacement::After,
    ..b.request()
  };
  let receipt: MovePageReceipt =
    msgpack(post(&app, &endpoint, owner, &input).await).await;
  assert!(receipt.suspended_tags.is_empty());
  let moved = tree(&app, &b.owner, &b.workshop).await;
  assert_eq!(
    ids(&moved.entries),
    [
      &b.left, &page, &peer, &b.root, &b.child, &b.right,
      &b.anchor
    ]
    .map(|e| e.key.as_str())
  );
  input.source_parent_key = page.key.clone();
  input.placement = PagePlacement::Last;
  input.anchor_key = None;
  input.source_revision = version(&moved, &page).into();
  input.destination_revision = input.source_revision.clone();
  let before = store.scan("").await.unwrap();
  assert_eq!(
    post(&app, &endpoint, owner, &input).await.status(),
    StatusCode::OK
  );
  assert_eq!(store.scan("").await.unwrap(), before);

  input.source_key = peer.key.clone();
  assert_eq!(
    post(&app, &endpoint, owner, &input).await.status(),
    StatusCode::OK
  );
  let last = tree(&app, &b.owner, &b.workshop).await;
  assert_eq!(
    ids(&last.entries),
    [
      &b.left, &page, &b.root, &b.child, &peer, &b.right,
      &b.anchor
    ]
    .map(|e| e.key.as_str())
  );
  assert_ne!(version(&moved, &page), version(&last, &page));
  assert_eq!(version(&moved, &b.left), version(&last, &b.left));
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

#[tokio::test]
async fn a_save_started_before_move_retries_with_effective_parent_and_preserves_a_concurrent_child()
 {
  let mut batch = Batch::default();
  let b = Books::new(&mut batch);
  let ns = namespace(&b.owner);
  let gate = CommitGate::new(ns.working_entry(key(&b.root)));
  let store: SharedStore = gate.clone();
  assert!(store.commit(batch).await.unwrap());
  let app = writer_app(&store, MAX_BYTES);
  let owner = Some(&b.owner);
  let update = UpdateDocument {
    request_id: "save".into(),
    base_revision: "0".into(),
    title: Some("saved title".into()),
    body: Some(sample_body("saved body")),
  };
  let child = CreatePage {
    parent_key: b.root.key.clone(),
    request_id: "create".into(),
    id: Some("memo".into()),
    title: "new".into(),
    body: sample_body("memo"),
  };
  let edit_path = format!("/documents/{}/edit", b.root.key);
  let (saved, added) = tokio::join!(
    post(&app, &edit_path, owner, &update),
    async {
      gate.reached.notified().await;
      let _: MovePageReceipt = msgpack(
        post(&app, &b.endpoint(), owner, &b.request()).await,
      )
      .await;
      let created: SaveReceipt =
        msgpack(post(&app, "/pages", owner, &child).await)
          .await;
      gate.resume.notify_one();
      created
    }
  );
  let saved: SaveReceipt = msgpack(saved).await;
  assert_eq!(saved.revision, "1");
  assert_eq!(saved.entry.title, "saved title");
  assert_eq!(saved.entry.parent.as_ref(), Some(&b.right.key));
  let state = tree(&app, &b.owner, &b.workshop).await;
  assert_eq!(
    ids(&state.entries),
    [
      &b.left,
      &b.right,
      &b.root,
      &b.child,
      &added.entry,
      &b.anchor
    ]
    .map(|e| e.key.as_str())
  );
  let hits = search(&app, &b.owner, "saved body", None).await;
  assert_eq!(hits[0].entry, saved.entry);
}

#[tokio::test]
async fn a_move_rechecks_descendant_ids_added_by_a_concurrent_create()
 {
  let mut batch = Batch::default();
  let b = Books::new(&mut batch);
  let ns = namespace(&b.owner);
  let gate = CommitGate::new(ns.page_parent(key(&b.root)));
  let store: SharedStore = gate.clone();
  assert!(store.commit(batch).await.unwrap());
  let app = writer_app(&store, MAX_BYTES);
  let owner = Some(&b.owner);
  let req = b.request();
  let endpoint = b.endpoint();
  let create = CreatePage {
    parent_key: b.child.key.clone(),
    request_id: "create".into(),
    id: b.anchor.id.clone(),
    title: "memo".into(),
    body: sample_body("memo"),
  };
  let (moved, added) =
    tokio::join!(post(&app, &endpoint, owner, &req), async {
      gate.reached.notified().await;
      let added: SaveReceipt =
        msgpack(post(&app, "/pages", owner, &create).await)
          .await;
      gate.resume.notify_one();
      added
    });
  assert_eq!(moved.status(), StatusCode::CONFLICT);
  let body = to_bytes(moved.into_body(), 4096).await.unwrap();
  let conflict: MovePageConflict =
    rmp_serde::from_slice(&body).unwrap();
  assert_eq!(conflict.conflicts.len(), 1);
  assert_eq!(conflict.conflicts[0].id, "anchor");
  let tree = tree(&app, &b.owner, &b.workshop).await;
  assert!(tree.order_versions.is_empty());
  assert_eq!(
    ids(&tree.entries),
    [
      &b.left,
      &b.root,
      &b.child,
      &added.entry,
      &b.right,
      &b.anchor
    ]
    .map(|e| e.key.as_str())
  );
}

#[tokio::test]
async fn a_concurrent_reorder_of_either_group_rejects_the_move_atomically()
 {
  for reorder_destination in [false, true] {
    let mut batch = Batch::default();
    let books = Books::new(&mut batch);
    let namespace = namespace(&books.owner);
    let (parent, anchor) = if reorder_destination {
      (&books.right, &books.anchor)
    } else {
      (&books.left, &books.root)
    };
    let peer = member(
      Kind::Page,
      Some(&books.workshop),
      Some(parent),
      "peer",
    );
    add_entry(&mut batch, namespace, peer.clone(), 12);
    let gate =
      CommitGate::new(namespace.page_parent(key(&books.root)));
    let store: SharedStore = gate.clone();
    assert!(store.commit(batch).await.unwrap());
    let app = writer_app(&store, MAX_BYTES);
    let endpoint = books.endpoint();
    let request = books.request();
    let owner = Some(&books.owner);
    let (moved, reordered) = tokio::join!(
      post(&app, &endpoint, owner, &request),
      async {
        gate.reached.notified().await;
        let result = post(
          &app,
          &format!(
            "/workshops/{}/tree/reorder",
            books.workshop
          ),
          owner,
          &sousarc_model::ReorderEntries {
            source_key: peer.key.clone(),
            anchor_key: anchor.key.clone(),
            placement: sousarc_model::Placement::Before,
            base_revision: "0".into(),
          },
        )
        .await;
        assert_eq!(result.status(), StatusCode::NO_CONTENT);
        let rows = store.scan("").await.unwrap();
        gate.resume.notify_one();
        rows
      }
    );
    empty_conflict(moved).await;
    assert_eq!(store.scan("").await.unwrap(), reordered);
  }
}
