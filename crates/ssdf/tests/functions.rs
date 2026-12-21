use serde_json::{Value, json};
use sousarc_ssdf::{
  Document, WriteDocument, decode_named, external, pack, unpack,
};

const FIRST: &str = "/doc-root/children/0/body/rows/1/cols/1";
const SECOND: &str = "/doc-root/children/1/body/rows/0/cols/1";
fn example() -> Value {
  serde_json::from_str(include_str!("fixtures/functions.json"))
    .unwrap()
}
fn evaluate(input: &Value) -> Value {
  let doc: Document =
    serde_json::from_value(input.clone()).unwrap();
  serde_json::to_value(doc.evaluate_functions()).unwrap()
}
fn expression(source: &str) -> Value {
  let mut input = example();
  input.pointer_mut(FIRST).unwrap()["formula"]["source"] =
    json!(source);
  evaluate(&input)["doubled000A"].take()
}
fn reject(input: Value) {
  let packed = rmp_serde::to_vec_named(&input).unwrap();
  assert!(
    decode_named::<WriteDocument>(&packed).is_err(),
    "accepted {input}"
  );
  assert!(serde_json::from_value::<Document>(input).is_err());
}

#[test]
fn formula_wire_round_trip_keeps_only_source_keys_and_spans() {
  let example = example();
  let document: Document =
    serde_json::from_value(example.clone()).unwrap();
  let result = evaluate(&example);
  assert_eq!(
    result["doubled000A"],
    json!({"kind":"number","text":"48"})
  );
  assert_eq!(result["nested0000A"]["text"], "51");
  assert_eq!(result["display000A"]["text"], "北港 帆船 白");
  assert_eq!(
    result["copied0000A"]["children"],
    example["doc-root"]["children"][0]["body"]["rows"][1]["cols"]
      [2]["children"]
  );
  assert_eq!(result["missing000A"]["kind"], "error");
  let stored = pack(&document).unwrap();
  let decoded = unpack(&stored, 8192).unwrap();
  assert_eq!(document, decoded);
  assert_eq!(serde_json::to_value(&decoded).unwrap(), example);
  assert_eq!(
    serde_json::to_value(decoded.evaluate_functions()).unwrap(),
    result
  );
  assert_eq!(decoded.image_keys().len(), 1);
  assert_eq!(
    external::node(&decoded, "copied0000A")
      .unwrap()
      .as_ref(),
    example.pointer(SECOND)
  );
  assert!(
    external::nodes(&decoded, None)
      .unwrap()
      .iter()
      .any(|n| n["type"] == "function_cell"
        && n["node_handle"] == "copied0000A")
  );
  assert!(
    !sousarc_ssdf::search_fields(&decoded)
      .iter()
      .any(|(_, _, t)| t == "48")
  );
}

#[test]
fn data_cells_since_v10_accept_a_single_typed_formula() {
  for version in [9, sousarc_ssdf::SCHEMA_VERSION + 1] {
    let mut input = example();
    input["schema_version"] = json!(version);
    reject(input);
  }
  for (key, value) in [
    ("children", json!([])),
    ("result", json!(48)),
    ("key", json!(null)),
    ("key", json!("people0000A")),
    ("formula", json!(null)),
    ("formula", json!({"language_version":2,"source":"1"})),
    (
      "formula",
      json!({"language_version":1,"source":"1","ast":[]}),
    ),
    ("formula", json!({"language_version":1})),
    ("formula", json!([1, "1"])),
    ("type", json!("table_cell")),
  ] {
    let mut bad = example();
    bad.pointer_mut(FIRST).unwrap()[key] = value;
    reject(bad);
  }
  let mut bad = example();
  bad["doc-root"]["children"][0]["body"]["rows"]
    .as_array_mut()
    .unwrap()
    .swap(0, 1);
  reject(bad);
  let mut bad = example();
  bad["doc-root"]["children"][1]["body"]["rows"][0]["cols"]
    [2]["count"] = json!(2);
  reject(bad);
}

