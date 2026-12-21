//! Release-only measurements and shared Node input. See doc/implement/table-functions.md.
use serde_json::{Value, json};
use sousarc_ssdf::{Document, encode, from_mock, pack};
use std::{hint::black_box, time::Instant};

const STATS: [&str; 6] =
  ["sum", "average", "min", "max", "count", "counta"];

fn median<T>(run: impl Fn() -> T) -> f64 {
  for _ in 0..20 {
    black_box(run());
  }
  let mut times = [0; 51].map(|_| {
    let now = Instant::now();
    drop(black_box(run()));
    now.elapsed()
  });
  times.sort_unstable();
  times[25].as_secs_f64() * 1e6
}

fn text(value: &str) -> Value {
  json!({"type":"table_cell","children":[{"type":"text","text":value}]})
}

fn formula(source: &str) -> Value {
  json!({"type":"function_cell","formula":{"language_version":2,"source":source}})
}

fn input(rows: Vec<Vec<Value>>) -> Document {
  let rows: Vec<_> = rows
    .into_iter()
    .map(|cols| json!({"type":"table_row","cols":cols}))
    .collect();
  let source = json!({"schema_version":12,"doc-root":{
    "type":"section","heading":{"level":1,"title":"計測"},
    "children":[{"type":"table","header":{"metadata":{},"settings":{}},"body":{"rows":rows}}]
  }});
  from_mock(
    "01900123-4567-7000-8000-000000000001",
    &serde_json::to_vec(&source).unwrap(),
  )
  .unwrap()
}

fn queries(
  n: usize,
  repeats: usize,
  prefix: &str,
  make: impl Fn(usize) -> String,
) -> Document {
  input(
    (0..n)
      .map(|i| {
        let mut row = vec![
          text(&format!("{prefix}{i:04}号")),
          text(&i.to_string()),
        ];
        if repeats == 0 && i != 0 {
          row.push(json!({"type":"table_cell","children":[]}));
        } else {
          for j in 0..repeats.max(1) {
            row.push(formula(&make(i * repeats + j)));
          }
        }
        row
      })
      .collect(),
  )
}

fn merged() -> Document {
  let mut rows = vec![vec![
    json!({"type":"table_cell","rowspan":256,"colspan":256,
      "children":[{"type":"text","text":"37"}]}),
    json!({"type":"dummy","count":255}),
    formula("sum(range(self,0,0,255,255))"),
  ]];
  for _ in 1..256 {
    rows.push(vec![
      json!({"type":"dummy","count":256}),
      formula("count(range(self,0,0,255,255))"),
    ]);
  }
  input(rows)
}

fn run(name: &str, doc: Document, limited: bool) {
  let bytes = encode(&doc).unwrap();
  let (fast, fast_cost) = doc.measure_functions(false);
  let (slow, slow_cost) = doc.measure_functions(true);
  let indexed = json!([fast, fast_cost]);
  let direct = json!([slow, slow_cost]);
  let values = indexed[0].as_object().unwrap();
  assert!(
    !values.is_empty()
      && values.values().all(|v| v["kind"] != "error"),
    "{name}"
  );
  let failures = direct[0]
    .as_object()
    .unwrap()
    .values()
    .filter(|v| v["message"] == "計算の処理上限を超えました")
    .count();
  if limited {
    assert!(failures > 0, "{name}");
    for (key, v) in direct[0].as_object().unwrap() {
      if v["kind"] != "error" {
        assert_eq!(v, &indexed[0][key]);
      }
    }
  } else {
    assert_eq!(direct[0], indexed[0], "{name}");
  }
  assert_eq!(encode(&doc).unwrap(), bytes);
  if std::env::args().any(|s| s == "--web") {
    println!(
      "{}",
      json!({"name": name, "body":doc, "indexed":indexed,"direct":direct, "limited":limited})
    );
    return;
  }
  let time = |direct| median(|| doc.measure_functions(direct));
  let scan = if limited {
    "-".into()
  } else {
    format!("{:.2}", time(true))
  };
  println!(
    "{name} {} {} {} {} {scan} {:.2} {} {}",
    values.len(),
    bytes.len(),
    pack(&doc).unwrap().len(),
    failures,
    time(false),
    direct[1],
    indexed[1]
  );
}

fn main() {
  if !std::env::args().any(|s| s == "--web") {
    println!(
      "case formulas msgpack zstd direct_limit_errors direct_us indexed_us direct_metrics indexed_metrics"
    );
  }
  let exact = |i: usize| {
    format!(r#"lookup_row(self,0,"項目{i:04}号",1).number()"#)
  };
  run("single", queries(400, 0, "項目", |_| exact(399)), false);
  run("first", queries(50, 8, "項目", |_| exact(0)), false);
  run("last", queries(50, 8, "項目", |_| exact(49)), false);
  let long = "長い共通の先頭部分".repeat(6);
  run(
    "prefix",
    queries(50, 8, &long, |i| {
      format!(
        r#"lookup_row(self,0,"{long}{:04}",1,"prefix").number()"#,
        49 - i % 50
      )
    }),
    false,
  );
  run(
    "missing",
    queries(50, 8, "項目", |i| {
      format!(
        r#"if_missing(lookup_row(self,0,"該当なし{i}",1).number(),0)"#
      )
    }),
    false,
  );
  run(
    "aggregate",
    queries(50, 8, "項目", |i| {
      format!("{}(column(self,1))", STATS[i % 6])
    }),
    false,
  );
  run(
    "distinct",
    queries(240, 1, "項目", |i| exact(239 - i)),
    false,
  );
  run(
    "large",
    queries(400, 1, "項目", |i| exact(399 - i)),
    true,
  );
  run("merged", merged(), true);
}
