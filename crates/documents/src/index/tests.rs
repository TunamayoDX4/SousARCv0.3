use super::*;
use crate::catalog::WorkingEntry;
use serde_json::json;
use sousarc_model::{
  Entry, Kind, Workshop,
  external::{
    DocumentLink, ExternalAccess, GrantTarget, TargetKind,
  },
};
use sousarc_ssdf::{from_mock, pack};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use std::collections::HashSet;

fn row(
  workshop: Uuid,
  parent: Option<Uuid>,
  id: &str,
) -> (Uuid, EntryRow) {
  let key = Uuid::now_v7();
  (
    key,
    EntryRow {
      entry: Entry {
        key: key.to_string(),
        kind: if parent.is_some() {
          Kind::Page
        } else {
          Kind::Book
        },
        parent: parent.map(|key| key.to_string()),
        workshop: Some(workshop.to_string()),
        scope: None,
        id: Some(id.into()),
        title: id.into(),
      },
      order: 0,
      short_summary: None,
      overview_markdown: None,
    },
  )
}

fn body_with_links(
  source: Uuid,
  href: &str,
  lead: &str,
) -> Result<Document> {
  let link = json!({"type":"link","href":href,"children":[{"type":"text","text":"link"}]});
  let json = json!({
    "schema_version": 9,
    "doc-root":{"type":"section","heading":{"level":1,"title":"heading"},
      "children":[{"type":"paragraph","children":[{"type":"text","text":lead},link,link]}]}
  });
  from_mock(&source.to_string(), &serde_json::to_vec(&json)?)
}

#[test]
fn replacements_preserve_independent_sources_and_occurrences()
-> Result<()> {
  let ns = Namespace::Owner(Uuid::now_v7());
  let (source, mut row) = row(Uuid::now_v7(), None, "source");
  let target = Uuid::now_v7();
  let href = format!("sarcdoc:{target}#_FbFaMe64-c");
  let mut body = body_with_links(source, &href, "本文")?;
  body.set_explicit_links(vec![DocumentLink {
    href: href.clone(),
    label: None,
  }])?;
  row.overview_markdown = Some(format!("[overview]({href})"));
  let postings: BTreeMap<_, _> =
    records(ns, source, &row, Some(&body))?
      .into_iter()
      .collect();
  let out = format!("{}!out/{source}/", ns.index());
  let reverse = format!("{}!in/{target}/{source}/", ns.index());
  for field in ["body", "overview", "explicit"] {
    let key = format!("{out}{field}/{target}");
    assert!(
      postings.contains_key(&format!("{reverse}{field}"))
    );
    #[derive(Deserialize)]
    struct Details {
      occurrences: Vec<Occurrence>,
    }
    #[derive(Deserialize)]
    struct Occurrence {
      node: Option<String>,
      anchor: Option<String>,
    }
    let items = decode::<Details>(&postings[&key])?.occurrences;
    assert!(
      items
        .iter()
        .all(|i| i.anchor.as_deref() == Some("_FbFaMe64-c"))
    );
    if field == "body" {
      assert_eq!(items.len(), 2);
      assert!(items.iter().all(|i| i.node.is_some()));
      assert_ne!(items[0].node, items[1].node);
    } else {
      assert_eq!(items.len(), 1);
      assert!(items[0].node.is_none());
    }
  }

  let mut next = row.clone();
  next.overview_markdown = None;
  let writes =
    replacement(ns, source, Some(&row), None, &next, None)?;
  let removed: BTreeMap<_, _> = writes
    .into_iter()
    .filter(|(k, _)| {
      k.starts_with(&out) || k.starts_with(&reverse)
    })
    .collect();
  assert_eq!(
    removed,
    BTreeMap::from([
      (format!("{out}overview/{target}"), None),
      (format!("{reverse}overview"), None)
    ])
  );
  let mut cleared = body.clone();
  cleared.set_explicit_links(vec![])?;
  let changes: BTreeMap<_, _> = replacement(
    ns,
    source,
    Some(&row),
    Some(&body),
    &row,
    Some(&cleared),
  )?
  .into_iter()
  .collect();
  assert_eq!(
    changes,
    BTreeMap::from([
      (format!("{out}explicit/{target}"), None),
      (format!("{reverse}explicit"), None)
    ])
  );
  Ok(())
}

