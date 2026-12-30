use super::*;
use crate::{
  editor_router, hooks::DocumentHooks,
  seed_sprites_with_fresh_keys,
};
use serde::Serialize;
use sousarc_model::{
  CreatePage, EditSnapshot, SaveReceipt, UpdateDocument,
};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

pub(super) fn writer_app(
  store: &SharedStore,
  max_bytes: usize,
) -> Router {
  Router::new().nest(
    "/api/v1",
    router(store.clone(), max_bytes).merge(editor_router(
      store.clone(),
      max_bytes,
      max_bytes + 128 * 1024,
      DocumentHooks::standard(),
    )),
  )
}

pub(super) async fn post(
  app: &Router,
  path: &str,
  user: Option<&User>,
  value: &impl Serialize,
) -> Response {
  let mut req = Request::post(format!("/api/v1{path}"))
    .header(header::CONTENT_TYPE, "application/msgpack")
    .body(Body::from(encode(value).unwrap()))
    .unwrap();
  if let Some(user) = user {
    req.extensions_mut().insert(user.clone());
  }
  let res = app.clone().oneshot(req).await.unwrap();
  assert_eq!(res.headers()[header::CACHE_CONTROL], "no-store");
  res
}

pub(super) fn sample_body(text: &str) -> Document {
  from_mock(MONEY, &serde_json::to_vec(&json!({
    "schema_version":10,"doc-root":{"type":"section","heading":{"level":1,"title":"文書内の題"},
      "children":[{"type":"paragraph","children":[{"type":"text","text":text}]}]}
  })).unwrap()).unwrap()
}

fn change(
  base: &str,
  title: Option<&str>,
  body: Option<Document>,
) -> UpdateDocument<Document> {
  UpdateDocument {
    links: None,
    tag_changes: Default::default(),
    short_summary: None,
    overview_markdown: None,
    request_id: Uuid::now_v7().to_string(),
    base_revision: base.into(),
    title: title.map(str::to_owned),
    body,
  }
}

pub(super) async fn header(
  app: &Router,
  owner: &User,
  key: &str,
) -> DocumentHeader {
  msgpack(
    get(
      app,
      &format!("/document-header?key={key}"),
      Some(owner),
    )
    .await,
  )
  .await
}

