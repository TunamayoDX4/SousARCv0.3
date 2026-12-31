use super::editor::{post, sample_body, writer_app};
use super::*;
use crate::catalog::{Catalog, WorkingEntry, WorkingVersion};
use sousarc_model::{
  CreatePage, Placement, ReorderEntries, SaveReceipt,
};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};

pub(super) fn member(
  kind: Kind,
  workshop: Option<&str>,
  parent: Option<&Entry>,
  name: &str,
) -> Entry {
  let mut row = entry(kind, &format!("資料{name}"), workshop);
  row.parent = parent.map(|e| e.key.clone());
  if kind == Kind::Tag {
    row.scope = Some(if parent.is_some() {
      Scope::Book
    } else if workshop.is_some() {
      Scope::Workshop
    } else {
      Scope::Global
    });
  }
  row
}

fn move_entry(
  source: &Entry,
  placement: Placement,
  anchor: &Entry,
  base: &str,
) -> ReorderEntries {
  ReorderEntries {
    source_key: source.key.clone(),
    anchor_key: anchor.key.clone(),
    placement,
    base_revision: base.to_owned(),
  }
}

pub(super) async fn tree(
  routes: &Router,
  owner: &User,
  workshop: &str,
) -> Tree {
  msgpack(
    get(
      routes,
      &format!(
        "/workshops/{workshop}/tree?order_versions=true"
      ),
      Some(owner),
    )
    .await,
  )
  .await
}

fn revision<'a>(tree: &'a Tree, entry: &Entry) -> &'a str {
  tree
    .order_versions
    .iter()
    .find(|g| g.parent == entry.parent && g.kind == entry.kind)
    .map_or("0", |g| g.revision.as_str())
}

pub(super) fn ids(entries: &[Entry]) -> Vec<&str> {
  entries.iter().map(|e| e.key.as_str()).collect()
}

