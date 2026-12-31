use super::{
  editor::{header, post, sample_body, writer_app},
  order::member,
  *,
};
use crate::{
  catalog::decode,
  hooks::{DocumentEvent, EventType},
};
use sousarc_model::{
  EditSnapshot, SaveReceipt, UpdateDocument,
};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

fn key(entry: &Entry) -> Uuid {
  parse_key(&entry.key).unwrap()
}

fn edit(entry: &Entry) -> String {
  format!("/documents/{}/edit", entry.key)
}

fn changes(
  base: &str,
  tags: &[(&Entry, bool)],
) -> UpdateDocument<Document> {
  UpdateDocument {
    request_id: Uuid::now_v7().to_string(),
    base_revision: base.into(),
    title: None,
    body: None,
    short_summary: None,
    overview_markdown: None,
    links: None,
    tag_changes: tags
      .iter()
      .map(|(tag, assigned)| (tag.key.clone(), *assigned))
      .collect(),
  }
}

async fn snapshot(
  app: &Router,
  owner: &User,
  entry: &Entry,
) -> EditSnapshot<Document> {
  msgpack(
    get(
      app,
      &format!("{}?include_tags=true", edit(entry)),
      Some(owner),
    )
    .await,
  )
  .await
}

struct Fixture {
  owner: User,
  stranger: User,
  book: Entry,
  page: Entry,
  global: Entry,
  local: Entry,
  scoped: Entry,
  wrong_book: Entry,
  wrong_workshop: Entry,
  foreign: Entry,
  hidden: Entry,
}

impl Fixture {
  async fn new(store: &SharedStore) -> Self {
    let owner = user("owner");
    let stranger = user("stranger");
    let ns = namespace(&owner);
    let mut batch = Batch::default();
    let ws = add_workshop(&mut batch, &owner, "workshop");
    let second_ws = add_workshop(&mut batch, &owner, "second");
    let foreign_ws =
      add_workshop(&mut batch, &stranger, "private");
    let book = member(Kind::Book, Some(&ws), None, "book");
    let page =
      member(Kind::Page, Some(&ws), Some(&book), "page");
    let second_book =
      member(Kind::Book, Some(&ws), None, "second");
    let global = member(Kind::Tag, None, None, "global");
    let local = member(Kind::Tag, Some(&ws), None, "local");
    let scoped =
      member(Kind::Tag, Some(&ws), Some(&book), "scoped");
    let wrong_book = member(
      Kind::Tag,
      Some(&ws),
      Some(&second_book),
      "other-book",
    );
    let wrong_workshop = member(
      Kind::Tag,
      Some(&second_ws),
      None,
      "other-workshop",
    );
    let foreign =
      member(Kind::Tag, Some(&foreign_ws), None, "foreign");
    let hidden = member(Kind::Tag, Some(&ws), None, "deleted");
    for (ordinal, entry) in [
      &book,
      &page,
      &second_book,
      &local,
      &scoped,
      &wrong_book,
      &wrong_workshop,
      &hidden,
    ]
    .into_iter()
    .enumerate()
    {
      add_entry(&mut batch, ns, entry.clone(), ordinal);
    }
    add_entry(&mut batch, Namespace::Global, global.clone(), 0);
    add_entry(
      &mut batch,
      namespace(&stranger),
      foreign.clone(),
      0,
    );
    put(&mut batch, ns.deletion(key(&hidden)), vec![]);
    put(
      &mut batch,
      ns.body(key(&page)),
      pack(&sample_body("original text")).unwrap(),
    );
    for tag in [&local, &wrong_book, &wrong_workshop, &hidden] {
      put(
        &mut batch,
        ns.assignment(key(tag), key(&page)),
        vec![],
      );
    }
    assert!(store.commit(batch).await.unwrap());
    reindex(store, &owner, MAX_BYTES).await.unwrap();
    Self {
      owner,
      stranger,
      book,
      page,
      global,
      local,
      scoped,
      wrong_book,
      wrong_workshop,
      foreign,
      hidden,
    }
  }
}