async fn assert_writer_contract(store: SharedStore) {
  let owner = user("writer");
  let stranger = user("stranger");
  seed_sprites_with_fresh_keys(&store, &owner, MAX_BYTES, true)
    .await
    .unwrap();
  let app = writer_app(&store, MAX_BYTES);
  let namespace = namespace(&owner);
  let workshop = &workshops(&app, &owner).await[0].key;
  let tree: Tree = msgpack(
    get(
      &app,
      &format!("/workshops/{workshop}/tree"),
      Some(&owner),
    )
    .await,
  )
  .await;
  let book = &tree.entries[0];
  let page = &tree.entries[6];
  let tag = &tree.entries[7];
  let book_key = parse_key(&book.key).unwrap();
  let path = format!("/documents/{}/edit", book.key);
  let initial: EditSnapshot<Document> =
    msgpack(get(&app, &path, Some(&owner)).await).await;
  assert_eq!(initial.revision, "0");
  assert_eq!(initial.entry.title, "スプライト設定");
  let initial_doc = initial.body.as_ref().unwrap();
  assert_eq!(initial_doc.schema_version(), 10);
  assert_eq!(
    serde_json::to_value(initial_doc).unwrap()["doc-root"]["heading"]
      ["title"],
    "スプライトの設定"
  );
  let original = (
    store.get(&namespace.entry(book_key)).await.unwrap(),
    store.get(&namespace.body(book_key)).await.unwrap(),
  );

  let update = change("0", Some("新しい資料集"), None);
  let first: SaveReceipt =
    msgpack(post(&app, &path, Some(&owner), &update).await)
      .await;
  assert_eq!(first.revision, "1");
  let edited: EditSnapshot<Document> =
    msgpack(get(&app, &path, Some(&owner)).await).await;
  assert_eq!(edited.body, initial.body);
  assert_eq!(edited.entry.title, "新しい資料集");
  let descendant = header(&app, &owner, &page.key).await;
  assert!(
    descendant
      .breadcrumbs
      .iter()
      .any(|crumb| crumb.entry.as_ref() == Some(&first.entry))
  );

  for (endpoint, actor, status) in [
    (path.as_str(), Some(&stranger), StatusCode::NOT_FOUND),
    (path.as_str(), None, StatusCode::UNAUTHORIZED),
  ] {
    assert_eq!(
      get(&app, endpoint, actor).await.status(),
      status
    );
    assert_eq!(
      post(&app, endpoint, actor, &update).await.status(),
      status
    );
  }
  let loser = change("0", Some("stale"), None);
  assert_eq!(
    post(&app, &path, Some(&owner), &loser).await.status(),
    StatusCode::CONFLICT
  );

  let update_body =
    change("1", None, Some(sample_body("本文の差し替え試験")));
  let second: SaveReceipt = msgpack(
    post(&app, &path, Some(&owner), &update_body).await,
  )
  .await;
  assert_eq!(second.revision, "2");
  assert_eq!(second.entry, first.entry);
  let replay: SaveReceipt =
    msgpack(post(&app, &path, Some(&owner), &update).await)
      .await;
  assert_eq!(replay, first);
  let mut changed_payload = update.clone();
  changed_payload.title = Some("異なる再送".into());
  assert_eq!(
    post(&app, &path, Some(&owner), &changed_payload)
      .await
      .status(),
    StatusCode::CONFLICT
  );
  assert_eq!(
    original,
    (
      store.get(&namespace.entry(book_key)).await.unwrap(),
      store.get(&namespace.body(book_key)).await.unwrap()
    )
  );
  let reader_body: Document = msgpack(
    get(
      &app,
      &format!("/documents/{}", book.key),
      Some(&owner),
    )
    .await,
  )
  .await;
  assert_eq!(Some(reader_body), update_body.body);
  assert_eq!(
    search(&app, &owner, "本文の差し替え", None).await[0].entry,
    second.entry
  );
  let old_heading =
    search(&app, &owner, "スプライトの設定", None).await;
  assert!(
    !old_heading.iter().any(|hit| hit.entry.key == book.key)
  );

  let create = CreatePage {
    short_summary: None,
    overview_markdown: None,
    parent_key: page.key.clone(),
    request_id: Uuid::now_v7().to_string(),
    id: Some("memo-1".into()),
    title: "新しい子ページ".into(),
    body: sample_body("新しい検索語"),
  };
  let (left, right) = tokio::join!(
    post(&app, "/pages", Some(&owner), &create),
    post(&app, "/pages", Some(&owner), &create)
  );
  let child: SaveReceipt = msgpack(left).await;
  assert_eq!(msgpack::<SaveReceipt>(right).await, child);
  assert_eq!(child.revision, "1");
  assert_eq!(
    child.entry.parent.as_deref(),
    Some(page.key.as_str())
  );
  let child_key = parse_key(&child.entry.key).unwrap();
  assert_eq!(child_key.get_version_num(), 7);
  assert!(
    store
      .get(&namespace.entry(child_key))
      .await
      .unwrap()
      .is_none()
  );
  assert!(
    store
      .get(&namespace.body(child_key))
      .await
      .unwrap()
      .is_none()
  );
  let index = search(&app, &owner, "新しい検索語", None).await;
  assert_eq!(index.len(), 1);
  assert_eq!(index[0].entry, child.entry);
  reindex(&store, &owner, MAX_BYTES).await.unwrap();
  assert_eq!(
    search(&app, &owner, "新しい検索語", None).await,
    index
  );

  for (parent_key, id, expected) in [
    (&book.key, "memo-1", StatusCode::CONFLICT),
    (
      &page.key,
      tag.id.as_deref().unwrap(),
      StatusCode::CONFLICT,
    ),
    (
      &page.key,
      book.id.as_deref().unwrap(),
      StatusCode::CONFLICT,
    ),
    (
      &book.key,
      page.id.as_deref().unwrap(),
      StatusCode::CONFLICT,
    ),
    (&book.key, "ab", StatusCode::BAD_REQUEST),
    (&tag.key, "test", StatusCode::FORBIDDEN),
  ] {
    let input = CreatePage {
      parent_key: parent_key.clone(),
      request_id: Uuid::now_v7().to_string(),
      id: Some(id.into()),
      ..create.clone()
    };
    assert_eq!(
      post(&app, "/pages", Some(&owner), &input)
        .await
        .status(),
      expected
    );
  }
  assert_eq!(
    post(&app, "/pages", Some(&stranger), &create)
      .await
      .status(),
    StatusCode::NOT_FOUND
  );
  let direct = CreatePage {
    parent_key: book.key.clone(),
    request_id: Uuid::now_v7().to_string(),
    id: None,
    ..create.clone()
  };
  let direct: SaveReceipt =
    msgpack(post(&app, "/pages", Some(&owner), &direct).await)
      .await;
  assert!(direct.entry.id.is_none());
  assert_eq!(
    direct.entry.parent.as_deref(),
    Some(book.key.as_str())
  );

  let child_path =
    format!("/documents/{}/edit", child.entry.key);
  let left = change("1", Some("first"), None);
  let right = change("1", Some("second"), None);
  let (left, right) = tokio::join!(
    post(&app, &child_path, Some(&owner), &left),
    post(&app, &child_path, Some(&owner), &right)
  );
  let mut statuses = [left.status(), right.status()];
  statuses.sort();
  assert_eq!(statuses, [StatusCode::OK, StatusCode::CONFLICT]);
  let replay: SaveReceipt =
    msgpack(post(&app, "/pages", Some(&owner), &create).await)
      .await;
  assert_eq!(replay, child);

  let mut batch = Batch::default();
  let other_book = entry(Kind::Book, "別冊", Some(workshop));
  add_entry(&mut batch, namespace, other_book.clone(), 99);
  let mut workshop_tag =
    entry(Kind::Tag, "工房タグ", Some(workshop));
  workshop_tag.scope = Some(Scope::Workshop);
  let mut global_tag = entry(Kind::Tag, "共有タグ", None);
  global_tag.scope = Some(Scope::Global);
  add_entry(&mut batch, namespace, workshop_tag.clone(), 100);
  add_entry(
    &mut batch,
    Namespace::Global,
    global_tag.clone(),
    101,
  );
  assert!(store.commit(batch).await.unwrap());
  // 同名のPage IDは別Bookで作成でき、そのBook内の同時作成は一件だけ確定する。
  let first_name = CreatePage {
    parent_key: other_book.key.clone(),
    request_id: Uuid::now_v7().to_string(),
    ..create.clone()
  };
  let second_name = CreatePage {
    request_id: Uuid::now_v7().to_string(),
    ..first_name.clone()
  };
  let (first_name, second_name) = tokio::join!(
    post(&app, "/pages", Some(&owner), &first_name),
    post(&app, "/pages", Some(&owner), &second_name),
  );
  let mut names = [first_name.status(), second_name.status()];
  names.sort();
  assert_eq!(names, [StatusCode::OK, StatusCode::CONFLICT]);

  for local in [tag, &workshop_tag] {
    let address = format!("/documents/{}", local.key);
    let edit = format!("{address}/edit");
    let value = change("0", Some("改名したタグ"), None);
    let receipt: SaveReceipt =
      msgpack(post(&app, &edit, Some(&owner), &value).await)
        .await;
    let header = header(&app, &owner, &local.key).await;
    assert_eq!(header.entry, receipt.entry);
    assert_eq!(
      get(&app, &address, Some(&owner)).await.status(),
      StatusCode::NO_CONTENT
    );
    let snapshot: EditSnapshot<Document> =
      msgpack(get(&app, &edit, Some(&owner)).await).await;
    assert!(snapshot.body.is_none());
    let append =
      change("1", None, Some(sample_body("タグ本文")));
    let _: SaveReceipt =
      msgpack(post(&app, &edit, Some(&owner), &append).await)
        .await;
    let reader: Document =
      msgpack(get(&app, &address, Some(&owner)).await).await;
    assert_eq!(Some(reader), append.body);
  }
  assert!(
    header(&app, &owner, &book.key)
      .await
      .tags
      .iter()
      .any(|t| t.key == tag.key && t.title == "改名したタグ")
  );
  let global_path =
    format!("/documents/{}/edit", global_tag.key);
  assert_eq!(
    get(&app, &global_path, Some(&owner)).await.status(),
    StatusCode::FORBIDDEN
  );
  assert_eq!(
    post(
      &app,
      &global_path,
      Some(&owner),
      &change("0", Some("denied"), None)
    )
    .await
    .status(),
    StatusCode::FORBIDDEN
  );
}

