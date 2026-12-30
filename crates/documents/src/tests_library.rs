use super::{
  editor::{header, post, sample_body, writer_app},
  order::{ids, member, tree},
  *,
};
use serde_json::Value;
use sousarc_model::{
  CreatePage, EditSnapshot, LibraryResult, SaveReceipt,
};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};

const COMMAND: &str = "/library/command";

async fn run(
  app: &Router,
  user: &User,
  input: Value,
) -> LibraryResult {
  let response = post(app, COMMAND, Some(user), &input).await;
  assert_eq!(response.status(), StatusCode::OK);
  msgpack(response).await
}

fn target(
  mode: &str,
  source: &Entry,
  ws: &str,
  row: Option<&Entry>,
) -> Value {
  json!({"mode":mode,"source_key":source.key,"workshop_key":ws,"target_key":row.map(|e| &e.key)})
}

async fn paste(
  app: &Router,
  owner: &User,
  target: Value,
) -> LibraryResult {
  let check = run(
    app,
    owner,
    json!({"action":"check_paste","target":target}),
  )
  .await;
  run(app,owner,json!({"action":"paste","request_id":Uuid::now_v7(),"revision":check.revision,"target":target})).await
}

async fn deletion(
  app: &Router,
  owner: &User,
  key: &str,
) -> Value {
  let check =
    run(app, owner, json!({"action":"check_delete","key":key}))
      .await;
  json!({"action":"delete","key":key,"revision":check.revision,"request_id":Uuid::now_v7()})
}

async fn deleted(
  app: &Router,
  owner: &User,
  ws: &str,
) -> LibraryResult {
  run(
    app,
    owner,
    json!({"action":"list_deleted","workshop_key":ws}),
  )
  .await
}

fn restore(key: &str, list: &LibraryResult) -> Value {
  json!({"action":"restore","key":key,"revision":list.revision,"request_id":Uuid::now_v7()})
}

fn create_book(ws: &str, id: Option<&str>) -> Value {
  json!({"action":"create_book","workshop_key":ws,"title":"New Book","id":id,"request_id":Uuid::now_v7()})
}

fn create_tag(
  ws: &str,
  book: Option<&Entry>,
  id: Option<&str>,
) -> Value {
  json!({"action":"create_tag","workshop_key":ws,"book_key":book.map(|e| &e.key),"title":"Local Tag","id":id,"request_id":Uuid::now_v7()})
}

fn create_ws(id: &str) -> Value {
  json!({"action":"create_workshop","title":"WorkShop","id":id,"request_id":Uuid::now_v7()})
}

async fn status(
  app: &Router,
  user: &User,
  input: &Value,
) -> StatusCode {
  post(app, COMMAND, Some(user), input).await.status()
}