#[tokio::test]
async fn tag_changes_persist_atomically_with_receipts_and_hooks_after_reopen()
 {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join("documents");
  let store = sousarc_fjall::open(&path).unwrap();
  let f = Fixture::new(&store).await;
  let ns = namespace(&f.owner);
  let app = writer_app(&store, MAX_BYTES);
  let original = snapshot(&app, &f.owner, &f.page).await;
  assert_eq!(original.tags, Some(vec![f.local.clone()]));
  // The existing GET response stays byte-compatible in shape: no tags field.
  for suffix in ["", "?include_tags=false"] {
    let response = get(
      &app,
      &format!("{}{suffix}", edit(&f.page)),
      Some(&f.owner),
    )
    .await;
    let bytes =
      to_bytes(response.into_body(), MAX_BYTES).await.unwrap();
    let raw: serde_json::Value =
      rmp_serde::from_slice(&bytes).unwrap();
    assert!(raw.get("tags").is_none());
  }
  let before_index = store.scan(&ns.index()).await.unwrap();
  let input = changes(
    "0",
    &[(&f.local, false), (&f.global, true), (&f.scoped, true)],
  );
  let edit_path = edit(&f.page);
  let (left, right) = tokio::join!(
    post(&app, &edit_path, Some(&f.owner), &input),
    post(&app, &edit_path, Some(&f.owner), &input),
  );
  let receipt: SaveReceipt = msgpack(left).await;
  assert_eq!(receipt, msgpack::<SaveReceipt>(right).await);
  assert_eq!(receipt.entry, original.entry);
  assert_eq!(receipt.revision, "1");
  assert_eq!(
    store.scan(&ns.index()).await.unwrap(),
    before_index
  );
  let saved = snapshot(&app, &f.owner, &f.page).await;
  assert_eq!(saved.body, original.body);
  assert_eq!(saved.revision, "1");
  assert_eq!(
    saved.tags,
    Some(vec![f.scoped.clone(), f.global.clone()])
  );
  assert_eq!(
    header(&app, &f.owner, &f.page.key).await.tags,
    saved.tags.clone().unwrap()
  );
  assert!(
    store
      .get(&ns.working_body(key(&f.page)))
      .await
      .unwrap()
      .is_none()
  );
  assert!(
    store
      .get(&ns.assignment(key(&f.local), key(&f.page)))
      .await
      .unwrap()
      .is_none()
  );
  for tag in [
    &f.global,
    &f.scoped,
    &f.wrong_book,
    &f.wrong_workshop,
    &f.hidden,
  ] {
    assert_eq!(
      store
        .get(&ns.assignment(key(tag), key(&f.page)))
        .await
        .unwrap(),
      Some(vec![])
    );
  }
  let queued =
    store.scan("documents/hooks/queued/").await.unwrap();
  assert_eq!(queued.len(), 1);
  let pending: serde_json::Value =
    decode(&queued[0].1).unwrap();
  let event: DocumentEvent =
    serde_json::from_value(pending["event"].clone()).unwrap();
  assert_eq!(event.request_id, input.request_id);
  assert_eq!(event.event_type, EventType::DocumentUpdated);
  assert_eq!(event.document, f.page.key);
  assert_eq!(event.revision, 1);
  let all = store.scan("documents/").await.unwrap();
  let different = UpdateDocument {
    tag_changes: [(f.global.key.clone(), false)].into(),
    ..input.clone()
  };
  assert_eq!(
    post(&app, &edit(&f.page), Some(&f.owner), &different)
      .await
      .status(),
    StatusCode::CONFLICT
  );
  let stale = changes("0", &[(&f.global, false)]);
  assert_eq!(
    post(&app, &edit(&f.page), Some(&f.owner), &stale)
      .await
      .status(),
    StatusCode::CONFLICT
  );
  assert_eq!(store.scan("documents/").await.unwrap(), all);
  drop(app);
  drop(store);

  let store = sousarc_fjall::open(&path).unwrap();
  let app = writer_app(&store, MAX_BYTES);
  assert_eq!(snapshot(&app, &f.owner, &f.page).await, saved);
  assert_eq!(
    msgpack::<SaveReceipt>(
      post(&app, &edit(&f.page), Some(&f.owner), &input).await
    )
    .await,
    receipt
  );
  assert_eq!(store.scan("documents/").await.unwrap(), all);
  // Book updates share the same assignment contract and can save title/body too.
  let mut book = changes(
    "0",
    &[(&f.scoped, true), (&f.global, true), (&f.local, true)],
  );
  book.title = Some("saved with tags".into());
  book.body = Some(sample_body("new book text"));
  book.short_summary = Some("summary".into());
  let _: SaveReceipt = msgpack(
    post(&app, &edit(&f.book), Some(&f.owner), &book).await,
  )
  .await;
  let saved_book = snapshot(&app, &f.owner, &f.book).await;
  assert_eq!(saved_book.entry.title, "saved with tags");
  assert_eq!(saved_book.body, book.body);
  assert_eq!(saved_book.short_summary, book.short_summary);
  assert_eq!(
    saved_book.tags,
    Some(vec![f.local, f.scoped, f.global])
  );
}