async fn put(
  store: &SharedStore,
  records: impl IntoIterator<Item = Record>,
) -> Result<()> {
  let batch = Batch {
    writes: records
      .into_iter()
      .map(|(key, value)| (key, Some(value)))
      .collect(),
    ..Default::default()
  };
  assert!(store.commit(batch).await?);
  Ok(())
}

#[tokio::test]
async fn backfill_and_reader_resolution_follow_the_current_catalog()
-> Result<()> {
  let temp = tempfile::tempdir()?;
  let store = sousarc_fjall::open(&temp.path().join("db"))?;
  let owner = Uuid::now_v7();
  let ns = Namespace::Owner(owner);
  let workshop = Uuid::now_v7();
  let (book, book_row) = row(workshop, None, "book");
  let (other, other_row) = row(workshop, None, "other");
  let (source, mut src) = row(workshop, Some(book), "source");
  let (target, mut dest) = row(workshop, Some(book), "dest");
  let origin = "https://test.example";
  let url =
    format!("{origin}:443/?read=alice%2Fws%2Fbook%2Fdest");
  let mut body =
    body_with_links(source, &url, &"猫".repeat(180))?;
  body.set_explicit_links(vec![DocumentLink {
    href: format!("sarcdoc:{other}"),
    label: None,
  }])?;
  src.overview_markdown = Some(format!(
    "[self](sarcdoc:{source}) [book](sarcdoc:{book})"
  ));
  let stamp = format!("{}/index-format", ns.revision());
  put(
    &store,
    [
      (
        ns.workshop(workshop),
        encode(&Workshop {
          key: workshop.to_string(),
          id: "ws".into(),
          title: "ws".into(),
        })?,
      ),
      (ns.entry(book), encode(&book_row)?),
      (ns.entry(other), encode(&other_row)?),
      (ns.entry(target), encode(&dest)?),
      (ns.entry(source), encode(&src)?),
      (
        ns.working_entry(source),
        encode(&WorkingEntry {
          row: src.clone(),
          version: crate::catalog::WorkingVersion {
            revision: 2,
            has_working_body: true,
          },
        })?,
      ),
      (ns.working_body(source), pack(&body)?),
      (stamp.clone(), b"5".to_vec()),
    ],
  )
  .await?;
  ensure_current(&store, owner, 100_000).await?;
  assert_eq!(store.get(&stamp).await?, Some(b"7".to_vec()));
  let mut grant = ExternalAccess {
    batch_export: false,
    images: false,
    session_name: None,
    user: User {
      key: owner.to_string(),
      id: "alice".into(),
      display_name: "Alice".into(),
    },
    target: Some(GrantTarget {
      kind: TargetKind::Book,
      key: book.to_string(),
    }),
    public_origin: origin.into(),
    public_path: String::new(),
    grant_id: "test".into(),
    read: true,
    write: false,
    expires_at: u64::MAX,
    checks: vec![],
  };

  let links = async |key, incoming, grant: &ExternalAccess| {
    let catalog = Catalog::load(&store, owner).await?;
    linked_documents(
      &store, owner, &catalog, grant, key, incoming,
    )
    .await
  };
  assert_eq!(
    body_lead(&store, owner, &src, source).await?,
    Some("猫".repeat(160))
  );
  assert_eq!(
    body_lead(&store, owner, &dest, target).await?,
    None
  );
  assert_eq!(
    links(source, false, &grant).await?,
    HashSet::from([book, target])
  );
  assert_eq!(
    links(target, true, &grant).await?,
    HashSet::from([source])
  );
  assert!(links(other, true, &grant).await?.is_empty());
  grant.public_origin = "https://different.example".into();
  assert_eq!(
    links(source, false, &grant).await?,
    HashSet::from([book])
  );
  assert!(links(target, true, &grant).await?.is_empty());
  grant.public_origin = origin.into();

  // Reassign the old reader address to a new UUID, without touching the source's index.
  dest.entry.id = Some("renamed".into());
  let (new_key, new_row) = row(workshop, Some(book), "dest");
  put(
    &store,
    [
      (ns.entry(target), encode(&dest)?),
      (ns.entry(new_key), encode(&new_row)?),
    ],
  )
  .await?;
  assert_eq!(
    links(source, false, &grant).await?,
    HashSet::from([book, new_key])
  );
  assert!(links(target, true, &grant).await?.is_empty());
  assert_eq!(
    links(new_key, true, &grant).await?,
    HashSet::from([source])
  );

  let (duplicate, dup_row) = row(workshop, Some(book), "dest");
  put(&store, [(ns.entry(duplicate), encode(&dup_row)?)])
    .await?;
  assert_eq!(
    links(source, false, &grant).await?,
    HashSet::from([book])
  );
  assert!(links(new_key, true, &grant).await?.is_empty());

  // Moving the duplicate away restores unique resolution. More than one
  // storage scan page of distinct sources must all appear in reverse lookups.
  let mut writes =
    vec![(ns.page_parent(duplicate), encode(&other)?)];
  let mut expected = HashSet::from([source]);
  for ordinal in 0..70 {
    let (key, mut row) =
      row(workshop, Some(book), &format!("ref-{ordinal}"));
    row.overview_markdown =
      Some(format!("[destination](sarcdoc:{new_key})"));
    writes.push((ns.entry(key), encode(&row)?));
    writes.extend(records(ns, key, &row, None)?);
    expected.insert(key);
  }
  put(&store, writes).await?;
  assert_eq!(links(new_key, true, &grant).await?, expected);
  assert_eq!(
    links(source, false, &grant).await?,
    HashSet::from([new_key, book])
  );

  // Even a stale reverse posting cannot make a hidden source visible.
  put(&store, [(ns.deletion(source), vec![])]).await?;
  expected.remove(&source);
  assert_eq!(links(new_key, true, &grant).await?, expected);
  Ok(())
}

