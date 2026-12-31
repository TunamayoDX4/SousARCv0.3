use super::*;
use crate::catalog::{WorkingEntry, WorkingVersion};
use serde_json::Value;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

#[derive(Default)]
struct ReadLog {
  inner: Memory,
  gets: Mutex<Vec<String>>,
  scans: Mutex<Vec<String>>,
}

#[async_trait]
impl Store for ReadLog {
  async fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
    self.gets.lock().unwrap().push(key.to_owned());
    self.inner.get(key).await
  }

  async fn scan(&self, prefix: &str) -> Result<Vec<Record>> {
    self.scans.lock().unwrap().push(prefix.to_owned());
    self.inner.scan(prefix).await
  }

  async fn commit_before(
    &self,
    batch: Batch,
    expires_at: Option<u64>,
  ) -> Result<bool> {
    self.inner.commit_before(batch, expires_at).await
  }
}

#[tokio::test]
async fn collection_wire_uses_current_metadata_and_reads_body_only_for_snippets()
 {
  let fixture: Value = serde_json::from_str(include_str!(
    "../../../web/tests/fixtures/document-collection.json"
  ))
  .unwrap();
  let expected: CollectionResponse =
    serde_json::from_value(fixture.clone()).unwrap();
  let item = &expected.items[0];
  let owner = user("owner");
  let ns = namespace(&owner);
  let logged = Arc::new(ReadLog::default());
  let store: SharedStore = logged.clone();
  let app = app(&store, MAX_BYTES);
  let mut batch = Batch::default();

  let key = parse_key(&item.entry.key).unwrap();
  let workshop = item.entry.workshop.as_ref().unwrap().clone();
  let book = item.entry.parent.as_ref().unwrap().clone();
  put(
    &mut batch,
    ns.workshop(parse_key(&workshop).unwrap()),
    encode(&Workshop {
      key: workshop.clone(),
      id: "workshop".into(),
      title: "工房".into(),
    })
    .unwrap(),
  );
  add_entry(
    &mut batch,
    ns,
    Entry {
      key: book.clone(),
      id: Some("book".into()),
      ..entry(Kind::Book, "設定資料", Some(&workshop))
    },
    0,
  );
  add_entry(
    &mut batch,
    ns,
    Entry {
      title: "旧タイトル".into(),
      ..item.entry.clone()
    },
    0,
  );
  put(
    &mut batch,
    ns.working_entry(key),
    encode(&WorkingEntry {
      row: EntryRow {
        entry: item.entry.clone(),
        order: 0,
        short_summary: item.short_summary.clone(),
        overview_markdown: item.overview_markdown.clone(),
      },
      version: WorkingVersion {
        revision: 1,
        has_working_body: true,
      },
    })
    .unwrap(),
  );
  let body = from_mock(&item.entry.key, &serde_json::to_vec(&json!({
    "schema_version": 9,
    "doc-root": {"type":"section","heading":{"level":1,"title":item.entry.title},"children":[
      {"type":"section","heading":{"level":2,"title":"基本情報"},"children":[
        {"type":"paragraph","children":[{"type":"text","text":"所属研究者"}]}
      ]}
    ]}
  })).unwrap()).unwrap();
  put(&mut batch, ns.working_body(key), pack(&body).unwrap());
  assert!(store.commit(batch).await.unwrap());

  let path = format!("/documents/{book}/collection");
  assert_eq!(
    get(&app, &path, None).await.status(),
    StatusCode::UNAUTHORIZED
  );
  assert_eq!(
    get(&app, &path, Some(&user("other"))).await.status(),
    StatusCode::NOT_FOUND
  );
  assert!(logged.gets.lock().unwrap().is_empty());
  logged.scans.lock().unwrap().clear();
  for suffix in [
    "",
    "?include=overview",
    "?include=snippet",
    "?include=overview,snippet",
  ] {
    let data: Value = msgpack(
      get(&app, &format!("{path}{suffix}"), Some(&owner)).await,
    )
    .await;
    let mut expected = fixture.clone();
    let entry = expected["items"][0].as_object_mut().unwrap();
    if !suffix.contains("overview") {
      entry.remove("overview_markdown");
    }
    let reads =
      std::mem::take(&mut *logged.gets.lock().unwrap());
    if suffix.contains("snippet") {
      assert_eq!(reads, [ns.working_body(key)]);
    } else {
      entry.remove("snippet");
      assert!(reads.is_empty());
    }
    assert_eq!(data, expected);
    let scans =
      std::mem::take(&mut *logged.scans.lock().unwrap());
    assert_eq!(
      scans
        .iter()
        .filter(
          |prefix| prefix.starts_with(&ns.assignment_prefix())
        )
        .count(),
      1
    );
  }
  for query in ["", "overview,overview", "unknown"] {
    assert_eq!(
      get(
        &app,
        &format!("{path}?include={query}"),
        Some(&owner)
      )
      .await
      .status(),
      StatusCode::BAD_REQUEST
    );
  }
}