#[tokio::test]
async fn groups_order_tree_search_and_tag_documents_after_reopen()
 {
  use Placement::{After, Before};
  let files = tempfile::tempdir().unwrap();
  let path = files.path().join("documents");
  let store = sousarc_fjall::open(&path).unwrap();
  let owner = user("工房主");
  let ns = namespace(&owner);
  let mut batch = Batch::default();
  let first = add_workshop(&mut batch, &owner, "第一工房");
  let second = add_workshop(&mut batch, &owner, "第二工房");
  let ws = Some(first.as_str());
  let a = member(Kind::Book, ws, None, "甲");
  let b = member(Kind::Book, ws, None, "乙");
  let x = member(Kind::Page, ws, Some(&a), "一頁");
  let y = member(Kind::Page, ws, Some(&a), "二頁");
  let x1 = member(Kind::Page, ws, Some(&x), "子頁");
  let b1 = member(Kind::Page, ws, Some(&b), "別冊の頁");
  let bt = member(Kind::Tag, ws, Some(&a), "本タグ甲");
  let bt2 = member(Kind::Tag, ws, Some(&a), "本タグ乙");
  let wt = member(Kind::Tag, ws, None, "工房タグ甲");
  let wt2 = member(Kind::Tag, ws, None, "工房タグ乙");
  let elsewhere =
    member(Kind::Book, Some(&second), None, "別の工房");
  let global = member(Kind::Tag, None, None, "全体");
  // 元の order は親子・別グループで入り交じっている。
  for (ordinal, e) in [
    &bt, &wt, &x1, &b1, &x, &y, &a, &b, &bt2, &wt2, &elsewhere,
  ]
  .into_iter()
  .enumerate()
  {
    add_entry(&mut batch, ns, e.clone(), ordinal);
    if e.kind != Kind::Tag {
      put(
        &mut batch,
        ns.assignment(
          parse_key(&global.key).unwrap(),
          parse_key(&e.key).unwrap(),
        ),
        vec![],
      );
    }
  }
  add_entry(&mut batch, Namespace::Global, global.clone(), 0);
  put(
    &mut batch,
    ns.body(parse_key(&x.key).unwrap()),
    pack(&sample_body("並べ替え前の本文")).unwrap(),
  );
  assert!(store.commit(batch).await.unwrap());
  reindex(&store, &owner, MAX_BYTES).await.unwrap();

  let routes = writer_app(&store, MAX_BYTES);
  let initial = tree(&routes, &owner, &first).await;
  assert!(initial.order_versions.is_empty());
  let children = format!("/documents/{}/collection", a.key);
  let collection: CollectionResponse =
    msgpack(get(&routes, &children, Some(&owner)).await).await;
  assert_eq!(collection.order_revision.as_deref(), Some("0"));
  assert_eq!(
    collection.tag_order_revision.as_deref(),
    Some("0")
  );
  assert_eq!(
    collection
      .items
      .into_iter()
      .map(|item| item.entry)
      .collect::<Vec<_>>(),
    [x.clone(), y.clone(), bt.clone(), bt2.clone()]
  );
  assert_eq!(
    ids(&initial.entries),
    [&a, &x, &x1, &y, &bt, &bt2, &b, &b1, &wt, &wt2, &global]
      .map(|e| e.key.as_str())
  );
  let original = store.scan("").await.unwrap();
  let endpoint = format!("/workshops/{first}/tree/reorder");
  for input in [
    move_entry(&b, Before, &a, "0"),
    move_entry(&x, After, &y, "0"),
    move_entry(&bt2, Before, &bt, "0"),
    move_entry(&wt, After, &wt2, "0"),
  ] {
    let res =
      post(&routes, &endpoint, Some(&owner), &input).await;
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
    assert!(
      to_bytes(res.into_body(), 1).await.unwrap().is_empty()
    );
  }
  let saved = tree(&routes, &owner, &first).await;
  assert_eq!(saved.order_versions.len(), 4);
  for suffix in ["", "?order_versions=false"] {
    let path = format!("/workshops/{first}/tree{suffix}");
    let legacy: serde_json::Value =
      msgpack(get(&routes, &path, Some(&owner)).await).await;
    assert!(legacy.get("order_versions").is_none());
    assert_eq!(
      legacy["entries"],
      serde_json::to_value(&saved.entries).unwrap()
    );
  }
  for e in [&a, &x, &bt, &wt] {
    assert_ne!(revision(&saved, e), "0");
  }
  let changed = store.scan("").await.unwrap();
  let preserved: Vec<_> = changed
    .iter()
    .filter(|(k, _)| {
      !k.contains("/order/") && k != &ns.revision()
    })
    .collect();
  assert_eq!(
    preserved,
    original
      .iter()
      .filter(|(k, _)| k != &ns.revision())
      .collect::<Vec<_>>()
  );

  for (input, expected) in [
    (move_entry(&b, Before, &a, "0"), StatusCode::CONFLICT),
    (
      move_entry(&b, Before, &a, revision(&saved, &a)),
      StatusCode::NO_CONTENT,
    ),
    (
      move_entry(&a, After, &a, revision(&saved, &a)),
      StatusCode::NO_CONTENT,
    ),
  ] {
    assert_eq!(
      post(&routes, &endpoint, Some(&owner), &input)
        .await
        .status(),
      expected
    );
  }
  assert_eq!(changed, store.scan("").await.unwrap());
  drop(routes);
  drop(store);

  let store = sousarc_fjall::open(&path).unwrap();
  let routes = writer_app(&store, MAX_BYTES);
  let restored = tree(&routes, &owner, &first).await;
  assert_eq!(saved, restored);
  let collection: CollectionResponse =
    msgpack(get(&routes, &children, Some(&owner)).await).await;
  assert_eq!(
    collection.order_revision.as_deref(),
    Some(revision(&restored, &x))
  );
  assert_eq!(
    collection.tag_order_revision.as_deref(),
    Some(revision(&restored, &bt))
  );
  assert_eq!(
    collection
      .items
      .into_iter()
      .map(|item| item.entry)
      .collect::<Vec<_>>(),
    [y.clone(), x.clone(), bt2.clone(), bt.clone()]
  );
  let expected =
    [&b, &b1, &a, &y, &x, &x1, &bt2, &bt, &wt2, &wt, &global]
      .map(|e| e.key.as_str());
  assert_eq!(ids(&restored.entries), expected);
  let other = tree(&routes, &owner, &second).await;
  assert!(other.order_versions.is_empty());
  assert_eq!(
    ids(&other.entries),
    [&elsewhere.key, &global.key]
  );
  for (scope, mut expected_hits) in [
    (Some(first.as_str()), expected.to_vec()),
    (None, expected.to_vec()),
  ] {
    if scope.is_none() {
      expected_hits
        .insert(expected_hits.len() - 1, &elsewhere.key);
    }
    let hits = search(&routes, &owner, "資料", scope).await;
    assert_eq!(
      hits
        .iter()
        .map(|h| h.entry.key.as_str())
        .collect::<Vec<_>>(),
      expected_hits
    );
  }
  let tagged: Vec<Entry> = msgpack(
    get(
      &routes,
      &format!("/tags/{}/documents", global.key),
      Some(&owner),
    )
    .await,
  )
  .await;
  assert_eq!(
    ids(&tagged),
    [&b, &b1, &a, &y, &x, &x1, &elsewhere]
      .map(|e| e.key.as_str())
  );
}