#[test]
fn ruby_reading_and_original_share_section_and_excerpt()
-> Result<()> {
  let ns = Namespace::Owner(Uuid::now_v7());
  let (key, row) = row(Uuid::now_v7(), None, "novel");
  let body = from_mock(
    &key.to_string(),
    &serde_json::to_vec(&json!({
      "schema_version":9, "doc-root":{"type":"section","heading":{"level":1,"title":"夜"},
      "children":[{"type":"collapse","default_close":true,"children":[
        {"type":"paragraph","children":[
          {"type":"text","text":"見上げる"},
          {"type":"inline_image","image_key":"019b2a41-72c4-7000-8000-123456789abc","viewer_enabled":true,"alt":"挿絵","element_description":"空の説明"},
          {"type":"text","text":"空に"},
          {"type":"ruby","reading":"つきかげ","children":[{"type":"text","text":"月影"}]},
          {"type":"text","text":"が差す"}
        ]}
      ]}]}
    }))?,
  )?;
  let index = records(ns, key, &row, Some(&body))?;
  let fragments: Vec<IndexRow> = index
    .iter()
    .filter(|(k, _)| k.contains("/body/"))
    .map(|(_, value)| decode(value))
    .collect::<Result<_>>()?;
  assert_eq!(fragments.len(), 5);
  assert_eq!(fragments[0].text, "見上げる");
  assert_eq!(fragments[1].text, "挿絵");
  assert_eq!(fragments[2].text, "空の説明");
  assert_eq!(fragments[3].text, "空に月影が差す");
  assert_eq!(fragments[4].text, "つきかげ");
  assert_eq!(fragments[3].snippet, fragments[4].snippet);
  assert!(
    fragments
      .iter()
      .all(|row| row.anchor == fragments[0].anchor)
  );
  Ok(())
}
