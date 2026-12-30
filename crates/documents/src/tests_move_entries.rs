use super::{
  editor::{post, sample_body, writer_app},
  order::{ids, member, tree},
  *,
};
use crate::{
  catalog::Catalog, editor_router, hooks::DocumentHooks,
};
use sousarc_model::{
  CreatePage, EditSnapshot, LibraryCommand, LibraryResult,
  MoveEntries, MoveEntrySource, MovePageConflict,
  MovePageReceipt, PagePlacement, Placement, ReorderEntries,
  SaveReceipt, UpdateDocument,
};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};

struct WorkshopFixture {
  owner: User,
  workshop: String,
  batch: Batch,
}

impl WorkshopFixture {
  fn new() -> Self {
    let mut batch = Batch::default();
    let owner = user("owner");
    let workshop = add_workshop(&mut batch, &owner, "workshop");
    Self {
      owner,
      workshop,
      batch,
    }
  }

  fn entry(
    &mut self,
    kind: Kind,
    parent: Option<&Entry>,
    id: &str,
  ) -> Entry {
    let mut entry =
      member(kind, Some(&self.workshop), parent, id);
    entry.id = Some(id.into());
    let order = self.batch.writes.len();
    add_entry(
      &mut self.batch,
      namespace(&self.owner),
      entry.clone(),
      order,
    );
    entry
  }

  fn mark(&mut self, entry: &Entry) {
    put(
      &mut self.batch,
      namespace(&self.owner).deletion(key(entry)),
      vec![],
    );
  }

  fn assign(&mut self, page: &Entry, tag: &Entry) {
    put(
      &mut self.batch,
      namespace(&self.owner).assignment(key(tag), key(page)),
      vec![],
    );
  }

  async fn seed(&mut self, store: &SharedStore) {
    assert!(
      store
        .commit(std::mem::take(&mut self.batch))
        .await
        .unwrap()
    );
  }

  async fn tree(&self, app: &Router) -> Tree {
    tree(app, &self.owner, &self.workshop).await
  }

  async fn send(
    &self,
    app: &Router,
    input: &MoveEntries,
  ) -> Response {
    post(
      app,
      &self.endpoint("move-entries"),
      Some(&self.owner),
      input,
    )
    .await
  }

  fn endpoint(&self, action: &str) -> String {
    format!("/workshops/{}/tree/{action}", self.workshop)
  }
}

fn key(entry: &Entry) -> Uuid {
  parse_key(&entry.key).unwrap()
}

fn version<'a>(
  tree: &'a Tree,
  parent: &Option<String>,
  kind: Kind,
) -> &'a str {
  tree
    .order_versions
    .iter()
    .find(|group| &group.parent == parent && group.kind == kind)
    .map_or("0", |group| group.revision.as_str())
}

fn input(
  tree: &Tree,
  roots: &[&Entry],
  parent: Option<&Entry>,
  placement: PagePlacement,
  anchor: Option<&Entry>,
) -> MoveEntries {
  let destination_parent_key =
    parent.map(|entry| entry.key.clone());
  MoveEntries {
    entries: roots
      .iter()
      .map(|entry| MoveEntrySource {
        source_key: entry.key.clone(),
        source_parent_key: entry.parent.clone(),
        source_revision: version(
          tree,
          &entry.parent,
          entry.kind,
        )
        .into(),
      })
      .collect(),
    destination_revision: version(
      tree,
      &destination_parent_key,
      roots[0].kind,
    )
    .into(),
    destination_parent_key,
    placement,
    anchor_key: anchor.map(|entry| entry.key.clone()),
  }
}

fn assert_order(tree: &Tree, expected: &[&Entry]) {
  assert_eq!(
    ids(&tree.entries),
    expected
      .iter()
      .map(|entry| entry.key.as_str())
      .collect::<Vec<_>>()
  );
}

async fn assert_empty_conflict(response: Response) {
  assert_eq!(response.status(), StatusCode::CONFLICT);
  assert!(
    to_bytes(response.into_body(), 0)
      .await
      .unwrap()
      .is_empty()
  );
}

