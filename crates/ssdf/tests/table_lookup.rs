use serde_json::{Value, json};

const DUPLICATE: &str = "検索に一致する位置が複数あります";
const MISSING: &str = "検索に一致するセルがありません";
const CYCLE: &str = "セル参照が循環しています";
const DEPTH: &str = "セル参照は 16 段までです";

fn text(s: &str) -> Value {
  json!({"type":"table_cell","children":[{"type":"text","text":s}]})
}

fn formula(source: &str) -> Value {
  json!({"type":"function_cell","formula":{"language_version":2,"source":source}})
}

// Return function results in evaluation order, without depending on keys.
fn evaluate(rows: Vec<Vec<Value>>) -> Vec<Value> {
  let rows: Vec<_> = rows
    .into_iter()
    .map(|cols| json!({"type":"table_row","cols":cols}))
    .collect();
  let source = json!({"schema_version":12, "doc-root":{
    "type":"section","heading":{"title":"検索","level":1},
    "children":[{"type":"table","header":{"metadata":{},"settings":{}},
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

#[test]
fn hundreds_of_exact_and_prefix_queries_share_one_scan() {
  let rows = (0..450).map(|i| {
    let k = 449 - i;
    vec![
      text(&format!("項目{i:03}号")),
      text(&i.to_string()),
      formula(&format!(r#"lookup_row(self,0,"項目{k:03}号",1).number()"#)),
      formula(&format!(r#"lookup_row(self,0,"項目{k:03}",1,"prefix","unique").text()"#)),
    ]
  }).collect();
  let values = evaluate(rows);
  assert_eq!(values.len(), 900);
  for (i, value) in values.iter().enumerate() {
    assert_eq!(
      value["text"],
      (449 - i / 2).to_string(),
      "{value}"
    );
  }
}

#[test]
fn splitting_edges_keeps_hits_and_distinct_terminals() {
  // The two emoji share three bytes. Some terms end inside an edge
  // or at a branch which was not originally a terminal.
  let keys = [
    "😀東京駅",
    "😀東京駅",
    "😁東京",
    "😀東京",
    "😀",
    "",
    " A",
    "a",
  ];
  let results = evaluate(vec![
    keys.iter().map(|s| text(s)).collect(),
    (0..keys.len()).map(|i| text(&i.to_string())).collect(),
    vec![
      formula(r#"lookup_column(self,0,"absent",1).text()"#),
      formula(
        r#"lookup_column(self,0,"😀東",1,"prefix").text()"#,
      ),
      formula(r#"lookup_column(self,0,"😀東",1).text()"#),
      formula(
        r#"lookup_column(self,0,"😀東京",1,"exact","unique").text()"#,
      ),
      formula(
        r#"lookup_column(self,0,"😀東京",1,"prefix","unique").text()"#,
      ),
      formula(
        r#"lookup_column(self,0,"😀東京駅",1,"exact","unique").text()"#,
      ),
      formula(
        r#"lookup_column(self,0,"😁",1,"prefix","unique").text()"#,
      ),
      formula(r#"lookup_column(self,0,"😀",1).text()"#),
    ],
    vec![
      formula(r#"lookup_column(self,0,"",1,"prefix").text()"#),
      formula(
        r#"lookup_column(self,0,"",1,"exact","unique").text()"#,
      ),
      formula(
        r#"lookup_column(self,0,"",1,"prefix","unique").text()"#,
      ),
      formula(
        r#"if_missing(lookup_column(self,0,"A",1).text(),"none")"#,
      ),
      formula(r#"lookup_column(self,0," A",1).text()"#),
      formula(r#"lookup_column(self,0,"a",1).text()"#),
      formula(r#"lookup_column(self,0,"😀東京駅",0).number()"#),
      formula(r#"lookup_column(self,1,"3",0).text()"#),
    ],
  ]);
  for (value, expected) in results.iter().zip([
    MISSING,
    "0",
    MISSING,
    "3",
    DUPLICATE,
    DUPLICATE,
    "2",
    "4",
    "0",
    "5",
    DUPLICATE,
    "none",
    "6",
    "7",
    "数値に変換できません",
    "😀東京",
  ]) {
    assert_eq!(
      value.get("message").unwrap_or(&value["text"]),
      expected,
      "{value}"
    );
  }
}

#[test]
fn scans_stop_before_errors_and_resume_at_the_frontier() {
  let results = evaluate(vec![
    vec![
      formula(r#"lookup_column(self,1,"ab",1).text()"#),
      formula(
        r#"lookup_column(self,1,"a",1,"prefix","unique").text()"#,
      ),
      formula(
        r#"if_missing(lookup_column(self,1,"ab",1,"exact","unique").text(),"none")"#,
      ),
      formula(r#"lookup_column(self,1,"ac",1).text()"#),
      formula(r#"lookup_column(self,1,"later",1).text()"#),
    ],
    vec![
      text("ab"),
      text("ac"),
      formula("1/0"),
      text("ab"),
      text("later"),
    ],
  ]);
  assert_eq!(results[0]["text"], "ab");
  assert_eq!(results[1]["message"], DUPLICATE);
  assert_eq!(results[2]["message"], "0 で割れません");
  assert_eq!(results[3]["text"], "ac");
  assert_eq!(results[4]["message"], "0 で割れません");
}

#[test]
fn nested_search_can_only_reuse_confirmed_hits() {
  let results = evaluate(vec![
    vec![
      formula(r#"lookup_column(self,1,"B",2).text()"#),
      formula(
        r#"lookup_column(self,1,"B",2,"exact","unique").text()"#,
      ),
      formula(r#"lookup_column(self,1,"B",1).text()"#),
      formula(r#"lookup_column(self,1,"C",2).text()"#),
    ],
    vec![
      text("A"),
      formula(r#"lookup_column(self,1,"A",2).text()"#),
      formula("cell_ref(self,2,2).text()"),
      text("C"),
    ],
    vec![
      text("B"),
      text("result"),
      formula(r#"lookup_column(self,1,"C",2).text()"#),
      text("unreachable"),
    ],
  ]);
  assert_eq!(results[0]["text"], "result");
  assert_eq!(results[2]["text"], "B");
  assert_eq!(results[4]["text"], "B");
  for i in [1, 3, 5, 6] {
    assert_eq!(results[i]["message"], CYCLE);
  }
  let direct = evaluate(vec![vec![formula(
    r#"lookup_row(self,0,"x",0).text()"#,
  )]]);
  assert_eq!(direct[0]["message"], CYCLE);
}

#[test]
fn large_merges_skip_owners_but_keep_logical_coordinates() {
  let mut rows = vec![vec![
    json!({"type":"table_cell","colspan":256,"rowspan":256,"children":[{"type":"text","text":"key"}]}),
    json!({"type":"dummy","count":255}),
    text("first"),
  ]];
  // A maximum-area merge. Reading all 256 positions per column would
  // exhaust the step budget even with the owner's text already cached.
  for _ in 1..256 {
    rows.push(vec![
      json!({"type":"dummy","count":256}),
      formula(r#"if_missing(lookup_row(self,row_index()-1,"absent",256).text(),"none")"#),
    ]);
  }
  rows.push(vec![
    json!({"type":"table_cell","colspan":255,"children":[{"type":"text","text":"left"}]}),
    json!({"type":"dummy","count":254}),
    formula(r#"lookup_row(self,1,"key",256).text()"#),
    formula(r#"lookup_row(self,1,"key",256,"exact","unique").text()"#),
  ]);
  rows.push(vec![
    json!({"type":"table_cell","colspan":255,"children":[]}),
    json!({"type":"dummy","count":254}),
    formula(r#"lookup_column(self,255,"k",256,"prefix","unique").text()"#),
    formula(r#"lookup_column(self,255,"key",256).text()"#),
  ]);
  let values = evaluate(rows);
  assert!(values[..255].iter().all(|v| v["text"] == "none"));
  assert_eq!(values[255]["text"], "first");
  assert_eq!(values[256]["message"], DUPLICATE);
  assert_eq!(values[257]["message"], DUPLICATE);
  assert_eq!(values[258]["text"], "left");
}

#[test]
fn cached_depth_is_checked_at_first_second_or_end_as_needed() {
  let queries = vec![
    formula(r#"lookup_column(self,0,"x",0).text()"#),
    formula(
      r#"lookup_column(self,0,"x",0,"exact","unique").text()"#,
    ),
    formula(
      r#"lookup_column(self,0,"only",0,"exact","unique").text()"#,
    ),
    formula(r#"lookup_column(self,0,"late",0).text()"#),
    formula(
      r#"lookup_column(self,0,"only",0,"prefix","unique").text()"#,
    ),
    formula(
      r#"if_missing(lookup_column(self,0,"absent",0).text(),"none")"#,
    ),
  ];
  let mut rows = vec![
    vec![
      text("x"),
      text("x"),
      text("only"),
      formula("1"),
      text("late"),
      text("only2"),
    ],
    vec![
      queries[5].clone(),
      text("-"),
      text("-"),
      text("-"),
      text("-"),
      text("-"),
    ],
  ];
  // Warm the entire line, then request each answer at stack depth 16.
  rows.extend(vec![
    vec![formula("cell_offset(1,0).text()"); 6];
    15
  ]);
  rows.push(queries);
  let v = evaluate(rows);
  assert_eq!(v[1]["text"], "none");
  assert_eq!(v[2]["text"], "x");
  assert_eq!(v[3]["message"], DUPLICATE);
  for value in &v[4..8] {
    assert_eq!(value["message"], DEPTH, "{value}");
  }
  // A caller one level shallower can consume the entire line.
  assert_eq!(v[10]["text"], "only");
  assert_eq!(v[11]["text"], "late");
  assert_eq!(v[12]["message"], DUPLICATE);
  assert_eq!(v[13]["text"], "none");
}

#[test]
fn inline_from_a_text_result_pays_for_escaped_bytes_and_the_wrapper()
 {
  let values = evaluate(vec![vec![
    text("A"),
    text(&"\"".repeat(524287)),
    formula("cell_ref(self,0,1).text()"),
    formula(r#"lookup_row(self,0,"A",2).inner()"#),
    formula("counta(range(self,0,3,0,3))"),
    formula("2 + 1"),
  ]]);
  assert_eq!(values[0]["kind"], "text");
  for v in &values[1..3] {
    assert_eq!(
      v["message"],
      "計算結果の容量が 1 MiB を超えています"
    );
  }
  assert_eq!(values[3]["text"], "3");
}

#[test]
fn large_terms_pay_for_cached_reads_and_obey_size_limits() {
  let query = formula(
    "lookup_column(self,0,cell_ref(self,0,0).text(),1).text()",
  );
  let mut rows =
    vec![vec![text(&"a".repeat(1 << 20))], vec![text("ok")]];
  rows.extend(vec![vec![query]; 10]);
  let values = evaluate(rows);
  assert_eq!(values[0]["text"], "ok");
  assert_eq!(values[1]["text"], "ok");
  assert_eq!(
    values.last().unwrap()["message"],
    "計算の処理上限を超えました"
  );

  let values = evaluate(vec![
    vec![text(&"a".repeat((1 << 20) + 1))],
    vec![formula(
      r#"if_missing(lookup_column(self,0,"a",0).text(),"none")"#,
    )],
  ]);
  assert_eq!(
    values[0]["message"],
    "計算結果の容量が 1 MiB を超えています"
  );
}

#[test]
fn nested_prefixes_can_be_split_and_followed_iteratively() {
  // Every shorter key splits the previous edge. The final lookup must
  // traverse the entire chain to reach the original exact terminal.
  let mut rows: Vec<_> = (1..=1024)
    .rev()
    .map(|n| vec![text(&"a".repeat(n)), text("ok")])
    .collect();
  rows[1][1] =
    formula(r#"lookup_row(self,0,"missing",1).text()"#);
  rows[2][1] = formula(
    "lookup_row(self,0,cell_ref(self,0,0).text(),1).text()",
  );
  let values = evaluate(rows);
  assert_eq!(values[0]["message"], MISSING);
  assert_eq!(values[1]["text"], "ok");
}

#[test]
fn failed_search_retains_dependency_depth_when_reused() {
  for warm in [false, true] {
    let mut cells = vec![formula(if warm {
      r#"lookup_column(self,1,"absent",1).text()"#
    } else {
      "0"
    })];
    cells.extend(vec![formula("cell_offset(0,1).text()"); 15]);
    cells.push(formula(
      r#"lookup_column(self,1,"absent",1).text()"#,
    ));
    let mut data = vec![text("x"); 16];
    data.push(formula("1/0"));
    let results = evaluate(vec![cells, data]);
    assert_eq!(results[1]["message"], DEPTH, "warm={warm}");
    assert_eq!(results[2]["message"], "0 で割れません");
  }
}

#[test]
fn a_cached_cycle_counts_both_cells_from_either_entry() {
  for entry in [0, 1] {
    let mut cells = vec![
      formula("cell_ref(self,0,1).text()"),
      formula(r#"lookup_column(self,0,"x",0).text()"#),
    ];
    cells.extend(vec![formula("cell_offset(0,1).text()"); 14]);
    cells.push(formula(&format!(
      "cell_ref(self,0,{entry}).text()"
    )));
    let results = evaluate(vec![cells]);
    assert_eq!(results[2]["message"], DEPTH);
    assert_eq!(results[3]["message"], CYCLE);
  }
}
