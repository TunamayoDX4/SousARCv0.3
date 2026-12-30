use super::*;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

fn distances<'a>(
  page: &'a Value,
  group: &str,
) -> Vec<(&'a str, u64)> {
  page[group]
    .as_array()
    .unwrap()
    .iter()
    .map(|item| {
      (
        item["key"].as_str().unwrap(),
        item["hop"].as_u64().unwrap(),
      )
    })
    .collect()
}

#[tokio::test]
async fn hierarchy_pages_both_directions_without_turning_at_ancestors()
 {
  let f = Fixture::new().await;
  let app = f.app();
  let grant = f.grant(TargetKind::Book);
  let grandchild = entry(
    Kind::Page,
    "leaf",
    None,
    Some(&f.workshop),
    Some(&f.page.key),
  );
  let mut batch = Batch::default();
  put_entry(&mut batch, f.ns(), &grandchild);
  advance(&mut batch, f.ns());
  assert!(f.store.commit(batch).await.unwrap());

  let all =
    related(&app, &grant, &f.parent, "hierarchy&hops=8").await;
  assert!(all.get("parent").is_none());
  assert_eq!(
    distances(&all, "ancestors"),
    [(f.book.key.as_str(), 1)]
  );
  assert_eq!(
    distances(&all, "items"),
    [(f.page.key.as_str(), 1), (grandchild.key.as_str(), 2)]
  );
  let first = related(
    &app,
    &grant,
    &f.parent,
    "hierarchy&hops=2&limit=1",
  )
  .await;
  assert_eq!(
    distances(&first, "ancestors"),
    [(f.book.key.as_str(), 1)]
  );
  assert!(keys(&first).is_empty());
  let cursor = first["next_cursor"].as_str().unwrap();
  let second = related(
    &app,
    &grant,
    &f.parent,
    &format!("hierarchy&hops=1..=2&limit=1&cursor={cursor}"),
  )
  .await;
  assert_eq!(
    distances(&second, "items"),
    [(f.page.key.as_str(), 1)]
  );
  assert!(distances(&second, "ancestors").is_empty());
  let third = related(
    &app,
    &grant,
    &f.parent,
    &format!(
      "hierarchy&hops=2&limit=1&cursor={}",
      second["next_cursor"].as_str().unwrap()
    ),
  )
  .await;
  assert_eq!(
    distances(&third, "items"),
    [(grandchild.key.as_str(), 2)]
  );
  assert!(third.get("next_cursor").is_none());
  let upwards =
    related(&app, &grant, &grandchild, "hierarchy&hops=2..=3")
      .await;
  assert_eq!(
    distances(&upwards, "ancestors"),
    [(f.parent.key.as_str(), 2), (f.book.key.as_str(), 3)]
  );
  assert!(keys(&upwards).is_empty());
}