#[tokio::test]
async fn create_checks_namespaces_receipts_and_clicked_targets()
{
  let store: SharedStore = Arc::new(Memory::default());
  let app = writer_app(&store, MAX_BYTES);
  let owner = user("owner");
  let other = user("other");
  let input = create_ws("shared");
  assert_eq!(
    post(&app, COMMAND, None, &input).await.status(),
    StatusCode::UNAUTHORIZED
  );
  let (a, b) = tokio::join!(
    run(&app, &owner, input.clone()),
    run(&app, &owner, input.clone())
  );
  assert_eq!(a.workshop, b.workshop);
  assert_eq!(a.revision, b.revision);
  assert_eq!(a.count, 1);
  let ws = a.workshop.unwrap().key;
  let foreign_ws = run(&app, &other, input.clone())
    .await
    .workshop
    .unwrap()
    .key;
  assert_eq!(
    status(&app, &owner, &create_ws("shared")).await,
    StatusCode::CONFLICT
  );
  let mut changed = input.clone();
  changed["id"] = json!("other");
  assert_eq!(
    status(&app, &owner, &changed).await,
    StatusCode::CONFLICT
  );
  for id in ["", "ab", "invalid/id"] {
    assert_eq!(
      status(&app, &owner, &create_ws(id)).await,
      StatusCode::BAD_REQUEST
    );
  }

  let other_ws = run(&app, &owner, create_ws("second"))
    .await
    .workshop
    .unwrap()
    .key;
  let book =
    run(&app, &owner, create_book(&ws, Some("book-name")))
      .await
      .entry
      .unwrap();
  let none = run(&app, &owner, create_book(&ws, None))
    .await
    .entry
    .unwrap();
  assert_eq!(none.id, None);
  let local =
    run(&app, &owner, create_tag(&ws, None, Some("work-tag")))
      .await
      .entry
      .unwrap();
  assert_eq!(local.scope, Some(Scope::Workshop));
  let tag = run(
    &app,
    &owner,
    create_tag(&ws, Some(&book), Some("work-tag")),
  )
  .await
  .entry
  .unwrap();
  assert_eq!(tag.scope, Some(Scope::Book));
  let foreign_book =
    run(&app, &other, create_book(&foreign_ws, None))
      .await
      .entry
      .unwrap();
  let foreign_target = target("copy", &foreign_book, &ws, None);

  let mut batch = Batch::default();
  let global = member(Kind::Tag, None, None, "global");
  add_entry(&mut batch, Namespace::Global, global.clone(), 0);
  assert!(store.commit(batch).await.unwrap());
  let page: SaveReceipt = msgpack(
    post(
      &app,
      "/pages",
      Some(&owner),
      &CreatePage {
        short_summary: None,
        overview_markdown: None,
        id: Some("page-name".into()),
        title: "Page".into(),
        parent_key: book.key.clone(),
        body: sample_body("body"),
        request_id: "child".into(),
      },
    )
    .await,
  )
  .await;

  let before = store.scan("").await.unwrap();
  for (input, code) in [
    (create_book(&ws, Some("work-tag")), StatusCode::CONFLICT),
    (
      create_tag(&ws, None, Some("book-name")),
      StatusCode::CONFLICT,
    ),
    (
      create_tag(&ws, Some(&book), Some("book-name")),
      StatusCode::CONFLICT,
    ),
    (
      create_tag(&ws, Some(&book), Some("page-name")),
      StatusCode::CONFLICT,
    ),
    (
      create_tag(&other_ws, Some(&book), None),
      StatusCode::NOT_FOUND,
    ),
    (
      create_tag(&ws, Some(&page.entry), None),
      StatusCode::BAD_REQUEST,
    ),
    (create_book(&foreign_ws, None), StatusCode::NOT_FOUND),
    (
      json!({"action":"check_delete","key":global.key}),
      StatusCode::FORBIDDEN,
    ),
    (
      json!({"action":"list_deleted","workshop_key":foreign_ws}),
      StatusCode::NOT_FOUND,
    ),
  ] {
    assert_eq!(status(&app, &owner, &input).await, code);
  }
  for invalid in [
    foreign_target,
    target("cut", &global, &ws, None),
    target("copy", &book, &ws, Some(&local)),
    target("copy", &page.entry, &ws, None),
    target("cut", &page.entry, &ws, Some(&page.entry)),
    target("copy", &local, &ws, Some(&book)),
    target("cut", &tag, &ws, Some(&local)),
    target("copy", &page.entry, &ws, Some(&tag)),
    target("copy", &page.entry, &other_ws, Some(&book)),
    target("copy", &global, &ws, Some(&foreign_book)),
  ] {
    assert!(
      status(
        &app,
        &owner,
        &json!({"action":"check_paste","target":invalid})
      )
      .await
      .is_client_error()
    );
  }
  assert_eq!(before, store.scan("").await.unwrap());
  for row in [
    None,
    Some(&global),
    Some(&local),
    Some(&book),
    Some(&tag),
    Some(&page.entry),
  ] {
    let copy =
      paste(&app, &owner, target("copy", &global, &ws, row))
        .await
        .entry
        .unwrap();
    let in_book = row.is_some_and(|r| {
      r == &book || r == &tag || r == &page.entry
    });
    assert_ne!(copy.key, global.key);
    assert_eq!(copy.parent, in_book.then(|| book.key.clone()));
    assert_eq!(
      copy.scope,
      Some(if in_book {
        Scope::Book
      } else {
        Scope::Workshop
      })
    );
  }
}

