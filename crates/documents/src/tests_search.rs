use super::{
  editor::{post, sample_body, writer_app},
  order::member,
  *,
};
use crate::catalog::{WorkingEntry, WorkingVersion, advance};
use serde_json::Value;
use sousarc_model::{MovePage, MovePageReceipt, PagePlacement};
use sousarc_search::{
  SearchDocument, SearchRequest, SearchResponse, VECTOR_MODEL,
};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[path = "tests_search_resolved.rs"]
mod resolved;

async fn post_search(
  app: &Router,
  owner: Option<&User>,
  payload: Value,
) -> Response {
  let mut req = Request::builder()
    .method("QUERY")
    .uri("/api/v1/search")
    .header(header::CONTENT_TYPE, "application/json")
    .body(Body::from(payload.to_string()))
    .unwrap();
  if let Some(owner) = owner {
    req.extensions_mut().insert(owner.clone());
  }
  let response = app.clone().oneshot(req).await.unwrap();
  assert_eq!(
    response.headers()[header::CACHE_CONTROL],
    "no-store"
  );
  response
}

async fn json_response<T: DeserializeOwned>(
  response: Response,
) -> T {
  assert_eq!(response.status(), StatusCode::OK);
  assert_eq!(
    response.headers()[header::CONTENT_TYPE],
    "application/json"
  );
  let bytes =
    to_bytes(response.into_body(), MAX_BYTES).await.unwrap();
  serde_json::from_slice(&bytes).unwrap()
}

#[derive(serde::Deserialize)]
struct Snapshot {
  revision: String,
  documents: Vec<SearchDocument>,
}

async fn book_revision(
  app: &Router,
  owner: &User,
  book: &Entry,
) -> String {
  let result: Value = json_response(
    get(
      app,
      &format!("/search/books/{}/revision", book.key),
      Some(owner),
    )
    .await,
  )
  .await;
  result["revision"].as_str().unwrap().to_owned()
}

struct SearchFixture {
  owner: User,
  workshop: String,
  other_workshop: String,
  book: Entry,
  destination: Entry,
  page: Entry,
  scoped_tag: Entry,
  global_tag: Entry,
}

impl SearchFixture {
  async fn write(store: &SharedStore) -> Self {
    let mut batch = Batch::default();
    let owner = user("search-owner");
    let ns = namespace(&owner);
    let workshop = add_workshop(&mut batch, &owner, "scope");
    let other_workshop =
      add_workshop(&mut batch, &owner, "other");
    let book =
      member(Kind::Book, Some(&workshop), None, "検索Book");
    let destination =
      member(Kind::Book, Some(&workshop), None, "移動先");
    let page =
      member(Kind::Page, Some(&workshop), Some(&book), "旧題");
    let scoped_tag = member(
      Kind::Tag,
      Some(&workshop),
      Some(&book),
      "Book限定タグ",
    );
    let global_tag = member(
      Kind::Tag,
      None,
      None,
      &format!("公開札{}", owner.key),
    );
    for row in [&book, &destination, &page, &scoped_tag] {
      add_entry(&mut batch, ns, row.clone(), 0);
    }
    add_entry(
      &mut batch,
      Namespace::Global,
      global_tag.clone(),
      0,
    );
    let key = parse_key(&page.key).unwrap();
    put(
      &mut batch,
      ns.body(key),
      pack(&sample_body("旧本文")).unwrap(),
    );
    let mut working = page.clone();
    working.title = "新題".into();
    put(
      &mut batch,
      ns.working_entry(key),
      encode(&WorkingEntry {
        row: EntryRow {
          entry: working,
          order: 0,
          short_summary: None,
          overview_markdown: Some(
            "**要点** [参照](https://example.test/)".into(),
          ),
        },
        version: WorkingVersion {
          revision: 1,
          has_working_body: true,
        },
      })
      .unwrap(),
    );
    put(
      &mut batch,
      ns.working_body(key),
      pack(&sample_body("交換札の本文")).unwrap(),
    );
    advance(&mut batch, ns);
    advance(&mut batch, Namespace::Global);
    assert!(store.commit(batch).await.unwrap());
    Self {
      owner,
      workshop,
      other_workshop,
      book,
      destination,
      page,
      scoped_tag,
      global_tag,
    }
  }

  fn snapshot_path(&self) -> String {
    format!("/search/books/{}/snapshot", self.book.key)
  }
}

#[tokio::test]
async fn search_endpoint_contract_on_fjall() {
  let directory = tempfile::tempdir().unwrap();
  verify_search_endpoints(
    sousarc_fjall::open(&directory.path().join("documents"))
      .unwrap(),
  )
  .await;
}

#[tokio::test]
#[ignore = "requires a dedicated SOUSARC_TEST_POSTGRES_URL schema"]
async fn search_endpoint_contract_on_postgres() {
  let url = std::env::var("SOUSARC_TEST_POSTGRES_URL").unwrap();
  verify_search_endpoints(
    sousarc_postgres::open(&url).await.unwrap(),
  )
  .await;
}