#[tokio::test]
async fn shift_and_ctrl_moves_follow_tree_order_and_same_order_keeps_revisions()
 {
  for (selected, expected) in [
    ([1, 2], [0, 3, 1, 2, 4]), // Shift B..C before E.
    ([2, 0], [1, 3, 0, 2, 4]), // Ctrl C, A before E.
  ] {
    let store: SharedStore = Arc::new(Memory::default());
    let mut f = WorkshopFixture::new();
    let book = f.entry(Kind::Book, None, "book");
    let pages = ["a", "b", "c", "d", "e"]
      .map(|id| f.entry(Kind::Page, Some(&book), id));
    f.seed(&store).await;
    let app = writer_app(&store, MAX_BYTES);
    let before = f.tree(&app).await;
    let roots = selected.map(|i| &pages[i]);
    let request = input(
      &before,
      &roots,
      Some(&book),
      PagePlacement::Before,
      Some(&pages[4]),
    );
    let receipt: MovePageReceipt =
      msgpack(f.send(&app, &request).await).await;
    assert!(receipt.suspended_tags.is_empty());
    let after = f.tree(&app).await;
    let mut expected = expected.map(|i| &pages[i]).to_vec();
    expected.insert(0, &book);
    assert_order(&after, &expected);
    let parent = Some(book.key.clone());
    assert_ne!(version(&after, &parent, Kind::Page), "0");
    assert_eq!(after.order_versions.len(), 1);
    let records = store.scan("").await.unwrap();
    assert_empty_conflict(f.send(&app, &request).await).await;
    let no_op = input(
      &after,
      &roots,
      Some(&book),
      PagePlacement::Before,
      Some(&pages[4]),
    );
    let receipt: MovePageReceipt =
      msgpack(f.send(&app, &no_op).await).await;
    assert!(receipt.suspended_tags.is_empty());
    assert_eq!(store.scan("").await.unwrap(), records);

    let legacy: serde_json::Value = msgpack(
      get(
        &app,
        &format!("/workshops/{}/tree", f.workshop),
        Some(&f.owner),
      )
      .await,
    )
    .await;
    assert_eq!(
      legacy,
      json!({"workshop": after.workshop, "entries": after.entries})
    );
  }
}

#[tokio::test]
async fn two_books_and_each_local_tag_group_reorder_with_the_same_receipt()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let mut f = WorkshopFixture::new();
  let [a, b, c] =
    ["a", "b", "c"].map(|id| f.entry(Kind::Book, None, id));
  let page = f.entry(Kind::Page, Some(&a), "page");
  let [p, q, r] =
    ["p", "q", "r"].map(|id| f.entry(Kind::Tag, Some(&a), id));
  let [x, y, z] =
    ["x", "y", "z"].map(|id| f.entry(Kind::Tag, None, id));
  f.seed(&store).await;
  let app = writer_app(&store, MAX_BYTES);
  for (roots, parent, anchor) in [
    ([&b, &a], None, &c),
    ([&y, &x], None, &z),
    ([&q, &p], Some(&a), &r),
  ] {
    let request = input(
      &f.tree(&app).await,
      &roots,
      parent,
      PagePlacement::After,
      Some(anchor),
    );
    let receipt: MovePageReceipt =
      msgpack(f.send(&app, &request).await).await;
    assert!(receipt.suspended_tags.is_empty());
  }
  let after = f.tree(&app).await;
  assert_order(
    &after,
    &[&c, &a, &page, &r, &p, &q, &b, &z, &x, &y],
  );
  assert_eq!(after.order_versions.len(), 3);
  assert!(
    store
      .scan("")
      .await
      .unwrap()
      .iter()
      .all(|(key, _)| !key.contains("/parent/"))
  );
}

#[tokio::test]
async fn cross_book_branches_persist_with_hidden_descendants_versions_urls_and_tag_assignments()
 {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join("documents");
  verify_cross_book_branches(|| async {
    sousarc_fjall::open(&path).unwrap()
  })
  .await;
}