#[test]
fn grammar_is_closed_and_checked_before_storage() {
  for source in [
    "",
    "=1+2",
    "1 2",
    "1 + ",
    "1.",
    "1e4",
    "1 % \"2\"",
    "1;1",
    "self",
    "cell_ref(self, 0, 1)",
    "cell_ref(self,0,0).inner()+1",
    "cell_ref(self,0,0).other()",
    "cell_offset(0,\"年齢\").number()",
    "row_index(1)",
    "row_count(table(\"people0000A\", \"people0000A\"))",
    "column_header(self, 0).text(1)",
    "row_count(table(\"x\"))",
    "unknown()",
    "selected()",
    "{{tblhead}}",
    "1 || 0",
    "null",
    "\"\\t\"",
    "window.open()",
    &" ".repeat(4097),
    &format!("{}1{}", "(".repeat(17), ")".repeat(17)),
    &"1+".repeat(129),
  ] {
    let mut input = example();
    input.pointer_mut(FIRST).unwrap()["formula"]["source"] =
      json!(source);
    reject(input);
  }
}

#[test]
fn precedence_conversion_nested_calls_and_headers() {
  for (source, expected) in [
    (" 2 + 3 * 4 % 5 ", "4"),
    ("(2 + 3) * 4 % 5", "0"),
    ("-7 % 3", "-1"),
    ("-0", "0"),
    ("8 / 2 / 2", "2"),
    ("-(-0.5 + +2)", "-1.5"),
    ("1-2-3", "-4"),
    ("column_header(self, column_index()).text()", "倍"),
    ("row_header(table(\"other00000A\"), 0).text()", "朝"),
    (
      "column_count(table(\"other00000A\")) + row_count(self)",
      "6",
    ),
    (
      "cell_ref(self,row_count(self)-1,\"年齢\").number()+1",
      "25",
    ),
    (
      "cell_ref(self,0,0).number()+cell_offset(0,-1).number()",
      "48",
    ),
    ("\"{{tblhead}}\\n\\\"\\\\\"", "{{tblhead}}\n\"\\"),
  ] {
    assert_eq!(
      expression(source)["text"],
      expected,
      "{source}"
    );
  }
  let mut source = example();
  source["doc-root"]["children"][0]["body"]["rows"][1]["cols"]
    [0]["children"][0]["children"][0]["text"] =
    json!(" -12.3 ");
  assert_eq!(evaluate(&source)["doubled000A"]["text"], "-24.6");
}

#[test]
fn dynamic_errors_are_local_survive_storage_and_clear_after_repair()
 {
  for source in [
    "1/0",
    "1%0",
    "cell_ref(self,-1,0).text()",
    "cell_offset(0,0).inner()",
    "cell_offset(0,0.1).inner()",
    "cell_ref(self,0,2).number()",
    "cell_ref(self,0,\"missing\").text()",
    "row_header(self,0).text()",
    "row_count(table(\"xxxxxxxxxxA\"))",
    "cell_ref(self,0,\"\").number()",
  ] {
    assert_eq!(expression(source)["kind"], "error", "{source}");
  }
  let mut bad = example();
  bad.pointer_mut(FIRST).unwrap()["formula"]["source"] =
    json!("cell_ref(table(\"other00000A\"),0,3).number()");
  let values = evaluate(&bad);
  for key in ["nested0000A", "doubled000A"] {
    assert!(
      values[key]["message"]
        .as_str()
        .unwrap()
        .contains("循環")
    );
  }
  assert_eq!(values["display000A"]["kind"], "text");
  bad.pointer_mut(FIRST).unwrap()["formula"]["source"] =
    json!("30 * 2");
  assert_eq!(evaluate(&bad)["nested0000A"]["text"], "63");
  let mut duplicate = example();
  duplicate["doc-root"]["children"][0]["body"]["rows"][0]["cols"]
    [1]["children"][0]["text"] = json!("港");
  assert!(
    evaluate(&duplicate)["copied0000A"]["message"]
      .as_str()
      .unwrap()
      .contains("複数")
  );
}

#[test]
fn exports_escape_formula_text_without_interpreting_it() {
  let mut input = example();
  let cell = input.pointer_mut(FIRST).unwrap();
  cell["formula"]["source"] = json!("\"<script>&\"");
  for format in ["html", "markdown"] {
    let output =
      external::render(&json!({}), Some(cell), "node", format)
        .unwrap();
    assert!(!output.contains("<script>"));
    assert!(output.contains("&lt;script&gt;&amp;"));
  }
  assert_eq!(
    external::render(&json!({}), Some(cell), "node", "text")
      .unwrap(),
    "\"<script>&\""
  );
}

fn row_results(cells: &[Value]) -> Vec<Value> {
  table_results(
    &[json!({"type":"table_row","cols":cells})],
    json!({}),
  )
}