async fn verify_search_endpoints(store: SharedStore) {
  let f = SearchFixture::write(&store).await;
  let app = writer_app(&store, MAX_BYTES);
  let owner = &f.owner;
  let other = user("other");
  let book_capabilities = format!(
    "/search/capabilities?book={}&workshop={}",
    f.book.key, f.workshop
  );
  for path in [
    &f.snapshot_path(),
    &book_capabilities,
    &format!("/search/books/{}/revision", f.book.key),
  ] {
    assert_eq!(
      get(&app, path, None).await.status(),
      StatusCode::UNAUTHORIZED
    );
    assert_eq!(
      get(&app, path, Some(&other)).await.status(),
      StatusCode::NOT_FOUND
    );
  }
  assert_eq!(
    post_search(&app, None, json!({"query": "交換札"}))
      .await
      .status(),
    StatusCode::UNAUTHORIZED
  );
  assert_eq!(
    post_search(
      &app,
      Some(&other),
      json!({"query": "交換札", "book": f.book.key})
    )
    .await
    .status(),
    StatusCode::NOT_FOUND
  );

  let cross: Value = json_response(
    get(&app, "/search/capabilities", Some(owner)).await,
  )
  .await;
  assert_eq!(
    cross,
    json!({
      "methods": ["exact", "prefix", "partial"],
      "preprocess": ["whitespace"],
      "dictionary": null,
    })
  );
  let scoped: Value = json_response(
    get(&app, &book_capabilities, Some(owner)).await,
  )
  .await;
  assert_eq!(
    scoped["methods"],
    json!([
      "exact", "prefix", "partial", "regex", "distance",
      "bm25", "vector"
    ])
  );
  assert_eq!(
    scoped["preprocess"],
    json!(["whitespace", "identity", "raw", "lines"])
  );
  assert_eq!(scoped["dictionary"], Value::Null);
  assert_eq!(scoped["vector_model"], VECTOR_MODEL);

  for invalid in [
    json!({"query": "交換札", "workshop": null, "book": null, "methods": {"regex": 1.0}}),
    json!({"query": "交換札", "preprocess": "identity"}),
    json!({"query": "交換札", "book": f.book.key, "preprocess": "lindera"}),
    json!({"query": "交換札", "condition": {"term": "要点"}}),
  ] {
    assert_eq!(
      post_search(&app, Some(owner), invalid).await.status(),
      StatusCode::BAD_REQUEST
    );
  }
  assert_eq!(
    post_search(&app, Some(owner), json!({"query":"交換札","book":f.book.key,"workshop": f.other_workshop})).await.status(),
    StatusCode::NOT_FOUND,
  );
  assert_eq!(
    get(
      &app,
      &format!(
        "/search/capabilities?book={}&workshop={}",
        f.book.key, f.other_workshop
      ),
      Some(owner)
    )
    .await
    .status(),
    StatusCode::NOT_FOUND
  );

  let snap: Snapshot = json_response(
    get(&app, &f.snapshot_path(), Some(owner)).await,
  )
  .await;
  assert_eq!(
    snap.revision,
    book_revision(&app, owner, &f.book).await
  );
  assert_eq!(
    snap
      .documents
      .iter()
      .map(|doc| doc.entry.key.as_str())
      .collect::<Vec<_>>(),
    [&f.book.key, &f.page.key, &f.scoped_tag.key],
  );
  let saved = &snap.documents[1];
  let header = editor::header(&app, owner, &f.page.key).await;
  assert_eq!(saved.entry, header.entry);
  assert_eq!(saved.snippet, header.summary.unwrap());
  assert_eq!(saved.snippet, "要点 参照");
  let body: Document = msgpack(
    get(
      &app,
      &format!("/documents/{}", f.page.key),
      Some(owner),
    )
    .await,
  )
  .await;
  for (field, anchor, text) in
    sousarc_ssdf::search_fields(&body)
  {
    assert!(saved.fragments.iter().any(
      |fragment| fragment.field == field
        && fragment.anchor.as_ref() == Some(&anchor)
        && fragment.text == text
    ));
  }

  let request = json!({
    "condition": {"and": [{"term":"交換札"}, {"not":{"term":"旧本文"}}]},
    "workshop": f.workshop,
    "book": f.book.key,
    "explain": true,
  });
  let result: Value = json_response(
    post_search(&app, Some(owner), request.clone()).await,
  )
  .await;
  let local = sousarc_search::run(
    &serde_json::from_value::<SearchRequest>(request).unwrap(),
    &snap.documents,
    None,
  )
  .unwrap();
  assert_eq!(result, serde_json::to_value(local).unwrap());
  assert_eq!(result["hits"][0]["entry"]["key"], f.page.key);
  assert_eq!(result["hits"][0]["field"], "body");
  let evidence = &result["hits"][0]["evidence"][0];
  let fragment = &saved.fragments
    [evidence["fragment"].as_u64().unwrap() as usize];
  let start = evidence["start"].as_u64().unwrap() as usize;
  let end = evidence["end"].as_u64().unwrap() as usize;
  assert_eq!(&fragment.text[start..end], "交換札");

  let outside: SearchResponse = json_response(
    post_search(&app, Some(&other), json!({"query": "交換札"}))
      .await,
  )
  .await;
  assert!(outside.hits.is_empty());
  let shared: SearchResponse = json_response(
    post_search(
      &app,
      Some(owner),
      json!({"query": f.global_tag.title, "workshop": f.workshop}),
    )
    .await,
  )
  .await;
  assert_eq!(shared.hits[0].entry, f.global_tag);
  let restricted: SearchResponse = json_response(
    post_search(
      &app,
      Some(owner),
      json!({"query": f.global_tag.title, "book": f.book.key}),
    )
    .await,
  )
  .await;
  assert!(restricted.hits.is_empty());

  let mut global_change = Batch::default();
  advance(&mut global_change, Namespace::Global);
  assert!(store.commit(global_change).await.unwrap());
  let new_revision = book_revision(&app, owner, &f.book).await;
  assert_ne!(new_revision, snap.revision);
  let _: MovePageReceipt = msgpack(
    post(
      &app,
      &format!("/workshops/{}/tree/move-page", f.workshop),
      Some(owner),
      &MovePage {
        source_key: f.page.key.clone(),
        source_parent_key: f.book.key.clone(),
        destination_parent_key: f.destination.key.clone(),
        placement: PagePlacement::Last,
        anchor_key: None,
        source_revision: "0".into(),
        destination_revision: "0".into(),
      },
    )
    .await,
  )
  .await;
  let moved: Snapshot = json_response(
    get(&app, &f.snapshot_path(), Some(owner)).await,
  )
  .await;
  assert_ne!(moved.revision, new_revision);
  assert!(
    !moved
      .documents
      .iter()
      .any(|doc| doc.entry.key == f.page.key)
  );
  let found: SearchResponse = json_response(
    post_search(
      &app,
      Some(owner),
      json!({"query": "交換札", "book": f.destination.key}),
    )
    .await,
  )
  .await;
  assert_eq!(
    found.hits[0].entry.parent.as_deref(),
    Some(f.destination.key.as_str())
  );
  let mut deletion = Batch::default();
  put(
    &mut deletion,
    namespace(owner)
      .deletion(parse_key(&f.destination.key).unwrap()),
    vec![],
  );
  advance(&mut deletion, namespace(owner));
  assert!(store.commit(deletion).await.unwrap());
  assert_eq!(
    get(
      &app,
      &format!("/search/books/{}/revision", f.destination.key),
      Some(owner)
    )
    .await
    .status(),
    StatusCode::NOT_FOUND
  );
  let deleted: SearchResponse = json_response(
    post_search(&app, Some(owner), json!({"query": "交換札"}))
      .await,
  )
  .await;
  assert!(deleted.hits.is_empty());
}