#[tokio::test]
#[ignore = "requires a dedicated SOUSARC_TEST_POSTGRES_URL schema"]
async fn persisted_move_entries_on_postgres() {
  let url = std::env::var("SOUSARC_TEST_POSTGRES_URL").unwrap();
  verify_cross_book_branches(|| async {
    sousarc_postgres::open(&url).await.unwrap()
  })
  .await;
}

async fn verify_cross_book_branches<
  F: Future<Output = SharedStore>,
>(
  open: impl Fn() -> F,
) {
  let store = open().await;
  let mut f = WorkshopFixture::new();
  let x = f.entry(Kind::Book, None, "x");
  let p = f.entry(Kind::Page, Some(&x), "p");
  let a = f.entry(Kind::Page, Some(&p), "a");
  let hidden = f.entry(Kind::Page, Some(&p), "hidden");
  let old_x = f.entry(Kind::Tag, Some(&x), "old-x");
  let y = f.entry(Kind::Book, None, "y");
  let q = f.entry(Kind::Page, Some(&y), "q");
  let c = f.entry(Kind::Page, Some(&q), "c");
  let retained = f.entry(Kind::Page, Some(&y), "retained");
  let d = f.entry(Kind::Page, Some(&y), "d");
  let old_y = f.entry(Kind::Tag, Some(&y), "old-y");
  let z = f.entry(Kind::Book, None, "z");
  let r = f.entry(Kind::Page, Some(&z), "r");
  let e = f.entry(Kind::Page, Some(&r), "e");
  let old_z = f.entry(Kind::Tag, Some(&z), "old-z");
  let local = f.entry(Kind::Tag, None, "local");
  for (page, tag) in [
    (&a, &old_x),
    (&hidden, &old_x),
    (&q, &old_y),
    (&r, &old_z),
    (&e, &old_z),
    (&p, &local),
  ] {
    f.assign(page, tag);
  }
  f.mark(&hidden);
  f.mark(&retained);
  f.seed(&store).await;
  let app = writer_app(&store, MAX_BYTES);
  let edit = format!("/documents/{}/edit", p.key);
  let update = UpdateDocument {
    request_id: "draft".into(),
    base_revision: "0".into(),
    title: Some("Working title".into()),
    body: Some(sample_body("Working text")),
    short_summary: None,
    overview_markdown: None,
    links: None,
    tag_changes: Default::default(),
  };
  let saved: SaveReceipt =
    msgpack(post(&app, &edit, Some(&f.owner), &update).await)
      .await;
  let before = f.tree(&app).await;
  let request = input(
    &before,
    &[&r, &q, &p],
    Some(&y),
    PagePlacement::Before,
    Some(&d),
  );
  let stable = |records: Vec<Record>| {
    records
      .into_iter()
      .filter(|(record, _)| {
        record != &namespace(&f.owner).revision()
          && !record.contains("/parent/")
          && !record.contains("/order/")
      })
      .collect::<Vec<_>>()
  };
  let records = stable(store.scan("").await.unwrap());
  let receipt: serde_json::Value =
    msgpack(f.send(&app, &request).await).await;
  assert_eq!(
    receipt,
    json!({"suspended_tags": [
      {"page_key": a.key, "tag_key": old_x.key},
      {"page_key": r.key, "tag_key": old_z.key},
      {"page_key": e.key, "tag_key": old_z.key}
    ]})
  );
  assert_eq!(stable(store.scan("").await.unwrap()), records);
  drop(app);
  drop(store);

  let store = open().await;
  let app = writer_app(&store, MAX_BYTES);
  let moved = f.tree(&app).await;
  assert_order(
    &moved,
    &[
      &x, &old_x, &y, &p, &a, &q, &c, &r, &e, &d, &old_y, &z,
      &old_z, &local,
    ],
  );
  assert_eq!(moved.order_versions.len(), 3);
  for book in [&x, &y, &z] {
    assert_ne!(
      version(&moved, &Some(book.key.clone()), Kind::Page),
      "0"
    );
  }
  let catalog =
    Catalog::load(&store, parse_key(&f.owner.key).unwrap())
      .await
      .unwrap();
  assert_eq!(
    catalog.subtree(key(&y), true),
    [
      &y, &retained, &p, &a, &hidden, &q, &c, &r, &e, &d,
      &old_y,
    ]
    .map(key)
  );
  assert_eq!(
    get(
      &app,
      "/document-header?path=owner/workshop/x/p/a",
      Some(&f.owner)
    )
    .await
    .status(),
    StatusCode::NOT_FOUND
  );
  let header: DocumentHeader = msgpack(
    get(
      &app,
      "/document-header?path=owner/workshop/y/p/a",
      Some(&f.owner),
    )
    .await,
  )
  .await;
  assert_eq!(header.entry, a);
  let snapshot: EditSnapshot<Document> =
    msgpack(get(&app, &edit, Some(&f.owner)).await).await;
  assert_eq!(snapshot.entry.parent.as_ref(), Some(&y.key));
  assert_eq!(snapshot.entry.title, saved.entry.title);
  assert_eq!(snapshot.revision, saved.revision);
  assert_eq!(snapshot.body, update.body);

  for entry in [&retained, &hidden] {
    let list: LibraryResult = msgpack(
      post(
        &app,
        "/library/command",
        Some(&f.owner),
        &LibraryCommand::ListDeleted {
          workshop_key: f.workshop.clone(),
        },
      )
      .await,
    )
    .await;
    let _: LibraryResult = msgpack(
      post(
        &app,
        "/library/command",
        Some(&f.owner),
        &LibraryCommand::Restore {
          request_id: entry.key.clone(),
          key: entry.key.clone(),
          revision: list.revision,
        },
      )
      .await,
    )
    .await;
  }
  let restored = f.tree(&app).await;
  assert_order(
    &restored,
    &[
      &x, &old_x, &y, &retained, &p, &a, &hidden, &q, &c, &r,
      &e, &d, &old_y, &z, &old_z, &local,
    ],
  );
  let restored_entry = |key: &str| {
    restored
      .entries
      .iter()
      .find(|entry| entry.key == key)
      .unwrap()
  };
  let back = input(
    &restored,
    &[restored_entry(&p.key), restored_entry(&r.key)],
    Some(&x),
    PagePlacement::Last,
    None,
  );
  let receipt: MovePageReceipt =
    msgpack(f.send(&app, &back).await).await;
  assert!(receipt.suspended_tags.is_empty());
  let tagged: Vec<Entry> = msgpack(
    get(
      &app,
      &format!("/tags/{}/documents", old_x.key),
      Some(&f.owner),
    )
    .await,
  )
  .await;
  assert_eq!(ids(&tagged), [&a.key, &hidden.key]);
}