#[tokio::test]
async fn separate_deletion_marks_hide_every_legacy_route_and_survive_reopen()
 {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join("library");
  let store = sousarc_fjall::open(&path).unwrap();
  let owner = user("owner");
  seed_sprites(&store, &owner, MAX_BYTES).await.unwrap();
  let app = writer_app(&store, MAX_BYTES);
  let ws = &workshops(&app, &owner).await[0].key;
  let initial = tree(&app, &owner, ws).await;
  let root = &initial.entries[0];
  let tag = &initial.entries[7];
  let money = &initial.entries[6];
  let parent = &initial.entries[3];
  let request = CreatePage {
    short_summary: None,
    overview_markdown: None,
    parent_key: parent.key.clone(),
    id: Some("memo".into()),
    title: "memo".into(),
    body: sample_body("private text"),
    request_id: "legacy-create".into(),
  };
  let child: SaveReceipt =
    msgpack(post(&app, "/pages", Some(&owner), &request).await)
      .await;
  let stale = deletion(&app, &owner, &root.key).await;
  let cut_child =
    deletion(&app, &owner, &child.entry.key).await;
  run(&app, &owner, cut_child).await;
  assert_eq!(
    status(&app, &owner, &stale).await,
    StatusCode::CONFLICT
  );
  assert_eq!(
    post(&app, "/pages", Some(&owner), &request)
      .await
      .status(),
    StatusCode::NOT_FOUND
  );
  let conflicting = CreatePage {
    request_id: "new-request".into(),
    ..request.clone()
  };
  assert_eq!(
    post(&app, "/pages", Some(&owner), &conflicting)
      .await
      .status(),
    StatusCode::CONFLICT
  );
  let cut_root = deletion(&app, &owner, &root.key).await;
  let (a, b) = tokio::join!(
    run(&app, &owner, cut_root.clone()),
    run(&app, &owner, cut_root.clone())
  );
  assert_eq!(a.count, 8);
  assert_eq!(a.revision, b.revision);
  assert!(tree(&app, &owner, ws).await.entries.is_empty());
  reindex(&store, &owner, MAX_BYTES).await.unwrap();
  assert!(
    search(&app, &owner, "交換札", None).await.is_empty()
  );
  assert!(
    search(&app, &owner, "sprites", Some(ws))
      .await
      .is_empty()
  );
  for path in [
    format!("/documents/{}",money.key),format!("/documents/{}/edit",money.key),
    format!("/document-header?key={}",money.key),format!("/tags/{}/documents",tag.key),
    "/document-header?path=owner/sousarc/sprites-ideas/sprites-culture/sprites-money".into(),
  ] { assert_eq!(get(&app,&path,Some(&owner)).await.status(),StatusCode::NOT_FOUND); }
  assert_eq!(post(&app,&format!("/documents/{}/edit",money.key),Some(&owner),&json!({"title":"not saved","base_revision":"0","request_id":"hidden"})).await.status(),StatusCode::NOT_FOUND);
  assert_eq!(
    post(&app, "/pages", Some(&owner), &conflicting)
      .await
      .status(),
    StatusCode::NOT_FOUND
  );
  assert_eq!(post(&app,&format!("/workshops/{ws}/tree/reorder"),Some(&owner),&json!({"source_key":root.key,"anchor_key":tag.key,"placement":"after","base_revision":"0"})).await.status(),StatusCode::NOT_FOUND);
  assert_eq!(post(&app,&format!("/workshops/{ws}/tree/move-page"),Some(&owner),&json!({"source_key":money.key,"source_parent_key":parent.key,"destination_parent_key":root.key,"placement":"last","anchor_key":null,"source_revision":"0","destination_revision":"0"})).await.status(),StatusCode::NOT_FOUND);
  assert_eq!(
    status(&app, &owner, &create_book(ws, root.id.as_deref()))
      .await,
    StatusCode::CONFLICT
  );
  assert_eq!(
    status(&app, &owner, &create_tag(ws, Some(root), None))
      .await,
    StatusCode::NOT_FOUND
  );
  let list = deleted(&app, &owner, ws).await;
  assert_eq!(
    list
      .deleted
      .iter()
      .map(|m| (&m.entry.key, m.count))
      .collect::<Vec<_>>(),
    [(&root.key, 8), (&child.entry.key, 1)]
  );
  assert_eq!(
    status(&app, &owner, &restore(&child.entry.key, &list))
      .await,
    StatusCode::CONFLICT
  );
  drop(app);
  drop(store);
  let store = sousarc_fjall::open(&path).unwrap();
  let app = writer_app(&store, MAX_BYTES);
  assert_eq!(
    run(&app, &owner, cut_root).await.revision,
    a.revision
  );
  let list = deleted(&app, &owner, ws).await;
  let input = restore(&root.key, &list);
  let restored = run(&app, &owner, input.clone()).await;
  assert_eq!(restored.count, 8);
  assert_eq!(
    run(&app, &owner, input).await.revision,
    restored.revision
  );
  assert_eq!(
    tree(&app, &owner, ws).await.entries,
    initial.entries
  );
  assert_eq!(
    search(&app, &owner, "交換札", Some(ws)).await[0].entry,
    *money
  );
  assert_eq!(
    header(&app, &owner, &root.key).await.tags,
    std::slice::from_ref(tag)
  );
  let list = deleted(&app, &owner, ws).await;
  assert_eq!(list.deleted.len(), 1);
  assert_eq!(list.deleted[0].entry, child.entry);
  run(&app, &owner, restore(&child.entry.key, &list)).await;
  assert_eq!(
    header(&app, &owner, &child.entry.key).await.entry,
    child.entry
  );
  assert_eq!(
    search(&app, &owner, "private text", None).await[0].entry,
    child.entry
  );
}

#[tokio::test]
async fn book_copy_and_cut_on_fjall() {
  let files = tempfile::tempdir().unwrap();
  let path = files.path().join("library");
  verify_transfers(|| async {
    sousarc_fjall::open(&path).unwrap()
  })
  .await;
}

#[tokio::test]
#[ignore = "requires a dedicated SOUSARC_TEST_POSTGRES_URL schema"]
async fn book_copy_and_cut_on_postgres() {
  let url = std::env::var("SOUSARC_TEST_POSTGRES_URL").unwrap();
  verify_transfers(|| async {
    sousarc_postgres::open(&url).await.unwrap()
  })
  .await;
}

