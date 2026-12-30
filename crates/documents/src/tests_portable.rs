use super::{
  editor::{header, post, sample_body, writer_app},
  order::tree,
  *,
};
use serde_json::Value;
use sousarc_document_archive::{Archive, Item, codec};
use sousarc_model::{EditSnapshot, external::DocumentLink};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use std::io::{Read, Seek};

#[path = "tests_portable/body.rs"]
mod body;

const READER_ORIGIN: &str = "https://reader.example.test";

struct Fixture {
  routes: Router,
  owner: User,
  workshop: String,
  store: SharedStore,
  _dir: tempfile::TempDir,
}

impl Fixture {
  async fn new() -> Self {
    Self::at(READER_ORIGIN).await
  }

  async fn at(public_base: &str) -> Self {
    let store: SharedStore = Arc::new(Memory::default());
    Self::with_store(public_base, store).await
  }

  async fn with_store(
    public_base: &str,
    store: SharedStore,
  ) -> Self {
    let owner = user("owner");
    let dir = tempfile::tempdir().unwrap();
    let images = sousarc_images::ImageService::start(
      store.clone(),
      Default::default(),
      dir.path(),
    )
    .unwrap();
    let routes =
      writer_app(&store, MAX_BYTES).merge(Router::new().nest(
        "/api/v1",
        crate::transfer_router(
          store.clone(),
          MAX_BYTES,
          images,
          Default::default(),
          public_base.into(),
        ),
      ));
    seed_sprites(&store, &owner, MAX_BYTES).await.unwrap();
    let workshop =
      workshops(&routes, &owner).await[0].key.clone();
    Self {
      routes,
      owner,
      workshop,
      store,
      _dir: dir,
    }
  }

  async fn request(
    &self,
    path: &str,
    actor: &User,
    body: Vec<u8>,
    mime: &str,
  ) -> Response {
    let req = Request::post(format!("/api/v1{path}"))
      .extension(actor.clone())
      .header(header::CONTENT_TYPE, mime)
      .body(Body::from(body))
      .unwrap();
    let res = self.routes.clone().oneshot(req).await.unwrap();
    assert_eq!(
      res.headers()[header::CACHE_CONTROL],
      "no-store"
    );
    res
  }

  async fn send(
    &self,
    path: &str,
    data: Value,
    status: StatusCode,
  ) -> Value {
    let res = self
      .request(
        path,
        &self.owner,
        serde_json::to_vec(&data).unwrap(),
        "application/json",
      )
      .await;
    let code = res.status();
    let body =
      to_bytes(res.into_body(), MAX_BYTES).await.unwrap();
    assert_eq!(code, status);
    serde_json::from_slice(&body).unwrap()
  }

  async fn upload(&self, bytes: Vec<u8>) -> String {
    let res = self
      .request(
        "/document-uploads",
        &self.owner,
        bytes,
        "application/octet-stream",
      )
      .await;
    assert_eq!(res.status(), StatusCode::OK);
    let data: Value = serde_json::from_slice(
      &to_bytes(res.into_body(), MAX_BYTES).await.unwrap(),
    )
    .unwrap();
    format!(
      "/document-uploads/{}",
      data["id"].as_str().unwrap()
    )
  }

  async fn prepare(
    &self,
    url: &str,
    target: Option<&str>,
    decisions: Value,
  ) -> Value {
    self.send(&format!("{url}/preview"),json!({"workshop_key":self.workshop,"target_key":target,"decisions":decisions}),StatusCode::OK).await
  }
}

fn payload(entries: Vec<Item>) -> Vec<u8> {
  let mut file = tempfile::tempfile().unwrap();
  codec::write(
    &mut file,
    &Archive {
      entries,
      images: vec![],
    },
    MAX_BYTES,
  )
  .unwrap();
  file.rewind().unwrap();
  let mut data = vec![];
  file.read_to_end(&mut data).unwrap();
  data
}