#[tokio::test]
async fn overlapping_roots_and_invalid_keys_are_rejected_before_any_write()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let mut f = WorkshopFixture::new();
  let book = f.entry(Kind::Book, None, "book");
  let p = f.entry(Kind::Page, Some(&book), "p");
  let a = f.entry(Kind::Page, Some(&p), "a");
  let b = f.entry(Kind::Page, Some(&a), "b");
  let c = f.entry(Kind::Page, Some(&a), "c");
  let d = f.entry(Kind::Page, Some(&p), "d");
  let q = f.entry(Kind::Page, Some(&book), "q");
  let hidden = f.entry(Kind::Page, Some(&book), "hidden");
  let hidden_child =
    f.entry(Kind::Page, Some(&hidden), "hidden-child");
  f.mark(&hidden);
  let tag = f.entry(Kind::Tag, Some(&book), "tag");
  let local = f.entry(Kind::Tag, None, "local");
  let global = member(Kind::Tag, None, None, "global");
  add_entry(&mut f.batch, Namespace::Global, global.clone(), 0);
  let stranger = user("stranger");
  let other = add_workshop(&mut f.batch, &stranger, "other");
  let foreign =
    member(Kind::Book, Some(&other), None, "foreign");
  add_entry(
    &mut f.batch,
    namespace(&stranger),
    foreign.clone(),
    0,
  );
  let other = add_workshop(&mut f.batch, &f.owner, "other");
  let elsewhere =
    member(Kind::Book, Some(&other), None, "elsewhere");
  add_entry(
    &mut f.batch,
    namespace(&f.owner),
    elsewhere.clone(),
    0,
  );
  f.seed(&store).await;
  let app = writer_app(&store, MAX_BYTES);
  let tree = f.tree(&app).await;
  let valid = input(
    &tree,
    &[&d, &a],
    Some(&q),
    PagePlacement::Last,
    None,
  );
  let snapshot = store.scan("").await.unwrap();
  let mut duplicate = valid.clone();
  duplicate.entries[0] = duplicate.entries[1].clone();
  duplicate.entries[0].source_key =
    key(&a).simple().to_string();
  let mut one = valid.clone();
  one.entries.pop();
  let mut stale_parent = valid.clone();
  stale_parent.entries[0].source_parent_key =
    Some(book.key.clone());
  let mut stale_source = valid.clone();
  stale_source.entries[0].source_revision = "old".into();
  let mut stale_destination = valid.clone();
  stale_destination.destination_revision = "old".into();
  let mut invalid_uuid = valid.clone();
  invalid_uuid.entries[0].source_key = "invalid".into();
  let mut wrong_anchor = valid.clone();
  wrong_anchor.placement = PagePlacement::Before;
  wrong_anchor.anchor_key = Some(p.key.clone());
  let mut same_root = valid.clone();
  same_root.destination_parent_key = Some(a.key.clone());
  for (request, status) in [
    (one, StatusCode::BAD_REQUEST),
    (duplicate, StatusCode::BAD_REQUEST),
    (
      input(
        &tree,
        &[&a, &b, &d],
        Some(&q),
        PagePlacement::Last,
        None,
      ),
      StatusCode::BAD_REQUEST,
    ),
    (
      input(
        &tree,
        &[&a, &d],
        Some(&b),
        PagePlacement::Last,
        None,
      ),
      StatusCode::BAD_REQUEST,
    ),
    (
      input(
        &tree,
        &[&a, &d],
        Some(&a),
        PagePlacement::Before,
        Some(&b),
      ),
      StatusCode::BAD_REQUEST,
    ),
    (
      input(
        &tree,
        &[&a, &tag],
        Some(&q),
        PagePlacement::Last,
        None,
      ),
      StatusCode::BAD_REQUEST,
    ),
    (
      input(
        &tree,
        &[&tag, &local],
        Some(&book),
        PagePlacement::Before,
        Some(&tag),
      ),
      StatusCode::BAD_REQUEST,
    ),
    (
      input(
        &tree,
        &[&a, &d],
        Some(&tag),
        PagePlacement::Last,
        None,
      ),
      StatusCode::BAD_REQUEST,
    ),
    (
      input(
        &tree,
        &[&a, &d],
        Some(&foreign),
        PagePlacement::Last,
        None,
      ),
      StatusCode::NOT_FOUND,
    ),
    (
      input(
        &tree,
        &[&a, &d],
        Some(&elsewhere),
        PagePlacement::Last,
        None,
      ),
      StatusCode::NOT_FOUND,
    ),
    (
      input(
        &tree,
        &[&a, &hidden_child],
        Some(&q),
        PagePlacement::Last,
        None,
      ),
      StatusCode::NOT_FOUND,
    ),
    (
      input(
        &tree,
        &[&tag, &global],
        Some(&book),
        PagePlacement::Before,
        Some(&tag),
      ),
      StatusCode::FORBIDDEN,
    ),
    (wrong_anchor, StatusCode::BAD_REQUEST),
    (same_root, StatusCode::BAD_REQUEST),
    (invalid_uuid, StatusCode::NOT_FOUND),
    (stale_parent, StatusCode::CONFLICT),
    (stale_source, StatusCode::CONFLICT),
    (stale_destination, StatusCode::CONFLICT),
  ] {
    let response = f.send(&app, &request).await;
    assert_eq!(response.status(), status);
    assert!(
      to_bytes(response.into_body(), 0)
        .await
        .unwrap()
        .is_empty()
    );
    assert_eq!(store.scan("").await.unwrap(), snapshot);
  }
  for (owner, status) in [
    (None, StatusCode::UNAUTHORIZED),
    (Some(&stranger), StatusCode::NOT_FOUND),
  ] {
    assert_eq!(
      post(&app, &f.endpoint("move-entries"), owner, &valid)
        .await
        .status(),
      status
    );
  }
  assert_eq!(store.scan("").await.unwrap(), snapshot);

  let _: MovePageReceipt =
    msgpack(f.send(&app, &valid).await).await;
  let moved = f.tree(&app).await;
  assert_order(
    &moved,
    &[&book, &p, &q, &a, &b, &c, &d, &tag, &local, &global],
  );
  assert_eq!(
    moved.entries.iter().find(|entry| entry.key == b.key),
    Some(&b)
  );
  assert_eq!(
    moved.entries.iter().find(|entry| entry.key == c.key),
    Some(&c)
  );
}