#[tokio::test]
async fn working_rows_hide_stale_members_and_new_siblings_append_in_legacy_order()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("工房主");
  let ns = namespace(&owner);
  let mut batch = Batch::default();
  let workshop = add_workshop(&mut batch, &owner, "本棚");
  let ws = Some(workshop.as_str());
  let book = member(Kind::Book, ws, None, "本");
  let a = member(Kind::Page, ws, Some(&book), "甲");
  let mut b = member(Kind::Page, ws, Some(&book), "乙");
  let c = member(Kind::Page, ws, Some(&book), "丙");
  let nested = member(Kind::Page, ws, Some(&b), "内側");
  let nested2 = member(Kind::Page, ws, Some(&b), "内側二");
  for (i, e) in [&book, &a, &b, &c, &nested, &nested2]
    .into_iter()
    .enumerate()
  {
    add_entry(&mut batch, ns, e.clone(), 20 + i);
  }
  assert!(store.commit(batch).await.unwrap());
  let routes = writer_app(&store, MAX_BYTES);
  let endpoint = format!("/workshops/{workshop}/tree/reorder");
  for input in [
    move_entry(&c, Placement::Before, &a, "0"),
    move_entry(&nested2, Placement::Before, &nested, "0"),
  ] {
    assert_eq!(
      post(&routes, &endpoint, Some(&owner), &input)
        .await
        .status(),
      StatusCode::NO_CONTENT
    );
  }
  let initial = tree(&routes, &owner, &workshop).await;
  assert_eq!(initial.order_versions.len(), 2);
  let mut batch = Batch::default();
  batch
    .writes
    .push((ns.entry(parse_key(&a.key).unwrap()), None));
  b.parent = Some(b.key.clone());
  let row = WorkingEntry {
    row: EntryRow {
      entry: b.clone(),
      order: 0,
      short_summary: None,
      overview_markdown: None,
    },
    version: WorkingVersion::default(),
  };
  put(
    &mut batch,
    ns.working_entry(parse_key(&b.key).unwrap()),
    encode(&row).unwrap(),
  );
  let x = member(Kind::Page, ws, Some(&book), "追加一");
  let y = member(Kind::Page, ws, Some(&book), "追加二");
  add_entry(&mut batch, ns, y.clone(), 1);
  add_entry(&mut batch, ns, x.clone(), 0);
  assert!(store.commit(batch).await.unwrap());
  let live = tree(&routes, &owner, &workshop).await;
  assert_eq!(
    ids(&live.entries),
    [&book.key, &c.key, &x.key, &y.key]
  );
  assert_eq!(live.order_versions.len(), 1);
  assert_eq!(revision(&initial, &c), revision(&live, &c));
  let stranger = user("別の所有者");
  let mut batch = Batch::default();
  let foreign = add_workshop(&mut batch, &stranger, "非公開");
  let private =
    member(Kind::Book, Some(&foreign), None, "非公開");
  add_entry(
    &mut batch,
    namespace(&stranger),
    private.clone(),
    0,
  );
  let elsewhere =
    add_workshop(&mut batch, &owner, "同じ所有者の別工房");
  let other = member(
    Kind::Book,
    Some(&elsewhere),
    None,
    "同じ所有者の別冊",
  );
  add_entry(&mut batch, ns, other.clone(), 0);
  let local_tag = member(Kind::Tag, ws, Some(&book), "本タグ");
  add_entry(&mut batch, ns, local_tag.clone(), 0);
  let child = member(Kind::Page, ws, Some(&c), "異なる親の子");
  add_entry(&mut batch, ns, child.clone(), 0);
  let global = member(Kind::Tag, None, None, "全体");
  add_entry(&mut batch, Namespace::Global, global.clone(), 0);
  assert!(store.commit(batch).await.unwrap());
  let snapshot = store.scan("").await.unwrap();
  for (source, anchor, expected) in [
    (&a, &c, StatusCode::NOT_FOUND),
    (&c, &b, StatusCode::NOT_FOUND),
    (&nested, &c, StatusCode::NOT_FOUND),
    (&c, &private, StatusCode::NOT_FOUND),
    (&book, &other, StatusCode::NOT_FOUND),
    (&c, &local_tag, StatusCode::BAD_REQUEST),
    (&c, &child, StatusCode::BAD_REQUEST),
    (&c, &global, StatusCode::FORBIDDEN),
    (&global, &local_tag, StatusCode::FORBIDDEN),
  ] {
    let input = move_entry(
      source,
      Placement::After,
      anchor,
      revision(&live, &c),
    );
    assert_eq!(
      post(&routes, &endpoint, Some(&owner), &input)
        .await
        .status(),
      expected
    );
  }
  let input =
    move_entry(&x, Placement::Before, &c, revision(&live, &c));
  assert_eq!(
    post(&routes, &endpoint, None, &input).await.status(),
    StatusCode::UNAUTHORIZED
  );
  assert_eq!(
    post(&routes, &endpoint, Some(&stranger), &input)
      .await
      .status(),
    StatusCode::NOT_FOUND
  );
  assert_eq!(store.scan("").await.unwrap(), snapshot);
}

