//! Linked inputs are supplied for one evaluation of the source document.
use super::*;
use serde_json::{Value as Json, json};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

fn key(value: &str) -> NodeKey {
  NodeKey::try_from(value.to_owned()).unwrap()
}

fn text(value: &str) -> Vec<Inline> {
  vec![Inline::Text {
    key: None,
    text: value.into(),
  }]
}

fn reference(key: &str) -> Json {
  json!({
    "type": "inline_reference", "key":key,
    "ref": {
      "kind":"import", "document":"01900123-4567-7000-8000-000000000001",
      "export_id":"01900123-4567-7000-8000-000000000003"
    }
  })
}

fn fixture(links: &[(usize, usize)]) -> Json {
  let mut doc: Json = serde_json::from_str(include_str!(
    "../../../tests/fixtures/table-functions.json"
  ))
  .unwrap();
  doc["schema_version"] = json!(13);
  let rows =
    &mut doc["doc-root"]["children"][0]["body"]["rows"];
  for &(row, col) in links {
    let leaf = &mut rows[row]["cols"][col]["children"][0];
    *leaf = reference(leaf["key"].as_str().unwrap());
  }
  doc
}

fn formula(
  doc: &mut Json,
  row: usize,
  col: usize,
  source: &str,
) {
  doc["doc-root"]["children"][1]["body"]["rows"][row]["cols"]
    [col]["formula"] =
    json!({"language_version":2, "source":source});
}

#[test]
fn projections_search_and_statistics_use_expanded_values() {
  let mut doc =
    fixture(&[(0, 1), (1, 0), (1, 1), (2, 1), (3, 2)]);
  let header = &mut doc["doc-root"]["children"][0]["body"]["rows"]
    [0]["cols"][1];
  header["children"].as_array_mut().unwrap().insert(
    0,
    json!({"type":"text","key":"prefix0000A","text":"点"}),
  );
  formula(
    &mut doc,
    0,
    0,
    r#"lookup_row(table("people0000A"),"名前",cell_ref(table("people0000A"),2,2).text(),"点数").number()"#,
  );
  formula(
    &mut doc,
    0,
    1,
    r#"lookup_column(table("people0000A"),0,"41",0).text()"#,
  );
  formula(
    &mut doc,
    0,
    2,
    r#"lookup_row(table("people0000A"),0,"青葉","点数","exact","unique").inner()"#,
  );
  formula(
    &mut doc,
    1,
    0,
    r#"column_header(table("people0000A"),1).text()"#,
  );
  formula(
    &mut doc,
    2,
    0,
    r#"sum(column(table("people0000A"),"点数"))"#,
  );
  formula(
    &mut doc,
    2,
    2,
    r#"cell_ref(table("people0000A"),0,"点数").number()"#,
  );
  let doc: Document = serde_json::from_value(doc).unwrap();
  let source = serde_json::to_value(&doc).unwrap();
  let rich = json!([{"type":"strong","children":[{"type":"text","text":"41"}]}]);
  let image = json!([{
    "type":"inline_image",
    "image_key":"01900123-4567-7000-8000-000000000020",
    "viewer_enabled":true,"alt":"18","element_description":""
  }]);
  let mut seen = HashSet::new();
  let result =
    doc
      .0
      .evaluate_linked(None, None, &mut |cell, children| {
        assert!(seen.insert(cell));
        assert!(matches!(
          children.last(),
          Some(Inline::Reference { .. })
        ));
        Ok(match String::from(cell).as_str() {
          "Cell000004A" => {
            assert_eq!(children.len(), 2);
            assert_eq!(inline_text(&children[..1]), "点");
            text("点数")
          }
          "Cell000009A" | "Cell000027A" => text("青葉"),
          "Cell000012A" => {
            serde_json::from_value(rich.clone()).unwrap()
          }
          "Cell000019A" => {
            serde_json::from_value(image.clone()).unwrap()
          }
          _ => panic!("unexpected input"),
        })
      });
  assert_eq!(seen.len(), 5);
  let results = serde_json::to_value(result.results).unwrap();
  assert_eq!(results["lookupOne0A"]["children"], rich);
  assert_eq!(
    results["lookupCol0A"],
    json!({"kind":"text","text":"41"})
  );
  for (cell, expected) in [
    ("lookupRow0A", "41"),
    ("legacyRef0A", "42"),
    ("alternate0A", "点数"),
    ("totalCell0A", "71"),
    ("meanValue0A", "41"),
    ("highValue0A", "41"),
    ("lowValue00A", "30"),
    ("numCount00A", "2"),
    ("allCount00A", "8"),
  ] {
    assert_eq!(results[cell]["text"], expected);
  }
  assert_eq!(serde_json::to_value(&doc).unwrap(), source);
}