#[tokio::test]
async fn hidden_and_incoming_branch_id_collisions_are_sorted_and_leave_no_writes()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let mut f = WorkshopFixture::new();
  let x = f.entry(Kind::Book, None, "x");
  let p = f.entry(Kind::Page, Some(&x), "p");
  let hidden = f.entry(Kind::Page, Some(&p), "duplicate");
  f.mark(&hidden);
  f.entry(Kind::Page, Some(&p), "z");
  f.entry(Kind::Page, Some(&p), "z");
  f.entry(Kind::Page, Some(&p), "branch");
  f.entry(Kind::Page, Some(&p), "branch");
  f.entry(Kind::Page, Some(&p), "local-id");
  f.entry(Kind::Page, Some(&p), "destination");
  let y = f.entry(Kind::Book, None, "y");
  let q = f.entry(Kind::Page, Some(&y), "z");
  let z = f.entry(Kind::Book, None, "destination");
  let retained = f.entry(Kind::Page, Some(&z), "duplicate");
  let tag = f.entry(Kind::Tag, Some(&z), "local-id");
  f.mark(&retained);
  f.mark(&tag);
  f.seed(&store).await;
  let app = writer_app(&store, MAX_BYTES);
  let request = input(
    &f.tree(&app).await,
    &[&q, &p],
    Some(&z),
    PagePlacement::Last,
    None,
  );
  let initial = store.scan("").await.unwrap();
  let response = f.send(&app, &request).await;
  assert_eq!(response.status(), StatusCode::CONFLICT);
  assert_eq!(
    response.headers()[header::CONTENT_TYPE],
    "application/msgpack"
  );
  let bytes =
    to_bytes(response.into_body(), 4096).await.unwrap();
  let conflict: MovePageConflict =
    rmp_serde::from_slice(&bytes).unwrap();
  assert_eq!(
    conflict
      .conflicts
      .iter()
      .map(|entry| entry.id.as_str())
      .collect::<Vec<_>>(),
    ["branch", "destination", "duplicate", "local-id", "z"]
  );
  assert_eq!(store.scan("").await.unwrap(), initial);
}

