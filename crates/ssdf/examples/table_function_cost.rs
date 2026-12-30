//! Release-only measurements and shared Node input. See doc/implement/table-function-cost.md.
mod support;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sousarc_ssdf::{Document, encode, from_mock, pack};
use std::{
  fmt,
  hint::black_box,
  io::{self, Write},
  process::ExitCode,
  time::Instant,
};
use support::{Failure, Mode};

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

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Case {
  Single,
  First,
  Last,
  Prefix,
  Missing,
  Aggregate,
  Distinct,
  Large,
  Merged,
}

impl Case {
  fn label(self) -> &'static str {
    match self {
      Self::Single => "single",
      Self::First => "first",
      Self::Last => "last",
      Self::Prefix => "prefix",
      Self::Missing => "missing",
      Self::Aggregate => "aggregate",
      Self::Distinct => "distinct",
      Self::Large => "large",
      Self::Merged => "merged",
    }
  }
}

// measure_functions returns an opaque Serialize. Accept only these counters.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Counters {
  aggregate_cells: usize,
  aggregate_hits: usize,
  candidates: usize,
  lookup_hits: usize,
  output_bytes: usize,
  steps: usize,
}

impl fmt::Display for Counters {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(
      f,
      "{{\"aggregate_cells\":{},\"aggregate_hits\":{},\"candidates\":{},\
       \"lookup_hits\":{},\"output_bytes\":{},\"steps\":{}}}",
      self.aggregate_cells,
      self.aggregate_hits,
      self.candidates,
      self.lookup_hits,
      self.output_bytes,
      self.steps
    )
  }
}

enum TableMetric {
  Header,
  Sample {
    case: Case,
    formulas: usize,
    msgpack: usize,
    zstd: usize,
    failures: usize,
    direct_us: Option<f64>,
    indexed_us: f64,
    direct: Counters,
    indexed: Counters,
  },
}

impl fmt::Display for TableMetric {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let Self::Sample {
      case,
      formulas,
      msgpack,
      zstd,
      failures,
      direct_us,
      indexed_us,
      direct,
      indexed,
    } = self
    else {
      return f.write_str(
        "case formulas msgpack zstd direct_limit_errors direct_us indexed_us direct_metrics indexed_metrics",
      );
    };
    write!(
      f,
      "{} {formulas} {msgpack} {zstd} {failures} ",
      case.label()
    )?;
    if let Some(us) = direct_us {
      write!(f, "{us:.2}")?;
    } else {
      f.write_str("-")?;
    }
    write!(f, " {indexed_us:.2} {direct} {indexed}")
  }
}

#[expect(
  clippy::disallowed_methods,
  reason = "Only fixed cases, counters and timings reach benchmark stdout"
)]
fn write_metric(metric: TableMetric) -> Result<(), Failure> {
  writeln!(io::stdout().lock(), "{metric}")
    .map_err(|_| Failure::Output)
}

// This functional payload is consumed by web/tests/table-function-cost.ts.
#[derive(Serialize)]
struct TableFixture {
  body: Value,
  direct: Value,
  indexed: Value,
  limited: bool,
  name: Case,
}

#[expect(
  clippy::disallowed_methods,
  reason = "The --web pipe carries only generated table cases"
)]
fn write_fixture(fixture: TableFixture) -> Result<(), Failure> {
  let mut bytes = serde_json::to_vec(&fixture)
    .map_err(|_| Failure::Output)?;
  bytes.push(b'\n');
  io::stdout()
    .lock()
    .write_all(&bytes)
    .map_err(|_| Failure::Output)
}

