use super::*;
use sousarc_model::external::{
  ExternalAccess, GrantTarget, TargetKind,
};

fn session(f: &SearchFixture) -> ExternalAccess {
  ExternalAccess {
    user: f.owner.clone(),
    grant_id: "reader".into(),
    target: None,
    read: true,
    write: false,
    batch_export: false,
    images: false,
    session_name: None,
    expires_at: u64::MAX,
    public_origin: "https://example.test".into(),
    public_path: String::new(),
    checks: vec![("session/revoked".into(), None)],
  }
}

async fn references(
  gate: &Arc<BodyGate>,
) -> (SharedStore, SearchFixture) {
  let store: SharedStore = gate.clone();
  let f = SearchFixture::write(&store).await;
  let ns = namespace(&f.owner);
  let mut fixture: Value = serde_json::from_str(include_str!(
    "../../ssdf/tests/fixtures/references.json"
  ))
  .unwrap();
  let root = &mut fixture["body"]["doc-root"];
  let items = root["children"].as_array_mut().unwrap();
  for node in &mut items[0..4] {
    node["ref"]["document"] = json!(f.destination.key);
  }
  // Keep the index, the import and an unavailable target.
  items.drain(2..4);
  let destination =
    ns.body(parse_key(&f.destination.key).unwrap());
  *gate.key.lock().unwrap() = Some(destination.clone());
  let mut batch = Batch::default();
  for (path, body) in [
    (
      ns.working_body(parse_key(&f.page.key).unwrap()),
      &fixture["body"],
    ),
    (destination, &fixture["sources"][0]["body"]),
  ] {
    let doc: Document =
      serde_json::from_value(body.clone()).unwrap();
    put(&mut batch, path, pack(&doc).unwrap());
  }
  advance(&mut batch, ns);
  assert!(store.commit(batch).await.unwrap());
  (store, f)
}

#[tokio::test]
async fn book_filter_allows_other_readable_sources_but_book_grant_does_not()
 {
  let gate = Arc::new(BodyGate::default());
  let (store, f) = references(&gate).await;
  let access = session(&f);
  let app = super::super::app(&store, MAX_BYTES)
    .layer(axum::Extension(access.clone()));
  let query = json!({"query":"青葉","book":f.book.key});
  let resolved = json!({
    "query": "青葉", "book": f.book.key, "resolution": "resolved"
  });
  let source: Value = json_response(
    post_search(&app, Some(&f.owner), query).await,
  )
  .await;
  assert_eq!(source["hits"], json!([]));
  let snapshot: Snapshot = json_response(
    get(&app, &f.snapshot_path(), Some(&f.owner)).await,
  )
  .await;
  assert!(
    snapshot
      .documents
      .iter()
      .flat_map(|doc| &doc.fragments)
      .all(|fragment| !fragment.text.contains("青葉"))
  );
  assert_eq!(gate.reads.load(Ordering::SeqCst), 0);

  let mut grant = access.clone();
  grant.target = Some(GrantTarget {
    kind: TargetKind::Book,
    key: f.book.key.clone(),
  });
  let external = external_search_app(&store);
  let old_mcp = super::super::app(&store, MAX_BYTES)
    .layer(axum::Extension(grant.clone()));
  for response in [
    external_post_search(
      &external,
      Some(&grant),
      resolved.clone(),
    )
    .await,
    post_search(&old_mcp, Some(&f.owner), resolved.clone())
      .await,
  ] {
    let denied: Value = json_response(response).await;
    assert_eq!(denied["hits"], json!([]));
    assert_eq!(denied["incomplete"], false);
  }
  assert_eq!(gate.reads.load(Ordering::SeqCst), 0);

  let reader: Value = json_response(
    post_search(&app, Some(&f.owner), resolved.clone()).await,
  )
  .await;
  assert!(reader.get("node_hits").is_none());
  assert_eq!(reader["hits"].as_array().unwrap().len(), 1);
  assert_eq!(reader["hits"][0]["entry"]["key"], f.page.key);
  assert_eq!(reader["hits"][0]["anchor"], "Q000000000A");
  assert_eq!(reader["hits"][0]["reference_key"], "Q000000002A");
  assert_eq!(reader["hits"][0]["snippet"], "隊長は青葉");
  assert_eq!(gate.reads.load(Ordering::SeqCst), 1);
  grant.target = Some(GrantTarget {
    kind: TargetKind::Workshop,
    key: f.workshop.clone(),
  });
  let result: Value = json_response(
    external_search_at(
      &external,
      Some(&grant),
      &format!("?scope=document&root={}", f.page.key),
      resolved,
    )
    .await,
  )
  .await;
  assert_eq!(result["hits"].as_array().unwrap().len(), 1);
  let hit = &result["hits"][0];
  assert_eq!(hit["entry"]["key"], f.page.key);
  assert_eq!(hit["entry"]["parent"], Value::Null);
  assert_eq!(hit["anchor"], "Q000000000A");
  assert_eq!(hit["reference_key"], "Q000000002A");
  assert_eq!(hit["snippet"], "隊長は青葉");
  assert_eq!(result["node_hits"][0]["snippet"], "隊長は青葉");
  assert_eq!(result["node_hits"].as_array().unwrap().len(), 1);
  assert_eq!(
    result["node_hits"][0]["document_key"],
    f.page.key
  );
  assert_eq!(
    result["node_hits"][0]["node_handle"],
    "Q000000002A"
  );
  assert!(!result.to_string().contains(&f.destination.key));

  // The destination is both a candidate and a dependency. Decode it once.
  gate.reads.store(0, Ordering::SeqCst);
  let all: Value = json_response(
    post_search(
      &app,
      Some(&f.owner),
      json!({"query":"青葉","resolution":"resolved"}),
    )
    .await,
  )
  .await;
  assert_eq!(all["hits"].as_array().unwrap().len(), 2);
  assert_eq!(gate.reads.load(Ordering::SeqCst), 1);
  for term in ["北部", "参照先を利用できません"] {
    let request = json!({
      "query": term, "book": f.book.key, "resolution": "resolved"
    });
    let result: Value = json_response(
      post_search(&app, Some(&f.owner), request).await,
    )
    .await;
    assert_eq!(result["hits"], json!([]));
  }
}