#[tokio::test]
async fn cas_retry_uses_new_ancestor_order_and_preserves_new_child_and_draft()
 {
  let mut f = WorkshopFixture::new();
  let x = f.entry(Kind::Book, None, "x");
  let p = f.entry(Kind::Page, Some(&x), "p");
  let y = f.entry(Kind::Book, None, "y");
  let q = f.entry(Kind::Page, Some(&y), "q");
  let d = f.entry(Kind::Page, Some(&y), "d");
  let z = f.entry(Kind::Book, None, "z");
  let gate =
    CommitGate::new(namespace(&f.owner).page_parent(key(&p)));
  let store: SharedStore = gate.clone();
  f.seed(&store).await;
  let app = writer_app(&store, MAX_BYTES);
  let request = input(
    &f.tree(&app).await,
    &[&q, &p],
    Some(&z),
    PagePlacement::Last,
    None,
  );
  let edit = format!("/documents/{}/edit", q.key);
  let (moved, (saved, child, destination_child)) =
    tokio::join!(f.send(&app, &request), async {
      wait_for_commit(&gate).await;
      assert_eq!(
        post(
          &app,
          &f.endpoint("reorder"),
          Some(&f.owner),
          &ReorderEntries {
            source_key: y.key.clone(),
            anchor_key: x.key.clone(),
            placement: Placement::Before,
            base_revision: "0".into(),
          }
        )
        .await
        .status(),
        StatusCode::NO_CONTENT
      );
      let saved: SaveReceipt = msgpack(
        post(
          &app,
          &edit,
          Some(&f.owner),
          &UpdateDocument {
            request_id: "draft".into(),
            base_revision: "0".into(),
            title: Some("Concurrent draft".into()),
            body: Some(sample_body("Concurrent text")),
            short_summary: None,
            overview_markdown: None,
            links: None,
            tag_changes: Default::default(),
          },
        )
        .await,
      )
      .await;
      let child =
        create_page(&app, &f.owner, &p, "new-child").await;
      let destination_child =
        create_page(&app, &f.owner, &z, "destination-child")
          .await;
      gate.resume.notify_one();
      (saved, child, destination_child)
    });
  let _: MovePageReceipt = msgpack(moved).await;
  assert_order(
    &f.tree(&app).await,
    &[
      &y,
      &d,
      &x,
      &z,
      &destination_child.entry,
      &q,
      &p,
      &child.entry,
    ],
  );
  let snapshot: EditSnapshot<Document> =
    msgpack(get(&app, &edit, Some(&f.owner)).await).await;
  assert_eq!(snapshot.entry.parent.as_ref(), Some(&z.key));
  assert_eq!(snapshot.entry.title, saved.entry.title);
  assert_eq!(snapshot.revision, saved.revision);
}