#[tokio::test]
async fn writer_contract_on_fjall() {
  let files = tempfile::tempdir().unwrap();
  assert_writer_contract(
    sousarc_fjall::open(&files.path().join("documents"))
      .unwrap(),
  )
  .await;
}

#[tokio::test]
#[ignore = "requires a dedicated SOUSARC_TEST_POSTGRES_URL schema"]
async fn writer_contract_on_postgres() {
  let url = std::env::var("SOUSARC_TEST_POSTGRES_URL").unwrap();
  assert_writer_contract(
    sousarc_postgres::open(&url).await.unwrap(),
  )
  .await;
}

struct CatalogScanGate {
  store: Memory,
  book_record: String,
  armed: std::sync::atomic::AtomicBool,
  reached: tokio::sync::Notify,
  resume: tokio::sync::Notify,
}

#[async_trait]
impl Store for CatalogScanGate {
  async fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
    self.store.get(key).await
  }

  async fn scan(&self, prefix: &str) -> Result<Vec<Record>> {
    let rows = self.store.scan(prefix).await?;
    if rows.iter().any(|(key, _)| key == &self.book_record)
      && self
        .armed
        .swap(false, std::sync::atomic::Ordering::SeqCst)
    {
      self.reached.notify_one();
      self.resume.notified().await;
    }
    Ok(rows)
  }

  async fn commit_before(
    &self,
    batch: Batch,
    deadline: Option<u64>,
  ) -> Result<bool> {
    self.store.commit_before(batch, deadline).await
  }
}

#[tokio::test]
async fn page_create_replay_reloads_catalog_after_concurrent_commit()
 {
  let owner = user("writer");
  let gate = Arc::new(CatalogScanGate {
    store: Memory::default(),
    book_record: namespace(&owner)
      .entry(parse_key(BOOK).unwrap()),
    armed: true.into(),
    reached: Default::default(),
    resume: Default::default(),
  });
  let store: SharedStore = gate.clone();
  seed_sprites(&store, &owner, MAX_BYTES).await.unwrap();
  let app = writer_app(&store, MAX_BYTES);
  let input = CreatePage {
    parent_key: BOOK.into(),
    request_id: "concurrent-create".into(),
    id: None,
    title: "新しい子ページ".into(),
    body: sample_body("本文"),
    short_summary: None,
    overview_markdown: None,
  };
  let replay = tokio::spawn({
    let app = app.clone();
    let owner = owner.clone();
    let input = input.clone();
    async move { post(&app, "/pages", Some(&owner), &input).await }
  });
  tokio::time::timeout(
    std::time::Duration::from_secs(5),
    gate.reached.notified(),
  )
  .await
  .unwrap();
  let first: SaveReceipt =
    msgpack(post(&app, "/pages", Some(&owner), &input).await)
      .await;
  gate.resume.notify_one();
  assert_eq!(
    msgpack::<SaveReceipt>(replay.await.unwrap()).await,
    first
  );
}