#[tokio::test]
async fn tag_change_validation_rejects_invalid_scopes_kinds_and_other_owners_without_writes()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let f = Fixture::new(&store).await;
  let app = writer_app(&store, MAX_BYTES);
  let before = store.scan("documents/").await.unwrap();
  for assigned in [true, false] {
    for (tag, status) in [
      (&f.book, StatusCode::BAD_REQUEST),
      (&f.page, StatusCode::BAD_REQUEST),
      (&f.wrong_book, StatusCode::BAD_REQUEST),
      (&f.wrong_workshop, StatusCode::BAD_REQUEST),
      (&f.foreign, StatusCode::NOT_FOUND),
      (&f.hidden, StatusCode::NOT_FOUND),
    ] {
      let mut input =
        changes("0", &[(&f.global, true), (tag, assigned)]);
      input.title = Some("must roll back".into());
      input.body = Some(sample_body("must roll back body"));
      assert_eq!(
        post(&app, &edit(&f.page), Some(&f.owner), &input)
          .await
          .status(),
        status
      );
      assert_eq!(
        store.scan("documents/").await.unwrap(),
        before
      );
    }
  }
  let input = changes("0", &[(&f.global, true)]);
  for (entry, actor, status) in [
    (&f.page, Some(&f.stranger), StatusCode::NOT_FOUND),
    (&f.page, None, StatusCode::UNAUTHORIZED),
    (&f.global, Some(&f.owner), StatusCode::FORBIDDEN),
    (&f.local, Some(&f.owner), StatusCode::FORBIDDEN),
  ] {
    assert_eq!(
      post(&app, &edit(entry), actor, &input).await.status(),
      status
    );
  }
  assert_eq!(
    snapshot(&app, &f.owner, &f.local).await.tags,
    Some(vec![])
  );
  for invalid in [
    json!(null),
    json!([]),
    json!([f.global.key]),
    json!({f.global.key.clone(): 1}),
    json!({f.global.key.clone(): "true"}),
    json!({f.global.key.clone(): null}),
    json!({"not-a-uuid": true}),
    json!({f.global.key.clone(): true, key(&f.global).simple().to_string(): false}),
  ] {
    let mut request = serde_json::to_value(&input).unwrap();
    request["tag_changes"] = invalid;
    assert_eq!(
      post(&app, &edit(&f.page), Some(&f.owner), &request)
        .await
        .status(),
      StatusCode::BAD_REQUEST
    );
  }
  let mut missing = changes("0", &[]);
  missing
    .tag_changes
    .insert(Uuid::now_v7().to_string(), true);
  assert_eq!(
    post(&app, &edit(&f.page), Some(&f.owner), &missing)
      .await
      .status(),
    StatusCode::NOT_FOUND
  );
  for request in [
    json!({"request_id":"empty","base_revision":"0"}),
    json!({"request_id":"empty","base_revision":"0","tag_changes":{}}),
  ] {
    assert_eq!(
      post(&app, &edit(&f.page), Some(&f.owner), &request)
        .await
        .status(),
      StatusCode::BAD_REQUEST
    );
  }
  assert_eq!(store.scan("documents/").await.unwrap(), before);
}

#[tokio::test]
async fn concurrent_tag_and_document_saves_publish_only_the_winning_batch()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let f = Fixture::new(&store).await;
  let app = writer_app(&store, MAX_BYTES);
  let tag = changes("0", &[(&f.global, true)]);
  let title = UpdateDocument {
    title: Some("concurrent title".into()),
    ..changes("0", &[])
  };
  let edit_path = edit(&f.page);
  let (tag_response, title_response) = tokio::join!(
    post(&app, &edit_path, Some(&f.owner), &tag),
    post(&app, &edit_path, Some(&f.owner), &title),
  );
  let tag_won = tag_response.status() == StatusCode::OK;
  let mut statuses =
    [tag_response.status(), title_response.status()];
  statuses.sort();
  assert_eq!(statuses, [StatusCode::OK, StatusCode::CONFLICT]);
  let saved = snapshot(&app, &f.owner, &f.page).await;
  assert_eq!(saved.revision, "1");
  let tags = saved.tags.unwrap();
  assert!(tags.contains(&f.local));
  assert_eq!(tags.contains(&f.global), tag_won);
  assert_eq!(saved.entry.title == "concurrent title", !tag_won);
  assert_eq!(
    store
      .scan("documents/hooks/queued/")
      .await
      .unwrap()
      .len(),
    1
  );
  let ns = namespace(&f.owner);
  assert_eq!(
    store.scan(&ns.receipt("")).await.unwrap().len(),
    1
  );
}

#[tokio::test]
async fn a_global_tag_removed_during_save_is_revalidated_before_commit()
 {
  use crate::catalog::advance;
  let store: SharedStore = Arc::new(Memory::default());
  let f = Fixture::new(&store).await;
  let ns = namespace(&f.owner);
  // A new gate can pause the assignment batch after catalog validation.
  let rows =
    store.scan("").await.unwrap().into_iter().collect();
  let gate = Arc::new(CommitGate {
    store: Memory(Mutex::new(rows)),
    write_key: ns.assignment(key(&f.global), key(&f.page)),
    armed: true.into(),
    reached: Default::default(),
    resume: Default::default(),
  });
  let store: SharedStore = gate.clone();
  let app = writer_app(&store, MAX_BYTES);
  let input = changes("0", &[(&f.global, true)]);
  let owner = f.owner.clone();
  let path = edit(&f.page);
  let save = tokio::spawn(async move {
    post(&app, &path, Some(&owner), &input).await
  });
  tokio::time::timeout(
    std::time::Duration::from_secs(5),
    gate.reached.notified(),
  )
  .await
  .unwrap();
  let mut batch = Batch::default();
  batch
    .writes
    .push((Namespace::Global.entry(key(&f.global)), None));
  advance(&mut batch, Namespace::Global);
  assert!(store.commit(batch).await.unwrap());
  let before = store.scan("documents/").await.unwrap();
  gate.resume.notify_one();
  assert_eq!(
    save.await.unwrap().status(),
    StatusCode::NOT_FOUND
  );
  assert_eq!(store.scan("documents/").await.unwrap(), before);
}
