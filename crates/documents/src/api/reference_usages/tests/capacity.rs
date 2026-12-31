use super::*;
use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

const MAX_BYTES: usize = 4 * 1024 * 1024;

fn id(index: usize) -> String {
  format!("01900123-4567-7000-8000-{index:012x}")
}

fn imports(
  source: Uuid,
  ids: impl Iterator<Item = String>,
) -> Document {
  let children: Vec<_> = ids.enumerate().map(|(n, export_id)| {
    json!({"type":"block_reference","key":URL_SAFE_NO_PAD.encode((n as u64 + 2).to_be_bytes()),
           "ref":{"kind":"import","document":source,"export_id":export_id}})
  }).collect();
  serde_json::from_value(json!({"schema_version":13,"doc-root":{
    "type":"section","anchor":"AAAAAAAAAAE","heading":{"level":1,"title":"A"},"children":children
  }})).unwrap()
}

async fn bounded(f: &Fixture, request: Value) -> Value {
  let response = f.send(request.to_string()).await;
  assert_eq!(response.status(), StatusCode::OK);
  let bytes = to_bytes(response.into_body(), 16 * MAX_BYTES)
    .await
    .unwrap();
  assert!(bytes.len() <= MAX_BYTES);
  serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn repeated_titles_fit_without_changing_saved_titles() {
  for title in [
    "文".repeat(139731),
    "文".repeat(139730),
    "短い".to_owned(),
    "字".repeat(256),
    "字".repeat(257),
    "😀\"\n".repeat(139731),
  ] {
    let f = Fixture::new().await;
    let original = imports(f.source, (0..10).map(|_| id(1)));
    let mut batch = Batch::default();
    let consumer = f.consumer(&mut batch, &title, &original);
    f.commit(batch).await;
    for limit in [10, 50] {
      let page =
        bounded(&f, json!({"document":f.source,"limit":limit}))
          .await;
      let items = page["items"].as_array().unwrap();
      assert_eq!(items.len(), 10);
      let expected = if title.chars().count() <= 256 {
        title.clone()
      } else {
        format!(
          "{}…",
          title.chars().take(256).collect::<String>()
        )
      };
      for (n, item) in items.iter().enumerate() {
        assert_eq!(item["title"], expected);
        assert_eq!(item["document"], consumer.to_string());
        assert_eq!(
          item["key"],
          URL_SAFE_NO_PAD.encode((n as u64 + 2).to_be_bytes())
        );
      }
    }
    assert_eq!(
      f.store
        .get(&f.ns.entry(consumer))
        .await
        .unwrap()
        .unwrap(),
      encode(&f.row(consumer, &title)).unwrap()
    );
  }
}

#[tokio::test]
async fn many_detached_exports_fit_even_with_one_location() {
  for documents in [1, 100, 107] {
    check_detached(documents).await;
  }
}

async fn check_detached(documents: usize) {
  let f = Fixture::new().await;
  let mut batch = Batch::default();
  for n in 0..documents {
    f.consumer(
      &mut batch,
      "短題",
      &imports(f.source, (n * 512..(n + 1) * 512).map(id)),
    );
  }
  f.commit(batch).await;
  let count = documents * 512;
  for limit in [1, 10, 50] {
    let page =
      bounded(&f, json!({"document":f.source,"limit":limit}))
        .await;
    assert_eq!(page["total"], count);
    assert_eq!(page["items"].as_array().unwrap().len(), limit);
    assert_eq!(page["exports"].as_array().unwrap().len(), 100);
    assert_eq!(page["exports_truncated"], true);
    let candidates = bounded(
      &f,
      json!({
        "document": f.source, "view": "exports",
        "version": page["version"], "limit": limit
      }),
    )
    .await;
    assert_eq!(
      candidates["exports"].as_array().unwrap().len(),
      limit
    );
    assert_eq!(candidates["more"], true);
    assert_eq!(candidates["exports"][0]["export_id"], id(0));
    assert_eq!(
      candidates["exports"][limit - 1]["export_id"],
      id(limit - 1)
    );
  }
  let last = id(count - 1);
  let filtered = bounded(
    &f,
    json!({"document":f.source,"export_id":last,"limit":1}),
  )
  .await;
  let tail = bounded(&f, json!({
    "document": f.source, "view": "exports",
    "version": filtered["version"], "after": id(count - 2), "limit": 1
  })).await;
  assert_eq!(tail["more"], false);
  assert_eq!(tail["exports"], filtered["exports"]);
  assert_eq!(filtered["total"], 1);
  assert_eq!(filtered["items"][0]["export_id"], last);
}

#[tokio::test]
async fn page_unused_definitions_and_detached_ids() {
  let f = Fixture::new().await;
  let mut batch = Batch::default();
  let source: Document = serde_json::from_value(json!({
    "schema_version":13,
    "metadata":{"exports":[
      {"id":id(2),"name":"同名","target":{"kind":"section","key":"AAAAAAAAAAI"}},
      {"id":id(5),"name":"同名","target":{"kind":"section","key":"AAAAAAAAAAI"}}
    ]},
    "doc-root":{"type":"section","anchor":"AAAAAAAAAAE","heading":{"level":1,"title":"A"},
      "children":[{"type":"section","anchor":"AAAAAAAAAAI","heading":{"level":2,"title":"B"},"children":[]}]}
  })).unwrap();
  batch
    .writes
    .push((f.ns.body(f.source), Some(pack(&source).unwrap())));
  for ids in [vec![7, 4, 5, 4, 3], vec![6, 1, 4, 5, 5]] {
    f.consumer(
      &mut batch,
      "消費側",
      &imports(f.source, ids.into_iter().map(id)),
    );
  }
  f.commit(batch).await;
  let locations = bounded(
    &f,
    json!({"view":"locations","document":f.source,"limit":3}),
  )
  .await;
  assert!(locations.get("exports").is_none());
  assert_eq!(locations["total"], 10);
  let version = &locations["version"];
  let base = json!({
    "view": "exports", "document": f.source,
    "version": version, "limit": 2
  });
  let mut request = base.clone();
  let mut pages = vec![];
  let mut rows = vec![];
  loop {
    let page = bounded(&f, request.clone()).await;
    assert_eq!(&page["version"], version);
    assert_eq!(
      page["definitions"],
      json!({(id(2)):"同名",(id(5)):"同名"})
    );
    assert!(page.get("items").is_none());
    assert_eq!(page["after"], request["after"]);
    rows.extend(
      page["exports"].as_array().unwrap().iter().cloned(),
    );
    let more = page["more"].as_bool().unwrap();
    pages.push((request.clone(), page));
    if !more {
      break;
    }
    assert!(rows.len() < 7);
    request["after"] =
      rows.last().unwrap()["export_id"].clone();
  }
  assert_eq!(rows.len(), 7);
  for (n, row) in (1..=7).zip(&rows) {
    let (documents, total) = match n {
      2 => (0, 0),
      4 | 5 => (2, 3),
      _ => (1, 1),
    };
    assert_eq!(
      *row,
      json!({"export_id":id(n),"documents":documents,"total":total})
    );
  }
  for (request, page) in pages.into_iter().rev() {
    assert_eq!(bounded(&f, request).await, page);
  }
  for (search, expected) in [
    ("同名".to_owned(), vec![&rows[1], &rows[4]]),
    (id(7), vec![&rows[6]]),
  ] {
    let mut search_request = base.clone();
    search_request["search"] = json!(search);
    let page = bounded(&f, search_request).await;
    assert_eq!(page["exports"], json!(expected));
    assert_eq!(page["more"], false);
  }
  let mut seen = std::collections::HashSet::new();
  let mut locations_pages = vec![];
  for offset in [0, 3, 6, 9] {
    let query = json!({
      "document": f.source, "view": "locations",
      "version": version, "offset": offset, "limit": 3
    });
    let page = bounded(&f, query.clone()).await;
    for row in page["items"].as_array().unwrap() {
      assert!(
        seen.insert((
          row["document"].clone(),
          row["key"].clone()
        ))
      );
    }
    locations_pages.push((query, page));
  }
  assert_eq!(seen.len(), 10);
  for (query, page) in locations_pages.into_iter().rev() {
    assert_eq!(bounded(&f, query).await, page);
  }
  let mut change = Batch::default();
  advance(&mut change, Namespace::Global);
  *f.store.pending.lock().unwrap() = Some(change);
  f.reject(request, StatusCode::CONFLICT).await;
  f.reject(
    json!({
      "document": f.source, "view": "locations",
      "version": version
    }),
    StatusCode::CONFLICT,
  )
  .await;
}