#[tokio::test]
async fn write_size_and_messagepack_validation_precede_commit()
{
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("writer");
  seed_sprites(&store, &owner, MAX_BYTES).await.unwrap();
  let doc = sample_body("サイズ境界");
  let limit = sousarc_ssdf::encode(&doc).unwrap().len();
  let accepted = writer_app(&store, limit);
  let below = writer_app(&store, limit - 1);
  let edit = format!("/documents/{MONEY}/edit");
  let input = change("0", None, Some(doc));
  assert_eq!(
    post(&below, &edit, Some(&owner), &input).await.status(),
    StatusCode::PAYLOAD_TOO_LARGE
  );
  let result: SaveReceipt = msgpack(
    post(
      &accepted,
      "/pages",
      Some(&owner),
      &CreatePage {
        short_summary: None,
        overview_markdown: None,
        parent_key: BOOK.to_owned(),
        request_id: "size-test".into(),
        id: None,
        title: "題".into(),
        body: input.body.clone().unwrap(),
      },
    )
    .await,
  )
  .await;
  assert_eq!(result.revision, "1");
  for (media, payload, expected) in [
    ("text/plain", vec![], StatusCode::UNSUPPORTED_MEDIA_TYPE),
    (
      "application/msgpack",
      vec![0x90],
      StatusCode::BAD_REQUEST,
    ),
    (
      "application/msgpack",
      vec![0; limit + 128 * 1024 + 1],
      StatusCode::PAYLOAD_TOO_LARGE,
    ),
  ] {
    let mut req = Request::post(format!("/api/v1{edit}"))
      .header(header::CONTENT_TYPE, media)
      .body(Body::from(payload))
      .unwrap();
    req.extensions_mut().insert(owner.clone());
    assert_eq!(
      accepted.clone().oneshot(req).await.unwrap().status(),
      expected
    );
  }
}

#[tokio::test]
async fn page_description_requests_validate_retry_preserve_and_clear()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("writer");
  seed_sprites(&store, &owner, MAX_BYTES).await.unwrap();
  let app = writer_app(&store, MAX_BYTES);
  let mut create = CreatePage {
    parent_key: BOOK.into(),
    request_id: "descriptions".into(),
    id: None,
    title: "Page".into(),
    short_summary: Some("あ".repeat(41)),
    overview_markdown: Some(format!("# {}", "あ".repeat(300))),
    body: sample_body("Page body"),
  };
  assert_eq!(
    post(&app, "/pages", Some(&owner), &create)
      .await
      .status(),
    StatusCode::BAD_REQUEST
  );
  create.short_summary = Some("あ".repeat(40));
  let child: SaveReceipt =
    msgpack(post(&app, "/pages", Some(&owner), &create).await)
      .await;
  let path = format!("/documents/{}/edit", child.entry.key);
  let saved: EditSnapshot<Document> =
    msgpack(get(&app, &path, Some(&owner)).await).await;
  assert_eq!(saved.short_summary, create.short_summary);
  assert_eq!(saved.overview_markdown, create.overview_markdown);
  create.short_summary = None;
  assert_eq!(
    post(&app, "/pages", Some(&owner), &create)
      .await
      .status(),
    StatusCode::CONFLICT
  );

  let mut update = change("1", None, None);
  for invalid in
    ["二\n行".into(), "二\r行".into(), "a".repeat(81)]
  {
    update.short_summary = Some(invalid);
    assert_eq!(
      post(&app, &path, Some(&owner), &update).await.status(),
      StatusCode::BAD_REQUEST
    );
  }
  update.short_summary = Some("**plain**".into());
  update.overview_markdown =
    Some(format!("# {}a", "あ".repeat(300)));
  assert_eq!(
    post(&app, &path, Some(&owner), &update).await.status(),
    StatusCode::BAD_REQUEST
  );
  update.overview_markdown = None;
  let receipt: SaveReceipt =
    msgpack(post(&app, &path, Some(&owner), &update).await)
      .await;
  assert_eq!(receipt.revision, "2");
  assert_eq!(
    msgpack::<SaveReceipt>(
      post(&app, &path, Some(&owner), &update).await
    )
    .await,
    receipt
  );
  let info = header(&app, &owner, &child.entry.key).await;
  assert_eq!(info.short_summary, update.short_summary);
  assert_eq!(info.overview_markdown, saved.overview_markdown);
  assert_eq!(info.summary, Some("あ".repeat(300)));
  update.overview_markdown = Some(String::new());
  assert_eq!(
    post(&app, &path, Some(&owner), &update).await.status(),
    StatusCode::CONFLICT
  );

  let clear = UpdateDocument {
    overview_markdown: Some(String::new()),
    ..change("2", None, None)
  };
  let _: SaveReceipt =
    msgpack(post(&app, &path, Some(&owner), &clear).await)
      .await;
  let info = header(&app, &owner, &child.entry.key).await;
  assert_eq!(info.short_summary, update.short_summary);
  assert_eq!(info.overview_markdown, None);
  assert_eq!(info.summary, None);
  let clear = UpdateDocument {
    short_summary: Some(String::new()),
    ..change("3", None, None)
  };
  let _: SaveReceipt =
    msgpack(post(&app, &path, Some(&owner), &clear).await)
      .await;
  let snapshot: EditSnapshot<Document> =
    msgpack(get(&app, &path, Some(&owner)).await).await;
  assert_eq!(snapshot.short_summary, None);
  assert_eq!(snapshot.body, saved.body);
}