async fn verify_transfers<F: Future<Output = SharedStore>>(
  open: impl Fn() -> F,
) {
  let store = open().await;
  let owner = user("creator");
  let ns = namespace(&owner);
  crate::seed_sprites_with_fresh_keys(
    &store, &owner, MAX_BYTES, true,
  )
  .await
  .unwrap();
  let app = writer_app(&store, MAX_BYTES);
  let first = &workshops(&app, &owner).await[0].key;
  let initial = tree(&app, &owner, first).await;
  let book = &initial.entries[0];
  let life = &initial.entries[1];
  let culture = &initial.entries[3];
  let money = &initial.entries[6];
  let tag = &initial.entries[7];
  let second = run(&app, &owner, create_ws("second"))
    .await
    .workshop
    .unwrap()
    .key;
  let peer =
    run(&app, &owner, create_book(&second, Some("peer")))
      .await
      .entry
      .unwrap();
  let workshop_tag = run(
    &app,
    &owner,
    create_tag(first, None, Some("work-tag")),
  )
  .await
  .entry
  .unwrap();
  let global = member(Kind::Tag, None, None, "shared");
  let key = |entry: &Entry| parse_key(&entry.key).unwrap();
  let mut batch = Batch::default();
  add_entry(&mut batch, Namespace::Global, global.clone(), 0);
  for (tag, doc) in [
    (&global, book),
    (&workshop_tag, book),
    (tag, money),
    (&global, money),
    (&workshop_tag, money),
  ] {
    put(&mut batch, ns.assignment(key(tag), key(doc)), vec![]);
  }
  assert!(store.commit(batch).await.unwrap());
  let original_row =
    store.get(&ns.entry(key(book))).await.unwrap();
  let original_body =
    store.get(&ns.body(key(book))).await.unwrap();
  let money_path = format!("/documents/{}/edit", money.key);
  let edit_path = format!("/documents/{}/edit", book.key);
  let original_money: EditSnapshot<Document> =
    msgpack(get(&app, &money_path, Some(&owner)).await).await;
  let anchor = serde_json::to_value(&original_money.body)
    .unwrap()["doc-root"]["anchor"]
    .as_str()
    .unwrap()
    .to_owned();
  let export = Uuid::now_v7();
  let linked = from_mock(&book.key, &serde_json::to_vec(&json!({"schema_version":11,"doc-root":{"type":"section","heading":{"level":1,"title":"saved heading"},"children":[
    {"type":"paragraph","children":[
      {"type":"link","href":format!("sarcdoc:{}#{anchor}",money.key),"children":[{"type":"text","text":"internal"}]},
      {"type":"link","href":format!("sarcdoc:{}",peer.key),"children":[{"type":"text","text":"outside"}]}
    ]},
    {"type":"block_reference","ref":{"kind":"import","document":money.key,"export_id":export}},
    {"type":"block_reference","ref":{"kind":"snippet","document":peer.key}},
    {"type":"block_reference","ref":{"kind":"index","document":book.key}}
  ]}})).unwrap()).unwrap();
  let overview = |key: &str| {
    format!(
      "[internal](sarcdoc:{key}#{anchor}) [outside](sarcdoc:{})",
      peer.key
    )
  };
  let saved:SaveReceipt = msgpack(post(&app,&edit_path,Some(&owner),&json!({"base_revision":"0","request_id":"saved","title":"Edited Book","short_summary":"saved summary","overview_markdown":overview(&money.key),"body":linked})).await).await;
  let _:sousarc_model::MovePageReceipt = msgpack(post(&app,&format!("/workshops/{first}/tree/move-page"),Some(&owner),&json!({
    "source_key":money.key,"source_parent_key":culture.key,"destination_parent_key":book.key,"placement":"before","anchor_key":life.key,"source_revision":"0","destination_revision":"0"
  })).await).await;
  let ordered = tree(&app, &owner, first).await;
  assert_eq!(ordered.entries[1].key, money.key);
  let input = target("copy", book, first, None);
  let check = run(
    &app,
    &owner,
    json!({"action":"check_paste","target":input}),
  )
  .await;
  let request = json!({"action":"paste","target":input,"revision":check.revision,"request_id":"copy"});
  let (x, y) = tokio::join!(
    run(&app, &owner, request.clone()),
    run(&app, &owner, request.clone())
  );
  assert_eq!(x.revision, y.revision);
  let copied = x.entry.unwrap();
  assert_eq!(copied, y.entry.unwrap());
  assert_eq!(x.count, 8);
  assert_eq!(copied.title, saved.entry.title);
  assert_eq!(copied.id.as_deref(), Some("sprites-ideas-2"));
  let copy_tree = tree(&app, &owner, first).await;
  let copies = &copy_tree.entries[8..16];
  assert_eq!(copies[0], copied);
  assert_eq!(
    copies.iter().skip(1).map(|e| &e.id).collect::<Vec<_>>(),
    ordered.entries[1..8]
      .iter()
      .map(|e| &e.id)
      .collect::<Vec<_>>()
  );
  assert_eq!(copies[1].parent.as_ref(), Some(&copied.key));
  let copy_tag = &copies[7];
  let copy_money = &copies[1];
  for (old, new) in ordered.entries[..8].iter().zip(copies) {
    assert_ne!(old.key, new.key);
  }
  for copy in [&copied, copy_money] {
    let tags = header(&app, &owner, &copy.key).await.tags;
    assert_eq!(tags.len(), 3);
    for t in [copy_tag, &global, &workshop_tag] {
      assert!(tags.contains(t));
    }
  }
  let copy_snapshot: EditSnapshot<Document> = msgpack(
    get(
      &app,
      &format!("/documents/{}/edit", copied.key),
      Some(&owner),
    )
    .await,
  )
  .await;
  let mut expected = serde_json::to_value(&linked).unwrap();
  assert_eq!(
    copy_snapshot.short_summary.as_deref(),
    Some("saved summary")
  );
  assert_eq!(
    copy_snapshot.overview_markdown,
    Some(overview(&copy_money.key))
  );
  expected["doc-root"]["children"][0]["children"][0]["href"] =
    json!(format!("sarcdoc:{}#{anchor}", copy_money.key));
  expected["doc-root"]["children"][1]["ref"]["document"] =
    json!(copy_money.key);
  expected["doc-root"]["children"][3]["ref"]["document"] =
    json!(copied.key);
  assert_eq!(
    serde_json::to_value(copy_snapshot.body).unwrap(),
    expected
  );
  let copy_child: EditSnapshot<Document> = msgpack(
    get(
      &app,
      &format!("/documents/{}/edit", copy_money.key),
      Some(&owner),
    )
    .await,
  )
  .await;
  assert_eq!(copy_child.body, original_money.body);
  assert_eq!(
    search(&app, &owner, "saved heading", Some(first))
      .await
      .len(),
    2
  );
  let cross_copy = paste(
    &app,
    &owner,
    target("copy", money, &second, Some(&peer)),
  )
  .await
  .entry
  .unwrap();
  assert_eq!(
    header(&app, &owner, &cross_copy.key).await.tags,
    std::slice::from_ref(&global)
  );

  // A restored child must keep both its destination and ID even when
  // the containing Book was cut while the child was independently hidden.
  let mark = deletion(&app, &owner, &money.key).await;
  run(&app, &owner, mark).await;
  let moved =
    paste(&app, &owner, target("cut", book, &second, None))
      .await;
  assert_eq!(moved.count, 8);
  assert_eq!(moved.entry.unwrap().key, book.key);
  assert_eq!(
    header(&app, &owner, &book.key).await.overview_markdown,
    Some(overview(&money.key))
  );
  let moved_tree = tree(&app, &owner, &second).await;
  assert!(moved_tree.entries.iter().any(|e| e.key == tag.key
    && e.parent.as_ref() == Some(&book.key)));
  assert!(
    !moved_tree.entries.iter().any(|e| e.key == money.key)
  );
  assert!(
    deleted(&app, &owner, first).await.deleted.is_empty()
  );
  let list = deleted(&app, &owner, &second).await;
  assert_eq!(list.deleted[0].entry.key, money.key);
  assert_eq!(
    list.deleted[0].entry.workshop.as_ref(),
    Some(&second)
  );
  assert_eq!(
    list.deleted[0].entry.parent.as_ref(),
    Some(&book.key)
  );
  run(&app, &owner, restore(&money.key, &list)).await;
  assert_eq!(
    header(&app, &owner, &money.key).await.tags.len(),
    2
  );
  assert_eq!(
    status(
      &app,
      &owner,
      &create_tag(&second, Some(book), money.id.as_deref())
    )
    .await,
    StatusCode::CONFLICT
  );
  assert_eq!(
    search(&app, &owner, "saved heading", Some(&second)).await
      [0]
      .entry
      .key,
    book.key
  );
  assert_eq!(
    search(&app, &owner, "saved heading", Some(first)).await[0]
      .entry
      .key,
    copied.key
  );
  let collision =
    run(&app, &owner, create_book(first, book.id.as_deref()))
      .await
      .entry
      .unwrap();
  let input = target("cut", book, first, None);
  let before = store.scan("").await.unwrap();
  assert_eq!(
    status(
      &app,
      &owner,
      &json!({"action":"check_paste","target":input})
    )
    .await,
    StatusCode::CONFLICT
  );
  let revision = deleted(&app, &owner, &second).await.revision;
  assert_eq!(status(&app,&owner,&json!({"action":"paste","target":input,"revision":revision,"request_id":"no-collision"})).await,StatusCode::CONFLICT);
  assert_eq!(store.scan("").await.unwrap(), before);
  let third = run(&app, &owner, create_ws("third"))
    .await
    .workshop
    .unwrap()
    .key;
  paste(&app, &owner, target("cut", &collision, &third, None))
    .await;
  paste(&app, &owner, target("cut", book, first, None)).await;
  let tags = header(&app, &owner, &money.key).await.tags;
  assert_eq!(tags.len(), 3);
  assert!(tags.contains(&workshop_tag));
  paste(&app, &owner, target("cut", book, &second, None)).await;
  drop(app);
  drop(store);
  let store = open().await;
  let app = writer_app(&store, MAX_BYTES);
  let moved_header = header(&app, &owner, &money.key).await;
  assert_eq!(
    moved_header.entry.parent.as_ref(),
    Some(&book.key)
  );
  assert_eq!(
    moved_header.entry.workshop.as_ref(),
    Some(&second)
  );
  assert_eq!(
    store.get(&ns.entry(key(book))).await.unwrap(),
    original_row
  );
  assert_eq!(
    store.get(&ns.body(key(book))).await.unwrap(),
    original_body
  );
  assert_eq!(
    run(&app, &owner, request).await.entry.unwrap(),
    copied
  );
  let sorted = tree(&app, &owner, &second).await;
  let root = sorted
    .entries
    .iter()
    .position(|e| e.key == book.key)
    .unwrap();
  assert_eq!(
    ids(&sorted.entries[root + 1..root + 8]),
    ids(&ordered.entries[1..8])
  );
}