async fn wait_for_commit(gate: &CommitGate) {
  tokio::time::timeout(
    std::time::Duration::from_secs(5),
    gate.reached.notified(),
  )
  .await
  .expect("move did not reach the first CAS");
}

async fn create_page(
  app: &Router,
  owner: &User,
  parent: &Entry,
  id: &str,
) -> SaveReceipt {
  msgpack(
    post(
      app,
      "/pages",
      Some(owner),
      &CreatePage {
        request_id: id.into(),
        parent_key: parent.key.clone(),
        title: id.into(),
        id: Some(id.into()),
        body: sample_body(id),
        short_summary: None,
        overview_markdown: None,
      },
    )
    .await,
  )
  .await
}

#[tokio::test]
async fn cas_retry_rejects_new_branch_conflicts_and_a_competing_source_reorder()
 {
  for reorder_source in [false, true] {
    let mut f = WorkshopFixture::new();
    let x = f.entry(Kind::Book, None, "x");
    let p = f.entry(Kind::Page, Some(&x), "p");
    let peer = f.entry(Kind::Page, Some(&x), "peer");
    let y = f.entry(Kind::Book, None, "y");
    let q = f.entry(Kind::Page, Some(&y), "collision");
    let z = f.entry(Kind::Book, None, "z");
    let gate =
      CommitGate::new(namespace(&f.owner).page_parent(key(&p)));
    let store: SharedStore = gate.clone();
    f.seed(&store).await;
    let app = writer_app(&store, MAX_BYTES);
    let request = input(
      &f.tree(&app).await,
      &[&q, &p],
      Some(&z),
      PagePlacement::Last,
      None,
    );
    let (moved, competing_state) =
      tokio::join!(f.send(&app, &request), async {
        wait_for_commit(&gate).await;
        if reorder_source {
          assert_eq!(
            post(
              &app,
              &f.endpoint("reorder"),
              Some(&f.owner),
              &ReorderEntries {
                source_key: peer.key.clone(),
                anchor_key: p.key.clone(),
                placement: Placement::Before,
                base_revision: "0".into(),
              }
            )
            .await
            .status(),
            StatusCode::NO_CONTENT
          );
        } else {
          // The new child in P now conflicts with the other incoming branch.
          create_page(&app, &f.owner, &p, "collision").await;
        }
        let last = store.scan("").await.unwrap();
        gate.resume.notify_one();
        last
      });
    if reorder_source {
      assert_empty_conflict(moved).await;
    } else {
      assert_eq!(moved.status(), StatusCode::CONFLICT);
      assert_eq!(
        moved.headers()[header::CONTENT_TYPE],
        "application/msgpack"
      );
      let body =
        to_bytes(moved.into_body(), 4096).await.unwrap();
      assert_eq!(
        rmp_serde::from_slice::<serde_json::Value>(&body)
          .unwrap(),
        json!({"conflicts": [{"id": "collision"}]})
      );
    }
    assert_eq!(store.scan("").await.unwrap(), competing_state);
  }
}