#[tokio::test]
async fn legacy_original_and_working_summaries_stay_plain_and_editable()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("owner");
  let ns = namespace(&owner);
  let app = writer_app(&store, MAX_BYTES);
  let mut batch = Batch::default();
  let ws = add_workshop(&mut batch, &owner, "WorkShop");
  let book = entry(Kind::Book, "book", Some(&ws));
  let key = parse_key(&book.key).unwrap();
  let original_text = "[link](https://example.org) **bold**";
  let original = encode(&json!({"entry": book, "order": 0, "summary": original_text})).unwrap();
  put(&mut batch, ns.entry(key), original.clone());
  assert!(store.commit(batch).await.unwrap());

  let path = format!("/documents/{key}/edit");
  let original_header = header(&app, &owner, &book.key).await;
  assert_eq!(
    original_header.summary.as_deref(),
    Some(original_text)
  );
  assert_eq!(original_header.short_summary, None);
  let original_edit: EditSnapshot<Document> =
    msgpack(get(&app, &path, Some(&owner)).await).await;
  assert_eq!(
    original_edit.overview_markdown,
    Some(sousarc_ssdf::legacy_overview(original_text))
  );
  assert_eq!(original_edit.revision, "0");

  let legacy = format!("# *{}*", "森".repeat(350));
  let mut batch = Batch::default();
  put(
    &mut batch,
    ns.working_entry(key),
    encode(&json!({
      "row": {"entry":book,"order":0,"summary":legacy},
      "version":{"revision":3,"has_working_body":false}
    }))
    .unwrap(),
  );
  assert!(store.commit(batch).await.unwrap());
  assert_eq!(
    header(&app, &owner, &book.key).await.summary,
    Some(legacy.clone())
  );
  let mut update = change("3", Some("Renamed"), None);
  update.overview_markdown =
    Some(sousarc_ssdf::legacy_overview(&legacy));
  update.short_summary = Some("short".into());
  let receipt: SaveReceipt =
    msgpack(post(&app, &path, Some(&owner), &update).await)
      .await;
  assert_eq!(receipt.revision, "4");
  let working_bytes = store
    .get(&ns.working_entry(key))
    .await
    .unwrap()
    .unwrap();
  let working: serde_json::Value =
    rmp_serde::from_slice(&working_bytes).unwrap();
  assert!(working["row"].get("summary").is_none());
  assert_eq!(
    working["row"]["overview_markdown"],
    json!(update.overview_markdown)
  );
  assert_eq!(
    store.get(&ns.entry(key)).await.unwrap(),
    Some(original)
  );
  let clear = UpdateDocument {
    overview_markdown: Some(String::new()),
    ..change("4", None, None)
  };
  let _: SaveReceipt =
    msgpack(post(&app, &path, Some(&owner), &clear).await)
      .await;
  let info = header(&app, &owner, &book.key).await;
  assert_eq!(info.summary, None);
  assert_eq!(info.short_summary.as_deref(), Some("short"));
}

#[tokio::test]
async fn update_replays_a_receipt_written_before_descriptions()
{
  use sha2::{Digest, Sha256};
  #[derive(Serialize)]
  struct OldUpdate<'a> {
    request_id: &'a str,
    base_revision: &'a str,
    title: &'a str,
  }
  #[derive(Serialize)]
  enum OldOperation<'a> {
    Update(Uuid, OldUpdate<'a>),
  }
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("writer");
  let ns = namespace(&owner);
  let app = writer_app(&store, MAX_BYTES);
  let mut batch = Batch::default();
  let ws = add_workshop(&mut batch, &owner, "WorkShop");
  let book = entry(Kind::Book, "Current title", Some(&ws));
  let key = parse_key(&book.key).unwrap();
  add_entry(&mut batch, ns, book.clone(), 0);
  let old_request = || OldUpdate {
    request_id: "pre-upgrade-edit",
    base_revision: "5",
    title: "Old title",
  };
  let fingerprint: [u8; 32] = Sha256::digest(
    encode(&OldOperation::Update(key, old_request())).unwrap(),
  )
  .into();
  let receipt = SaveReceipt {
    entry: Entry {
      title: old_request().title.into(),
      ..book
    },
    revision: "6".into(),
  };
  let receipt_key = ns.receipt(&format!(
    "{:x}",
    Sha256::digest(old_request().request_id.as_bytes())
  ));
  put(
    &mut batch,
    receipt_key,
    encode(
      &json!({"receipt":receipt,"fingerprint":fingerprint}),
    )
    .unwrap(),
  );
  assert!(store.commit(batch).await.unwrap());

  let path = format!("/documents/{key}/edit");
  let replay: SaveReceipt = msgpack(
    post(&app, &path, Some(&owner), &old_request()).await,
  )
  .await;
  assert_eq!(replay, receipt);
  let snapshot: EditSnapshot<Document> =
    msgpack(get(&app, &path, Some(&owner)).await).await;
  assert_eq!(snapshot.revision, "0");
  assert_eq!(snapshot.entry.title, "Current title");
}

