use serde_json::{Value, json};
use sousarc_ssdf::{Document, from_mock};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

const STATS: [&str; 6] =
  ["sum", "average", "min", "max", "count", "counta"];

fn formula(source: &str) -> Value {
  json!({"type":"function_cell","formula":{"language_version":2,"source":source}})
}

fn text(s: &str) -> Value {
  json!({"type":"table_cell","children":[{"type":"text","text":s}]})
}

fn span(s: &str, height: usize, width: usize) -> Value {
  let mut cell = text(s);
  cell["rowspan"] = json!(height);
  cell["colspan"] = json!(width);
  cell
}

fn dummy(count: usize) -> Value {
  json!({"type":"dummy","count":count})
}

// Return function outputs in row order, including any dependencies.
fn evaluate(rows: Vec<Vec<Value>>) -> Vec<Value> {
  let rows: Vec<_> = rows
    .into_iter()
    .map(|cols| json!({"type":"table_row","cols":cols}))
    .collect();
  let source = json!({"schema_version":12,"doc-root":{
    "type":"section","heading":{"level":1,"title":"集計"},
    "children":[{"type":"table","header":{"metadata":{},"settings":{}},
    "body":{"rows":rows}}]
  }});
  let doc = from_mock(
    "01900123-4567-7000-8000-000000000001",
    &serde_json::to_vec(&source).unwrap(),
  )
  .unwrap();
  let keyed = serde_json::to_value(&doc).unwrap();
  let mut results =
    serde_json::to_value(doc.evaluate_functions()).unwrap();
  keyed["doc-root"]["children"][0]["body"]["rows"]
    .as_array()
    .unwrap()
    .iter()
    .flat_map(|row| row["cols"].as_array().unwrap())
    .filter(|cell| cell["type"] == "function_cell")
    .map(|cell| results[cell["key"].as_str().unwrap()].take())
    .collect()
}

fn numbers(values: &[Value], expected: &[&str]) {
  assert_eq!(values.len(), expected.len());
  for (value, n) in values.iter().zip(expected) {
    assert_eq!(value, &json!({"kind":"number","text":n}));
  }
}

#[test]
fn unlabeled_images_count_as_filled_but_never_numeric() {
  let image = json!({"type":"inline_image",
    "image_key":"01900123-4567-7000-8000-000000000020",
    "viewer_enabled":true,"alt":"","element_description":""});
  let mut cells = vec![
    text(" +2.5 "),
    formula("-3"),
    formula("\"0.5\""),
    text("24円"),
    text("1e3"),
    text("  "),
    formula("\"\""),
    json!({"type":"table_cell","children":[]}),
    json!({"type":"table_cell","children":[image]}),
    json!({"type":"table_cell","children":[{"type":"text","text":"42"},image]}),
    formula("cell_ref(self,0,8).inner()"),
  ];
  cells.extend(STATS.map(|name| {
    formula(&format!("{name}(range(self,0,0,0,10))"))
  }));
  let result = evaluate(vec![cells]);
  numbers(&result[4..], &["0", "0", "-3", "2.5", "3", "9"]);
}

#[test]
fn sums_follow_row_order_even_when_rounding_matters() {
  // Adding 1 before cancellation would lose it to rounding.
  let results = evaluate(vec![
    vec![
      text("10000000000000000"),
      text("-10000000000000000"),
      formula("sum(column(self,column_index()-2))"),
    ],
    vec![
      text("1"),
      text("0"),
      formula("sum(range(self,0,0,1,1))"),
    ],
  ]);
  numbers(&results, &["10000000000000000", "1"]);
}

#[test]
fn overflow_is_local_to_sum_and_average() {
  let largest = f64::MAX.to_string();
  let mut cells = vec![
    text(&largest),
    text(&largest),
    text("-0"),
    text(&"9".repeat(310)),
  ];
  cells.extend(STATS.map(|name| {
    formula(&format!("{name}(range(self,0,0,0,3))"))
  }));
  let result = evaluate(vec![cells]);
  for v in &result[..2] {
    assert_eq!(
      v["message"],
      "計算結果が有限の数値ではありません"
    );
  }
  numbers(&result[2..], &["0", &largest, "3", "4"]);
}