#[tokio::test]
async fn normalized_hops_bind_cursors_and_validate_the_configured_limit()
 {
  let f = Fixture::new().await;
  let app = f.app();
  let grant = f.grant(TargetKind::Book);
  let first =
    related(&app, &grant, &f.book, "hierarchy&limit=1").await;
  for hops in ["1", "1..=1"] {
    let same = related(
      &app,
      &grant,
      &f.book,
      &format!("hierarchy&limit=1&hops={hops}"),
    )
    .await;
    assert_eq!(same, first);
  }
  let cursor1 = first["next_cursor"].as_str().unwrap();
  let multi =
    related(&app, &grant, &f.book, "hierarchy&limit=1&hops=3")
      .await;
  let cursor = multi["next_cursor"].as_str().unwrap();
  let mut mounted = grant.clone();
  mounted.public_path = "/sousarcv3".into();
  for (hops, value) in [("1", cursor1), ("3", cursor)] {
    let path = format!(
      "relations?relation=hierarchy&hops={hops}&limit=1&cursor={value}"
    );
    assert_eq!(
      get(&app, &mounted, &f.book, &path).await.status(),
      StatusCode::BAD_REQUEST
    );
  }
  for (hops, value) in [
    ("1", cursor),
    ("3", cursor1),
    ("2..=3", cursor),
    ("2", cursor),
  ] {
    let path = format!(
      "relations?relation=hierarchy&hops={hops}&limit=1&cursor={value}"
    );
    let response = get(&app, &grant, &f.book, &path).await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
  }
  for hops in
    ["", "0", "..=2", "3..=1", "9", "1..=9", "4294967296"]
  {
    let response = get(
      &app,
      &grant,
      &f.book,
      &format!("relations?relation=hierarchy&hops={hops}"),
    )
    .await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
  }
  let mut batch = Batch::default();
  advance(&mut batch, Namespace::Global);
  assert!(f.store.commit(batch).await.unwrap());
  let path = format!(
    "relations?relation=hierarchy&hops=1..=3&limit=1&cursor={cursor}"
  );
  let stale = get(&app, &grant, &f.book, &path).await;
  assert_eq!(stale.status(), StatusCode::CONFLICT);

  for (max, status) in
    [(2, StatusCode::BAD_REQUEST), (31, StatusCode::OK)]
  {
    let custom = external_read_router_with_hop_limit(
      f.store.clone(),
      MAX_BYTES,
      None,
      std::num::NonZeroU32::new(max).unwrap(),
    );
    let res = get(
      &custom,
      &grant,
      &f.book,
      "relations?relation=hierarchy&hops=31",
    )
    .await;
    assert_eq!(res.status(), status);
  }
}

#[tokio::test]
async fn links_follow_shortest_visible_paths_resolve_reader_urls_and_break_cycles()
 {
  let f = Fixture::new().await;
  let app = f.app();
  let book = f.grant(TargetKind::Book);
  let workshop = f.grant(TargetKind::Workshop);
  let mut batch = Batch::default();
  let url =
    format!("{ORIGIN}/?read=owner%2Fworkshop%2Fbook%2Fparent");
  for (source, destinations) in [
    (
      &f.book,
      vec![url.clone(), format!("sarcdoc:{}", f.peer.key)],
    ),
    (
      &f.parent,
      vec![
        format!("sarcdoc:{}", f.page.key),
        format!("sarcdoc:{}", f.book.key),
      ],
    ),
    (
      &f.page,
      vec![url, format!("sarcdoc:{}", f.book_tag.key)],
    ),
    (&f.peer, vec![format!("sarcdoc:{}", f.book_tag.key)]),
  ] {
    let mut row = entry_row(source);
    row.overview_markdown = Some(
      destinations
        .into_iter()
        .map(|href| format!("[see]({href})"))
        .collect::<Vec<_>>()
        .join(" "),
    );
    batch.writes.push((
      f.ns().entry(id(source)),
      Some(encode(&row).unwrap()),
    ));
  }
  advance(&mut batch, f.ns());
  assert!(f.store.commit(batch).await.unwrap());
  let scoped =
    related(&app, &book, &f.book, "outgoing_links&hops=4")
      .await;
  assert_eq!(
    distances(&scoped, "items"),
    [
      (f.parent.key.as_str(), 1),
      (f.page.key.as_str(), 2),
      (f.book_tag.key.as_str(), 3)
    ]
  );
  let wider = related(
    &app,
    &workshop,
    &f.book,
    "outgoing_links&hops=2..=4",
  )
  .await;
  assert_eq!(
    distances(&wider, "items"),
    [(f.page.key.as_str(), 2), (f.book_tag.key.as_str(), 2)]
  );
  let reverse =
    related(&app, &book, &f.book_tag, "incoming_links&hops=4")
      .await;
  assert_eq!(
    distances(&reverse, "items"),
    [
      (f.page.key.as_str(), 1),
      (f.parent.key.as_str(), 2),
      (f.book.key.as_str(), 3)
    ]
  );

  // The reader address becomes ambiguous after another catalog row gets
  // the same path. The literal UUID links remain valid in both directions.
  let mut duplicate = f.parent.clone();
  duplicate.key = Uuid::now_v7().to_string();
  let mut batch = Batch::default();
  put_entry(&mut batch, f.ns(), &duplicate);
  advance(&mut batch, f.ns());
  assert!(f.store.commit(batch).await.unwrap());
  let forward =
    related(&app, &book, &f.book, "outgoing_links&hops=4")
      .await;
  assert!(keys(&forward).is_empty());
  let reverse =
    related(&app, &book, &f.book_tag, "incoming_links&hops=4")
      .await;
  assert_eq!(
    distances(&reverse, "items"),
    [(f.page.key.as_str(), 1), (f.parent.key.as_str(), 2)]
  );
}