fn item(entry: Entry) -> Item {
  Item {
    lineage: parse_key(&entry.key).unwrap(),
    entry,
    bases: vec![Uuid::now_v7()],
    short_summary: None,
    overview_markdown: None,
    tags: vec![],
    body: None,
  }
}

fn apply(plan: &Value) -> Value {
  json!({"plan_id":plan["plan_id"],"request_id":Uuid::now_v7()})
}

async fn head(
  f: &Fixture,
  path: &str,
  user: &User,
) -> Response {
  let req = Request::head(format!("/api/v1{path}"))
    .extension(user.clone())
    .body(Body::empty())
    .unwrap();
  f.routes.clone().oneshot(req).await.unwrap()
}

#[tokio::test]
async fn logged_publication_survives_disconnection_and_lost_commit_reply()
 {
  use sousarc_logging::{Operation, Outcome, Stage};
  use tokio::{
    sync::Notify,
    time::{Duration, timeout},
  };

  #[derive(Default)]
  struct Gate {
    store: Memory,
    reached: Notify,
    release: Notify,
  }
  #[async_trait]
  impl Store for Gate {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
      self.store.get(key).await
    }
    async fn scan(&self, prefix: &str) -> Result<Vec<Record>> {
      self.store.scan(prefix).await
    }
    async fn commit_before(
      &self,
      batch: Batch,
      expires: Option<u64>,
    ) -> Result<bool> {
      if batch.writes.iter().any(|(key, _)| {
        key.starts_with("documents/receipt/")
          && key.contains("/transfer/")
      }) {
        self.reached.notify_one();
        self.release.notified().await;
        assert!(
          self.store.commit_before(batch, expires).await?
        );
        anyhow::bail!("K09_PRIVATE_commit_reply")
      }
      self.store.commit_before(batch, expires).await
    }
  }
  timeout(Duration::from_secs(5), async {
    let gate = Arc::new(Gate::default());
    let f = Fixture::with_store(READER_ORIGIN, gate.clone()).await;
    let ticket = f.send("/document-downloads", json!({"key":MONEY,"format":"ssdf"}), StatusCode::OK).await;
    let path = format!("/document-downloads/{}", ticket["id"].as_str().unwrap());
    let response = get(&f.routes, &path, Some(&f.owner)).await;
    let bytes = to_bytes(response.into_body(), MAX_BYTES).await.unwrap();
    let url = f.upload(bytes.to_vec()).await;
    let request = apply(&f.prepare(&url, Some(MONEY), json!([])).await);
    let path = format!("{url}/apply");
    let (ctx, sink) = crate::observe::tests::capture();
    ctx.clone().scope(async {
      tokio::select! {
        _ = gate.reached.notified() => {}
        _ = f.send(&path, request.clone(), StatusCode::OK) => panic!("publication should be pending"),
      }
    }).await;
    assert!(sink.rows(Operation::DocumentImport).is_empty());
    gate.release.notify_one();
    while sink.rows(Operation::DocumentImport).is_empty() {
      tokio::time::sleep(Duration::from_millis(2)).await;
    }
    let rows = sink.rows(Operation::DocumentImport);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].stage, Some(Stage::Confirmed));
    assert_eq!(rows[0].trace_id, ctx.trace_id());
    assert_eq!(rows[0].parent_span_id, Some(ctx.span_id()));
    assert_eq!(rows[0].outcome, Some(Outcome::Success));
    let replay = f.send(&path, request, StatusCode::OK).await;
    assert_eq!(replay["entry"]["parent"], MONEY);
  }).await.unwrap();
}

