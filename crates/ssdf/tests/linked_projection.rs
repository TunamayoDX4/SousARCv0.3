use serde_json::{Value, json};
use sousarc_ssdf::{
  Document,
  resolution::{Issue, Purpose, Resolver, Source},
};
use std::sync::Arc;
use uuid::Uuid;

const READER: Uuid =
  Uuid::from_u128(0x01900123_4567_7000_8000_000000000001);
const REPORT: Uuid =
  Uuid::from_u128(0x01900123_4567_7000_8000_000000000002);
const INPUT: Uuid =
  Uuid::from_u128(0x01900123_4567_7000_8000_000000000004);

fn report() -> Value {
  let mut doc: Value = serde_json::from_str(include_str!(
    "fixtures/table-functions.json"
  ))
  .unwrap();
  doc["schema_version"] = json!(13);
  doc
}

fn person_leaf(
  data: &mut Value,
  row: usize,
  col: usize,
) -> &mut Value {
  &mut data["doc-root"]["children"][0]["body"]["rows"][row]["cols"]
    [col]["children"][0]
}

fn document(block: Value) -> Arc<Document> {
  Arc::new(
    serde_json::from_value(json!({
      "schema_version":13,
      "doc-root":{"type":"section","anchor":"reader0000A",
        "heading":{"level":1,"title":"一覧"},"children":[block]}
    }))
    .unwrap(),
  )
}

fn source(body: Arc<Document>) -> Option<Source> {
  Some(Source {
    title: "資料".into(),
    body: Some(body),
  })
}

fn cell(document: Uuid, table: &str, key: &str) -> Value {
  json!({"type":"inline_reference","key":"lookup0000A",
    "ref":{"kind":"retrieve","document":document,
      "target":{"kind":"cell","table":table,"key":key}}})
}

fn read(
  block: Value,
  data: &Value,
  purpose: Purpose,
) -> Resolver {
  let mut session = Resolver::for_output(
    READER,
    "一覧".into(),
    document(block),
    purpose,
  );
  assert_eq!(session.needed(), [REPORT]);
  let report = serde_json::from_value(data.clone()).unwrap();
  session
    .provide(REPORT, source(Arc::new(report)))
    .unwrap();
  session
}

fn lookup() -> Value {
  json!({"type":"paragraph","key":"line000000A",
    "children":[cell(REPORT, "report0000A", "alternate0A")]})
}

#[test]
fn stale_or_unavailable_lookup_key_never_becomes_a_miss() {
  let names = |text: &str| {
    document(json!({
      "type":"paragraph","key":"line000000A",
      "children":[{"type":"text","key":"label00000A","text":text}]
    }))
  };
  let original = names("【Kai】");
  let target = json!({"kind":"range","parent":"line000000A",
    "start":{"key":"label00000A","offset":1},
    "end":{"key":"label00000A","offset":4}});
  let basis = original
    .range_basis(
      INPUT,
      &serde_json::from_value(target.clone()).unwrap(),
    )
    .unwrap();
  let mut data = report();
  // The saved lookup returns Leader for Kai, 未登録 only for a genuine miss.
  *person_leaf(&mut data, 1, 0) = json!({
    "type":"inline_reference","key":"Cell000008A",
    "ref":{"kind":"retrieve","document":INPUT,
      "target":target,"basis":basis}
  });

  for purpose in [Purpose::Full, Purpose::Search] {
    let start = || {
      let mut session = read(lookup(), &data, purpose);
      assert_eq!(session.needed(), [INPUT]);
      session
    };
    let mut session = start();
    session
      .provide(INPUT, source(original.clone()))
      .unwrap();
    let valid = session.finish().unwrap();
    assert!(
      valid.markdown(&json!({})).unwrap().contains("Leader")
    );
    assert!(valid.searchable_nodes().iter().any(|n| {
      n.is_reference
        && n.key == "lookup0000A"
        && n.text == "Leader"
    }));

    for issue in
      [Issue::Reselect, Issue::Unavailable, Issue::Limit]
    {
      let mut session = start();
      match issue {
        Issue::Reselect => {
          session.provide(INPUT, source(names("【Ray】")))
        }
        Issue::Unavailable => session.provide(INPUT, None),
        Issue::Limit => session.limit(INPUT),
        _ => unreachable!(),
      }
      .unwrap();
      let view = session.finish().unwrap();
      assert_eq!(
        view.diagnostics[0].node_handle,
        "lookup0000A"
      );
      assert_eq!(view.diagnostics[0].issue, issue);
      let failure = &view.formula_failures[0];
      assert_eq!(failure.document, REPORT);
      assert_eq!(failure.cell, "alternate0A");
      assert_eq!(failure.issue, issue);
      assert!(view.sources.iter().all(|s| s.document != INPUT));
      let md = view.markdown(&json!({})).unwrap();
      assert!(md.contains(issue.message()), "{md}");
      assert!(
        !md.contains("Leader") && !md.contains("未登録"),
        "{md}"
      );
      let hits = view.searchable_nodes();
      assert_eq!(hits.len(), 1);
      assert_eq!(hits[0].text, "一覧");
    }
  }
}