#[test]
fn header_only_column_has_no_data_or_numeric_extrema() {
  let mut input: Value = serde_json::from_str(include_str!(
    "fixtures/table-functions.json"
  ))
  .unwrap();
  let tables = &mut input["doc-root"]["children"];
  tables[0]["body"]["rows"]
    .as_array_mut()
    .unwrap()
    .truncate(1);
  let rows = &mut tables[1]["body"]["rows"];
  rows.as_array_mut().unwrap().truncate(2);
  for (i, name) in STATS.iter().enumerate() {
    rows[i / 3]["cols"][i % 3]["formula"] = json!({"language_version":2,
      "source":format!(r#"{name}(column(table("people0000A"),"年齢"))"#)});
  }
  let doc: Document = serde_json::from_value(input).unwrap();
  let results =
    serde_json::to_value(doc.evaluate_functions()).unwrap();
  for key in ["lookupRow0A", "emptyText0A", "legacyRef0A"] {
    assert_eq!(results[key]["text"], "0");
  }
  for key in ["lookupCol0A", "lookupOne0A", "alternate0A"] {
    assert_eq!(
      results[key]["message"],
      "集計できる数値がありません"
    );
  }
}

#[test]
fn intersects_owners_from_above_and_left_once_in_row_order() {
  // The first owner begins outside both axes. The next spans
  // three rows. A new horizontal merge crosses the left edge.
  let results = evaluate(vec![
    vec![
      span("7", 2, 3),
      dummy(2),
      span("1", 3, 1),
      text("99"),
    ],
    vec![dummy(4), text("99")],
    vec![span("8", 1, 3), dummy(3), text("99")],
    vec![text("99"), span("2", 1, 3), dummy(2), text("99")],
    vec![
      formula("sum(range(self,1,1,row_index()-1,3))"),
      formula("count(range(self,1,column_index(),3,3))"),
      formula("sum(row(self,2))"),
      formula(
        "sum(range(self,0,column_index(),row_index()-1,column_index()))",
      ),
      formula(
        "sum(range(self,row_index(),0,row_index(),column_index()-1))",
      ),
    ],
  ]);
  numbers(&results, &["18", "4", "108", "3", "133"]);
}

#[test]
fn giant_merged_rectangles_fit_the_budget() {
  let mut rows = vec![vec![
    span("5", 65, 1000),
    dummy(999),
    span("6", 65, 1000),
    dummy(999),
  ]];
  rows.extend(vec![vec![dummy(2000)]; 64]);
  rows.push(vec![
    formula("sum(range(self,0,0,64,1999))"),
    formula("counta(range(self,1,998,63,1001))"),
    span("0", 1, 998),
    dummy(997),
    span("0", 1, 1000),
    dummy(999),
  ]);
  numbers(&evaluate(rows), &["11", "2"]);
}

#[test]
fn six_statistics_share_a_scan_across_420_calls() {
  // Even one scan per statistic would exceed the shared budget.
  let mut rows = vec![vec![text("2"); 420]; 20];
  rows.push(
    (0..420)
      .map(|i| {
        let stat = STATS[i % 6];
        formula(&format!("{stat}(range(self,0,0,19,419))"))
      })
      .collect(),
  );
  let results = evaluate(rows);
  assert_eq!(results.len(), 420);
  for group in results.chunks(6) {
    numbers(group, &["16800", "2", "2", "2", "8400", "8400"]);
  }
}

#[test]
fn cycles_and_cell_errors_are_never_skipped() {
  let results = evaluate(vec![vec![
    formula("sum(range(self,0,0,0,0))"),
    formula("count(range(self,0,2,0,2))"),
    formula("counta(range(self,0,2,0,2))"),
    formula("min(range(self,0,4,0,4))"),
    formula("max(range(self,0,3,0,3))"),
    formula("counta(range(self,0,6,0,7))"),
    formula("1/0"),
    formula("cell_ref(self,0,7).number()"),
    formula("sum(range(self,0,9,0,9))"),
    text("3"),
  ]]);
  for v in &results[..5] {
    assert_eq!(v["message"], "セル参照が循環しています");
  }
  assert_eq!(results[5]["message"], "0 で割れません");
  assert_eq!(results[8]["text"], "3");
}

#[test]
fn cached_depth_is_rechecked_and_failed_scans_are_retryable() {
  for warm in [false, true] {
    let mut cells = vec![formula(if warm {
      "sum(range(self,0,16,0,17))"
    } else {
      "0"
    })];
    cells
      .extend(vec![formula("cell_offset(0,1).number()"); 14]);
    cells.extend([
      formula("max(range(self,0,16,0,17))"),
      formula("cell_offset(0,1).number()"),
      formula("1"),
    ]);
    let results = evaluate(vec![cells]);
    assert_eq!(
      results[1]["message"],
      "セル参照は 16 段までです"
    );
    assert!(results[2..].iter().all(|v| v["text"] == "1"));
  }
}

#[test]
fn repeated_errors_do_not_exhaust_the_budget_for_unrelated_formulas()
 {
  let mut data = vec![text("1"); 399];
  data.push(formula("1/0"));
  let mut reports: Vec<_> = (0..399)
    .map(|i| formula(&format!("{}(row(self,0))", STATS[i % 6])))
    .collect();
  reports.push(formula("1+2"));
  let results = evaluate(vec![data, reports]);
  for v in &results[..400] {
    assert_eq!(v["message"], "0 で割れません");
  }
  assert_eq!(results[400]["text"], "3");
}

#[test]
fn oversized_text_and_repeated_decimal_parsing_are_bounded() {
  let result = evaluate(vec![vec![
    text(&"0".repeat((1 << 20) + 1)),
    formula("count(range(self,0,0,0,0))"),
  ]]);
  assert_eq!(
    result[0]["message"],
    "計算結果の容量が 1 MiB を超えています"
  );
  let mut cells = vec![text(&"0".repeat(1 << 20))];
  cells.extend(vec![text("1"); 8]);
  cells.extend((0..9).map(|i| {
    formula(&format!("count(range(self,0,0,0,{i}))"))
  }));
  let result = evaluate(vec![cells]);
  assert_eq!(result[0]["text"], "1");
  assert_eq!(
    result[8]["message"],
    "計算の処理上限を超えました"
  );
}

#[test]
fn cached_failure_keeps_the_failing_cells_depth() {
  for warm in [false, true] {
    let mut cells = vec![formula(if warm {
      "sum(range(self,0,15,0,15))"
    } else {
      "0"
    })];
    cells
      .extend(vec![formula("cell_offset(0,1).number()"); 13]);
    cells.extend([
      formula("count(range(self,0,15,0,15))"),
      formula("cell_offset(0,1).number()"),
      formula("cell_offset(0,1).number()"),
      formula("1/0"),
    ]);
    let results = evaluate(vec![cells]);
    assert_eq!(
      results[1]["message"],
      "セル参照は 16 段までです"
    );
    assert_eq!(results[2]["message"], "0 で割れません");
  }
}

#[test]
fn repeated_stack_errors_leave_budget_for_unrelated_cells() {
  let mut cycle = vec![text("1"); 399];
  cycle.push(formula("sum(row(self,0))"));
  let mut deep = vec![text("1"); 384];
  deep.extend(vec![formula("cell_offset(0,1).number()"); 15]);
  deep.push(formula("1"));

  for (data, message) in [
    (cycle, "セル参照が循環しています"),
    (deep, "セル参照は 16 段までです"),
  ] {
    let mut reports: Vec<_> = (0..399)
      .map(|i| {
        formula(&format!("{}(row(self,0))", STATS[i % 6]))
      })
      .collect();
    reports.push(formula("1+2"));
    let results = evaluate(vec![data, reports]);
    let reports = &results[results.len() - 400..];
    assert_eq!(reports[399]["text"], "3");
    for v in &reports[..399] {
      assert_eq!(v["message"], message);
    }
  }
}
