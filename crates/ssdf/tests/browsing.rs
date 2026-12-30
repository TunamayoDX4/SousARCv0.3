use serde_json::{Value, json};
use sousarc_ssdf::{
  Document,
  external::{
    heading_id, heading_index, heading_page, index_markdown,
    index_text, node, render, section_by_id,
  },
};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use uuid::Uuid;

const DOCUMENT_KEY: Uuid =
  uuid::uuid!("01a1cdde-1b0b-7fde-8102-7cfcf0df912f");
const BODY: &str = include_str!("fixtures/browsing.json");
const TITLE: &str = "森 [地図] *星* &copy; <b> \\ 🌙";

#[test]
fn heading_index_follows_stored_hierarchy_and_keeps_document_local_identity()
 {
  let body: Document = serde_json::from_str(BODY).unwrap();
  let items = heading_index(DOCUMENT_KEY, &body).unwrap();
  assert_eq!(items.len(), 4);
  assert_eq!(
    items
      .iter()
      .map(|item| (item.title.as_str(), item.level, item.depth))
      .collect::<Vec<_>>(),
    [
      (TITLE, 1, 1),
      ("同名", 5, 2),
      ("同名", 2, 3),
      ("末尾\r\n[付記]", 3, 2)
    ],
  );
  assert_eq!(items[0].parent_id, None);
  assert_eq!(items[1].parent_id, Some(items[0].heading_id));
  assert_eq!(items[2].parent_id, Some(items[1].heading_id));
  assert_eq!(items[3].parent_id, Some(items[0].heading_id));
  assert_ne!(items[1].heading_id, items[2].heading_id);
  for item in &items {
    assert_eq!(
      item.heading_id,
      heading_id(DOCUMENT_KEY, &item.node_handle).unwrap()
    );
    assert_eq!(
      item.href,
      format!("sarcdoc:{DOCUMENT_KEY}#{}", item.node_handle)
    );
    assert_eq!(
      node(&body, &item.node_handle).unwrap().unwrap()["heading"]
        ["title"],
      item.title
    );
  }

  let (page, total) =
    heading_page(DOCUMENT_KEY, &body, 2..=5, 1, 1);
  assert_eq!(total, 3);
  assert_eq!(page.len(), 1);
  assert_eq!(page[0].heading_id, items[2].heading_id);
  assert_eq!(page[0].parent_id, Some(items[1].heading_id));
  assert_eq!(
    section_by_id(DOCUMENT_KEY, &body, page[0].heading_id)
      .unwrap(),
    node(&body, &items[2].node_handle).unwrap()
  );
  assert!(
    section_by_id(Uuid::nil(), &body, items[2].heading_id)
      .unwrap()
      .is_none()
  );

  let mut edited: Value = serde_json::from_str(BODY).unwrap();
  edited["doc-root"]["heading"]["title"] = json!("新しい表題");
  edited["doc-root"]["children"]
    .as_array_mut()
    .unwrap()
    .swap(1, 3);
  let edited = serde_json::from_value(edited).unwrap();
  let after = heading_index(DOCUMENT_KEY, &edited).unwrap();
  assert_eq!(after[0].title, "新しい表題");
  for (new, old) in after
    .iter()
    .zip([&items[0], &items[3], &items[1], &items[2]])
  {
    assert_eq!(new.heading_id, old.heading_id);
    assert_eq!(new.parent_id, old.parent_id);
    assert_eq!(new.node_handle, old.node_handle);
  }
  let other = heading_index(Uuid::nil(), &body).unwrap();
  assert_ne!(other[0].heading_id, items[0].heading_id);
  assert_eq!(other[0].node_handle, items[0].node_handle);
}

#[test]
fn outline_representations_escape_labels_and_keep_links_on_partial_pages()
 {
  let body = serde_json::from_str(BODY).unwrap();
  let items = heading_index(DOCUMENT_KEY, &body).unwrap();
  let markdown = index_markdown(&items);
  let mut options = comrak::Options::default();
  options.render.r#unsafe = true;
  let html = comrak::markdown_to_html(&markdown, &options);
  assert!(
    html.contains(
      "森 [地図] *星* &amp;copy; &lt;b&gt; \\ 🌙</a>"
    )
  );
  assert!(html.contains("末尾 [付記]</a>"));
  assert_eq!(html.matches("<ul>").count(), 3);
  for item in &items {
    assert!(html.contains(&format!("href=\"{}\"", item.href)));
  }
  assert_eq!(
    index_text(&items),
    format!("{TITLE}\n  同名\n    同名\n  末尾 [付記]\n")
  );

  let partial = index_markdown(&items[2..]);
  let html = comrak::markdown_to_html(&partial, &options);
  assert_eq!(html.matches("<a href=").count(), 2);
  assert_eq!(html.matches("<ul>").count(), 1);
  let mut filtered = items;
  filtered.remove(1);
  let html = comrak::markdown_to_html(
    &index_markdown(&filtered),
    &options,
  );
  assert_eq!(html.matches("<a href=").count(), 3);
  assert_eq!(index_markdown(&[]), "");
  assert_eq!(index_text(&[]), "");
}

#[test]
fn plain_text_export_preserves_visible_labels_and_semantic_boundaries()
 {
  let source: Value = serde_json::from_str(BODY).unwrap();
  let body: Document =
    serde_json::from_value(source.clone()).unwrap();
  let metadata = json!({
    "entry":{"title":"資料", "kind":"page"},
    "short_summary":"一言",
    "overview_markdown":"## 概要\n\n**地図** [北へ](https://example.net) ![絵](map.png)\n\n```\n一行\n\n二行\n```",
  });
  let metadata_text = "資料\n\n一言\n\nKind: page\n\n概要\n地図 北へ 絵\n一行\n\n二行";
  let doc_text = format!(
    "{metadata_text}\n\n{TITLE}\n\n見る → 北の森\n\n同名\n\n同名\n\n  first\r\n\r\n\tlast\n\n\n次の項目\n\n表の名前\n\n列A\t列B\n\t一行 二行 続き\n\n末尾\r\n[付記]"
  );
  assert_eq!(
    render(&metadata, Some(&source), "document", "text")
      .unwrap(),
    doc_text
  );
  assert_eq!(
    render(&metadata, Some(&source), "metadata", "text")
      .unwrap(),
    metadata_text
  );
  assert_eq!(
    render(&metadata, None, "document", "text").unwrap(),
    metadata_text
  );
  for (handle, expected) in [
    ("AAAAAAAAAAM", "北の森"),
    ("AAAAAAAAAAw", "  first\r\n\r\n\tlast\n"),
    ("AAAAAAAAABA", "表の名前\n\n列A\t列B\n\t一行 二行 続き"),
    ("AAAAAAAAABY", "\t一行 二行 続き"),
    ("AAAAAAAAABg", "一行\r\n二行\t続き"),
  ] {
    let subtree = node(&body, handle).unwrap().unwrap();
    assert_eq!(
      render(&metadata, Some(&subtree), "node", "text")
        .unwrap(),
      expected
    );
  }
  assert!(render(&metadata, None, "node", "text").is_err());
  assert!(
    render(&metadata, Some(&metadata), "node", "text").is_err()
  );
}
