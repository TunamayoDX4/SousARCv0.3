//! Compare full typed outputs and diagnostics with direct coordinate scans.
use super::*;
use serde_json::{Value as Json, json};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

fn cell(value: &str, height: usize, width: usize) -> Json {
  let children = if value.is_empty() {
    json!([])
  } else {
    json!([{"type":"text","text":value}])
  };
  json!({"type":"table_cell","children":children,"rowspan":height,"colspan":width})
}

fn dummy(n: usize) -> Json {
  json!({"type":"dummy", "count":n})
}

fn inputs() -> [Vec<Json>; 4] {
  [
    vec![
      cell("31", 2, 2),
      dummy(1),
      cell("😀京", 1, 1),
      cell("5", 3, 2),
      dummy(1),
    ],
    vec![dummy(2), cell("-0.5", 1, 1), dummy(2)],
    vec![cell("2", 1, 3), dummy(4)],
    vec![
      cell("😀", 1, 1),
      cell("", 1, 1),
      cell("😁", 1, 1),
      cell("54", 1, 1),
      cell("😀京都", 1, 1),
    ],
  ]
}

fn compare(queries: &[String]) -> Json {
  let rows = inputs()
    .map(|cols| json!({"type":"table_row","cols":cols}));
  let formulas: Vec<Json> = queries.iter().map(|source|
    json!({"type":"function_cell", "formula":{"language_version":2, "source":source}})
  ).collect();
  let value = json!({"schema_version":12,"doc-root":{
    "type":"section","heading":{"title":"対照","level":1},
    "children":[
      {"type":"table","header":{"metadata":{},"settings":{}},"body":{"rows":rows}},
      {"type":"table","header":{"metadata":{},"settings":{}},"body":{"rows":[{"type":"table_row","cols": formulas}]}}
    ]
  }});
  let doc = Document::from_mock_json(
    [3; 16],
    &serde_json::to_vec(&value).unwrap(),
  )
  .unwrap();
  let mut keyed = serde_json::to_value(doc).unwrap();
  keyed["doc-root"]["children"][0]["header"]["metadata"]["key"] =
    json!("people0000A");
  let doc: Document = serde_json::from_value(keyed).unwrap();
  let evaluate = |direct| {
    let (results, stats) = doc.measure_functions(direct);
    let results = serde_json::to_value(results).unwrap();
    let stats = serde_json::to_value(stats).unwrap();
    assert_eq!(
      results.as_object().unwrap().len(),
      queries.len()
    );
    assert!(
      stats["steps"].as_u64().unwrap() < MAX_STEPS as u64
    );
    (results, stats)
  };
  let (indexed, stats) = evaluate(false);
  let (scanned, reference) = evaluate(true);
  assert_eq!(indexed, scanned);
  assert_eq!(stats["output_bytes"], reference["output_bytes"]);
  assert!(
    !indexed.to_string().contains("参照先の表がありません")
  );
  assert!(
    stats["steps"].as_u64() < reference["steps"].as_u64()
  );
  stats
}

#[test]
fn all_rectangles_in_a_sparse_table_agree_for_every_stat() {
  let mut queries = Vec::new();
  for top in 0..4 {
    for bottom in top..4 {
      for left in 0..5 {
        for right in left..5 {
          for op in
            ["sum", "average", "min", "max", "count", "counta"]
          {
            queries.push(format!(
              r#"{op}(range(table("people0000A"),{top},{left},{bottom},{right}))"#
            ));
          }
        }
      }
    }
  }
  assert_eq!(queries.len(), 900);
  for batch in queries.chunks(180) {
    let stats = compare(batch);
    assert_eq!(stats["aggregate_hits"], 150);
  }
}

#[test]
fn each_search_line_agrees_before_and_after_finishing_the_index()
 {
  for (axis, length) in [("row", 5), ("column", 4)] {
    for pos in 0..length {
      let mut queries = Vec::new();
      for term in [
        "3",
        "31",
        "5",
        "54",
        "😀京",
        "😀",
        "",
        "2",
        "😁",
        "😀京都",
        "unknown",
        "-0.5",
      ] {
        for method in ["exact", "prefix"] {
          for duplicate in ["first", "unique"] {
            for result in 0..length {
              queries.push(format!(
                r#"if_missing(lookup_{axis}(table("people0000A"),{pos},"{term}",{result},"{method}","{duplicate}").text(),"なし")"#
              ));
            }
          }
        }
      }
      for _ in 0..2 {
        let stats = compare(&queries);
        assert_eq!(
          stats["candidates"],
          if axis == "row" {
            [3, 3, 4, 2, 2][pos]
          } else {
            [3, 3, 2, 5][pos]
          }
        );
        assert!(
          stats["lookup_hits"].as_u64().unwrap()
            >= (queries.len() - 5) as u64
        );
        queries.reverse();
      }
    }
  }
}

#[test]
fn reentering_an_aggregate_checks_the_prefix_before_the_cycle()
{
  let mut sources = vec![
    "sum(range(self,0,1,0,2))",
    "cell_ref(self,0,3).number()",
    "max(range(self,0,1,0,2))",
  ];
  // The first owner needs 15 frames. The next can only re-read
  // that prefix when it is the root of the evaluation.
  sources.extend(["cell_offset(0,1).number()"; 13]);
  sources.push("1");
  let cells: Vec<_> = sources.iter().map(|source|
    json!({"type":"function_cell","formula":{"language_version":2,"source":source}})
  ).collect();
  let value = json!({"schema_version":12,"doc-root":{
    "type":"section","heading":{"title":"対照","level":1},
    "children":[{"type":"table","header":{"metadata":{},"settings":{}},
    "body":{"rows":[{"type":"table_row","cols":cells}]}}]
  }});
  let doc = Document::from_mock_json(
    [3; 16],
    &serde_json::to_vec(&value).unwrap(),
  )
  .unwrap();
  let keyed = serde_json::to_value(&doc).unwrap();
  let cols = &keyed["doc-root"]["children"][0]["body"]["rows"]
    [0]["cols"];
  for direct in [true, false] {
    let result =
      serde_json::to_value(doc.measure_functions(direct).0)
        .unwrap();
    assert_eq!(
      result[cols[0]["key"].as_str().unwrap()]["message"],
      DEPTH
    );
    assert_eq!(
      result[cols[2]["key"].as_str().unwrap()]["message"],
      CYCLE
    );
  }
}