#[tokio::test]
async fn search_relations_use_only_visible_documents_in_scope()
{
  let directory = tempfile::tempdir().unwrap();
  let store =
    sousarc_fjall::open(&directory.path().join("documents"))
      .unwrap();
  let f = SearchFixture::write(&store).await;
  let owner = &f.owner;
  let ns = namespace(owner);
  let foreign_owner = user("foreign");
  let foreign_ns = namespace(&foreign_owner);
  let mut batch = Batch::default();
  let foreign_ws =
    add_workshop(&mut batch, &foreign_owner, "private");
  let foreign_book =
    member(Kind::Book, Some(&foreign_ws), None, "private");
  add_entry(&mut batch, foreign_ns, foreign_book.clone(), 0);

  let ws = Some(f.workshop.as_str());
  let result = member(Kind::Page, ws, Some(&f.book), "result");
  let hidden = member(Kind::Page, ws, Some(&f.book), "hidden");
  let orphan =
    member(Kind::Page, ws, Some(&foreign_book), "orphan");
  for entry in [&result, &hidden, &orphan] {
    add_entry(&mut batch, ns, entry.clone(), 1);
  }
  let key = |entry: &Entry| parse_key(&entry.key).unwrap();
  put(&mut batch, ns.deletion(key(&hidden)), vec![]);
  put(
    &mut batch,
    ns.body(key(&result)),
    pack(&sample_body("到達結果")).unwrap(),
  );

  let targets =
    [&f.book, &f.book, &f.destination, &foreign_book, &hidden];
  let links: Vec<_> = targets.into_iter().map(|target| {
    json!({"type": "link", "href": format!("sarcdoc:{}#{SECTION}", target.key), "children": [{"type": "text", "text": "参照"}]})
  }).collect();
  let body = json!({
    "schema_version": 9,
    "doc-root": {"type": "section", "heading": {"level": 1, "title": "見出し"},
      "children": [{"type": "paragraph", "children": links}]},
  });
  let body =
    from_mock(&f.page.key, &serde_json::to_vec(&body).unwrap())
      .unwrap();
  put(
    &mut batch,
    ns.working_body(key(&f.page)),
    pack(&body).unwrap(),
  );

  for (entry, markdown) in [
    (
      &f.page,
      format!(
        "[Book外](sarcdoc:{}) [他の所有者](sarcdoc:{})",
        f.destination.key, foreign_book.key
      ),
    ),
    (
      &f.scoped_tag,
      format!(
        "[リンク][ref]\n\n[ref]: sarcdoc:{}#{SECTION}",
        result.key
      ),
    ),
  ] {
    put(
      &mut batch,
      ns.working_entry(key(entry)),
      encode(&WorkingEntry {
        row: EntryRow {
          entry: entry.clone(),
          order: 0,
          short_summary: None,
          overview_markdown: Some(markdown),
        },
        version: WorkingVersion {
          revision: 2,
          has_working_body: entry.kind == Kind::Page,
        },
      })
      .unwrap(),
    );
  }
  for tag in [&f.scoped_tag, &f.global_tag] {
    put(
      &mut batch,
      ns.assignment(key(tag), key(&f.page)),
      vec![],
    );
  }
  let tag = key(&f.scoped_tag);
  put(
    &mut batch,
    foreign_ns.assignment(tag, key(&result)),
    vec![],
  );
  put(
    &mut batch,
    ns.assignment(key(&f.page), key(&result)),
    vec![],
  );
  put(&mut batch, ns.assignment(tag, tag), vec![]);
  advance(&mut batch, ns);
  assert!(store.commit(batch).await.unwrap());

  let app = writer_app(&store, MAX_BYTES);
  let snapshot: Snapshot = json_response(
    get(&app, &f.snapshot_path(), Some(owner)).await,
  )
  .await;
  assert_eq!(snapshot.documents.len(), 4);
  let document = |entry: &Entry| {
    snapshot
      .documents
      .iter()
      .find(|doc| doc.entry.key == entry.key)
      .unwrap()
  };
  let source = document(&f.page);
  assert_eq!(source.links.as_slice(), [f.book.key.as_str()]);
  assert_eq!(
    source.tags.as_slice(),
    [f.scoped_tag.key.as_str()]
  );
  assert!(document(&result).tags.is_empty());
  assert!(document(&f.scoped_tag).tags.is_empty());
  assert_eq!(
    document(&f.scoped_tag).links.as_slice(),
    [result.key.as_str()]
  );
  for doc in &snapshot.documents {
    if let Some(parent) = &doc.entry.parent {
      assert!(
        snapshot
          .documents
          .iter()
          .any(|doc| &doc.entry.key == parent)
      );
    }
  }

  let request = json!({
    "book": f.book.key, "query": "到達結果", "kinds": ["page"], "fields": ["body"], "explain": true,
    "context": {
      "anchor_page": f.page.key,
      "active_documents": [],
      "weights": {"parent": 0, "child": 0, "tag": 10, "link": 10},
    },
  });
  let response: Value = json_response(
    post_search(&app, Some(owner), request.clone()).await,
  )
  .await;
  let local = sousarc_search::run(
    &serde_json::from_value(request).unwrap(),
    &snapshot.documents,
    None,
  )
  .unwrap();
  assert_eq!(response, serde_json::to_value(local).unwrap());
  let hits = response["hits"].as_array().unwrap();
  assert_eq!(hits.len(), 1);
  assert_eq!(hits[0]["entry"]["key"], result.key);
  let proximity = &hits[0]["proximity"];
  assert_eq!(proximity["anchor_distance"], 2);
  let strength = proximity["anchor_strength"].as_f64().unwrap();
  assert!((strength - 0.64).abs() < 1e-9);
}