#[tokio::test]
async fn body_limit_is_configured_independently_of_the_single_move_limit()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let mut f = WorkshopFixture::new();
  let [a, b, c] =
    ["a", "b", "c"].map(|id| f.entry(Kind::Book, None, id));
  f.seed(&store).await;
  let app = Router::new().nest(
    "/api/v1",
    router(store.clone(), MAX_BYTES).merge(editor_router(
      store.clone(),
      MAX_BYTES,
      8192,
      DocumentHooks::standard(),
    )),
  );
  let mut request = input(
    &f.tree(&app).await,
    &[&a, &b],
    None,
    PagePlacement::After,
    Some(&c),
  );
  request.destination_revision = "v".repeat(4500);
  let bytes = encode(&request).unwrap();
  assert!(bytes.len() > 4096);
  assert_empty_conflict(f.send(&app, &request).await).await;
  let snapshot = store.scan("").await.unwrap();
  for (media, body, expected) in [
    (
      "application/json",
      bytes.clone(),
      StatusCode::UNSUPPORTED_MEDIA_TYPE,
    ),
    (
      "application/msgpack",
      [bytes, vec![0xc0]].concat(),
      StatusCode::BAD_REQUEST,
    ),
    (
      "application/msgpack",
      vec![0; 8193],
      StatusCode::PAYLOAD_TOO_LARGE,
    ),
  ] {
    let mut req = Request::post(format!(
      "/api/v1{}",
      f.endpoint("move-entries")
    ))
    .header(header::CONTENT_TYPE, media)
    .body(Body::from(body))
    .unwrap();
    req.extensions_mut().insert(f.owner.clone());
    assert_eq!(
      app.clone().oneshot(req).await.unwrap().status(),
      expected
    );
  }
  assert_eq!(store.scan("").await.unwrap(), snapshot);
}

#[tokio::test]
async fn opposed_moves_cannot_create_a_cycle_after_cas_retry() {
  let mut f = WorkshopFixture::new();
  let x = f.entry(Kind::Book, None, "x");
  let p = f.entry(Kind::Page, Some(&x), "p");
  let p2 = f.entry(Kind::Page, Some(&x), "p2");
  let y = f.entry(Kind::Book, None, "y");
  let q = f.entry(Kind::Page, Some(&y), "q");
  let q2 = f.entry(Kind::Page, Some(&y), "q2");
  let gate =
    CommitGate::new(namespace(&f.owner).page_parent(key(&p)));
  let store: SharedStore = gate.clone();
  f.seed(&store).await;
  let app = writer_app(&store, MAX_BYTES);
  let initial = f.tree(&app).await;
  let forward = input(
    &initial,
    &[&p, &p2],
    Some(&q),
    PagePlacement::Last,
    None,
  );
  let reverse = input(
    &initial,
    &[&q, &q2],
    Some(&p),
    PagePlacement::Last,
    None,
  );
  let (rejected, after_reverse) =
    tokio::join!(f.send(&app, &forward), async {
      wait_for_commit(&gate).await;
      let _: MovePageReceipt =
        msgpack(f.send(&app, &reverse).await).await;
      let records = store.scan("").await.unwrap();
      gate.resume.notify_one();
      records
    });
  assert_eq!(rejected.status(), StatusCode::BAD_REQUEST);
  assert_eq!(store.scan("").await.unwrap(), after_reverse);
  assert_order(
    &f.tree(&app).await,
    &[&x, &p, &q, &q2, &p2, &y],
  );
}