#[tokio::test]
async fn logged_download_and_import_distinguish_ticket_body_and_replay()
 {
  use sousarc_logging::{Code, Operation, Outcome, Stage};
  let f = Fixture::new().await;
  let (ctx, sink) = crate::observe::tests::capture();
  let (path, bytes) = ctx
    .clone()
    .scope(async {
      let ticket = f
        .send(
          "/document-downloads",
          json!({"key":MONEY,"format":"ssdf"}),
          StatusCode::OK,
        )
        .await;
      let path = format!(
        "/document-downloads/{}",
        ticket["id"].as_str().unwrap()
      );
      let res = head(&f, &path, &f.owner).await;
      assert_eq!(res.status(), StatusCode::OK);
      assert!(sink.rows(Operation::DocumentExport).is_empty());
      let response =
        get(&f.routes, &path, Some(&f.owner)).await;
      assert_eq!(response.status(), StatusCode::OK);
      (path, response.into_body())
    })
    .await;
  drop(bytes);
  let rows = sink.rows(Operation::DocumentExport);
  assert_eq!(rows.len(), 2);
  assert_eq!(rows[0].stage, Some(Stage::Commit));
  assert_eq!(rows[1].code, Some(Code::BodyInterrupted));
  assert_eq!(rows[1].trace_id, ctx.trace_id());
  assert_eq!(
    get(&f.routes, &path, Some(&f.owner)).await.status(),
    StatusCode::NOT_FOUND
  );

  ctx
    .clone()
    .scope(async {
      let ticket = f
        .send(
          "/document-downloads",
          json!({"key":MONEY,"format":"ssdf"}),
          StatusCode::OK,
        )
        .await;
      let path = format!(
        "/document-downloads/{}",
        ticket["id"].as_str().unwrap()
      );
      let response =
        get(&f.routes, &path, Some(&f.owner)).await;
      let bytes = to_bytes(response.into_body(), MAX_BYTES)
        .await
        .unwrap();
      let url = f.upload(bytes.to_vec()).await;
      let plan = f.prepare(&url, Some(MONEY), json!([])).await;
      let apply_path = format!("{url}/apply");
      let request = apply(&plan);
      let saved = f
        .send(&apply_path, request.clone(), StatusCode::OK)
        .await;
      let replay =
        f.send(&apply_path, request, StatusCode::OK).await;
      assert_eq!(saved, replay);
    })
    .await;
  let rows = sink.rows(Operation::DocumentImport);
  assert_eq!(rows.len(), 2);
  assert_eq!(rows[0].stage, Some(Stage::Commit));
  assert_eq!(rows[1].stage, Some(Stage::Reused));
  for row in rows {
    assert_eq!(row.parent_span_id, Some(ctx.span_id()));
    assert_eq!(row.trace_id, ctx.trace_id());
    assert_eq!(row.outcome, Some(Outcome::Success));
  }
  let rows = sink.rows(Operation::DocumentExport);
  assert_eq!(rows.len(), 4);
  assert_eq!(rows[3].stage, Some(Stage::Body));
  assert_eq!(rows[3].outcome, Some(Outcome::Success));
}

#[tokio::test]
async fn download_head_checks_ownership_without_consuming_the_ticket()
 {
  let f = Fixture::new().await;
  let ticket = f
    .send(
      "/document-downloads",
      json!({"key":MONEY,"format":"ssdf"}),
      StatusCode::OK,
    )
    .await;
  let path = format!(
    "/document-downloads/{}",
    ticket["id"].as_str().unwrap()
  );
  assert_eq!(
    head(&f, &path, &user("other")).await.status(),
    StatusCode::NOT_FOUND
  );
  let mut heads = Vec::new();
  for _ in 0..2 {
    let response = head(&f, &path, &f.owner).await;
    assert_eq!(response.status(), StatusCode::OK);
    heads.push(response.headers().clone());
    assert!(
      to_bytes(response.into_body(), 0)
        .await
        .unwrap()
        .is_empty()
    );
  }
  let response = get(&f.routes, &path, Some(&f.owner)).await;
  assert_eq!(response.status(), StatusCode::OK);
  for headers in heads {
    for name in [
      header::CONTENT_LENGTH,
      header::CONTENT_TYPE,
      header::CONTENT_DISPOSITION,
      header::CACHE_CONTROL,
    ] {
      assert_eq!(headers[&name], response.headers()[&name]);
    }
  }
  let length = response.headers()[header::CONTENT_LENGTH]
    .to_str()
    .unwrap()
    .parse::<usize>()
    .unwrap();
  assert!(length > 0);
  assert_eq!(
    to_bytes(response.into_body(), MAX_BYTES)
      .await
      .unwrap()
      .len(),
    length
  );
  assert_eq!(
    head(&f, &path, &f.owner).await.status(),
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    get(&f.routes, &path, Some(&f.owner)).await.status(),
    StatusCode::NOT_FOUND
  );
}