fn run(
  case: Case,
  doc: Document,
  mode: Mode,
) -> Result<(), Failure> {
  let limited = matches!(case, Case::Large | Case::Merged);
  let bytes = encode(&doc).unwrap();
  let mut indexed = json!(doc.measure_functions(false));
  let mut direct = json!(doc.measure_functions(true));
  let values = indexed[0].as_object().unwrap();
  assert!(
    !values.is_empty()
      && values.values().all(|v| v["kind"] != "error"),
    "indexed calculation failed"
  );
  let failures = direct[0]
    .as_object()
    .unwrap()
    .values()
    .filter(|v| v["message"] == "計算の処理上限を超えました")
    .count();
  if limited {
    assert!(failures > 0);
    for (key, v) in direct[0].as_object().unwrap() {
      if v["kind"] != "error" {
        assert!(v == &indexed[0][key]);
      }
    }
  } else {
    assert!(direct[0] == indexed[0]);
  }
  assert!(encode(&doc).unwrap() == bytes);
  if matches!(mode, Mode::Web) {
    return write_fixture(TableFixture {
      // Keep the original JSON object key order on the Node pipe.
      body: json!(doc),
      direct,
      indexed,
      limited,
      name: case,
    });
  }
  let time = |direct| median(|| doc.measure_functions(direct));
  write_metric(TableMetric::Sample {
    case,
    formulas: values.len(),
    msgpack: bytes.len(),
    zstd: pack(&doc).unwrap().len(),
    failures,
    direct_us: (!limited).then(|| time(true)),
    indexed_us: time(false),
    direct: serde_json::from_value(direct[1].take())
      .map_err(|_| Failure::Output)?,
    indexed: serde_json::from_value(indexed[1].take())
      .map_err(|_| Failure::Output)?,
  })
}

fn benchmark(mode: Mode) -> Result<(), Failure> {
  if matches!(mode, Mode::Measure) {
    write_metric(TableMetric::Header)?;
  }
  let exact = |i: usize| {
    format!(r#"lookup_row(self,0,"項目{i:04}号",1).number()"#)
  };
  run(
    Case::Single,
    queries(400, 0, "項目", |_| exact(399)),
    mode,
  )?;
  run(Case::First, queries(50, 8, "項目", |_| exact(0)), mode)?;
  run(Case::Last, queries(50, 8, "項目", |_| exact(49)), mode)?;
  let long = "長い共通の先頭部分".repeat(6);
  run(
    Case::Prefix,
    queries(50, 8, &long, |i| {
      format!(
        r#"lookup_row(self,0,"{long}{:04}",1,"prefix").number()"#,
        49 - i % 50
      )
    }),
    mode,
  )?;
  run(
    Case::Missing,
    queries(50, 8, "項目", |i| {
      format!(
        r#"if_missing(lookup_row(self,0,"該当なし{i}",1).number(),0)"#
      )
    }),
    mode,
  )?;
  run(
    Case::Aggregate,
    queries(50, 8, "項目", |i| {
      format!("{}(column(self,1))", STATS[i % 6])
    }),
    mode,
  )?;
  run(
    Case::Distinct,
    queries(240, 1, "項目", |i| exact(239 - i)),
    mode,
  )?;
  run(
    Case::Large,
    queries(400, 1, "項目", |i| exact(399 - i)),
    mode,
  )?;
  run(Case::Merged, merged(), mode)
}

fn main() -> ExitCode {
  support::execute(benchmark)
}

#[test]
fn counters_reject_extra_fields_and_text() {
  let mut metrics = json!({
    "aggregate_cells": 1, "aggregate_hits": 2, "candidates": 3,
    "lookup_hits": 4, "output_bytes": 5, "steps": 6
  });
  let counters =
    serde_json::from_value::<Counters>(metrics.clone());
  assert!(
    counters
      .is_ok_and(|v| v.to_string() == metrics.to_string())
  );

  metrics["extra"] = json!("private");
  assert!(
    serde_json::from_value::<Counters>(metrics.clone())
      .is_err()
  );
  metrics.as_object_mut().unwrap().remove("extra");
  metrics["steps"] = json!("private");
  assert!(serde_json::from_value::<Counters>(metrics).is_err());
}