#[tokio::test]
async fn legacy_overviews_are_indexed_and_only_one_representative_is_returned()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("owner");
  let ns = namespace(&owner);
  let mut batch = Batch::default();
  let ws = add_workshop(&mut batch, &owner, "works");
  let book = entry(Kind::Book, "森の資料", Some(&ws));
  let key = parse_key(&book.key).unwrap();
  put(
    &mut batch,
    ns.entry(key),
    encode(&json!({
      "entry": book, "order": 0, "summary": "旧概要 *文字通り*"
    }))
    .unwrap(),
  );
  put(
    &mut batch,
    ns.body(key),
    pack(&sample_body("本文の先頭")).unwrap(),
  );
  assert!(store.commit(batch).await.unwrap());
  let app = writer_app(&store, MAX_BYTES);
  let legacy = search(&app, &owner, "旧概", None).await;
  assert_eq!(legacy.len(), 1);
  assert_eq!(legacy[0].field, "overview");
  assert_eq!(legacy[0].snippet, "旧概要 *文字通り*");
  let body = search(&app, &owner, "本文", None).await.remove(0);
  assert!(body.anchor.is_some());
  let path = format!("/documents/{key}/edit");
  for (base, summary, overview, expected) in [
    (
      "0",
      Some("森の精霊が暮らす"),
      Some("# 地図\n\n[谷](https://example.org)の記録"),
      "森の精霊が暮らす",
    ),
    ("1", Some(""), None, "地図\n谷の記録"),
    ("2", None, Some(""), "本文の先頭"),
  ] {
    let mut update = change(base, None, None);
    update.short_summary = summary.map(str::to_owned);
    update.overview_markdown = overview.map(str::to_owned);
    let _: SaveReceipt =
      msgpack(post(&app, &path, Some(&owner), &update).await)
        .await;
    for query in ["本文", "森の資料"] {
      let found = search(&app, &owner, query, Some(&ws)).await;
      assert_eq!(found.len(), 1);
      assert_eq!(found[0].snippet, expected);
      if query == "本文" {
        assert_eq!(found[0].anchor, body.anchor);
        assert_eq!(found[0].field, "body");
      }
    }
    assert!(
      search(&app, &owner, "旧概", None).await.is_empty()
    );
    assert_eq!(
      search(&app, &owner, "谷の", None).await.len(),
      usize::from(base != "2")
    );
    assert_eq!(
      search(&app, &owner, "森の精", None).await.len(),
      usize::from(base == "0")
    );
    assert!(
      search(&app, &owner, "精霊", None).await.is_empty()
    );
    assert!(
      search(&app, &owner, "https", None).await.is_empty()
    );
  }
  let before = store.scan(&ns.index()).await.unwrap();
  reindex(&store, &owner, MAX_BYTES).await.unwrap();
  assert_eq!(store.scan(&ns.index()).await.unwrap(), before);
}

#[tokio::test]
async fn legacy_receipt_is_read_only_and_scoped_to_owner_and_target()
 {
  use sha2::{Digest, Sha256};
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("writer");
  let stranger = user("other");
  let ns = namespace(&owner);
  let key = parse_key(MONEY).unwrap();
  let mut batch = Batch::default();
  let ws = add_workshop(&mut batch, &owner, "Workshop");
  let mut book = entry(Kind::Book, "Tables", Some(&ws));
  book.key = MONEY.into();
  add_entry(&mut batch, ns, book.clone(), 0);
  let receipt = SaveReceipt {
    entry: book,
    revision: "6".into(),
  };
  put(
    &mut batch,
    ns.receipt(&format!(
      "{:x}",
      Sha256::digest(b"old-table-save")
    )),
    encode(
      &json!({"receipt":receipt,"fingerprint":vec![0u8; 32]}),
    )
    .unwrap(),
  );
  assert!(store.commit(batch).await.unwrap());
  let app = writer_app(&store, MAX_BYTES);
  let path = format!(
    "/documents/{key}/edit-receipt?mode=update&request_id=old-table-save"
  );
  let before = store.scan("documents/").await.unwrap();
  let result: SaveReceipt =
    msgpack(get(&app, &path, Some(&owner)).await).await;
  assert_eq!(result, receipt);
  assert_eq!(
    get(&app, &path, Some(&stranger)).await.status(),
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    get(&app, &path.replace("update", "create"), Some(&owner))
      .await
      .status(),
    StatusCode::CONFLICT
  );
  assert_eq!(
    get(
      &app,
      &path.replace("old-table-save", "not-sent"),
      Some(&owner)
    )
    .await
    .status(),
    StatusCode::NO_CONTENT
  );
  let mut old = json!({"request_id":"old-table-save","base_revision":"0","body":sample_body("v9")});
  old["body"]["schema_version"] = json!(4);
  assert_eq!(
    post(
      &app,
      &format!("/documents/{key}/edit"),
      Some(&owner),
      &old
    )
    .await
    .status(),
    StatusCode::BAD_REQUEST
  );
  assert_eq!(store.scan("documents/").await.unwrap(), before);
}