#[tokio::test]
async fn confirmed_delete_racing_a_legacy_create_cannot_hide_the_new_subtree()
 {
  let owner = user("owner");
  let gate = CommitGate::new(
    namespace(&owner).deletion(parse_key(BOOK).unwrap()),
  );
  let store: SharedStore = gate.clone();
  seed_sprites(&store, &owner, MAX_BYTES).await.unwrap();
  let app = writer_app(&store, MAX_BYTES);
  let input = deletion(&app, &owner, BOOK).await;
  let request = CreatePage {
    short_summary: None,
    overview_markdown: None,
    parent_key: BOOK.into(),
    request_id: "page-create".into(),
    id: None,
    title: "New leaf".into(),
    body: sample_body("New leaf"),
  };
  let (response, created) = tokio::join!(
    post(&app, COMMAND, Some(&owner), &input),
    async {
      gate.reached.notified().await;
      let created: SaveReceipt = msgpack(
        post(&app, "/pages", Some(&owner), &request).await,
      )
      .await;
      gate.resume.notify_one();
      created
    }
  );
  assert_eq!(response.status(), StatusCode::CONFLICT);
  assert_eq!(
    header(&app, &owner, &created.entry.key).await.entry,
    created.entry
  );
  let check = run(
    &app,
    &owner,
    json!({"action":"check_delete","key":BOOK}),
  )
  .await;
  assert_eq!(check.count, 9);
  assert!(
    deleted(
      &app,
      &owner,
      &workshops(&app, &owner).await[0].key
    )
    .await
    .deleted
    .is_empty()
  );
}