#[tokio::test]
async fn reader_links_rebuild_both_v6_indexes_and_follow_only_the_current_mount()
 {
  let f = Fixture::new().await;
  let mut root = f.grant(TargetKind::Workshop);
  root.target = None;
  let mut mounted = root.clone();
  mounted.public_path = "/apps/Arc".into();
  let base = format!("{ORIGIN}:443/apps/Arc");
  let parent = "?read=owner%2Fworkshop%2Fbook%2Fparent";
  let doc = sousarc_ssdf::from_mock(
    &f.book.key,
    &serde_json::to_vec(&json!({
      "schema_version": 9,
      "doc-root":{"type":"section","heading":{"level":1,"title":"Book"},
        "children":[{"type":"paragraph","children":[
          {"type":"link","href":format!("{base}/{parent}"),"children":[{"type":"text","text":"parent"}]}
        ]}]}
    })).unwrap(),
  ).unwrap();
  let mut global = body(&f.global_tag, "global");
  global
    .set_explicit_links(vec![
      sousarc_model::external::DocumentLink {
        href: format!("{base}/?read=owner/workshop/peer"),
        label: None,
      },
    ])
    .unwrap();
  let mut batch = Batch::default();
  let stamp =
    |ns: Namespace| format!("{}/index-format", ns.revision());
  let stale =
    |ns: Namespace| format!("{}!in/url-old", ns.index());
  for ns in [f.ns(), Namespace::Global] {
    batch.writes.push((stamp(ns), Some(b"6".to_vec())));
    batch.writes.push((stale(ns), Some(vec![])));
    advance(&mut batch, ns);
  }
  let book_key = f.ns().body(id(&f.book));
  let book_bytes = sousarc_ssdf::pack(&doc).unwrap();
  batch
    .writes
    .push((book_key.clone(), Some(book_bytes.clone())));
  batch.writes.push((
    Namespace::Global.body(id(&f.global_tag)),
    Some(sousarc_ssdf::pack(&global).unwrap()),
  ));
  for (source, href) in [
    (
      &f.parent,
      format!("{base}/?read=%40global%2Fglobalcanary"),
    ),
    (&f.peer, format!("{ORIGIN}/{parent}")),
    (&f.page, format!("{base}/x/../{parent}")),
  ] {
    let mut row = entry_row(source);
    row.overview_markdown = Some(format!("[see]({href})"));
    batch.writes.push((
      f.ns().entry(id(source)),
      Some(encode(&row).unwrap()),
    ));
  }
  assert!(f.store.commit(batch).await.unwrap());

  let app = f.app();
  for (source, dest) in [
    (&f.book, &f.parent),
    (&f.parent, &f.global_tag),
    (&f.global_tag, &f.peer),
  ] {
    assert_eq!(
      keys(
        &related(&app, &mounted, source, "outgoing_links")
          .await
      ),
      [&dest.key]
    );
    assert_eq!(
      keys(
        &related(&app, &mounted, dest, "incoming_links").await
      ),
      [&source.key]
    );
  }
  for ns in [f.ns(), Namespace::Global] {
    assert_eq!(
      f.store.get(&stamp(ns)).await.unwrap(),
      Some(b"7".to_vec())
    );
    assert_eq!(f.store.get(&stale(ns)).await.unwrap(), None);
  }
  assert_eq!(
    f.store.get(&book_key).await.unwrap(),
    Some(book_bytes)
  );
  let forward =
    related(&app, &mounted, &f.book, "outgoing_links&hops=4")
      .await;
  assert_eq!(
    distances(&forward, "items"),
    [
      (f.parent.key.as_str(), 1),
      (f.global_tag.key.as_str(), 2),
      (f.peer.key.as_str(), 3)
    ]
  );
  let reverse =
    related(&app, &mounted, &f.peer, "incoming_links&hops=4")
      .await;
  assert_eq!(
    distances(&reverse, "items"),
    [
      (f.global_tag.key.as_str(), 1),
      (f.parent.key.as_str(), 2),
      (f.book.key.as_str(), 3)
    ]
  );
  assert_eq!(
    keys(
      &related(&app, &root, &f.parent, "incoming_links").await
    ),
    [&f.peer.key]
  );
  assert!(
    keys(
      &related(&app, &root, &f.book, "outgoing_links&hops=4")
        .await
    )
    .is_empty()
  );
  mounted.public_path = "/apps/arc".into();
  assert!(
    keys(
      &related(
        &app,
        &mounted,
        &f.parent,
        "incoming_links&hops=4"
      )
      .await
    )
    .is_empty()
  );
}