#[tokio::test]
async fn tickets_are_private_one_shot_and_stale_plans_cannot_commit()
 {
  let f = Fixture::new().await;
  let stranger = user("other");
  let params = json!({"key":MONEY,"format":"ssdf"});
  let res = f
    .request(
      "/document-downloads",
      &stranger,
      serde_json::to_vec(&params).unwrap(),
      "application/json",
    )
    .await;
  assert_eq!(res.status(), StatusCode::NOT_FOUND);
  let ticket = f
    .send("/document-downloads", params, StatusCode::OK)
    .await;
  let path = format!(
    "/document-downloads/{}",
    ticket["id"].as_str().unwrap()
  );
  assert_eq!(
    get(&f.routes, &path, Some(&stranger)).await.status(),
    StatusCode::NOT_FOUND
  );
  let res = get(&f.routes, &path, Some(&f.owner)).await;
  assert!(
    res.headers()[header::CONTENT_DISPOSITION]
      .to_str()
      .unwrap()
      .contains(".sarcpage")
  );
  let bytes =
    to_bytes(res.into_body(), MAX_BYTES).await.unwrap();
  assert_eq!(
    get(&f.routes, &path, Some(&f.owner)).await.status(),
    StatusCode::NOT_FOUND
  );
  let url = f.upload(bytes.to_vec()).await;
  let preview = format!("{url}/preview");
  let request =
    json!({"workshop_key":f.workshop,"target_key":BOOK});
  let res = f
    .request(
      &preview,
      &stranger,
      serde_json::to_vec(&request).unwrap(),
      "application/json",
    )
    .await;
  assert_eq!(res.status(), StatusCode::NOT_FOUND);
  f.send(
    &preview,
    json!({"workshop_key":f.workshop}),
    StatusCode::BAD_REQUEST,
  )
  .await;
  f.send(
    &preview,
    json!({"workshop_key":Uuid::now_v7(),"target_key":BOOK}),
    StatusCode::NOT_FOUND,
  )
  .await;
  let first = f.prepare(&url, Some(MONEY), json!([])).await;
  let next = f.prepare(&url, Some(MONEY), json!([])).await;
  assert_ne!(first["plan_id"], next["plan_id"]);
  let path = format!("{url}/apply");
  f.send(&path, apply(&first), StatusCode::CONFLICT).await;
  let mut batch = Batch::default();
  crate::catalog::advance(&mut batch, namespace(&f.owner));
  assert!(f.store.commit(batch).await.unwrap());
  let before = f.store.scan("documents/").await.unwrap();
  f.send(&path, apply(&next), StatusCode::CONFLICT).await;
  assert_eq!(before, f.store.scan("documents/").await.unwrap());
  let updated = f.prepare(&url, Some(MONEY), json!([])).await;
  let request = apply(&updated);
  let (a, b) = tokio::join!(
    f.send(&path, request.clone(), StatusCode::OK),
    f.send(&path, request, StatusCode::OK)
  );
  assert_eq!(a, b);
  assert_eq!(a["entry"]["parent"], MONEY);
  assert_ne!(a["entry"]["key"], MONEY);
}