#[tokio::test]
async fn page_cut_checks_hidden_descendant_ids_and_preserves_suspended_assignments()
 {
  let owner = user("owner");
  let store: SharedStore = Arc::new(Memory::default());
  seed_sprites(&store, &owner, MAX_BYTES).await.unwrap();
  let app = writer_app(&store, MAX_BYTES);
  let first = &workshops(&app, &owner).await[0].key;
  let original = tree(&app, &owner, first).await;
  let root = &original.entries[3];
  let nested = &original.entries[6];
  let book_tag = &original.entries[7];
  let second = run(&app, &owner, create_ws("next"))
    .await
    .workshop
    .unwrap()
    .key;
  let dest = run(&app, &owner, create_book(&second, None))
    .await
    .entry
    .unwrap();
  let workshop_tag =
    run(&app, &owner, create_tag(first, None, None))
      .await
      .entry
      .unwrap();
  let colliding = run(
    &app,
    &owner,
    create_tag(&second, Some(&dest), nested.id.as_deref()),
  )
  .await
  .entry
  .unwrap();
  let global = member(Kind::Tag, None, None, "shared");
  let mut batch = Batch::default();
  add_entry(&mut batch, Namespace::Global, global.clone(), 0);
  for tag in [book_tag, &workshop_tag, &global] {
    put(
      &mut batch,
      namespace(&owner).assignment(
        parse_key(&tag.key).unwrap(),
        parse_key(&root.key).unwrap(),
      ),
      vec![],
    );
  }
  assert!(store.commit(batch).await.unwrap());

  let cyclic = target("cut", root, first, Some(nested));
  assert_eq!(
    status(
      &app,
      &owner,
      &json!({"action":"check_paste","target":cyclic})
    )
    .await,
    StatusCode::BAD_REQUEST
  );
  for entry in [nested, &colliding] {
    let mark = deletion(&app, &owner, &entry.key).await;
    run(&app, &owner, mark).await;
  }
  let move_target = target("cut", root, &second, Some(&dest));
  assert_eq!(
    status(
      &app,
      &owner,
      &json!({"action":"check_paste","target":move_target})
    )
    .await,
    StatusCode::CONFLICT
  );
  let list = deleted(&app, &owner, &second).await;
  run(&app, &owner, restore(&colliding.key, &list)).await;
  let extra = run(&app, &owner, create_book(&second, None))
    .await
    .entry
    .unwrap();
  paste(
    &app,
    &owner,
    target("cut", &colliding, &second, Some(&extra)),
  )
  .await;
  let moved = paste(&app, &owner, move_target).await;
  assert_eq!(moved.entry.as_ref().unwrap().key, root.key);
  assert_eq!(moved.count, 4);
  assert_eq!(
    moved.entry.unwrap().parent.as_ref(),
    Some(&dest.key)
  );
  assert_eq!(
    header(&app, &owner, &root.key).await.tags,
    std::slice::from_ref(&global)
  );
  assert!(
    !tree(&app, &owner, first)
      .await
      .entries
      .iter()
      .any(|e| e.key == root.key)
  );
  assert_eq!(
    status(
      &app,
      &owner,
      &create_tag(&second, Some(&dest), nested.id.as_deref())
    )
    .await,
    StatusCode::CONFLICT
  );
  let list = deleted(&app, &owner, &second).await;
  run(&app, &owner, restore(&nested.key, &list)).await;
  assert_eq!(
    header(&app, &owner, &nested.key)
      .await
      .entry
      .parent
      .as_ref(),
    Some(&root.key)
  );

  // A visible child row denotes its Page as destination, just like a Book row denotes the Book.
  let life = &original.entries[1];
  paste(&app, &owner, target("cut", root, first, Some(life)))
    .await;
  let h = header(&app, &owner, &root.key).await;
  assert_eq!(h.entry.parent.as_ref(), Some(&life.key));
  for tag in [book_tag, &workshop_tag, &global] {
    assert!(h.tags.contains(tag));
  }
  let mark = deletion(&app, &owner, &book_tag.key).await;
  run(&app, &owner, mark).await;
  assert!(
    !header(&app, &owner, &root.key)
      .await
      .tags
      .contains(book_tag)
  );
  let listed = deleted(&app, &owner, first).await;
  run(&app, &owner, restore(&book_tag.key, &listed)).await;
  assert!(
    header(&app, &owner, &root.key)
      .await
      .tags
      .contains(book_tag)
  );
}