#[tokio::test]
async fn concurrent_create_and_other_group_reorder_retry_but_same_group_conflicts()
 {
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("工房主");
  let ns = namespace(&owner);
  let mut batch = Batch::default();
  let workshop = add_workshop(&mut batch, &owner, "工房");
  let ws = Some(workshop.as_str());
  let book = member(Kind::Book, ws, None, "先冊");
  let other = member(Kind::Book, ws, None, "後冊");
  let a = member(Kind::Page, ws, Some(&book), "一頁");
  let b = member(Kind::Page, ws, Some(&book), "二頁");
  for (i, e) in [&book, &other, &a, &b].into_iter().enumerate()
  {
    add_entry(&mut batch, ns, e.clone(), i);
  }
  assert!(store.commit(batch).await.unwrap());
  let app = writer_app(&store, MAX_BYTES);
  let path = format!("/workshops/{workshop}/tree/reorder");
  let books = move_entry(&book, Placement::After, &other, "0");
  let pages = move_entry(&b, Placement::Before, &a, "0");
  let create = CreatePage {
    short_summary: None,
    overview_markdown: None,
    parent_key: book.key.clone(),
    request_id: "同時作成".into(),
    id: None,
    title: "追加".into(),
    body: sample_body("追加ページの本文"),
  };
  let (books, pages, created) = tokio::join!(
    post(&app, &path, Some(&owner), &books),
    post(&app, &path, Some(&owner), &pages),
    post(&app, "/pages", Some(&owner), &create),
  );
  assert_eq!(
    (books.status(), pages.status()),
    (StatusCode::NO_CONTENT, StatusCode::NO_CONTENT)
  );
  let created: SaveReceipt = msgpack(created).await;
  let c = &created.entry;
  let state = tree(&app, &owner, &workshop).await;
  assert_eq!(
    ids(&state.entries),
    [&other.key, &book.key, &b.key, &a.key, &c.key]
  );
  let base = revision(&state, &a);
  let left = move_entry(&a, Placement::Before, &b, base);
  let right = move_entry(&b, Placement::After, c, base);
  let (left, right) = tokio::join!(
    post(&app, &path, Some(&owner), &left),
    post(&app, &path, Some(&owner), &right),
  );
  let expected = match (left.status(), right.status()) {
    (StatusCode::NO_CONTENT, StatusCode::CONFLICT) => {
      [&a.key, &b.key, &c.key]
    }
    (StatusCode::CONFLICT, StatusCode::NO_CONTENT) => {
      [&a.key, &c.key, &b.key]
    }
    _ => panic!("unexpected reorder statuses"),
  };
  let live = tree(&app, &owner, &workshop).await;
  assert_eq!(ids(&live.entries[2..]), expected);
  assert_ne!(revision(&live, &a), base);
  assert_eq!(revision(&live, &book), revision(&state, &book));
}