#[test]
fn selected_roots_only_follow_their_actual_dependencies() {
  let mut doc = fixture(&[(0, 1), (1, 0), (1, 1), (2, 0)]);
  formula(
    &mut doc,
    0,
    0,
    r#"if_missing(lookup_row(table("people0000A"),0,"青葉",1).number(),cell_ref(table("people0000A"),1,0).number())"#,
  );
  let doc: Document = serde_json::from_value(doc).unwrap();
  let wanted = HashSet::from([key("legacyRef0A")]);
  let mut calls = Vec::new();
  let result = doc.0.evaluate_linked(
    None,
    Some(&wanted),
    &mut |cell, _| {
      calls.push(cell);
      Ok(match String::from(cell).as_str() {
        "Cell000009A" => text("青葉"),
        "Cell000012A" => text("31"),
        _ => panic!("unrelated or skipped dependency"),
      })
    },
  );
  assert_eq!(calls, [key("Cell000009A"), key("Cell000012A")]);
  assert_eq!(
    serde_json::to_value(result.results).unwrap(),
    json!({"legacyRef0A":{"kind":"number","text":"32"}})
  );
  let empty = doc.0.evaluate_linked(
    None,
    Some(&HashSet::new()),
    &mut |_, _| unreachable!(),
  );
  assert!(empty.results.0.is_empty());
}

#[test]
fn reentering_the_document_follows_only_the_referenced_formula()
{
  let doc: Document =
    serde_json::from_value(fixture(&[(1, 1)])).unwrap();
  let wanted = HashSet::from([key("legacyRef0A")]);
  // The referenced formula reads only the last row of the people table.
  // Running the whole document here would read the same link again.
  let linked = doc.0.evaluate_linked(
    None,
    Some(&wanted),
    &mut |cell, _| {
      assert_eq!(cell, key("Cell000012A"));
      let target = key("highValue0A");
      let inner = doc.0.evaluate_linked(
        None,
        Some(&HashSet::from([target])),
        &mut |_, _| panic!("false cycle"),
      );
      inner.results.displayed(target).ok_or(UNRESOLVED)
    },
  );
  assert_eq!(
    serde_json::to_value(linked.results).unwrap()["legacyRef0A"]
      ["text"],
    "31"
  );

  // The same dependency can be overridden by a draft, without reading its old link.
  let draft = doc.0.evaluate_linked(
    Some((key("Cell000012A"), "5")),
    Some(&wanted),
    &mut |_, _| unreachable!(),
  );
  assert_eq!(
    serde_json::to_value(draft.results).unwrap(),
    json!({"legacyRef0A":{"kind":"number","text":"6"}})
  );
}

#[test]
fn failed_inputs_are_cached_and_never_become_lookup_misses() {
  let mut doc = fixture(&[(0, 1), (1, 0), (1, 1)]);
  formula(
    &mut doc,
    0,
    0,
    r#"if_missing(lookup_row(table("people0000A"),0,"x",1).number(),-1)"#,
  );
  formula(
    &mut doc,
    0,
    1,
    r#"if_missing(lookup_row(table("people0000A"),2,"Leader",1).number(),-1)"#,
  );
  formula(
    &mut doc,
    0,
    2,
    r#"if_missing(lookup_row(table("people0000A"),"名前","x",1).number(),-1)"#,
  );
  let doc: Document = serde_json::from_value(doc).unwrap();
  let mut seen = HashSet::new();
  let result =
    doc.0.evaluate_linked(None, None, &mut |cell, _| {
      assert!(seen.insert(cell));
      Err(match String::from(cell).as_str() {
        "Cell000004A" => "参照先を利用できません",
        "Cell000009A" => "参照が循環しています",
        "Cell000012A" => "参照の展開上限を超えました",
        _ => panic!("unexpected input"),
      })
    });
  for (cell, error) in [
    ("lookupRow0A", "参照が循環しています"),
    ("legacyRef0A", "参照が循環しています"),
    ("lookupCol0A", "参照の展開上限を超えました"),
    ("meanValue0A", "参照の展開上限を超えました"),
    ("lookupOne0A", "参照先を利用できません"),
    ("totalCell0A", "参照先を利用できません"),
  ] {
    assert!(
      result.results.error_message(key(cell)) == Some(error)
    );
  }
  let offline = doc.evaluate_functions();
  for cell in [
    "lookupRow0A",
    "lookupCol0A",
    "lookupOne0A",
    "meanValue0A",
    "legacyRef0A",
  ] {
    assert_eq!(
      offline.error_message(key(cell)),
      Some(UNRESOLVED)
    );
  }
  assert_eq!(
    serde_json::to_value(offline).unwrap()["highValue0A"]["text"],
    "30"
  );
}