#[tokio::test]
async fn shared_tags_require_visible_members_and_mediators_at_every_hop()
 {
  let f = Fixture::new().await;
  let app = f.app();
  let book = f.grant(TargetKind::Book);
  let workshop = f.grant(TargetKind::Workshop);
  let mut batch = Batch::default();
  for (tag, member) in [
    (&f.book_tag, &f.book),
    (&f.workshop_tag, &f.peer),
    (&f.global_tag, &f.parent),
  ] {
    batch.writes.push((
      f.ns().assignment(id(tag), id(member)),
      Some(vec![]),
    ));
  }
  advance(&mut batch, f.ns());
  assert!(f.store.commit(batch).await.unwrap());
  let page =
    related(&app, &workshop, &f.book, "shared_tags&hops=3")
      .await;
  assert_eq!(
    distances(&page, "items"),
    [(f.page.key.as_str(), 1), (f.peer.key.as_str(), 2)]
  );
  let page =
    related(&app, &book, &f.book, "shared_tags&hops=2..=4")
      .await;
  assert!(keys(&page).is_empty());
  for (source, relation) in [
    (&f.peer, "siblings"),
    (&f.page, "tags"),
    (&f.book_tag, "tag_members"),
  ] {
    let direct =
      related(&app, &workshop, source, relation).await;
    let all = related(
      &app,
      &workshop,
      source,
      &format!("{relation}&hops=8"),
    )
    .await;
    assert_eq!(keys(&direct), keys(&all));
    assert!(
      distances(&all, "items")
        .iter()
        .all(|(_, hop)| *hop == 1)
    );
    let deeper = related(
      &app,
      &workshop,
      source,
      &format!("{relation}&hops=2..=8"),
    )
    .await;
    assert!(keys(&deeper).is_empty());
  }
}