fn retrieve_chapter(document: &str) -> Document {
  serde_json::from_value(json!({
    "schema_version": 11,
    "doc-root": {
      "type": "section", "anchor": "AAAAAAAAAAE",
      "heading": {"level": 1, "title": "利用先"},
      "children": [{
        "type": "block_reference", "key": "Q000000005A",
        "ref": {
          "kind": "retrieve", "document": document,
          "target": {"kind": "section", "key": "Q000000000A"}
        }
      }]
    }
  }))
  .unwrap()
}

#[tokio::test]
async fn direct_and_nested_indexes_skip_oversized_sources() {
  let gate = Arc::new(BodyGate::default());
  let store: SharedStore = gate.clone();
  let f = SearchFixture::write(&store).await;
  let ns = namespace(&f.owner);
  let destination =
    ns.body(parse_key(&f.destination.key).unwrap());
  *gate.key.lock().unwrap() = Some(destination.clone());
  let mut batch = Batch::default();
  put(
    &mut batch,
    destination,
    pack(&sample_body(&"x".repeat(1024 * 1024 + 1))).unwrap(),
  );
  // The Book matches directly. Its child Page retrieves the same
  // section, so it encounters the index one level deeper.
  let book: Document = serde_json::from_value(json!({
    "schema_version": 11,
    "doc-root": {
      "type": "section", "anchor": "Q000000000A",
      "heading": {"level": 1, "title": "第一章"},
      "children": [{
        "type": "block_reference", "key": "Q000000001A",
        "ref": {"kind": "index", "document": f.destination.key}
      }]
    }
  }))
  .unwrap();
  let page = retrieve_chapter(&f.book.key);
  put(
    &mut batch,
    ns.body(parse_key(&f.book.key).unwrap()),
    pack(&book).unwrap(),
  );
  put(
    &mut batch,
    ns.working_body(parse_key(&f.page.key).unwrap()),
    pack(&page).unwrap(),
  );
  advance(&mut batch, ns);
  assert!(store.commit(batch).await.unwrap());

  let result: Value = json_response(
    external_search_at(
      &external_search_app(&store),
      Some(&session(&f)),
      &format!("?scope=subtree&root={}", f.book.key),
      json!({"query":"第一章","resolution":"resolved"}),
    )
    .await,
  )
  .await;
  assert_eq!(gate.reads.load(Ordering::SeqCst), 0, "{result}");
  assert_eq!(result["incomplete"], false);
  let hits = result["hits"].as_array().unwrap();
  assert_eq!(hits.len(), 2);
  assert!(
    hits.iter().any(|hit| hit["entry"]["key"] == f.book.key
      && hit.get("reference_key").is_none())
  );
  assert!(
    hits.iter().any(|hit| hit["entry"]["key"] == f.page.key
      && hit["reference_key"] == "Q000000005A")
  );
}