#[tokio::test]
async fn search_budget_returns_complete_documents_before_the_cutoff()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let f = SearchFixture::write(&store).await;
  let owner = &f.owner;
  let ns = namespace(owner);
  let last = member(
    Kind::Page,
    Some(&f.workshop),
    Some(&f.book),
    "budget",
  );
  let mut batch = Batch::default();
  add_entry(&mut batch, ns, last.clone(), usize::MAX);
  put(
    &mut batch,
    ns.body(parse_key(&last.key).unwrap()),
    pack(&sample_body(&"交換札".repeat(1_000))).unwrap(),
  );
  advance(&mut batch, ns);
  assert!(store.commit(batch).await.unwrap());

  let app = super::app(&store, 2_048);
  let response: SearchResponse = json_response(
    post_search(
      &app,
      Some(owner),
      json!({"query": "交換札", "book": f.book.key}),
    )
    .await,
  )
  .await;
  assert!(response.incomplete);
  assert_eq!(response.hits.len(), 1);
  assert_eq!(response.hits[0].entry.key, f.page.key);
  let response =
    get(&app, &f.snapshot_path(), Some(owner)).await;
  assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
  assert!(
    to_bytes(response.into_body(), 0)
      .await
      .unwrap()
      .is_empty()
  );
  assert!(
    !book_revision(&app, owner, &f.book).await.is_empty()
  );
}

#[derive(Default)]
struct BodyGate {
  reads: AtomicUsize,
  store: Memory,
  key: Mutex<Option<String>>,
  reached: tokio::sync::Notify,
  resume: tokio::sync::Notify,
  armed: AtomicBool,
}