#[tokio::test]
async fn v9_promotes_only_on_body_writes_and_old_retries_cannot_erase_functions()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("writer");
  let ns = namespace(&owner);
  let mut batch = Batch::default();
  let ws = add_workshop(&mut batch, &owner, "WorkShop");
  let book = entry(Kind::Book, "書名", Some(&ws));
  let key = parse_key(&book.key).unwrap();
  add_entry(&mut batch, ns, book.clone(), 0);
  let mut original =
    serde_json::to_value(sample_body("旧本文")).unwrap();
  original["schema_version"] = json!(9);
  let legacy: Document =
    serde_json::from_value(original).unwrap();
  let bytes = pack(&legacy).unwrap();
  put(&mut batch, ns.body(key), bytes.clone());
  assert!(store.commit(batch).await.unwrap());
  let app = writer_app(&store, MAX_BYTES);
  let path = format!("/documents/{key}/edit");
  let title = change("0", Some("改題"), None);
  let _: SaveReceipt =
    msgpack(post(&app, &path, Some(&owner), &title).await)
      .await;
  let read: EditSnapshot<Document> =
    msgpack(get(&app, &path, Some(&owner)).await).await;
  assert_eq!(read.body.as_ref(), Some(&legacy));
  assert_eq!(
    store.get(&ns.body(key)).await.unwrap(),
    Some(bytes)
  );
  assert_eq!(
    store.get(&ns.working_body(key)).await.unwrap(),
    None
  );

  let old = change("1", None, Some(legacy.clone()));
  let receipt: SaveReceipt =
    msgpack(post(&app, &path, Some(&owner), &old).await).await;
  let promoted: EditSnapshot<Document> =
    msgpack(get(&app, &path, Some(&owner)).await).await;
  assert_eq!(
    promoted.body,
    Some(legacy.clone().into_current())
  );
  let formula = from_mock(&book.key, &serde_json::to_vec(&json!({
    "schema_version":10, "doc-root":{"type":"section","heading":{"level":1,"title":"関数"},
      "children":[{"type":"table","header":{"metadata":{},"settings":{}},
        "body":{"rows":[{"type":"table_row","cols":[{"type":"function_cell",
          "formula":{"language_version":1,"source":" 1 + 2 "}}]}]}}]}
  })).unwrap()).unwrap();
  let new =
    change(&promoted.revision, None, Some(formula.clone()));
  let latest: SaveReceipt =
    msgpack(post(&app, &path, Some(&owner), &new).await).await;
  let retry: SaveReceipt =
    msgpack(post(&app, &path, Some(&owner), &old).await).await;
  assert_eq!(retry, receipt);
  let stale =
    change(&latest.revision, None, Some(legacy.clone()));
  assert_eq!(
    post(&app, &path, Some(&owner), &stale).await.status(),
    StatusCode::BAD_REQUEST
  );
  let final_body: EditSnapshot<Document> =
    msgpack(get(&app, &path, Some(&owner)).await).await;
  assert_eq!(final_body.body, Some(formula));
  assert_eq!(final_body.revision, latest.revision);

  let create = CreatePage {
    short_summary: None,
    overview_markdown: None,
    parent_key: book.key.clone(),
    request_id: Uuid::now_v7().to_string(),
    id: None,
    title: "旧端末から新規作成".into(),
    body: legacy.clone(),
  };
  let child: SaveReceipt =
    msgpack(post(&app, "/pages", Some(&owner), &create).await)
      .await;
  let created: EditSnapshot<Document> = msgpack(
    get(
      &app,
      &format!("/documents/{}/edit", child.entry.key),
      Some(&owner),
    )
    .await,
  )
  .await;
  assert_eq!(created.body, Some(legacy.into_current()));
}

pub(super) fn reference_body(
  source: &str,
  export: Uuid,
) -> serde_json::Value {
  json!({
    "schema_version":11,
    "metadata":{
      "links":[{"href":format!("sarcdoc:{source}")}],
      "exports":[{"id":export,"name":"範囲","target":{
        "kind":"blocks","parent":"AAAAAAAAAAA","keys":["AAAAAAAAAAE"]
      }}]
    },
    "doc-root":{
      "type":"section","anchor":"AAAAAAAAAAA","heading":{"level":1,"title":"原文"},
      "children":[
        {"type":"paragraph","key":"AAAAAAAAAAE","children":[]},
        {"type":"block_reference","key":"AAAAAAAAAAI",
         "ref":{"kind":"import","document":source,"export_id":export}},
        {"type":"block_reference","key":"AAAAAAAAAAM","ref":{"kind":"index"}}
      ]
    }
  })
}

#[tokio::test]
async fn reference_writes_inherit_lists_independently_and_revalidate_ranges()
 {
  for schema in [11, 12, 13] {
    check_reference_writes(schema).await;
  }
}