#[tokio::test]
async fn resolved_search_uses_formula_values_and_omits_diagnostics()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let f = SearchFixture::write(&store).await;
  let ns = namespace(&f.owner);
  let mut batch = Batch::default();
  let doc: Document = serde_json::from_str(include_str!(
    "../../ssdf/tests/fixtures/functions.json"
  ))
  .unwrap();
  put(
    &mut batch,
    ns.working_body(parse_key(&f.page.key).unwrap()),
    pack(&doc).unwrap(),
  );
  advance(&mut batch, ns);
  assert!(store.commit(batch).await.unwrap());
  let app = external_search_app(&store);
  for (term, resolution, expected) in [
    ("48", "source", false),
    ("48", "resolved", true),
    ("cell_offset", "source", true),
    ("cell_offset", "resolved", false),
    ("セルを計算できません", "resolved", false),
  ] {
    let request = json!({
      "query": term, "resolution": resolution, "book": f.book.key
    });
    let result: Value = json_response(
      external_post_search(&app, Some(&session(&f)), request)
        .await,
    )
    .await;
    assert_eq!(
      result["hits"].as_array().unwrap().len(),
      usize::from(expected),
      "{term} {resolution}"
    );
    if expected {
      assert_eq!(
        result["node_hits"][0]["node_handle"],
        "doubled000A"
      );
    }
  }

  // The .inner() copy is navigable via its formula cell in the source.
  for term in ["帆船", "白"] {
    let request = json!({
      "query": term, "resolution": "resolved", "book": f.book.key
    });
    let result: Value = json_response(
      external_post_search(&app, Some(&session(&f)), request)
        .await,
    )
    .await;
    assert_eq!(result["incomplete"], false);
    assert_eq!(result["hits"][0]["entry"]["key"], f.page.key);
    assert!(result["hits"][0].get("reference_key").is_none());
    let nodes = result["node_hits"].as_array().unwrap();
    assert_eq!(nodes.len(), 3, "{term} {result}");
    for (hit, (key, kind, snippet)) in nodes.iter().zip([
      ("placeIcon0A", "inline_image", term),
      ("copied0000A", "function_cell", term),
      ("display000A", "function_cell", "北港 帆船 白"),
    ]) {
      assert_eq!(hit["document_key"], f.page.key);
      assert_eq!(hit["snippet"], snippet);
      let handle = hit["node_handle"].as_str().unwrap();
      assert_eq!(handle, key, "{term}");
      let source = sousarc_ssdf::external::node(&doc, handle)
        .unwrap()
        .unwrap();
      assert_eq!(source["type"], kind);
    }
  }
}