#[async_trait]
impl Store for BodyGate {
  async fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
    let value = self.store.get(key).await?;
    if self.key.lock().unwrap().as_deref() == Some(key) {
      self.reads.fetch_add(1, Ordering::SeqCst);
      if self.armed.swap(false, Ordering::SeqCst) {
        self.reached.notify_one();
        self.resume.notified().await;
      }
    }
    Ok(value)
  }

  async fn scan(&self, prefix: &str) -> Result<Vec<Record>> {
    self.store.scan(prefix).await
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
async fn snapshot_retries_if_a_book_is_hidden_during_body_extraction()
 {
  let gate = Arc::new(BodyGate {
    armed: true.into(),
    ..Default::default()
  });
  let store: SharedStore = gate.clone();
  let f = SearchFixture::write(&store).await;
  let ns = namespace(&f.owner);
  *gate.key.lock().unwrap() =
    Some(ns.working_body(parse_key(&f.page.key).unwrap()));
  let app = super::app(&store, MAX_BYTES);
  let path = f.snapshot_path();
  let owner = f.owner.clone();
  let snapshot = tokio::spawn(async move {
    get(&app, &path, Some(&owner)).await
  });
  tokio::time::timeout(
    std::time::Duration::from_secs(5),
    gate.reached.notified(),
  )
  .await
  .unwrap();
  let mut deletion = Batch::default();
  put(
    &mut deletion,
    ns.deletion(parse_key(&f.book.key).unwrap()),
    vec![],
  );
  advance(&mut deletion, ns);
  assert!(store.commit(deletion).await.unwrap());
  gate.resume.notify_one();
  let response = snapshot.await.unwrap();
  assert_eq!(response.status(), StatusCode::NOT_FOUND);
  assert!(
    to_bytes(response.into_body(), 0)
      .await
      .unwrap()
      .is_empty()
  );
}

#[tokio::test]
#[ignore = "requires both dictionary ZIPs extracted under SOUSARC_TEST_SEARCH_DICTIONARIES"]
async fn dictionary_capabilities_and_revisions_use_the_loaded_identity()
 {
  let directory = std::path::PathBuf::from(
    std::env::var_os("SOUSARC_TEST_SEARCH_DICTIONARIES")
      .unwrap(),
  );
  let store: SharedStore = Arc::new(Memory::default());
  let f = SearchFixture::write(&store).await;
  let owner = &f.owner;
  let app = super::app(&store, MAX_BYTES);
  let mut revisions =
    vec![book_revision(&app, owner, &f.book).await];
  for name in ["ipadic", "ipadic-neologd"] {
    let dictionary = Arc::new(
      sousarc_lindera::DictionaryAnalyzer::load(
        &directory.join(format!("lindera-{name}")),
      )
      .unwrap(),
    );
    let app = Router::new().nest(
      "/api/v1",
      crate::router_with_dictionary(
        store.clone(),
        MAX_BYTES,
        Some(dictionary.clone()),
      ),
    );
    let scoped: Value = json_response(
      get(
        &app,
        &format!("/search/capabilities?book={}", f.book.key),
        Some(owner),
      )
      .await,
    )
    .await;
    assert_eq!(
      scoped["preprocess"],
      json!([
        "whitespace",
        "identity",
        "raw",
        "lines",
        "lindera"
      ])
    );
    assert_eq!(
      scoped["dictionary"],
      json!({"name": name, "fingerprint": dictionary.fingerprint})
    );
    let cross: Value = json_response(
      get(&app, "/search/capabilities", Some(owner)).await,
    )
    .await;
    assert_eq!(cross["dictionary"], Value::Null);
    assert_eq!(cross["preprocess"], json!(["whitespace"]));
    let snap: Snapshot = json_response(
      get(&app, &f.snapshot_path(), Some(owner)).await,
    )
    .await;
    assert_eq!(
      snap.revision,
      book_revision(&app, owner, &f.book).await
    );
    assert!(!revisions.contains(&snap.revision));
    revisions.push(snap.revision);
    let hits: SearchResponse = json_response(post_search(
      &app, Some(owner), json!({"query":"交換札","book":f.book.key,"preprocess":"lindera"}),
    ).await).await;
    assert_eq!(hits.hits[0].entry.key, f.page.key);
  }
}

fn external_search_app(store: &SharedStore) -> Router {
  Router::new().nest(
    "/internal/external",
    crate::search::external_routes()
      .layer(axum::middleware::map_response(
        crate::api::no_store,
      ))
      .with_state(crate::api::DocumentState {
        store: store.clone(),
        max_bytes: MAX_BYTES,
        max_relation_hops:
          sousarc_model::external::default_max_relation_hops(),
        dictionary: None,
      }),
  )
}

async fn external_post_search(
  app: &Router,
  access: Option<&sousarc_model::external::ExternalAccess>,
  payload: Value,
) -> Response {
  external_search_at(app, access, "", payload).await
}

async fn external_search_at(
  app: &Router,
  access: Option<&sousarc_model::external::ExternalAccess>,
  suffix: &str,
  payload: Value,
) -> Response {
  let mut request = Request::builder()
    .method("QUERY")
    .uri(format!("/internal/external/search{suffix}"))
    .header(header::CONTENT_TYPE, "application/json")
    .body(Body::from(payload.to_string()))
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

#[tokio::test]
async fn external_search_returns_exact_nodes_and_keeps_the_legacy_representative()
 {
  use sousarc_model::external::{
    ExternalAccess, GrantTarget, TargetKind,
  };

  let store: SharedStore = Arc::new(Memory::default());
  let f = SearchFixture::write(&store).await;
  let body = json!({
    "schema_version": 9,
    "doc-root": {
      "type": "section", "heading": {"level": 1, "title": "本文"},
      "children": [
        {"type": "paragraph", "children": [
          {"type": "text", "text": "交換札"},
          {"type": "inline_image", "image_key": "019b2a41-72c4-7000-8000-123456789abc", "viewer_enabled": true, "alt": "段落挿絵", "element_description": "段落画像説明"},
          {"type": "text", "text": "野原"}
        ]},
        {"type": "paragraph", "children": [{"type": "text", "text": "交換札"}]},
        {"type": "table", "header": {"metadata": {"key": "AAAAAAAAAAE", "id": "exchanges", "display_name": "交換札一覧", "description": "有効"}, "settings": {}}, "body": {"rows": [
          {"type": "table_row", "cols": [
            {"type": "table_cell", "children": [
              {"type": "text", "text": "交換札"},
              {"type": "inline_image", "image_key": "019b2a41-72c4-7000-8000-123456789abc", "viewer_enabled": true, "alt": "セル挿絵", "element_description": "セル画像説明"},
              {"type": "text", "text": "夜の"},
              {"type": "ruby", "reading": "つき", "children": [{"type": "text", "text": "月"}]}
            ]}
          ]}
        ]}},
        {"type": "code_block", "language": "text", "text": "交換札\n交換札"}
      ]
    }
  });
  let document =
    from_mock(&f.page.key, &serde_json::to_vec(&body).unwrap())
      .unwrap();
  let encoded = serde_json::to_value(&document).unwrap();
  let root = &encoded["doc-root"];
  let blocks = &root["children"];
  let mut batch = Batch::default();
  let ns = namespace(&f.owner);
  put(
    &mut batch,
    ns.working_body(parse_key(&f.page.key).unwrap()),
    pack(&document).unwrap(),
  );
  advance(&mut batch, ns);
  assert!(store.commit(batch).await.unwrap());

  let access = ExternalAccess {
    batch_export: false,
    images: false,
    session_name: None,
    user: f.owner.clone(),
    grant_id: "book-search".into(),
    target: Some(GrantTarget {
      kind: TargetKind::Book,
      key: f.book.key.clone(),
    }),
    read: true,
    write: false,
    expires_at: u64::MAX,
    public_origin: "https://example.test".into(),
    public_path: String::new(),
    checks: Vec::new(),
  };
  let app = external_search_app(&store);
  let legacy_app = Router::new()
    .nest("/api/v1", router(store.clone(), MAX_BYTES));
  let request = json!({"query": "交換札", "methods": {"exact": 1.0}, "explain": true});
  let response: Value = json_response(
    external_post_search(&app, Some(&access), request.clone())
      .await,
  )
  .await;

  let hits = response["hits"].as_array().unwrap();
  assert_eq!(hits.len(), 1);
  assert_eq!(hits[0]["anchor"], root["anchor"]);
  let legacy: Value = json_response(
    post_search(&legacy_app, Some(&f.owner), request).await,
  )
  .await;
  let mut expected = legacy["hits"].clone();
  assert_eq!(
    expected[0]["entry"]["workshop"],
    json!(f.page.workshop)
  );
  expected[0]["entry"]["workshop"] = Value::Null;
  assert_eq!(response["hits"], expected);
  assert!(legacy.get("node_hits").is_none());

  let nodes = response["node_hits"].as_array().unwrap();
  assert_eq!(nodes.len(), 4);
  for (hit, key) in nodes.iter().zip([
    &blocks[0]["key"],
    &blocks[1]["key"],
    &blocks[2]["body"]["rows"][0]["cols"][0]["key"],
    &blocks[3]["key"],
  ]) {
    assert_eq!(
      hit,
      &json!({"document_key": f.page.key, "node_handle": key, "field": "body", "snippet": "交換札", "score": 0.25})
    );
  }

  let table_key = &blocks[2]["header"]["metadata"]["key"];
  let table_request = json!({
    "condition": {"and": [{"term": "有効"}, {"term": "交換札一覧"}]},
    "fields": ["table"], "methods": {"exact": 1.0}, "explain": true,
    "book": f.book.key
  });
  let snapshot: Snapshot = json_response(
    get(&legacy_app, &f.snapshot_path(), Some(&f.owner)).await,
  )
  .await;
  let page = snapshot
    .documents
    .iter()
    .find(|doc| doc.entry.key == f.page.key)
    .unwrap();
  let (base, _) = page
    .fragments
    .iter()
    .enumerate()
    .find(|(_, fragment)| fragment.text == "夜の月")
    .unwrap();
  let reading = page
    .fragments
    .iter()
    .find(|fragment| fragment.text == "つき")
    .unwrap();
  assert_eq!(reading.reading_of, Some((base, "夜の".len())));
  let cell = &blocks[2]["body"]["rows"][0]["cols"][0];
  for (query, key, snippet) in [
    ("段落挿絵", &blocks[0]["children"][1]["key"], "段落挿絵"),
    (
      "段落画像説明",
      &blocks[0]["children"][1]["key"],
      "段落画像説明",
    ),
    ("野原", &blocks[0]["key"], "野原"),
    ("セル挿絵", &cell["children"][1]["key"], "セル挿絵"),
    (
      "セル画像説明",
      &cell["children"][1]["key"],
      "セル画像説明",
    ),
    ("つき", &cell["key"], "夜の月"),
  ] {
    let request = json!({"query": query, "fields": ["body"], "methods": {"exact": 1.0}});
    let result: Value = json_response(
      external_post_search(&app, Some(&access), request).await,
    )
    .await;
    let nodes = result["node_hits"].as_array().unwrap();
    assert_eq!(nodes.len(), 1, "{query}");
    assert_eq!(nodes[0]["node_handle"], *key, "{query}");
    assert_eq!(nodes[0]["snippet"], snippet, "{query}");
    assert_eq!(result["hits"][0]["anchor"], root["anchor"]);
    let compat =
      search(&legacy_app, &f.owner, query, Some(&f.workshop))
        .await;
    assert_eq!(compat.len(), 1, "{query}");
    assert_eq!(
      compat[0].anchor.as_deref(),
      root["anchor"].as_str()
    );
    assert_eq!(compat[0].field, "body", "{query}");
    assert_eq!(compat[0].snippet, "要点 参照", "{query}");
  }
  for query in ["交換札野原", "交換札夜の月"] {
    let request = json!({"query": query, "fields": ["body"], "methods": {"exact": 1.0}});
    let result: Value = json_response(
      external_post_search(&app, Some(&access), request).await,
    )
    .await;
    assert_eq!(result["hits"], json!([]), "{query}");
    assert_eq!(result["node_hits"], json!([]), "{query}");
    assert!(
      search(&legacy_app, &f.owner, query, Some(&f.workshop))
        .await
        .is_empty(),
      "{query}"
    );
  }
  let table_result: Value = json_response(
    post_search(
      &legacy_app,
      Some(&f.owner),
      table_request.clone(),
    )
    .await,
  )
  .await;
  let local = sousarc_search::run(
    &serde_json::from_value::<SearchRequest>(
      table_request.clone(),
    )
    .unwrap(),
    &snapshot.documents,
    None,
  )
  .unwrap();
  assert_eq!(
    table_result,
    serde_json::to_value(&local).unwrap()
  );
  assert_eq!(local.hits.len(), 1);
  assert_eq!(table_result["hits"][0]["anchor"], *table_key);
  assert_eq!(table_result["hits"][0]["field"], "table");
  assert_eq!(table_result["hits"][0]["snippet"], "交換札一覧");
  let external: Value = json_response(
    external_post_search(&app, Some(&access), table_request)
      .await,
  )
  .await;
  assert_eq!(
    external["node_hits"].as_array().unwrap().len(),
    1
  );
  assert_eq!(
    external["node_hits"][0]["node_handle"],
    *table_key
  );
  let compat = search(
    &legacy_app,
    &f.owner,
    "交換札一覧",
    Some(&f.workshop),
  )
  .await;
  assert_eq!(compat.len(), 1);
  assert_eq!(compat[0].field, "table");
  assert_eq!(compat[0].anchor.as_deref(), table_key.as_str());
  assert_eq!(compat[0].snippet, "交換札一覧");

  let metadata: Value = json_response(
    external_post_search(
      &app,
      Some(&access),
      json!({"query": "新題"}),
    )
    .await,
  )
  .await;
  assert_eq!(metadata["hits"][0]["entry"]["key"], f.page.key);
  assert_eq!(metadata["node_hits"], json!([]));
}

#[tokio::test]
async fn external_search_intersects_scope_and_requires_read_permission()
 {
  use sousarc_model::external::{
    ExternalAccess, GrantTarget, TargetKind,
  };

  let store: SharedStore = Arc::new(Memory::default());
  let f = SearchFixture::write(&store).await;
  let mut batch = Batch::default();
  let ns = namespace(&f.owner);
  let sibling = member(
    Kind::Page,
    Some(&f.workshop),
    Some(&f.destination),
    "別Book",
  );
  let other_book = member(
    Kind::Book,
    Some(&f.other_workshop),
    None,
    "別Workshop",
  );
  for row in [&sibling, &other_book] {
    add_entry(&mut batch, ns, row.clone(), 1);
    put(
      &mut batch,
      ns.body(parse_key(&row.key).unwrap()),
      pack(&sample_body("交換札")).unwrap(),
    );
  }
  advance(&mut batch, ns);
  assert!(store.commit(batch).await.unwrap());
  let app = external_search_app(&store);
  let mut access = ExternalAccess {
    batch_export: false,
    images: false,
    session_name: None,
    user: f.owner.clone(),
    grant_id: "scoped-search".into(),
    target: Some(GrantTarget {
      kind: TargetKind::Book,
      key: f.book.key.clone(),
    }),
    read: true,
    write: false,
    expires_at: u64::MAX,
    public_origin: "https://example.test".into(),
    public_path: String::new(),
    checks: Vec::new(),
  };
  let query = json!({"query": "交換札"});
  let result: Value = json_response(
    external_post_search(&app, Some(&access), query.clone())
      .await,
  )
  .await;
  assert_eq!(result["node_hits"].as_array().unwrap().len(), 1);
  assert_eq!(
    result["node_hits"][0]["document_key"],
    f.page.key
  );
  assert_eq!(
    external_post_search(
      &app,
      Some(&access),
      json!({"query": "交換札", "book": f.destination.key})
    )
    .await
    .status(),
    StatusCode::NOT_FOUND,
  );
  access.target = Some(GrantTarget {
    kind: TargetKind::Workshop,
    key: f.workshop.clone(),
  });
  let result: Value = json_response(
    external_post_search(&app, Some(&access), query.clone())
      .await,
  )
  .await;
  assert_eq!(result["node_hits"].as_array().unwrap().len(), 2);
  let result: Value = json_response(
    external_post_search(
      &app,
      Some(&access),
      json!({"query": "交換札", "book": f.destination.key}),
    )
    .await,
  )
  .await;
  assert_eq!(result["node_hits"].as_array().unwrap().len(), 1);
  assert_eq!(
    result["node_hits"][0]["document_key"],
    sibling.key
  );
  let result: Value = json_response(
    external_post_search(
      &app,
      Some(&access),
      json!({"query": f.global_tag.title}),
    )
    .await,
  )
  .await;
  assert_eq!(result["hits"], json!([]));

  access.target = None;
  let result: Value = json_response(
    external_post_search(&app, Some(&access), query.clone())
      .await,
  )
  .await;
  assert_eq!(result["node_hits"].as_array().unwrap().len(), 3);
  access.read = false;
  assert_eq!(
    external_post_search(&app, Some(&access), query.clone())
      .await
      .status(),
    StatusCode::FORBIDDEN,
  );
  assert_eq!(
    external_post_search(&app, None, query).await.status(),
    StatusCode::UNAUTHORIZED,
  );
}

#[tokio::test]
async fn external_scoped_search_uses_visible_page_branches_and_authorizes_root()
 {
  use crate::catalog::{Group, OrderRecord};
  use sousarc_model::external::{
    ExternalAccess, GrantTarget, TargetKind,
  };

  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("browse-search");
  let ns = namespace(&owner);
  let mut batch = Batch::default();
  let workshop = add_workshop(&mut batch, &owner, "workshop");
  let ws = Some(workshop.as_str());
  let book = member(Kind::Book, ws, None, "needle book");
  let peer = member(Kind::Book, ws, None, "needle peer");
  let branch =
    member(Kind::Page, ws, Some(&book), "needle branch");
  let sibling =
    member(Kind::Page, ws, Some(&book), "needle sibling");
  let leaf =
    member(Kind::Page, ws, Some(&branch), "needle leaf");
  let hidden =
    member(Kind::Page, ws, Some(&branch), "needle hidden");
  let hidden_leaf =
    member(Kind::Page, ws, Some(&hidden), "needle hidden leaf");
  let tag = member(Kind::Tag, ws, Some(&book), "needle tag");
  let key = |row: &Entry| parse_key(&row.key).unwrap();
  for (order, row) in [
    &book,
    &peer,
    &branch,
    &sibling,
    &leaf,
    &hidden,
    &hidden_leaf,
    &tag,
  ]
  .into_iter()
  .enumerate()
  {
    add_entry(&mut batch, ns, row.clone(), order);
  }
  put(&mut batch, ns.deletion(key(&hidden)), vec![]);
  OrderRecord::replace(
    &mut batch,
    ns,
    Group::pages(parse_key(&workshop).unwrap(), key(&book)),
    vec![key(&sibling), key(&branch)],
  )
  .unwrap();
  advance(&mut batch, ns);
  assert!(store.commit(batch).await.unwrap());

  let app = external_search_app(&store);
  let access = ExternalAccess {
    batch_export: false,
    images: false,
    session_name: None,
    user: owner,
    grant_id: "browse-search".into(),
    target: Some(GrantTarget {
      kind: TargetKind::Book,
      key: book.key.clone(),
    }),
    read: true,
    write: false,
    expires_at: u64::MAX,
    public_origin: "https://example.test".into(),
    public_path: String::new(),
    checks: Vec::new(),
  };
  let query = json!({"query": "needle", "sort": "tree"});
  for (suffix, expected) in [
    (
      format!("?scope=document&root={}", branch.key),
      vec![&branch],
    ),
    (
      format!("?scope=subtree&root={}", branch.key),
      vec![&branch, &leaf],
    ),
    (
      format!("?scope=subtree&root={}", book.key),
      vec![&book, &sibling, &branch, &leaf],
    ),
    (format!("?scope=subtree&root={}", tag.key), vec![&tag]),
    (
      "?scope=global".into(),
      vec![&book, &sibling, &branch, &leaf, &tag],
    ),
    ("".into(), vec![&book, &sibling, &branch, &leaf, &tag]),
  ] {
    let result: SearchResponse = json_response(
      external_search_at(
        &app,
        Some(&access),
        &suffix,
        query.clone(),
      )
      .await,
    )
    .await;
    assert_eq!(
      result
        .hits
        .iter()
        .map(|hit| &hit.entry.key)
        .collect::<Vec<_>>(),
      expected.iter().map(|row| &row.key).collect::<Vec<_>>(),
      "{suffix}"
    );
    assert!(!result.incomplete);
  }
  for root in [&peer, &hidden, &hidden_leaf] {
    assert_eq!(
      external_search_at(
        &app,
        Some(&access),
        &format!("?scope=subtree&root={}", root.key),
        json!({})
      )
      .await
      .status(),
      StatusCode::NOT_FOUND
    );
  }
  for suffix in [
    "?scope=document".into(),
    "?scope=subtree&root=bad".into(),
    format!("?scope=global&root={}", book.key),
    format!("?root={}", book.key),
  ] {
    assert_eq!(
      external_search_at(
        &app,
        Some(&access),
        &suffix,
        query.clone()
      )
      .await
      .status(),
      StatusCode::BAD_REQUEST,
      "{suffix}"
    );
  }
}

#[tokio::test]
async fn external_scoped_search_filters_before_candidate_and_result_limits()
 {
  use sousarc_model::external::{
    ExternalAccess, GrantTarget, TargetKind,
  };

  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("browse-rank");
  let ns = namespace(&owner);
  let mut batch = Batch::default();
  let workshop = add_workshop(&mut batch, &owner, "workshop");
  let ws = Some(workshop.as_str());
  let book = member(Kind::Book, ws, None, "book");
  let branch =
    member(Kind::Page, ws, Some(&book), "outside branch");
  let mut outside =
    member(Kind::Page, ws, Some(&branch), "needle");
  outside.title = "needle".into();
  let target =
    member(Kind::Page, ws, Some(&book), "inside branch");
  for (order, row) in [&book, &branch, &outside, &target]
    .into_iter()
    .enumerate()
  {
    add_entry(&mut batch, ns, row.clone(), order);
  }
  put(
    &mut batch,
    ns.body(parse_key(&target.key).unwrap()),
    pack(&sample_body("needle")).unwrap(),
  );
  advance(&mut batch, ns);
  assert!(store.commit(batch).await.unwrap());

  let access = ExternalAccess {
    batch_export: false,
    images: false,
    session_name: None,
    user: owner,
    grant_id: "browse-rank".into(),
    target: Some(GrantTarget {
      kind: TargetKind::Book,
      key: book.key.clone(),
    }),
    read: true,
    write: false,
    expires_at: u64::MAX,
    public_origin: "https://example.test".into(),
    public_path: String::new(),
    checks: Vec::new(),
  };
  let app = external_search_app(&store);
  let query = json!({"query": "needle", "methods": {"exact": 1.0}, "limit":1});
  let suffix = format!("?scope=subtree&root={}", target.key);
  let result: SearchResponse = json_response(
    external_post_search(&app, Some(&access), query.clone())
      .await,
  )
  .await;
  assert_eq!(result.hits[0].entry.key, outside.key);
  assert!(!result.incomplete);
  let result: SearchResponse = json_response(
    external_search_at(
      &app,
      Some(&access),
      &suffix,
      query.clone(),
    )
    .await,
  )
  .await;
  assert_eq!(result.hits[0].entry.key, target.key);
  assert!(!result.incomplete);

  let mut batch = Batch::default();
  for order in 0..2048 {
    let page = member(Kind::Page, ws, Some(&branch), "needle");
    add_entry(&mut batch, ns, page, order);
  }
  advance(&mut batch, ns);
  assert!(store.commit(batch).await.unwrap());
  let result: SearchResponse = json_response(
    external_post_search(&app, Some(&access), query.clone())
      .await,
  )
  .await;
  assert!(result.incomplete);
  let result: SearchResponse = json_response(
    external_search_at(&app, Some(&access), &suffix, query)
      .await,
  )
  .await;
  assert_eq!(result.hits[0].entry.key, target.key);
  assert!(!result.incomplete);
}