#[tokio::test]
async fn page_archive_keeps_formula_sources_and_local_table_keys()
 {
  let f = Fixture::new().await;
  let original: Document = serde_json::from_value(json!({
    "schema_version":10, "doc-root":{
      "type":"section", "anchor":"AAAAAAAAAAE",
      "heading":{"level":1,"title":"集計"},
      "children":[
        {"type":"table","header":{"metadata":{"key":"people0000A"},"settings":{}},
         "body":{"rows":[{"type":"table_row","key":"dataRow000A","cols":[
           {"type":"table_cell","key":"ageCell000A","children":[
             {"type":"text","key":"ageText000A","text":"24"}]}]}]}},
        {"type":"table","header":{"metadata":{"key":"other00000A"},"settings":{}},
         "body":{"rows":[{"type":"table_row","key":"tripRow000A","cols":[
           {"type":"function_cell","key":"doubled000A","formula":{"language_version":1,
             "source":"  cell_ref(table(\"people0000A\"), 0, 0).number() * 2  "}}]}]}}
      ]}})).unwrap();
  let path = format!("/documents/{MONEY}/edit");
  let data: EditSnapshot<Document> =
    msgpack(get(&f.routes, &path, Some(&f.owner)).await).await;
  let update = json!({"request_id":Uuid::now_v7(),"base_revision":data.revision,"body":original});
  let saved =
    post(&f.routes, &path, Some(&f.owner), &update).await;
  assert_eq!(saved.status(), StatusCode::OK);
  let ticket = f
    .send(
      "/document-downloads",
      json!({"key":MONEY,"format":"ssdf"}),
      StatusCode::OK,
    )
    .await;
  let download = format!(
    "/document-downloads/{}",
    ticket["id"].as_str().unwrap()
  );
  let bytes = get(&f.routes, &download, Some(&f.owner)).await;
  let bytes =
    to_bytes(bytes.into_body(), MAX_BYTES).await.unwrap();
  let url = f.upload(bytes.to_vec()).await;
  let plan = f.prepare(&url, Some(MONEY), json!([])).await;
  let done = f
    .send(&format!("{url}/apply"), apply(&plan), StatusCode::OK)
    .await;
  let key = done["entry"]["key"].as_str().unwrap();
  assert_ne!(key, MONEY);
  let restored: EditSnapshot<Document> = msgpack(
    get(
      &f.routes,
      &format!("/documents/{key}/edit"),
      Some(&f.owner),
    )
    .await,
  )
  .await;
  let body = restored.body.unwrap();
  assert_eq!(body, original);
  let values =
    serde_json::to_value(body.evaluate_functions()).unwrap();
  assert_eq!(values["doubled000A"]["text"], "48");
}

#[tokio::test]
async fn maps_links_and_tag_dependencies_in_both_directions() {
  let f = Fixture::new().await;
  let mut page = item(entry(Kind::Page, "資料原稿", None));
  let mut tag =
    item(entry(Kind::Tag, "未登録の公開タグ", None));
  tag.entry.scope = Some(Scope::Global);
  let key = tag.lineage;
  page.tags.push(key);
  let mut body = sample_body("内側");
  body
    .set_explicit_links(vec![DocumentLink {
      href: format!("sarcdoc:{key}#AAAAAAAAAAA"),
      label: Some("引用".into()),
    }])
    .unwrap();
  page.body = Some(body);
  page.overview_markdown =
    Some(format!("[概要](sarcdoc:{key})"));
  let url = f.upload(payload(vec![page, tag])).await;
  let plan = f.prepare(&url, Some(BOOK), json!([])).await;
  assert_eq!(plan["items"][1]["entry"]["scope"], "book");
  let tag = plan["items"][1]["entry"]["key"].as_str().unwrap();
  assert_ne!(tag, key.to_string());
  let done = f
    .send(&format!("{url}/apply"), apply(&plan), StatusCode::OK)
    .await;
  let page = done["entry"]["key"].as_str().unwrap();
  let data: EditSnapshot<Document> = msgpack(
    get(
      &f.routes,
      &format!("/documents/{page}/edit"),
      Some(&f.owner),
    )
    .await,
  )
  .await;
  assert_eq!(
    data.body.unwrap().explicit_links()[0].href,
    format!("sarcdoc:{tag}#AAAAAAAAAAA")
  );
  assert_eq!(
    data.overview_markdown,
    Some(format!("[概要](sarcdoc:{tag})"))
  );
  let assigned = header(&f.routes, &f.owner, page).await.tags;
  assert_eq!(assigned[0].key, tag);
  assert_eq!(assigned[0].parent.as_deref(), Some(BOOK));
  let ticket = f
    .send(
      "/document-downloads",
      json!({"key":page,"format":"ssdf"}),
      StatusCode::OK,
    )
    .await;
  assert_eq!(ticket["tags"], 1);
}