#[tokio::test]
async fn incomplete_dependencies_cannot_make_not_true() {
  let gate = Arc::new(BodyGate::default());
  let (store, f) = references(&gate).await;
  let ns = namespace(&f.owner);
  let mut batch = Batch::default();
  put(
    &mut batch,
    ns.body(parse_key(&f.destination.key).unwrap()),
    pack(&sample_body(&"青葉".repeat(5000))).unwrap(),
  );
  advance(&mut batch, ns);
  assert!(store.commit(batch).await.unwrap());
  let app = super::super::app(&store, 4096)
    .layer(axum::Extension(session(&f)));
  let query = json!({
    "condition": {"and": [{"term": "新題"}, {"not": {"term": "青葉"}}]},
    "book": f.book.key, "resolution": "resolved"
  });
  let result: Value = json_response(
    post_search(&app, Some(&f.owner), query.clone()).await,
  )
  .await;
  assert_eq!(gate.reads.load(Ordering::SeqCst), 1);
  assert_eq!(result["incomplete"], true);
  assert_eq!(result["hits"], json!([]));

  let children: Vec<_> = (0
    ..=sousarc_ssdf::resolution::MAX_DOCUMENTS)
    .map(|i| {
      json!({
        "type":"block_reference","key":format!("Q{i:09}A"),
        "ref":{"kind":"snippet","document":Uuid::now_v7()}
      })
    })
    .collect();
  let doc: Document = serde_json::from_value(json!({
    "schema_version": 11,
    "doc-root": {
      "type": "section", "anchor": "AAAAAAAAAAE",
      "heading": {"level": 1, "title": "第一章"},
      "children": children
    }
  }))
  .unwrap();
  let mut batch = Batch::default();
  put(
    &mut batch,
    ns.working_body(parse_key(&f.page.key).unwrap()),
    pack(&doc).unwrap(),
  );
  advance(&mut batch, ns);
  assert!(store.commit(batch).await.unwrap());
  let app = super::super::app(&store, MAX_BYTES)
    .layer(axum::Extension(session(&f)));
  let result: Value = json_response(
    post_search(&app, Some(&f.owner), query).await,
  )
  .await;
  assert_eq!(result["incomplete"], true);
  assert_eq!(result["hits"], json!([]));
}

#[tokio::test]
async fn recheck_session_and_visibility_after_dependency_read()
{
  for revoke_session in [false, true] {
    let gate = Arc::new(BodyGate::default());
    let (store, f) = references(&gate).await;
    let ns = namespace(&f.owner);
    let app = super::super::app(&store, MAX_BYTES)
      .layer(axum::Extension(session(&f)));
    gate.armed.store(true, Ordering::SeqCst);
    let read = tokio::spawn(async move {
      let query = json!({
        "query": "青葉", "book": f.book.key, "resolution": "resolved"
      });
      post_search(&app, Some(&f.owner), query).await
    });
    tokio::time::timeout(
      std::time::Duration::from_secs(5),
      gate.reached.notified(),
    )
    .await
    .unwrap();
    let mut batch = Batch::default();
    if revoke_session {
      put(&mut batch, "session/revoked".into(), vec![]);
    } else {
      put(
        &mut batch,
        ns.deletion(parse_key(&f.destination.key).unwrap()),
        vec![],
      );
      advance(&mut batch, ns);
    }
    assert!(store.commit(batch).await.unwrap());
    gate.resume.notify_one();
    let response = read.await.unwrap();
    if revoke_session {
      assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    } else {
      let result: Value = json_response(response).await;
      assert_eq!(result["hits"], json!([]));
    }
  }
}

#[tokio::test]
async fn every_hop_must_be_inside_the_delegated_book() {
  let gate = Arc::new(BodyGate::default());
  let (store, f) = references(&gate).await;
  let ns = namespace(&f.owner);
  let mut batch = Batch::default();
  // Book A retrieves its own Page. That Page imports from Book B.
  let doc = retrieve_chapter(&f.page.key);
  put(
    &mut batch,
    ns.body(parse_key(&f.book.key).unwrap()),
    pack(&doc).unwrap(),
  );
  advance(&mut batch, ns);
  assert!(store.commit(batch).await.unwrap());
  let app = external_search_app(&store);
  let scope = format!("?scope=document&root={}", f.book.key);
  let mut access = session(&f);
  access.target = Some(GrantTarget {
    kind: TargetKind::Book,
    key: f.book.key.clone(),
  });
  for (term, expected) in [("第一章", 1), ("青葉", 0)] {
    let result: Value = json_response(
      external_search_at(
        &app,
        Some(&access),
        &scope,
        json!({"query": term, "resolution":"resolved"}),
      )
      .await,
    )
    .await;
    assert_eq!(
      result["hits"].as_array().unwrap().len(),
      expected
    );
  }
  assert_eq!(gate.reads.load(Ordering::SeqCst), 0);
  let result: Value = json_response(
    external_search_at(
      &app,
      Some(&session(&f)),
      &scope,
      json!({"query":"青葉","resolution":"resolved"}),
    )
    .await,
  )
  .await;
  assert_eq!(result["hits"][0]["entry"]["key"], f.book.key);
  assert_eq!(
    result["node_hits"][0]["node_handle"],
    "Q000000005A"
  );
  assert_eq!(gate.reads.load(Ordering::SeqCst), 1);
}