#[tokio::test]
async fn malformed_commands_and_a_failed_subtree_copy_leave_no_partial_records()
 {
  let owner = user("owner");
  let store: SharedStore = Arc::new(Memory::default());
  seed_sprites(&store, &owner, MAX_BYTES).await.unwrap();
  let app = writer_app(&store, MAX_BYTES);
  let ws = &workshops(&app, &owner).await[0].key;
  let book = &tree(&app, &owner, ws).await.entries[0];
  let target = target("copy", book, ws, None);
  let check = run(
    &app,
    &owner,
    json!({"action":"check_paste","target":target}),
  )
  .await;
  let input = json!({"action":"paste","request_id":"copy","target":target,"revision":check.revision});
  let path = namespace(&owner).body(parse_key(MONEY).unwrap());
  let original = store.get(&path).await.unwrap().unwrap();
  let mut broken = Batch::default();
  put(&mut broken, path.clone(), vec![1, 2, 3, 4]);
  assert!(store.commit(broken).await.unwrap());
  let before = store.scan("").await.unwrap();
  assert_eq!(
    status(&app, &owner, &input).await,
    StatusCode::INTERNAL_SERVER_ERROR
  );
  for (media,bytes,code) in [
    ("text/plain", encode(&input).unwrap(),StatusCode::UNSUPPORTED_MEDIA_TYPE),
    ("application/msgpack", [encode(&input).unwrap(),vec![0xc0]].concat(),StatusCode::BAD_REQUEST),
    ("application/msgpack", encode(&vec![&input]).unwrap(),StatusCode::BAD_REQUEST),
    ("application/msgpack",encode(&json!({"action":"paste","request_id":"x","revision":"x","target":["copy",BOOK,ws,null]})).unwrap(),StatusCode::BAD_REQUEST),
  ] {
    let mut request = Request::post(format!("/api/v1{COMMAND}")).header(header::CONTENT_TYPE,media).body(Body::from(bytes)).unwrap();
    request.extensions_mut().insert(owner.clone());
    assert_eq!(app.clone().oneshot(request).await.unwrap().status(),code);
  }
  assert_eq!(before, store.scan("").await.unwrap());
  let mut repaired = Batch::default();
  put(&mut repaired, path, original);
  assert!(store.commit(repaired).await.unwrap());
  assert_eq!(run(&app, &owner, input).await.count, 8);
}