#[tokio::test]
async fn reused_global_tag_before_pages_preserves_book_id_reservations()
 {
  let f = Fixture::new().await;
  let mut global = entry(Kind::Tag, "共有資料", None);
  global.scope = Some(Scope::Global);
  let mut batch = Batch::default();
  add_entry(&mut batch, Namespace::Global, global.clone(), 0);
  assert!(f.store.commit(batch).await.unwrap());

  let mut book = entry(Kind::Book, "転送対象", None);
  book.key = BOOK.into();
  let mut book = item(book);
  let tag = item(global);
  book.tags.push(tag.lineage);
  // The existing sprites-money is nested under another page in this Book.
  let mut page = entry(Kind::Page, "新しい直下ページ", None);
  page.parent = Some(BOOK.into());
  page.id = Some("sprites-money".into());
  let url =
    f.upload(payload(vec![book, tag, item(page)])).await;
  let plan = f
    .prepare(
      &url,
      None,
      json!([{"source":BOOK,"action":"keep"}]),
    )
    .await;
  assert_eq!(plan["items"][1]["entry"]["scope"], "global");
  assert_eq!(
    plan["items"][2]["entry"]["id"],
    "sprites-money-2"
  );
  let done = f
    .send(&format!("{url}/apply"), apply(&plan), StatusCode::OK)
    .await;
  assert_eq!(done["count"], 1);
}

#[tokio::test]
async fn duplicate_without_a_base_needs_a_choice_and_copy_reserves_ids()
 {
  let f = Fixture::new().await;
  let original = tree(&f.routes, &f.owner, &f.workshop)
    .await
    .entries
    .into_iter()
    .find(|e| e.key == BOOK)
    .unwrap();
  let mut source = entry(Kind::Book, &original.title, None);
  source.id = original.id.clone();
  let key = source.key.clone();
  let url = f.upload(payload(vec![item(source)])).await;
  let plan = f.prepare(&url, None, json!([])).await;
  assert_eq!(plan["items"][0]["action"], "conflict");
  assert_eq!(plan["items"][0]["can_merge"], false);
  assert!(plan["plan_id"].is_null());
  for (action, target) in [("merge", BOOK), ("replace", MONEY)]
  {
    f.send(&format!("{url}/preview"),json!({"workshop_key":f.workshop,"decisions":[{"source":key,"action":action,"target":target}]}),StatusCode::BAD_REQUEST).await;
  }
  let plan = f
    .prepare(
      &url,
      None,
      json!([{"source":key,"action":"copy","title":"別冊"}]),
    )
    .await;
  let done = f
    .send(&format!("{url}/apply"), apply(&plan), StatusCode::OK)
    .await;
  assert_eq!(done["entry"]["title"], "別冊");
  assert_eq!(
    done["entry"]["id"],
    format!("{}-2", original.id.as_deref().unwrap())
  );
  assert_eq!(
    header(&f.routes, &f.owner, BOOK).await.entry,
    original
  );
}