#[tokio::test]
async fn shared_tag_budget_counts_assignments_and_probes_before_pagination()
 {
  let f = Fixture::new().await;
  let app = f.app();
  let grant = f.grant(TargetKind::Book);
  let mut batch = Batch::default();
  let tag = id(&f.book_tag);
  batch.writes.push((
    f.ns().assignment(tag, id(&f.parent)),
    Some(vec![]),
  ));
  // One assignment probe, two live members and 16,381 dangling postings.
  // The second hop can reuse the first hop's complete tag expansion.
  for _ in 0..16_381 {
    batch.writes.push((
      f.ns().assignment(tag, Uuid::now_v7()),
      Some(vec![]),
    ));
  }
  advance(&mut batch, f.ns());
  assert!(f.store.commit(batch).await.unwrap());
  let view = "shared_tags&hops=2&limit=1";
  let within = related(&app, &grant, &f.page, view).await;
  assert_eq!(
    distances(&within, "items"),
    [(f.parent.key.as_str(), 1)]
  );
  // A cold snippet index advances the generation after traversal. The retry
  // uses the same work allowance, while a fresh request gets its own.
  let retry = get(
    &app,
    &grant,
    &f.page,
    &format!("relations?relation={view}&include=snippet"),
  )
  .await;
  assert_eq!(retry.status(), StatusCode::PAYLOAD_TOO_LARGE);
  let warm = related(
    &app,
    &grant,
    &f.page,
    &format!("{view}&include=snippet"),
  )
  .await;
  assert_eq!(keys(&warm), [&f.parent.key]);
  let mut batch = Batch::default();
  batch.writes.push((
    f.ns().assignment(tag, Uuid::now_v7()),
    Some(vec![]),
  ));
  advance(&mut batch, f.ns());
  assert!(f.store.commit(batch).await.unwrap());
  let rejected = get(
    &app,
    &grant,
    &f.page,
    &format!("relations?relation={view}"),
  )
  .await;
  assert_eq!(rejected.status(), StatusCode::PAYLOAD_TOO_LARGE);
  assert_eq!(
    to_bytes(rejected.into_body(), 128)
      .await
      .unwrap()
      .as_ref(),
    br#"{"error":"traversal_too_large"}"#
  );
}

#[tokio::test]
async fn snippets_are_only_loaded_for_the_selected_page() {
  let f = Fixture::new().await;
  let app = f.app();
  let grant = f.grant(TargetKind::Book);
  crate::index::ensure_current(
    &f.store,
    owner_key(&f.owner).unwrap(),
    MAX_BYTES,
  )
  .await
  .unwrap();
  let mut batch = Batch::default();
  batch.writes.push((
    format!(
      "{}{}/!lead/{}",
      f.ns().index(),
      f.workshop,
      f.page.key
    ),
    Some(vec![0xc1]),
  ));
  advance(&mut batch, f.ns());
  assert!(f.store.commit(batch).await.unwrap());
  let query = "hierarchy&hops=2&include=snippet&limit=2";
  let first = related(&app, &grant, &f.book, query).await;
  assert_eq!(keys(&first), [&f.parent.key, &f.book_tag.key]);
  let cursor = first["next_cursor"].as_str().unwrap();
  let next = get(
    &app,
    &grant,
    &f.book,
    &format!("relations?relation={query}&cursor={cursor}"),
  )
  .await;
  assert_eq!(next.status(), StatusCode::INTERNAL_SERVER_ERROR);
}

#[tokio::test]
async fn link_postings_share_a_budget_across_frontiers_even_with_a_full_page()
 {
  let f = Fixture::new().await;
  let app = f.app();
  let grant = f.grant(TargetKind::Book);
  crate::index::ensure_current(
    &f.store,
    owner_key(&f.owner).unwrap(),
    MAX_BYTES,
  )
  .await
  .unwrap();
  let mut batch = Batch::default();
  let prefix = f.ns().index();
  let first = format!("{prefix}!in/{}/", f.book.key);
  let second = format!("{prefix}!in/{}/", f.parent.key);
  batch.writes.push((
    format!("{first}{}/overview", f.parent.key),
    Some(vec![]),
  ));
  for _ in 0..8192 {
    let dangling = Uuid::now_v7();
    for prefix in [&first, &second] {
      batch.writes.push((
        format!("{prefix}{dangling}/body"),
        Some(vec![]),
      ));
    }
  }
  advance(&mut batch, f.ns());
  assert!(f.store.commit(batch).await.unwrap());
  let direct =
    related(&app, &grant, &f.book, "incoming_links&limit=1")
      .await;
  assert_eq!(keys(&direct), [&f.parent.key]);
  let exceeded = get(
    &app,
    &grant,
    &f.book,
    "relations?relation=incoming_links&hops=2&limit=1",
  )
  .await;
  assert_eq!(exceeded.status(), StatusCode::PAYLOAD_TOO_LARGE);
  assert_eq!(
    to_bytes(exceeded.into_body(), 128)
      .await
      .unwrap()
      .as_ref(),
    br#"{"error":"traversal_too_large"}"#
  );
}