#[test]
fn named_rows_and_covered_positions_share_the_merged_owner() {
  let mut doc: Json = serde_json::from_str(include_str!(
    "../../../tests/fixtures/functions.json"
  ))
  .unwrap();
  doc["schema_version"] = json!(13);
  let cells = &mut doc["doc-root"]["children"][1]["body"]["rows"]
    [0]["cols"];
  cells[0]["children"][0] = reference("tripLabel0A");
  cells[1] = json!({
    "type":"table_cell", "key":"copied0000A","colspan":2,
    "children":[reference("linked0000A")]
  });
  formula(&mut doc, 0, 3, r#"cell_ref(self,"夕",1).text()"#);
  formula(&mut doc, 0, 4, r#"sum(range(self,"夕",0,"夕",1))"#);
  formula(&mut doc, 0, 5, "row_header(self,0).text()");
  let doc: Document = serde_json::from_value(doc).unwrap();
  let mut calls = Vec::new();
  let result =
    doc.0.evaluate_linked(None, None, &mut |cell, _| {
      calls.push(cell);
      Ok(if cell == key("tripHead00A") {
        text("夕")
      } else {
        text("23")
      })
    });
  assert_eq!(calls, [key("tripHead00A"), key("copied0000A")]);
  let results = serde_json::to_value(result.results).unwrap();
  assert_eq!(results["display000A"]["text"], "23");
  assert_eq!(results["nested0000A"]["text"], "23");
  assert_eq!(results["missing000A"]["text"], "夕");
}

#[test]
fn preview_keeps_the_original_version_and_output_budget() {
  let mut doc = fixture(&[(1, 1)]);
  let read = r#"cell_ref(table("people0000A"),0,1).inner()"#;
  formula(&mut doc, 0, 0, read);
  let doc: Document = serde_json::from_value(doc).unwrap();
  let mut calls = 0;
  let preview = doc.0.evaluate_linked(
    Some((key("lookupCol0A"), read)),
    None,
    &mut |_, _| {
      calls += 1;
      Ok(text(&"x".repeat(MAX_BYTES / 2)))
    },
  );
  assert_eq!(calls, 1);
  assert_eq!(preview.language_version, Some(1));
  assert_eq!(preview.results.0.len(), 1);
  assert_eq!(
    preview.results.error_message(key("lookupCol0A")),
    Some(SIZE)
  );

  // A new evaluation sees fresh inputs and only spends the selected budget.
  let wanted = HashSet::from([key("lookupCol0A")]);
  let preview = doc.0.evaluate_linked(
    Some((
      key("lookupCol0A"),
      "sum(column(table(\"people0000A\"),1))",
    )),
    Some(&wanted),
    &mut |_, _| Ok(text("2")),
  );
  assert_eq!(preview.language_version, Some(2));
  assert_eq!(
    serde_json::to_value(preview.results).unwrap()["lookupCol0A"]
      ["text"],
    "50"
  );

  let preview = doc.0.evaluate_linked(
    Some((key("Cell000012A"), "3")),
    None,
    &mut |_, _| unreachable!(),
  );
  assert_eq!(
    serde_json::to_value(preview.results).unwrap()["Cell000012A"]
      ["text"],
    "3"
  );
}