fn table_results(
  rows: &[Value],
  settings: Value,
) -> Vec<Value> {
  let source = json!({"schema_version":10, "doc-root":{
    "type":"section","heading":{"title":"境界","level":1},
    "children":[{"type":"table","header":{"metadata":{},"settings":settings},
    "body":{"rows":rows}}]
  }});
  let doc = sousarc_ssdf::from_mock(
    "01900123-4567-7000-8000-000000000001",
    &serde_json::to_vec(&source).unwrap(),
  )
  .unwrap();
  let keyed = serde_json::to_value(&doc).unwrap();
  let mut result =
    serde_json::to_value(doc.evaluate_functions()).unwrap();
  keyed["doc-root"]["children"][0]["body"]["rows"]
    .as_array()
    .unwrap()
    .iter()
    .flat_map(|row| row["cols"].as_array().unwrap())
    .filter(|cell| cell["type"] == "function_cell")
    .map(|cell| result[cell["key"].as_str().unwrap()].take())
    .collect()
}

fn formula(source: &str) -> Value {
  json!({"type":"function_cell","formula":{"language_version":1,"source":source}})
}

#[test]
fn budgets_cover_both_cached_and_uncached_dependency_chains() {
  for reverse in [false, true] {
    let delta = if reverse { 1 } else { -1 };
    let next =
      formula(&format!("cell_offset(0, {delta}).number() + 1"));
    let mut cells = vec![next; 17];
    cells[0] = formula("1");
    if reverse {
      cells.reverse()
    }
    let mut values = row_results(&cells);
    if reverse {
      values.reverse()
    }
    for (i, v) in values[..16].iter().enumerate() {
      assert_eq!(v["text"], (i + 1).to_string());
    }
    assert!(
      values[16]["message"].as_str().unwrap().contains("16")
    );
  }
}

#[test]
fn output_and_evaluation_work_are_bounded_for_the_whole_snapshot()
 {
  let plain = json!({"type":"table_cell","children":[{"type":"text","text":"a".repeat(524288)}]});
  let read = formula("cell_ref(self, 0, 0).text()");
  let values = row_results(&[
    plain,
    read.clone(),
    read.clone(),
    read,
    formula("1"),
  ]);
  assert_eq!(values[0]["text"].as_str().unwrap().len(), 524288);
  assert_eq!(values[1]["kind"], "text");
  assert!(
    values[2]["message"].as_str().unwrap().contains("1 MiB")
  );
  assert_eq!(values[3]["kind"], "error");
  let heavy = formula(&("1+".repeat(127) + "1"));
  let values = row_results(&vec![heavy; 202]);
  assert_eq!(values[0]["text"], "128");
  assert!(
    values.last().unwrap()["message"]
      .as_str()
      .unwrap()
      .contains("処理上限")
  );
}

#[test]
fn output_limits_apply_to_projected_values_and_propagate_to_dependents()
 {
  let read = formula("cell_ref(self, 0, 0).text()");
  let plain = |size| json!({"type":"table_cell","children":[{"type":"text","text":"a".repeat(size)}]});
  // The serialized key and mark overhead is not part of a .text() result.
  let full = row_results(&[plain(1 << 20), read.clone()]);
  assert_eq!(full[0]["text"].as_str().unwrap().len(), 1 << 20);
  let mut cells = vec![plain(16384)];
  cells.extend(vec![read; 63]);
  // The rich projection does not fit, but the plain text alone still would.
  cells.push(formula("cell_ref(self, 0, 0).inner()"));
  cells.push(formula("cell_offset(0, -1).text()"));
  cells.push(formula("1 + 2"));
  let values = row_results(&cells);
  for v in &values[63..=64] {
    assert!(
      v["message"]
        .as_str()
        .is_some_and(|e| e.contains("1 MiB"))
    );
  }
  assert_eq!(values[65]["text"], "3");
  cells.swap(64, 65);
  cells[64] = formula("cell_offset(0, 1).text()");
  let values = row_results(&cells);
  assert_eq!(values[63]["kind"], "error");
  assert_eq!(values[64]["kind"], "error");
}