async fn check_reference_writes(schema: u8) {
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("writer");
  seed_sprites(&store, &owner, MAX_BYTES).await.unwrap();
  let app = writer_app(&store, MAX_BYTES);
  let create_page = async |data: &serde_json::Value| {
    post(&app, "/pages", Some(&owner), data).await
  };
  let mut original =
    reference_body(&Uuid::now_v7().to_string(), Uuid::now_v7());
  if schema == 13 {
    original = range_bodies(CULTURE, MONEY).0;
  }
  original["schema_version"] = json!(schema);
  let create = json!({"request_id":"create","parent_key":BOOK,"title":"新規","body":original});
  let created: SaveReceipt =
    msgpack(create_page(&create).await).await;
  let path = format!("/documents/{}/edit", created.entry.key);
  let save = async |id: &str,
                    base: &str,
                    body: &serde_json::Value| {
    let data =
      json!({"request_id":id,"base_revision":base,"body":body});
    post(&app, &path, Some(&owner), &data).await
  };
  let snapshot = || async {
    let data: EditSnapshot<Document> =
      msgpack(get(&app, &path, Some(&owner)).await).await;
    json!(data.body)
  };
  assert_eq!(snapshot().await, original);
  let mut body = original.clone();
  body.as_object_mut().unwrap().remove("metadata");
  body["doc-root"]["heading"]["title"] = json!("改題");
  let saved: SaveReceipt =
    msgpack(save("inherit", &created.revision, &body).await)
      .await;
  assert_eq!(
    snapshot().await["metadata"],
    original["metadata"]
  );

  let mut invalid = body.clone();
  invalid["doc-root"]["children"][0]["key"] =
    json!("AAAAAAAAAAo");
  invalid["metadata"] = json!({"links":[]});
  assert_eq!(
    save("missing", &saved.revision, &invalid)
      .await
      .status(),
    StatusCode::BAD_REQUEST
  );
  let mut clear_links = body.clone();
  clear_links["metadata"] = json!({"links":[]});
  let cleared: SaveReceipt =
    msgpack(save("links", &saved.revision, &clear_links).await)
      .await;
  assert_eq!(
    snapshot().await["metadata"],
    json!({"links":[],"exports":original["metadata"]["exports"]})
  );

  body["metadata"] =
    json!({"links":original["metadata"]["links"]});
  let restored: SaveReceipt =
    msgpack(save("restore", &cleared.revision, &body).await)
      .await;
  invalid["metadata"] = json!({"exports":[]});
  let done: SaveReceipt =
    msgpack(save("clear", &restored.revision, &invalid).await)
      .await;
  let mut expected = invalid.clone();
  expected["metadata"]["links"] =
    original["metadata"]["links"].clone();
  assert_eq!(snapshot().await, expected);
  let retry: SaveReceipt =
    msgpack(create_page(&create).await).await;
  assert_eq!(retry, created);
  for field in ["exports", "reference"] {
    let mut changed = create.clone();
    if field == "exports" {
      changed["body"]["metadata"]["exports"][0]["name"] =
        json!("変更");
    } else {
      changed["body"]["doc-root"]["children"][1]["ref"]["export_id"] =
        json!(Uuid::now_v7());
    }
    assert_eq!(
      create_page(&changed).await.status(),
      StatusCode::CONFLICT
    );
  }
  for version in 9..schema {
    let mut old = json!(sample_body("旧版"));
    old["schema_version"] = json!(version);
    assert_eq!(
      save("older", &done.revision, &old).await.status(),
      StatusCode::BAD_REQUEST
    );
  }
  let title = change(&done.revision, Some("表題"), None);
  let _: SaveReceipt =
    msgpack(post(&app, &path, Some(&owner), &title).await)
      .await;
  assert_eq!(snapshot().await, expected);
}

/// A source and a consumer with forward, self, expired and external retrievals.
pub(super) fn range_bodies(
  consumer: &str,
  source: &str,
) -> (serde_json::Value, serde_json::Value) {
  let target = json!({"kind":"range","parent":"AAAAAAAAAAE",
    "start":{"key":"AAAAAAAAAAQ","offset":1},"end":{"key":"AAAAAAAAAAQ","offset":2}});
  let mut original =
    reference_body(source, parse_key(BOOK).unwrap());
  original["schema_version"] = json!(13);
  original["metadata"]["exports"][0]["target"] = target.clone();
  original["doc-root"]["children"][0]["children"] = json!([{"type":"text","key":"AAAAAAAAAAQ","text":"甲乙丙"}]);
  let source_body: Document =
    serde_json::from_value(original.clone()).unwrap();
  let range = serde_json::from_value(target.clone()).unwrap();
  let mut body = original.clone();
  // Same keys and offsets, different partial-leaf text. Checking a
  // forward reference against the consumer itself must fail.
  body["doc-root"]["children"][0]["children"][0]["text"] =
    json!("別の文");
  let consumer_body: Document =
    serde_json::from_value(body.clone()).unwrap();
  let basis = |key| {
    let doc = if key == consumer {
      &consumer_body
    } else {
      &source_body
    };
    doc
      .range_basis(parse_key(key).unwrap(), &range)
      .unwrap()
  };
  let children = body["doc-root"]["children"][0]["children"]
    .as_array_mut()
    .unwrap();
  for (key, document, proof) in [
    ("AAAAAAAAAAU", source, basis(source)),
    ("AAAAAAAAAAY", consumer, basis(consumer)),
    ("AAAAAAAAAAc", source, "0".repeat(64)),
    ("AAAAAAAAAAg", BOOK, basis(BOOK)),
  ] {
    children.push(json!({"type":"inline_reference","key":key,"ref":{
      "kind":"retrieve","document":document,"target":target,"basis":proof
    }}));
  }
  children.push(json!({"type":"inline_reference","key":"AAAAAAAAAAk",
    "ref":{"kind":"import","document":source,"export_id":BOOK}}));
  (body, original)
}