#[tokio::test]
async fn create_book_and_local_tags_validate_and_store_descriptions()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let app = writer_app(&store, MAX_BYTES);
  let owner = user("creator");
  let ws = run(&app, &owner, create_ws("workshop"))
    .await
    .workshop
    .unwrap()
    .key;
  let parent = run(&app, &owner, create_book(&ws, None))
    .await
    .entry
    .unwrap();
  for mut input in [
    create_book(&ws, None),
    create_tag(&ws, None, None),
    create_tag(&ws, Some(&parent), None),
  ] {
    input["short_summary"] = json!("一".repeat(41));
    assert_eq!(
      status(&app, &owner, &input).await,
      StatusCode::BAD_REQUEST
    );
    input["short_summary"] = json!("森の精霊");
    input["overview_markdown"] =
      json!(format!("# {}", "あ".repeat(301)));
    assert_eq!(
      status(&app, &owner, &input).await,
      StatusCode::BAD_REQUEST
    );
    input["overview_markdown"] = json!("# 森の暮らし");
    let entry =
      run(&app, &owner, input.clone()).await.entry.unwrap();
    let found = header(&app, &owner, &entry.key).await;
    assert_eq!(
      found.short_summary.as_deref(),
      Some("森の精霊")
    );
    assert_eq!(
      found.overview_markdown.as_deref(),
      Some("# 森の暮らし")
    );
    assert_eq!(found.summary.as_deref(), Some("森の暮らし"));
    input["overview_markdown"] = json!("変更");
    assert_eq!(
      status(&app, &owner, &input).await,
      StatusCode::CONFLICT
    );
  }
}

#[test]
fn library_receipt_inputs_keep_the_pre_description_wire_encoding()
 {
  #[derive(serde::Serialize)]
  #[serde(tag = "action", rename_all = "snake_case")]
  enum OldCreate<'a> {
    CreateBook {
      request_id: &'a str,
      workshop_key: &'a str,
      title: &'a str,
      id: Option<&'a str>,
    },
    CreateTag {
      request_id: &'a str,
      workshop_key: &'a str,
      book_key: Option<&'a str>,
      title: &'a str,
      id: Option<&'a str>,
    },
  }
  for command in [
    OldCreate::CreateBook {
      request_id: "book",
      workshop_key: "workshop",
      title: "Book",
      id: None,
    },
    OldCreate::CreateTag {
      request_id: "tag",
      workshop_key: "workshop",
      book_key: Some("book"),
      title: "Tag",
      id: Some("local"),
    },
  ] {
    let bytes = encode(&command).unwrap();
    let decoded: sousarc_model::LibraryCommand =
      sousarc_ssdf::decode_named(&bytes).unwrap();
    assert_eq!(encode(&decoded).unwrap(), bytes);
  }
}

#[tokio::test]
async fn subtree_copy_verifies_ranges_before_changing_document_ids()
 {
  check_subtree_copy(editor::range_bodies).await
}

#[tokio::test]
async fn subtree_copy_keeps_result_keys_and_retargets_only_the_import()
 {
  check_subtree_copy(|_, source_key| {
    let mut source: Value = serde_json::from_str(include_str!(
      "../../ssdf/tests/fixtures/body-functions.json"
    )).unwrap();
    let mut consumer: Value = serde_json::from_str(include_str!(
      "../../ssdf/tests/fixtures/linked-inputs.json"
    )).unwrap();
    let blocks = &mut consumer["doc-root"]["children"];
    for path in ["/0/children/1/ref", "/1/body/rows/0/cols/0/children/0/ref"] {
      blocks.pointer_mut(path).unwrap()["document"] = json!(source_key);
    }
    source["metadata"] = json!({"exports":[{
      "id":blocks[0]["children"][1]["ref"]["export_id"],"name":"合計",
      "target":{"kind":"result","region":"region0001A","output":"output0001A"}
    }]});
    (consumer,source)
  }).await;
}

async fn check_subtree_copy(
  bodies: impl Fn(&str, &str) -> (Value, Value),
) {
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("writer");
  seed_sprites(&store, &owner, MAX_BYTES).await.unwrap();
  let app = writer_app(&store, MAX_BYTES);
  let ws = &workshops(&app, &owner).await[0].key;
  let initial = tree(&app, &owner, ws).await;
  let original = |key| {
    initial.entries.iter().find(|e| e.key == key).unwrap()
  };
  let (consumer, source) = bodies(CULTURE, MONEY);
  for (key, body) in [(CULTURE, &consumer), (MONEY, &source)] {
    let response = post(&app, &format!("/documents/{key}/edit"), Some(&owner),
      &json!({"request_id":key,"base_revision":"0","body":body})).await;
    assert_eq!(response.status(), StatusCode::OK);
  }
  let copied = paste(
    &app,
    &owner,
    target("copy", original(CULTURE), ws, Some(original(BOOK))),
  )
  .await
  .entry
  .unwrap();
  let after = tree(&app, &owner, ws).await;
  let money = after
    .entries
    .iter()
    .find(|e| {
      e.parent.as_ref() == Some(&copied.key)
        && e.title == original(MONEY).title
    })
    .unwrap();
  let (expected, copied_source) =
    bodies(&copied.key, &money.key);
  for (key, body) in [
    (CULTURE, consumer),
    (copied.key.as_str(), expected),
    (MONEY, source),
    (money.key.as_str(), copied_source),
  ] {
    let snapshot: EditSnapshot<Document> = msgpack(
      get(
        &app,
        &format!("/documents/{key}/edit"),
        Some(&owner),
      )
      .await,
    )
    .await;
    assert_eq!(json!(snapshot.body), body);
  }
}