#[tokio::test]
async fn page_collection_uses_moved_path_and_legacy_overview() {
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("owner");
  let ns = namespace(&owner);
  let mut batch = Batch::default();
  let workshop = add_workshop(&mut batch, &owner, "工房");
  let ws = Some(workshop.as_str());
  let previous = entry(Kind::Book, "以前の本", ws);
  let book = entry(Kind::Book, "移動先の本", ws);
  let parent = Entry {
    parent: Some(previous.key.clone()),
    ..entry(Kind::Page, "親", ws)
  };
  let child = Entry {
    parent: Some(parent.key.clone()),
    ..entry(Kind::Page, "子", ws)
  };
  let hidden = Entry {
    parent: Some(parent.key.clone()),
    ..entry(Kind::Page, "削除済み", ws)
  };
  let grandchild = Entry {
    parent: Some(child.key.clone()),
    ..entry(Kind::Page, "孫", ws)
  };
  for e in [&previous, &book, &parent, &hidden, &grandchild] {
    add_entry(&mut batch, ns, e.clone(), 0);
  }
  let parent_key = parse_key(&parent.key).unwrap();
  put(
    &mut batch,
    ns.page_parent(parent_key),
    encode(&parse_key(&book.key).unwrap()).unwrap(),
  );
  put(
    &mut batch,
    ns.deletion(parse_key(&hidden.key).unwrap()),
    Vec::new(),
  );
  let legacy = "旧概要 *文字通り*";
  put(
    &mut batch,
    ns.entry(parse_key(&child.key).unwrap()),
    encode(&json!({
      "entry": child, "order": 1, "summary": legacy,
    }))
    .unwrap(),
  );
  assert!(store.commit(batch).await.unwrap());
  let routes = app(&store, MAX_BYTES);
  let response: CollectionResponse =
    msgpack(get(&routes, &format!("/documents/{parent_key}/collection?include=overview,snippet"), Some(&owner)).await).await;
  assert_eq!(response.order_revision.as_deref(), Some("0"));
  assert_eq!(response.tag_order_revision, None);
  assert_eq!(response.items.len(), 1);
  let item = &response.items[0];
  assert_eq!(item.entry, child);
  assert_eq!(item.path, "工房 / 移動先の本 / 親 / 子");
  assert_eq!(
    item.overview_markdown,
    Some(sousarc_ssdf::legacy_overview(legacy))
  );
  assert_eq!(item.short_summary, None);
  assert_eq!(item.snippet, None);
  let empty: CollectionResponse = msgpack(
    get(
      &routes,
      &format!("/documents/{}/collection", grandchild.key),
      Some(&owner),
    )
    .await,
  )
  .await;
  assert!(empty.items.is_empty());
  assert_eq!(empty.order_revision.as_deref(), Some("0"));
  assert_eq!(
    get(
      &routes,
      &format!("/documents/{}/collection", hidden.key),
      Some(&owner)
    )
    .await
    .status(),
    StatusCode::NOT_FOUND
  );
}
