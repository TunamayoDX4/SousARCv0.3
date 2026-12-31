//! Authored keys and typed values shared by cells and body functions.
use super::*;
use serde_json::{Value as Json, json};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

const REGION: &str = "region0000A";
const TOTAL: &str = "output0000A";
const NEXT: &str = "output0001A";
const SUM: &str =
  r#"sum(column(table("people0000A"), "年齢"))"#;
const ADD: &str =
  r#"result("region0000A", "output0000A", "number") + 1"#;

fn output(
  key: &str,
  kind: &str,
  version: u8,
  source: &str,
) -> Json {
  json!({"key":key,"name":key,"kind":kind,
    "formula":{"language_version":version,"source":source}})
}

fn block(outputs: Vec<Json>) -> Json {
  json!({"type":"block_function","key":REGION,"name":"人物統計","outputs":outputs})
}

fn inline(output: Json) -> Json {
  json!({"type":"paragraph","key":"paragraph0A","children":[
    {"type":"inline_function","key":"region0001A","name":"人物統計","outputs":[output]}
  ]})
}

fn people(mut children: Vec<Json>) -> Json {
  let fixture: Json = serde_json::from_str(include_str!(
    "../../../tests/fixtures/table-functions.json"
  ))
  .unwrap();
  children.push(fixture["doc-root"]["children"][0].clone());
  json!({"schema_version":14,"doc-root":{
    "type":"section","anchor":"AAAAAAAAAAE","heading":{"level":1,"title":"人物"},
    "children":children
  }})
}

fn document(wire: &Json) -> Document {
  serde_json::from_value(wire.clone()).unwrap()
}