#[test]
fn vertical_merges_and_failed_dependencies_do_not_starve_unrelated_cells()
 {
  let mut rows = vec![json!({"type":"table_row","cols":[
    {"type":"table_cell","rowspan":500,"children":[{"type":"text","text":"未定"}]},
    formula("cell_ref(self,499,0).number()"),
    formula("cell_offset(0,-2).text()")
  ]})];
  for i in 1..500 {
    rows.push(json!({"type":"table_row","cols":[
      {"type":"dummy","count":1},
      formula(if i == 499 {"1 + 2"} else {"cell_ref(self,0,1).number()"}),
      formula("cell_offset(0,-2).text()")
    ]}));
  }
  // The other columns have their own staggered vertical merges. Looking
  // backwards through all rows containing any span would cost O(rows²).
  for (i, row) in rows.iter_mut().enumerate() {
    let cols = row["cols"].as_array_mut().unwrap();
    for start in 0..2 {
      cols.push(if i < start || (i == 499 && start == 1) {
        json!({"type":"table_cell","children":[]})
      } else if i % 2 == start {
        json!({"type":"table_cell","rowspan":2,"children":[]})
      } else {
        json!({"type":"dummy","count":1})
      });
    }
  }
  let cells = table_results(&rows, json!({}));
  assert_eq!(
    cells.iter().filter(|v| v["text"] == "未定").count(),
    500
  );
  assert_eq!(
    cells
      .iter()
      .filter(|v| v["message"] == "数値に変換できません")
      .count(),
    499
  );
  assert_eq!(
    cells.iter().filter(|v| v["text"] == "3").count(),
    1
  );
}

#[test]
fn named_lookups_share_one_header_index_for_each_snapshot() {
  // Re-scanning 400 headers once for every formula would exhaust the shared budget.
  let plain = |text: &str| json!({"type":"table_cell","children":[{"type":"text","text":text}]});
  let mut headers = vec![plain("年齢")];
  let mut values = vec![plain("24")];
  for i in 1..400 {
    headers.push(plain(&i.to_string()));
    values.push(formula(
      "cell_ref(self, 0, \"年齢\").number() + 1",
    ));
  }
  let cells = table_results(
    &[
      json!({"type":"table_row","cols":headers}),
      json!({"type":"table_row","cols":values}),
    ],
    json!({"header_position":"first_row"}),
  );
  assert_eq!(cells.len(), 399);
  assert!(cells.iter().all(|v| v["text"] == "25"));
}

#[test]
fn sparse_lookup_uses_merged_owners_for_both_rows_and_columns()
{
  let results = table_results(
    &[
      json!({"type":"table_row","cols":[
        {"type":"table_cell","colspan":1000,"children":[{"type":"text","text":"大"}]},
        {"type":"dummy","count":999},{"type":"table_cell","children":[]}
      ]}),
      json!({"type":"table_row","cols":[
        {"type":"function_cell","colspan":1000,"rowspan":2,"formula":{"language_version":1,"source":"column_index()+42"}},
        {"type":"dummy","count":999},formula("cell_ref(self,0,\"大\").number()")
      ]}),
      json!({"type":"table_row","cols":[
        {"type":"dummy","count":1000},formula("cell_offset(0,-1).number() + row_index()")
      ]}),
    ],
    json!({"header_position":"first_row"}),
  );
  assert!(results.iter().any(|v| v["text"] == "42"));
  assert!(results.iter().any(|v| v["text"] == "43"));
  assert!(results.iter().any(|v| {
    v["message"]
      .as_str()
      .is_some_and(|s| s.contains("複数"))
  }));
}

#[test]
fn every_covered_column_finds_the_correct_vertical_owner() {
  // The same column ranges have distinct owners in successive bands.
  // Exercise both aligned and unaligned spans up to the SSDF limit.
  let mut rows = Vec::new();
  let mut expected = Vec::new();
  for band in 0..2 {
    let mut cells = Vec::new();
    let mut refs = Vec::new();
    for width in [1, 2, 9, 32, 63, 128, 1000] {
      let label = format!("{band}/{width}");
      cells.push(
        json!({"type":"table_cell","rowspan":2,"colspan":width,
        "children":[{"type":"text","text":label}]}),
      );
      if width > 1 {
        cells.push(json!({"type":"dummy","count":width - 1}));
      }
      for _ in 0..width {
        refs.push(formula("cell_offset(-1,0).text()"));
        expected.push(label.clone());
      }
    }
    rows.push(json!({"type":"table_row","cols":cells}));
    rows.push(json!({"type":"table_row","cols":[{"type":"dummy","count":refs.len()}]}));
    rows.push(json!({"type":"table_row","cols":refs}));
  }
  let values = table_results(&rows, json!({}));
  assert_eq!(values.len(), expected.len());
  for (i, (v, text)) in values.iter().zip(expected).enumerate()
  {
    assert_eq!(v["text"], text, "cell {i}: {v}");
  }
}