#[tokio::test]
async fn reorder_requires_one_bounded_named_message() {
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("工房主");
  let mut batch = Batch::default();
  let workshop = add_workshop(&mut batch, &owner, "工房");
  let source =
    member(Kind::Book, Some(&workshop), None, "先冊");
  let anchor =
    member(Kind::Book, Some(&workshop), None, "後冊");
  add_entry(&mut batch, namespace(&owner), source.clone(), 0);
  add_entry(&mut batch, namespace(&owner), anchor.clone(), 1);
  assert!(store.commit(batch).await.unwrap());
  let init = store.scan("").await.unwrap();
  let routes = writer_app(&store, MAX_BYTES);
  let input =
    move_entry(&anchor, Placement::Before, &source, "0");
  let named = encode(&input).unwrap();
  let mut extra = serde_json::to_value(&input).unwrap();
  extra["unknown"] = json!(42);
  let mut unknown_placement =
    serde_json::to_value(&input).unwrap();
  unknown_placement["placement"] = json!("first");
  let mut numeric_placement =
    serde_json::to_value(&input).unwrap();
  numeric_placement["placement"] = json!(0);
  let mut map_placement = serde_json::to_value(&input).unwrap();
  map_placement["placement"] = json!({"before":null});
  for (media, bytes, expected) in [
    (
      "application/json",
      named.clone(),
      StatusCode::UNSUPPORTED_MEDIA_TYPE,
    ),
    (
      "application/msgpack",
      rmp_serde::to_vec(&input).unwrap(),
      StatusCode::BAD_REQUEST,
    ),
    (
      "application/msgpack",
      [named, vec![0xc0]].concat(),
      StatusCode::BAD_REQUEST,
    ),
    (
      "application/msgpack",
      encode(&extra).unwrap(),
      StatusCode::BAD_REQUEST,
    ),
    (
      "application/msgpack",
      encode(&unknown_placement).unwrap(),
      StatusCode::BAD_REQUEST,
    ),
    (
      "application/msgpack",
      encode(&numeric_placement).unwrap(),
      StatusCode::BAD_REQUEST,
    ),
    (
      "application/msgpack",
      encode(&map_placement).unwrap(),
      StatusCode::BAD_REQUEST,
    ),
    (
      "application/msgpack",
      vec![0; 4097],
      StatusCode::PAYLOAD_TOO_LARGE,
    ),
  ] {
    let mut req = Request::post(format!(
      "/api/v1/workshops/{workshop}/tree/reorder"
    ))
    .header(header::CONTENT_TYPE, media)
    .body(Body::from(bytes))
    .unwrap();
    req.extensions_mut().insert(owner.clone());
    assert_eq!(
      routes.clone().oneshot(req).await.unwrap().status(),
      expected
    );
  }
  assert_eq!(store.scan("").await.unwrap(), init);
}

#[tokio::test]
async fn deeply_nested_pages_project_once_in_preorder() {
  let store: SharedStore = Arc::new(Memory::default());
  let owner = user("工房主");
  let mut batch = Batch::default();
  let workshop = add_workshop(&mut batch, &owner, "深い階層");
  let mut parent =
    member(Kind::Book, Some(&workshop), None, "本");
  add_entry(&mut batch, namespace(&owner), parent.clone(), 0);
  let depth = 12_000;
  for order in 1..=depth {
    parent =
      member(Kind::Page, Some(&workshop), Some(&parent), "子");
    add_entry(
      &mut batch,
      namespace(&owner),
      parent.clone(),
      order,
    );
  }
  assert!(store.commit(batch).await.unwrap());
  let catalog =
    Catalog::load(&store, parse_key(&owner.key).unwrap())
      .await
      .unwrap();
  assert_eq!(catalog.visible().count(), depth + 1);
  let (rank, row) = catalog
    .ranked_entry(parse_key(&parent.key).unwrap())
    .unwrap();
  assert_eq!(rank, depth);
  assert_eq!(row.entry, parent);
}