fn results(wire: &Json) -> Json {
  serde_json::to_value(document(wire).evaluate_functions())
    .unwrap()
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn named_forward_reference_recomputes_after_storage_and_rename()
{
  let mut total = output(TOTAL, "number", 2, SUM);
  total["name"] = json!(" 合計年齢 ");
  let mut wire = people(vec![
    inline(output(NEXT, "number", 3, ADD)),
    block(vec![total]),
  ]);
  let first = document(&wire);
  assert!(first.0.has_formulas());
  let values =
    serde_json::to_value(first.evaluate_functions()).unwrap();
  assert_eq!(
    values,
    json!({
      (TOTAL): {"kind":"number","text":"72"},
      (NEXT): {"kind":"number","text":"73"}
    })
  );
  assert_eq!(serde_json::to_value(&first).unwrap(), wire);

  let children = &mut wire["doc-root"]["children"];
  children[1]["name"] = json!("改名");
  children[1]["outputs"][0]["name"] = json!("年齢の総和");
  children[2]["body"]["rows"][1]["cols"][1]["children"][0]["children"]
    [0]["text"] = json!("25");
  let updated = document(&wire);
  let packed = crate::pack(&updated).unwrap();
  let restored = crate::unpack(&packed, MAX_BYTES).unwrap();
  assert_eq!(serde_json::to_value(&restored).unwrap(), wire);
  let values =
    serde_json::to_value(restored.evaluate_functions())
      .unwrap();
  assert_eq!(values[TOTAL]["text"], "73");
  assert_eq!(values[NEXT]["text"], "74");
}

const LIST: &str =
  r#"list_of(column(table("people0000A"), "年齢"))"#;
const INNER: &str =
  r#"cell_ref(table("people0000A"), 0, 1).inner()"#;
const READ: &str =
  r#"cell_ref(table("people0000A"), 0, 1).number()"#;
const BLOCKS: &str =
  r#"result("region0000A","output0000A","blocks")"#;

fn key(s: &str) -> NodeKey {
  NodeKey::try_from(s).unwrap()
}

fn reject(wire: Json) {
  assert!(
    serde_json::from_value::<Document>(wire.clone()).is_err()
  );
  assert!(
    crate::decode_named::<crate::WriteDocument>(
      &rmp_serde::to_vec_named(&wire).unwrap()
    )
    .is_err()
  );
}

fn cell(key: &str, version: u8, source: &str) -> Json {
  json!({"type":"function_cell","key":key,
    "formula":{"language_version":version,"source":source}})
}

#[test]
fn names_are_optional_only_for_single_outputs_and_unique_after_trim_and_nfc()
 {
  let mut a = output(TOTAL, "number", 1, "2");
  let mut b = output(NEXT, "number", 1, "3");
  a.as_object_mut().unwrap().remove("name");
  let mut single = block(vec![a.clone()]);
  single.as_object_mut().unwrap().remove("name");
  document(&people(vec![single]));
  reject(people(vec![block(vec![a.clone(), b.clone()])]));
  a["name"] = json!("　が ");
  b["name"] = json!("か\u{3099}");
  reject(people(vec![block(vec![a.clone(), b.clone()])]));
  for invalid in [
    Json::Null,
    json!("　 "),
    json!("a\nb"),
    json!("a\u{2028}b"),
    json!("😀".repeat(129)),
  ] {
    let mut region = block(vec![a.clone()]);
    region["name"] = invalid.clone();
    reject(people(vec![region]));
    b["name"] = invalid;
    reject(people(vec![block(vec![b.clone()])]));
  }
  a["name"] = json!("😀".repeat(128));
  b["name"] = json!("か\u{3099}");
  let wire = people(vec![block(vec![a, b])]);
  assert_eq!(
    serde_json::to_value(document(&wire)).unwrap(),
    wire
  );
}

#[test]
fn only_authored_definitions_and_supported_output_counts_are_accepted()
 {
  let mut outputs: Vec<_> = (0..32)
    .map(|i| {
      output(&format!("output{i:04}A"), "number", 1, "0")
    })
    .collect();
  document(&people(vec![block(outputs.clone())]));
  outputs.push(output("output0032A", "number", 1, "1"));
  reject(people(vec![block(outputs)]));
  reject(people(vec![block(vec![])]));
  let a = output(TOTAL, "number", 1, "1");
  let mut line = inline(a.clone());
  line["children"][0]["outputs"]
    .as_array_mut()
    .unwrap()
    .push(output(NEXT, "number", 1, "2"));
  reject(people(vec![line]));
  for (path, field) in [
    ("", "diagnostics"),
    ("/outputs/0", "value"),
    ("/outputs/0", "display_key"),
    ("/outputs/0/formula", "result"),
  ] {
    let mut region = block(vec![a.clone()]);
    region.pointer_mut(path).unwrap()[field] =
      json!("computed");
    reject(people(vec![region]));
  }
}

#[test]
fn syntax_checks_the_declared_type_placement_and_language_before_storage()
 {
  for (kind, version, source) in [
    ("text", 1, "1"),
    ("inline", 1, "1"),
    ("number", 1, INNER),
    ("number", 1, SUM),
    ("number", 2, ADD),
    ("blocks", 2, LIST),
    ("text", 3, ADD),
    ("blocks", 3, INNER),
    ("number", 4, "1"),
    ("number", 3, r#"result("name","output0000A","number")"#),
    (
      "text",
      3,
      r#"result("region0000A","output0000A","string")"#,
    ),
    ("blocks", 3, r#"list_of(row(table("people0000A"),0))"#),
    ("number", 3, "selected()"),
  ] {
    reject(people(vec![block(vec![output(
      TOTAL, kind, version, source,
    )])]));
  }
  for source in [BLOCKS, LIST] {
    reject(people(vec![inline(output(
      TOTAL, "blocks", 3, source,
    ))]));
    let mut wire = people(vec![]);
    wire["doc-root"]["children"][0]["body"]["rows"][1]["cols"]
      [1] = cell("Cell000012A", 3, source);
    reject(wire);
  }
  let mut wire = people(vec![]);
  wire["doc-root"]["children"][0]["body"]["rows"][1]["cols"]
    [1] = cell("Cell000012A", 3, ADD);
  assert_eq!(results(&wire)["Cell000012A"]["kind"], "error");
  wire["schema_version"] = json!(13);
  reject(wire);
}

#[test]
fn no_implicit_cell_even_in_unused_fallback_or_nested_coordinate()
 {
  let wire =
    people(vec![inline(output(TOTAL, "number", 1, "0"))]);
  let doc = document(&wire);
  let lookup = r#"lookup_row(table("people0000A"),0,"Beryl",offset(1)).number()"#;
  for bad in [
    "row_index()",
    "column_index()",
    "cell_offset(0,0).number()",
    "row_count(self)",
    "sum(column(self,0))",
    r#"cell_ref(table("people0000A"),row_index(),0).number()"#,
  ] {
    let source = format!("if_missing({lookup}, {bad})");
    reject(people(vec![inline(output(
      TOTAL, "number", 2, &source,
    ))]));
    let preview = doc.0.preview(TOTAL.into(), &source).unwrap();
    assert!(
      preview.results.error_message(key(TOTAL)).is_some()
    );
  }
  let source = format!("if_missing({lookup}, {ADD})");
  let preview = doc.0.preview(TOTAL.into(), &source).unwrap();
  assert_eq!(preview.language_version, Some(3));
  assert_eq!(
    serde_json::to_value(preview.results).unwrap()[TOTAL]["text"],
    "24"
  );
}

#[test]
fn preview_uses_actual_type_and_minimum_language_and_retains_placement()
 {
  let wire = people(vec![
    block(vec![output(TOTAL, "number", 1, "0")]),
    inline(output(NEXT, "number", 3, ADD)),
  ]);
  let doc = document(&wire);
  for (source, kind, version) in [
    (r#""row_index()""#, "text", 1),
    (INNER, "inline", 1),
    (SUM, "number", 2),
    (LIST, "blocks", 3),
  ] {
    let preview = doc.0.preview(TOTAL.into(), source).unwrap();
    assert_eq!(preview.language_version, Some(version));
    assert_eq!(preview.results.0.len(), 1);
    assert_eq!(
      serde_json::to_value(preview.results).unwrap()[TOTAL]["kind"],
      kind
    );
  }
  let forbidden = doc.0.preview(NEXT.into(), LIST).unwrap();
  assert!(forbidden.results.error_message(key(NEXT)).is_some());
  assert!(doc.0.preview(REGION.into(), "0").is_err());
  let changed = doc.0.evaluate_linked(
    Some((key(TOTAL), r#""24""#)),
    Some(&HashSet::from([key(NEXT)])),
    &mut |_, _| unreachable!(),
  );
  assert_eq!(
    changed.results.error_message(key(NEXT)),
    Some(TYPE_CHANGED)
  );
  assert_eq!(serde_json::to_value(doc).unwrap(), wire);
}

#[test]
fn preview_type_change_skips_incompatible_readers_before_evaluation()
 {
  let source = r#"cell_ref(table("people0000A"), 0, 0).text()"#;
  let mut wire = people(vec![
    inline(output(NEXT, "text", 1, source)),
    block(vec![output(TOTAL, "number", 1, "1")]),
  ]);
  let rows =
    &mut wire["doc-root"]["children"][2]["body"]["rows"];
  // Exactly one of the two text results fits. The former numeric
  // consumer must not bring TOTAL ahead of NEXT during preview.
  rows[1]["cols"][0]["children"][0]["text"] =
    json!("x".repeat(MAX_BYTES / 2 + 1));
  rows[1]["cols"][1] = cell("Cell000012A", 3, ADD);
  let trial =
    document(&wire).0.preview(TOTAL.into(), source).unwrap();
  wire["doc-root"]["children"][1]["outputs"][0] =
    output(TOTAL, "text", 1, source);
  let saved = document(&wire).evaluate_functions();
  assert_eq!(
    saved.error_message(key("Cell000012A")),
    Some(TYPE_CHANGED)
  );
  assert_eq!(saved.error_message(key(TOTAL)), Some(SIZE));
  assert_eq!(
    trial.results.error_message(key(TOTAL)),
    saved.error_message(key(TOTAL))
  );
}

#[test]
fn preview_type_mismatch_does_not_introduce_a_false_cycle() {
  let source = r#"cell_ref(table("people0000A"), 0, 1).text()"#;
  let mut wire =
    people(vec![block(vec![output(TOTAL, "number", 1, "1")])]);
  wire["doc-root"]["children"][1]["body"]["rows"][1]["cols"]
    [1] = cell("Cell000012A", 3, ADD);
  let trial =
    document(&wire).0.preview(TOTAL.into(), source).unwrap();
  assert_eq!(
    trial.results.error_message(key(TOTAL)),
    Some(TYPE_CHANGED)
  );
}

#[test]
fn result_uses_both_keys_and_exact_type_even_after_reordering()
{
  let original = output(TOTAL, "number", 1, "5");
  let mut wire = people(vec![block(vec![
    output(NEXT, "number", 3, ADD),
    original.clone(),
  ])]);
  assert_eq!(results(&wire)[NEXT]["text"], "6");
  wire["doc-root"]["children"][0]["outputs"]
    .as_array_mut()
    .unwrap()
    .reverse();
  assert_eq!(results(&wire)[NEXT]["text"], "6");
  wire["doc-root"]["children"][0]["outputs"][0] =
    output(TOTAL, "text", 1, r#""5""#);
  assert_eq!(results(&wire)[NEXT]["message"], TYPE_CHANGED);
  let mut replaced = original.clone();
  replaced["key"] = json!("output0002A");
  wire["doc-root"]["children"][0]["outputs"][0] = replaced;
  assert_eq!(results(&wire)[NEXT]["kind"], "error");
  wire["doc-root"]["children"]
    .as_array_mut()
    .unwrap()
    .push(inline(original));
  assert_eq!(results(&wire)[NEXT]["kind"], "error");
  wire["doc-root"]["children"][0]["outputs"][1]["formula"]["source"] =
    json!(ADD.replace(REGION, "region0001A"));
  assert_eq!(results(&wire)[NEXT]["text"], "6");
}

#[test]
fn cells_keep_their_coordinates_and_share_cycles_with_body_outputs()
 {
  let mut wire = people(vec![block(vec![
    output(TOTAL, "number", 1, READ),
    output(NEXT, "number", 1, "7"),
  ])]);
  let rows =
    &mut wire["doc-root"]["children"][1]["body"]["rows"];
  rows[1]["cols"][1] = cell(
    "Cell000012A",
    1,
    "cell_offset(1,0).number()+column_index()+row_index()+row_count(self)",
  );
  rows[3]["cols"][1] = cell("Cell000025A", 3, ADD);
  let v = results(&wire);
  assert_eq!(v[TOTAL]["text"], "22");
  assert_eq!(v["Cell000025A"]["text"], "23");

  wire["doc-root"]["children"][1]["body"]["rows"][1]["cols"]
    [1] = cell("Cell000012A", 2, "sum(row(self,2))");
  let v = results(&wire);
  assert_eq!(v[TOTAL]["message"], "式の参照が循環しています");
  for k in ["Cell000012A", "Cell000025A"] {
    assert_eq!(v[k]["message"], CYCLE);
  }
  assert_eq!(v[NEXT]["text"], "7");
  let direct =
    people(vec![block(vec![output(TOTAL, "number", 3, ADD)])]);
  assert_eq!(
    results(&direct)[TOTAL]["message"],
    "式の参照が循環しています"
  );
}

#[test]
fn a_cached_named_chain_still_counts_towards_the_callers_depth()
{
  let mut outputs = vec![output(TOTAL, "number", 1, "1")];
  for i in 1..MAX_DEPTH {
    let previous = format!("output{:04}A", i - 1);
    outputs.push(output(
      &format!("output{i:04}A"),
      "number",
      3,
      &ADD.replace(TOTAL, &previous),
    ));
  }
  let mut wire = people(vec![block(outputs)]);
  let last = "output0015A";
  wire["doc-root"]["children"][1]["body"]["rows"][1]["cols"]
    [1] = cell("Cell000012A", 3, &ADD.replace(TOTAL, last));
  let v = results(&wire);
  assert_eq!(v["Cell000012A"]["message"], DEPTH);
  assert_eq!(v[last]["text"], "16");
  // Reverse root order: the cell is now a cached suffix.
  wire["doc-root"]["children"][1]["body"]["rows"][1]["cols"]
    [1] = cell("Cell000012A", 1, "1");
  wire["doc-root"]["children"][0]["outputs"][0] =
    output(TOTAL, "number", 1, READ);
  let v = results(&wire);
  assert_eq!(v["output0014A"]["text"], "15");
  assert_eq!(v[last]["message"], "式の参照は 16 段までです");
}

#[test]
fn list_and_inner_preserve_real_owners_rich_content_and_empty_items()
 {
  let mut wire = people(vec![block(vec![
    output(TOTAL, "blocks", 3, LIST),
    output(NEXT, "blocks", 3, BLOCKS),
    output("output0002A", "inline", 1, INNER),
  ])]);
  let rows =
    &mut wire["doc-root"]["children"][1]["body"]["rows"];
  let rich = &mut rows[1]["cols"][1]["children"];
  rich.as_array_mut().unwrap().push(json!({
    "type":"inline_image","key":"placeIcon0A",
    "image_key":"01900123-4567-7000-8000-000000000020",
    "viewer_enabled":true,"alt":"帆船","element_description":"白"
  }));
  let rich = rich.clone();
  rows[1]["cols"][1]["rowspan"] = json!(2);
  rows[2]["cols"][1] = json!({"type":"dummy","count":1});
  rows[3]["cols"][1]["children"] = json!([]);
  let doc = document(&wire);
  let (values, metrics) = doc.measure_functions(false);
  let list = values.displayed_blocks(key(TOTAL)).unwrap();
  assert!(values.displayed(key(TOTAL)).is_none());
  assert_eq!(values.displayed_blocks(key(NEXT)).unwrap(), list);
  let inline = key("output0002A");
  assert!(values.displayed_blocks(inline).is_none());
  assert_eq!(
    serde_json::to_value(values.displayed(inline).unwrap())
      .unwrap(),
    rich
  );
  let expected = json!([{"type":"list","ordered":false,"children":[
    {"type":"list_item","children":[{"type":"paragraph","children":rich}]},
    {"type":"list_item","children":[{"type":"paragraph","children":[]}]}
  ]}]);
  assert_eq!(serde_json::to_value(list).unwrap(), expected);
  assert_eq!(
    serde_json::to_value(metrics).unwrap()["output_bytes"],
    2 * encoded_size(&expected) + encoded_size(&rich)
  );

  wire["doc-root"]["children"][1]["body"]["rows"][3]["cols"]
    [1] = cell("Cell000025A", 1, "1/0");
  let values = results(&wire);
  for k in [TOTAL, NEXT] {
    assert_eq!(values[k]["message"], "0 で割れません");
  }
  assert_eq!(values["output0002A"]["children"], rich);
}

#[test]
fn shared_output_budget_charges_cells_first_and_each_copy_in_order()
 {
  let source = r#"cell_ref(table("people0000A"), 0, 0).text()"#;
  let mut wire = people(vec![block(vec![
    output(TOTAL, "text", 1, source),
    output(
      NEXT,
      "text",
      3,
      r#"result("region0000A","output0000A","text")"#,
    ),
    output("output0002A", "number", 1, "7"),
  ])]);
  let rows =
    &mut wire["doc-root"]["children"][1]["body"]["rows"];
  rows[1]["cols"][0]["children"][0]["text"] =
    json!("a".repeat(MAX_BYTES / 2 - 1));
  rows[1]["cols"][1] = cell("Cell000012A", 1, "900");
  let values = results(&wire);
  assert_eq!(values["Cell000012A"]["text"], "900");
  assert_eq!(values[TOTAL]["kind"], "text");
  assert_eq!(values[NEXT]["message"], SIZE);
  assert_eq!(values["output0002A"]["text"], "7");
  let preview =
    document(&wire).0.preview(NEXT.into(), source).unwrap();
  assert_eq!(
    preview.results.error_message(key(NEXT)),
    Some(SIZE)
  );
}

#[test]
fn body_and_cell_roots_share_steps() {
  let source = vec!["1"; 125].join("+");
  // 249 tokens + 249 instructions + entry = 499 steps per formula.
  let mut wire = people(vec![block(vec![
    output(TOTAL, "number", 1, &source),
    output(NEXT, "number", 1, &source),
  ])]);
  let rows =
    &mut wire["doc-root"]["children"][1]["body"]["rows"];
  *rows = json!([{"type":"table_row","key":"Cell000015A","cols":
    (0..199).map(|i| cell(&format!("formul{i:04}A"),1,&source)).collect::<Vec<_>>()
  }]);
  wire["doc-root"]["children"][1]["header"]["settings"] =
    json!({});
  let values = results(&wire);
  assert_eq!(values["formul0198A"]["text"], "125");
  assert_eq!(values[TOTAL]["text"], "125");
  assert_eq!(
    values[NEXT]["message"],
    "計算の処理上限を超えました"
  );
}

#[test]
fn linked_inputs_are_read_only_for_requested_dependencies() {
  let mut wire = people(vec![block(vec![
    output(TOTAL, "number", 2, SUM),
    output(NEXT, "blocks", 3, LIST),
  ])]);
  wire["doc-root"]["children"][1]["body"]["rows"][1]["cols"]
    [1]["children"] = json!([
    {"type":"inline_reference","key":"linked0000A","ref":{
       "kind":"import","document":"01900123-4567-7000-8000-000000000001",
       "export_id":"01900123-4567-7000-8000-000000000003"
    }}
  ]);
  let doc = document(&wire);
  assert_eq!(
    doc.evaluate_functions().error_message(key(TOTAL)),
    Some(UNRESOLVED)
  );
  let wanted = HashSet::from([key(TOTAL)]);
  let preview = doc.0.evaluate_linked(
    Some((key(TOTAL), SUM)),
    Some(&wanted),
    &mut |cell, _| {
      assert_eq!(cell, key("Cell000012A"));
      Ok(vec![Inline::Text {
        key: None,
        text: "25".into(),
      }])
    },
  );
  assert_eq!(preview.language_version, Some(2));
  assert_eq!(
    serde_json::to_value(preview.results).unwrap(),
    json!({(TOTAL):{"kind":"number","text":"73"}})
  );
  let mut calls = 0;
  let denied =
    doc.0.evaluate_linked(None, None, &mut |_, _| {
      calls += 1;
      Err("参照先を利用できません")
    });
  assert_eq!(calls, 1);
  for k in [TOTAL, NEXT] {
    assert_eq!(
      denied.results.error_message(key(k)),
      Some("参照先を利用できません")
    );
  }
}

#[test]
fn body_only_document_evaluates_nested_regions_but_never_literal_text()
 {
  let mut line = inline(output(TOTAL, "number", 1, "1 + 2"));
  line["children"].as_array_mut().unwrap().push(json!({
    "type":"text","key":"literal000A","text":ADD
  }));
  let wire = json!({"schema_version":14,"doc-root":{
    "type":"section","anchor":"AAAAAAAAAAE","heading":{"level":1,"title":"計算"},
    "children":[{"type":"quote","key":"quote00000A","children":[line]}]
  }});
  let doc = document(&wire);
  assert!(doc.0.has_formulas());
  assert_eq!(
    results(&wire),
    json!({(TOTAL):{"kind":"number","text":"3"}})
  );
  assert!(doc.0.preview("literal000A".into(), "9").is_err());
}

#[test]
fn rich_body_output_can_flow_through_a_cell_into_a_list() {
  let mut wire = people(vec![block(vec![
    output(TOTAL, "inline", 1, INNER),
    output(
      NEXT,
      "blocks",
      3,
      r#"list_of(column(table("people0000A"), "名前"))"#,
    ),
  ])]);
  let rows =
    &mut wire["doc-root"]["children"][1]["body"]["rows"];
  rows[1]["cols"][0] = cell(
    "Cell000009A",
    3,
    r#"result("region0000A","output0000A","inline")"#,
  );
  rows[2]["cols"][0] = cell("Cell000017A", 1, "20 + 4");
  let rich = rows[1]["cols"][1]["children"].clone();
  let v = results(&wire);
  assert_eq!(v["Cell000009A"]["children"], rich);
  assert_eq!(v[NEXT]["kind"], "blocks");
  let items = &v[NEXT]["children"][0]["children"];
  assert_eq!(items[0]["children"][0]["children"], rich);
  assert_eq!(
    items[1]["children"][0]["children"],
    json!([{"type":"text","text":"24"}])
  );
  assert_eq!(
    items[2]["children"][0]["children"][0]["text"],
    "Beryllium"
  );
}

#[test]
fn a_named_failure_keeps_both_spans_and_serializes_only_the_caller()
 {
  let caller =
    r#"123 + result("region0000A", "output0000A", "number")"#;
  for reverse in [false, true] {
    let mut outputs = vec![
      output(TOTAL, "number", 1, "1 / 0"),
      output(NEXT, "number", 3, caller),
    ];
    if reverse {
      outputs.reverse();
    }
    let values = document(&people(vec![block(outputs)]))
      .evaluate_functions();
    let error = values.error(key(NEXT)).unwrap();
    let ErrorKind::Authored(original) = error.failure.kind()
    else {
      panic!("lost original expression")
    };
    assert_eq!(original.key, key(TOTAL));
    assert_eq!((original.start, original.end), (2, 5));
    assert_eq!(
      serde_json::to_value(&values).unwrap()[NEXT],
      json!({"kind":"error","message":"0 で割れません","start":6,"end":caller.len()})
    );
  }
}
