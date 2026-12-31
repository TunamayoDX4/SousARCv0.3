use super::*;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

async fn get(
  app: &Router,
  grant: &ExternalAccess,
  source: &Entry,
  view: &str,
) -> Response {
  request(
    app,
    Some(grant),
    &format!("/documents/{}/{view}", source.key),
    None,
  )
  .await
}

async fn related(
  app: &Router,
  grant: &ExternalAccess,
  source: &Entry,
  query: &str,
) -> Value {
  read_json(
    get(
      app,
      grant,
      source,
      &format!("relations?relation={query}"),
    )
    .await,
  )
  .await
}

fn keys(page: &Value) -> Vec<&str> {
  page["items"]
    .as_array()
    .unwrap()
    .iter()
    .map(|item| item["key"].as_str().unwrap())
    .collect()
}

#[tokio::test]
async fn hierarchy_and_siblings_follow_tree_order_and_return_lightweight_rows()
 {
  let f = Fixture::new().await;
  let app = f.app();
  let grant = f.grant(TargetKind::Book);
  let mut changes = Batch::default();
  let another = entry(
    Kind::Page,
    "first",
    None,
    Some(&f.workshop),
    Some(&f.book.key),
  );
  put_entry(&mut changes, f.ns(), &another);
  let hidden = entry(
    Kind::Page,
    "hidden",
    None,
    Some(&f.workshop),
    Some(&f.book.key),
  );
  put_entry(&mut changes, f.ns(), &hidden);
  changes
    .writes
    .push((f.ns().deletion(id(&hidden)), Some(vec![])));
  let group = crate::catalog::Group::pages(
    canonical_key(&f.workshop).unwrap(),
    id(&f.book),
  );
  crate::catalog::OrderRecord::replace(
    &mut changes,
    f.ns(),
    group,
    vec![id(&hidden), id(&another), id(&f.parent)],
  )
  .unwrap();
  advance(&mut changes, f.ns());
  assert!(f.store.commit(changes).await.unwrap());

  let page = related(&app, &grant, &f.book, "hierarchy").await;
  assert_eq!(page.get("parent"), Some(&Value::Null));
  assert_eq!(
    keys(&page),
    [&another.key, &f.parent.key, &f.book_tag.key]
  );
  assert_eq!(
    page["items"][0],
    json!({"key":another.key,"kind":"page","title":"first","id":"first"})
  );
  let page = related(&app, &grant, &f.page, "hierarchy").await;
  assert_eq!(page["parent"]["key"], f.parent.key);
  assert!(keys(&page).is_empty());
  let page = related(&app, &grant, &f.parent, "siblings").await;
  assert!(!page.as_object().unwrap().contains_key("parent"));
  assert_eq!(keys(&page), [&another.key]);
  let page = related(&app, &grant, &f.book, "siblings").await;
  assert!(keys(&page).is_empty());
  let page = related(
    &app,
    &f.grant(TargetKind::Workshop),
    &f.book,
    "siblings",
  )
  .await;
  assert_eq!(keys(&page), [&f.peer.key]);
  let page =
    related(&app, &grant, &f.book_tag, "hierarchy").await;
  assert_eq!(page["parent"]["key"], f.book.key);

  let first =
    related(&app, &grant, &f.book, "children&limit=1").await;
  assert_eq!(keys(&first), [&another.key]);
  assert!(first.get("parent").is_none());
  assert!(first["items"][0].get("hop").is_none());
  let cursor = first["next_cursor"].as_str().unwrap();
  let second = related(
    &app,
    &grant,
    &f.book,
    &format!("children&limit=1&cursor={cursor}"),
  )
  .await;
  assert_eq!(keys(&second), [&f.parent.key]);
  assert!(second.get("next_cursor").is_none());
  let page =
    related(&app, &grant, &f.parent, "children&hops=1..=1")
      .await;
  assert_eq!(keys(&page), [&f.page.key]);
  let page =
    related(&app, &grant, &f.book_tag, "children").await;
  assert!(keys(&page).is_empty());
  let response = get(
    &app,
    &grant,
    &f.book,
    "relations?relation=children&hops=2",
  )
  .await;
  assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn tags_check_source_mediator_and_member_in_the_current_owner()
 {
  let f = Fixture::new().await;
  let app = f.app();
  let book = f.grant(TargetKind::Book);
  let workshop = f.grant(TargetKind::Workshop);
  let mut session = workshop.clone();
  session.target = None;
  let mut changes = Batch::default();
  for (tag, member) in [
    (&f.book_tag, &f.book),
    (&f.workshop_tag, &f.book),
    (&f.workshop_tag, &f.peer),
    (&f.global_tag, &f.parent),
    (&f.global_tag, &f.outside),
    // Suspended assignment. This peer is outside the book that defines the tag.
    (&f.book_tag, &f.peer),
  ] {
    changes.writes.push((
      f.ns().assignment(id(tag), id(member)),
      Some(vec![]),
    ));
  }
  let foreign = Namespace::Owner(Uuid::now_v7());
  changes.writes.push((
    foreign.assignment(id(&f.global_tag), id(&f.book)),
    Some(vec![]),
  ));
  advance(&mut changes, f.ns());
  assert!(f.store.commit(changes).await.unwrap());

  let page = related(&app, &book, &f.page, "tags").await;
  assert_eq!(keys(&page), [&f.book_tag.key]);
  let page = related(&app, &workshop, &f.page, "tags").await;
  assert_eq!(
    keys(&page),
    [&f.book_tag.key, &f.workshop_tag.key]
  );
  let page = related(&app, &session, &f.page, "tags").await;
  assert_eq!(
    keys(&page),
    [&f.book_tag.key, &f.workshop_tag.key, &f.global_tag.key]
  );
  let page =
    related(&app, &workshop, &f.page, "shared_tags").await;
  assert_eq!(keys(&page), [&f.book.key, &f.peer.key]);
  let page = related(&app, &book, &f.page, "shared_tags").await;
  assert_eq!(keys(&page), [&f.book.key]);
  let page =
    related(&app, &workshop, &f.book_tag, "tag_members").await;
  assert_eq!(keys(&page), [&f.book.key, &f.page.key]);
  let page =
    related(&app, &session, &f.global_tag, "tag_members").await;
  assert_eq!(
    keys(&page),
    [&f.parent.key, &f.page.key, &f.outside.key]
  );
  for view in ["summary", "relations?relation=tag_members"] {
    assert_eq!(
      get(&app, &workshop, &f.global_tag, view).await.status(),
      StatusCode::NOT_FOUND
    );
  }
  for (source, relation) in [
    (&f.book_tag, "shared_tags"),
    (&f.book_tag, "tags"),
    (&f.book, "tag_members"),
  ] {
    assert!(
      keys(&related(&app, &book, source, relation).await)
        .is_empty()
    );
  }
}

#[tokio::test]
async fn tag_members_page_across_store_batches_and_invalidate_on_generation_changes()
 {
  let f = Fixture::new().await;
  let app = f.app();
  let grant = f.grant(TargetKind::Book);
  let mut batch = Batch::default();
  let mut expected = vec![f.page.key.clone()];
  // The first fixture Page is nested under its parent's branch, ahead of
  // these later direct children. The last scan batch contains that Page.
  for n in 0..140 {
    let page = entry(
      Kind::Page,
      &format!("p{n}"),
      None,
      Some(&f.workshop),
      Some(&f.book.key),
    );
    put_entry(&mut batch, f.ns(), &page);
    batch.writes.push((
      f.ns().assignment(id(&f.book_tag), id(&page)),
      Some(vec![]),
    ));
    expected.push(page.key);
  }
  advance(&mut batch, f.ns());
  assert!(f.store.commit(batch).await.unwrap());

  let mut page =
    related(&app, &grant, &f.book_tag, "tag_members").await;
  assert_eq!(keys(&page), expected[..25]);
  let first_cursor =
    page["next_cursor"].as_str().unwrap().to_owned();
  let mut all = keys(&page)
    .into_iter()
    .map(str::to_owned)
    .collect::<Vec<_>>();
  while let Some(cursor) =
    page.get("next_cursor").and_then(Value::as_str)
  {
    page = related(
      &app,
      &grant,
      &f.book_tag,
      &format!("tag_members&cursor={cursor}"),
    )
    .await;
    all.extend(keys(&page).into_iter().map(str::to_owned));
  }
  assert_eq!(all, expected);

  for (source, query) in [
    (&f.book_tag, "relation=tag_members&limit=0".to_string()),
    (
      &f.book_tag,
      "relation=tag_members&limit=101".to_string(),
    ),
    (
      &f.book_tag,
      format!(
        "relation=tag_members&limit=100&cursor={first_cursor}"
      ),
    ),
    (
      &f.book_tag,
      format!(
        "relation=tag_members&include=description&cursor={first_cursor}"
      ),
    ),
    (
      &f.book_tag,
      format!("relation=tags&cursor={first_cursor}"),
    ),
    (
      &f.page,
      format!("relation=tag_members&cursor={first_cursor}"),
    ),
  ] {
    assert_eq!(
      get(&app, &grant, source, &format!("relations?{query}"))
        .await
        .status(),
      StatusCode::BAD_REQUEST
    );
  }

  let view = format!(
    "relations?relation=tag_members&cursor={first_cursor}"
  );
  let mut another_grant = grant.clone();
  another_grant.grant_id = "other-grant".into();
  for other in [&another_grant, &f.grant(TargetKind::Workshop)]
  {
    assert_eq!(
      get(&app, other, &f.book_tag, &view).await.status(),
      StatusCode::BAD_REQUEST
    );
  }
  for ns in [f.ns(), Namespace::Global] {
    let page =
      related(&app, &grant, &f.book_tag, "tag_members").await;
    let stale = page["next_cursor"].as_str().unwrap();
    let mut batch = Batch::default();
    advance(&mut batch, ns);
    assert!(f.store.commit(batch).await.unwrap());
    let response = get(
      &app,
      &grant,
      &f.book_tag,
      &format!("relations?relation=tag_members&cursor={stale}"),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    assert_eq!(
      to_bytes(response.into_body(), 128)
        .await
        .unwrap()
        .as_ref(),
      br#"{"error":"stale_cursor"}"#
    );
  }
}

#[tokio::test]
async fn summary_and_relation_includes_read_current_metadata_and_indexed_body_lead()
 {
  let f = Fixture::new().await;
  let app = f.app();
  let grant = f.grant(TargetKind::Book);
  let mut working = entry_row(&f.page);
  working.short_summary = Some("short".into());
  working.overview_markdown = Some("**Overview**".into());
  working.entry.id = None;
  let mut batch = Batch::default();
  batch.writes.push((
    f.ns().working_entry(id(&f.page)),
    Some(
      encode(&WorkingEntry {
        row: working,
        version: WorkingVersion {
          revision: 5,
          has_working_body: false,
        },
      })
      .unwrap(),
    ),
  ));
  advance(&mut batch, f.ns());
  assert!(f.store.commit(batch).await.unwrap());
  let plain: Value =
    read_json(get(&app, &grant, &f.page, "summary").await)
      .await;
  assert_eq!(
    plain,
    json!({"key":f.page.key,"kind":"page","title":f.page.title,"summary":"short","revision":"5"})
  );
  let desc: Value = read_json(
    get(&app, &grant, &f.page, "summary?include=description")
      .await,
  )
  .await;
  assert_eq!(
    desc["description"],
    json!({"format":"markdown","text":"**Overview**"})
  );
  assert!(desc.get("snippet").is_none());
  let page = related(
    &app,
    &grant,
    &f.parent,
    "hierarchy&include=snippet,description",
  )
  .await;
  let child = &page["items"][0];
  assert_eq!(child["description"], desc["description"]);
  assert_eq!(
    child["snippet"],
    json!({"type":"body_lead","text":"first body"})
  );
  assert!(child.get("revision").is_none());
  assert!(page["parent"].get("snippet").is_none());
  let lead: Value = read_json(
    get(&app, &grant, &f.page, "summary?include=snippet").await,
  )
  .await;
  assert_eq!(lead["snippet"], child["snippet"]);
  assert!(lead.get("description").is_none());
}

#[tokio::test]
async fn metadata_reads_and_denied_indexed_reads_skip_cold_index_work()
 {
  let f = Fixture::new().await;
  let grant = f.grant(TargetKind::Book);
  let gate = BodyGate::new(&f);
  let app = external_read_router(gate.clone(), MAX_BYTES, None);
  for (source, view, status) in [
    (&f.page, "summary", StatusCode::OK),
    (&f.page, "summary?include=description", StatusCode::OK),
    (&f.page, "relations?relation=hierarchy", StatusCode::OK),
    (&f.page, "relations?relation=tags", StatusCode::OK),
    (
      &f.peer,
      "summary?include=snippet",
      StatusCode::NOT_FOUND,
    ),
    (
      &f.peer,
      "relations?relation=incoming_links",
      StatusCode::NOT_FOUND,
    ),
  ] {
    let response = tokio::time::timeout(
      Duration::from_secs(2),
      get(&app, &grant, source, view),
    )
    .await
    .unwrap();
    assert_eq!(response.status(), status);
    assert!(gate.armed.load(Ordering::SeqCst));
  }
  let mut batch = Batch::default();
  batch.writes.push((GRANT_RECORD.into(), None));
  assert!(f.store.commit(batch).await.unwrap());
  for view in [
    "summary?include=snippet",
    "relations?relation=outgoing_links",
  ] {
    let response = tokio::time::timeout(
      Duration::from_secs(2),
      get(&app, &grant, &f.page, view),
    )
    .await
    .unwrap();
    assert_unauthorized(response).await;
    assert!(gate.armed.load(Ordering::SeqCst));
  }
}

#[tokio::test]
async fn incoming_and_outgoing_links_exclude_self_and_return_each_scoped_target_once()
 {
  let f = Fixture::new().await;
  let app = f.app();
  let grant = f.grant(TargetKind::Book);
  let mut changes = Batch::default();
  for (source, targets) in [
    (
      &f.page,
      vec![&f.book, &f.book, &f.page, &f.peer, &f.parent],
    ),
    (&f.book, vec![&f.page]),
    (&f.peer, vec![&f.page]),
  ] {
    let mut row = entry_row(source);
    row.overview_markdown = Some(
      targets
        .into_iter()
        .map(|target| format!("[read](sarcdoc:{})", target.key))
        .collect::<Vec<_>>()
        .join(" "),
    );
    changes.writes.push((
      f.ns().entry(id(source)),
      Some(encode(&row).unwrap()),
    ));
  }
  advance(&mut changes, f.ns());
  assert!(f.store.commit(changes).await.unwrap());
  let page =
    related(&app, &grant, &f.page, "outgoing_links").await;
  assert_eq!(keys(&page), [&f.book.key, &f.parent.key]);
  let page =
    related(&app, &grant, &f.page, "incoming_links").await;
  assert_eq!(keys(&page), [&f.book.key]);
}

#[tokio::test]
async fn response_budget_counts_json_escaping_across_projected_items()
 {
  let f = Fixture::new().await;
  let app = f.app();
  let grant = f.grant(TargetKind::Book);
  let mut batch = Batch::default();
  for source in [&f.parent, &f.book_tag] {
    let mut row = entry_row(source);
    row.overview_markdown = Some("\0".repeat(700_000));
    batch.writes.push((
      f.ns().entry(id(source)),
      Some(encode(&row).unwrap()),
    ));
  }
  advance(&mut batch, f.ns());
  assert!(f.store.commit(batch).await.unwrap());
  for (view, status) in [
    ("relations?relation=hierarchy", StatusCode::OK),
    (
      "relations?relation=hierarchy&include=description&limit=1",
      StatusCode::OK,
    ),
    (
      "relations?relation=hierarchy&include=description",
      StatusCode::PAYLOAD_TOO_LARGE,
    ),
  ] {
    assert_eq!(
      get(&app, &grant, &f.book, view).await.status(),
      status
    );
  }
}

#[tokio::test]
async fn revocation_during_cold_index_build_discards_navigation_results()
 {
  let f = Fixture::new().await;
  let gate = BodyGate::new(&f);
  let app = external_read_router(gate.clone(), MAX_BYTES, None);
  let grant = f.grant(TargetKind::Book);
  let source = f.page.clone();
  let response = tokio::spawn(async move {
    get(
      &app,
      &grant,
      &source,
      "relations?relation=outgoing_links",
    )
    .await
  });
  gate.wait_for_read().await;
  let mut revoked = Batch::default();
  revoked.writes.push((GRANT_RECORD.into(), None));
  assert!(f.store.commit(revoked).await.unwrap());
  gate.release.notify_one();
  assert_unauthorized(response.await.unwrap()).await;
}

mod hops;