#[test]
fn only_a_real_lookup_miss_requests_the_fallback_document() {
  let mut data = report();
  *person_leaf(&mut data, 2, 1) =
    cell(INPUT, "people0000A", "Cell000025A");
  let tables = &mut data["doc-root"]["children"];
  tables[1]["body"]["rows"][1]["cols"][0]["formula"]["source"] = json!(
    r#"if_missing(lookup_row(table("people0000A"),0,"Beryl",1).number(),cell_ref(table("people0000A"),1,1).number())"#
  );
  for (name, expected) in [("Beryl", "24"), ("Kai", "30")] {
    person_leaf(&mut data, 1, 0)["text"] = json!(name);
    let mut session = read(lookup(), &data, Purpose::Search);
    if name == "Kai" {
      assert_eq!(session.needed(), [INPUT]);
      let other = serde_json::from_value(report()).unwrap();
      session.provide(INPUT, source(Arc::new(other))).unwrap();
    }
    assert!(session.needed().is_empty());
    let view = session.finish().unwrap();
    assert!(view.diagnostics.is_empty());
    assert!(view.searchable_nodes().iter().any(|n| {
      n.is_reference
        && n.key == "lookup0000A"
        && n.text == expected
    }));
  }
}

#[test]
fn aggregate_cycle_keeps_independent_row_results() {
  let mut data = report();
  // The first age reads its own column total. The maximum uses only the last row.
  *person_leaf(&mut data, 1, 1) =
    cell(REPORT, "report0000A", "totalCell0A");
  let row = json!({"type":"block_reference","key":"block00000A",
    "ref":{"kind":"retrieve","document":REPORT,
      "target":{"kind":"row","table":"report0000A","keys":["Cell000031A"]}}});
  let view = read(row, &data, Purpose::Full).finish().unwrap();
  let md = view.markdown(&json!({})).unwrap();
  assert!(
    md.contains(Issue::Cycle.message()) && md.contains(">30<"),
    "{md}"
  );
  for key in ["totalCell0A", "meanValue0A"] {
    assert!(view.formula_failures.iter().any(
      |f| f.node_handle == "block00000A"
        && f.document == REPORT
        && f.cell == key
        && f.issue == Issue::Cycle
    ));
  }
  let hits: Vec<_> = view
    .searchable_nodes()
    .into_iter()
    .filter(|n| n.is_reference)
    .map(|n| n.text)
    .collect();
  assert_eq!(hits, ["計算結果", "30"]);
}

fn rendered_paragraphs(
  block: Value,
  data: &Value,
) -> [String; 2] {
  let view = read(block, data, Purpose::Full).finish().unwrap();
  assert!(view.diagnostics.is_empty());
  let mut options = comrak::Options::default();
  options.extension.strikethrough = true;
  options.render.r#unsafe = true;
  [
    view.markdown(&json!({})).unwrap(),
    view.annotated(Default::default()).unwrap().markdown,
  ]
  .map(|md| comrak::markdown_to_html(&md, &options))
}

#[test]
fn quoted_range_keeps_its_style_between_host_words() {
  let mut data = report();
  let export = &mut data["metadata"]["exports"][0];
  export["target"] = json!({"kind":"range","parent":"Cell000012A",
    "start":{"key":"Cell000010A","offset":1},
    "end":{"key":"Cell000010A","offset":5}});
  let block = json!({"type":"paragraph","key":"line000000A","children":[
    {"type":"text","key":"left000000A","text":"年齢は"},
    {"type":"inline_reference","key":"inline0000A","ref":{
      "kind":"import","document":REPORT,"export_id":export["id"]}},
    {"type":"text","key":"right00000A","text":"です。"}
  ]});
  for (kind, tag) in [
    ("strong", "strong"),
    ("emphasis", "em"),
    ("strike", "s"),
  ] {
    let mark = person_leaf(&mut data, 1, 1);
    mark["type"] = json!(kind);
    mark["children"][0]["text"] = json!("前「24」後");
    let view = read(block.clone(), &data, Purpose::Search)
      .finish()
      .unwrap();
    let hit = view
      .searchable_nodes()
      .into_iter()
      .find(|hit| hit.is_reference)
      .unwrap();
    assert_eq!(hit.text, "「24」");
    assert_eq!(hit.key, "inline0000A");
    assert_eq!(hit.anchor, "reader0000A");
    assert_eq!(view.sources[0].node_handle, hit.key);
    assert_eq!(view.sources[0].document, REPORT);
    assert_eq!(
      view.sources[0].anchor.as_deref(),
      Some("AAAAAAAAAAE")
    );
    for html in rendered_paragraphs(block.clone(), &data) {
      assert!(
        html.contains(&format!("年齢は<{tag}"))
          && html.contains(&format!(">「24」</{tag}>です。")),
        "{html}"
      );
    }
  }
}

#[test]
fn adjacent_struck_cells_have_no_literal_delimiters() {
  let mut data = report();
  person_leaf(&mut data, 1, 1)["type"] = json!("strike");
  let first = cell(REPORT, "people0000A", "Cell000012A");
  let mut second = first.clone();
  second["key"] = json!("inline0000A");
  let block = json!({"type":"paragraph","key":"line000000A","children":[first, second]});
  for html in rendered_paragraphs(block, &data) {
    assert!(
      html.contains("<p><s>24</s><s>24</s></p>"),
      "{html}"
    );
  }
}

#[test]
fn annotated_color_does_not_hide_the_host_text_boundary() {
  let mut data = report();
  let mark = person_leaf(&mut data, 1, 1);
  mark["children"][0]["text"] = json!("「24」");
  *mark = json!({"type":"text_color","key":"color00000A","color":"#112233","children":[mark]});
  let block = json!({"type":"paragraph","key":"line000000A","children":[
    {"type":"text","key":"left000000A","text":"年齢は"},
    cell(REPORT, "people0000A", "Cell000012A"),
    {"type":"text","key":"right00000A","text":"です。"}
  ]});
  let [md, annotated] = rendered_paragraphs(block, &data);
  assert!(md.contains("<strong>「24」</strong>"), "{md}");
  assert!(
    annotated.contains("年齢は<strong>「24」〔文字 ")
      && annotated.contains("〕</strong>です。"),
    "{annotated}"
  );
}
