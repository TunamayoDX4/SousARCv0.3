//! See doc/implement/reference-cost.md. With --web, stdout feeds Node.
mod support;

use serde::{Serialize, Serializer};
use serde_json::{Value, json};
use sousarc_ssdf::{
  Document, encode, external, pack,
  resolution::{MAX_BYTES, Resolved, Resolver, Source},
  searchable_nodes, unpack,
};
use std::{
  collections::BTreeMap,
  fmt,
  hint::black_box,
  io::{self, Write},
  process::ExitCode,
  sync::Arc,
  time::Instant,
};
use support::{Failure, Mode};
use uuid::Uuid;

const ROOT: Uuid =
  uuid::uuid!("01900123-4567-7000-8000-000000000000");

fn id(n: usize) -> Uuid {
  format!("01900123-4567-7000-8000-{n:012}")
    .parse()
    .unwrap()
}

fn root(docs: usize, copies: usize) -> Document {
  let mut children = Vec::new();
  for _ in 0..copies {
    for n in 1..=docs {
      let doc = id(n);
      for spec in [
        json!({"kind":"import", "document":doc, "export_id":id(99)}),
        json!({"kind":"retrieve", "document":doc,
          "target":{"kind":"table", "key":"total00000A"}}),
        json!({"kind":"index", "document":doc}),
        json!({"kind":"snippet", "document":doc, "mode":"headings"}),
      ] {
        let key = format!("Q{:09}A", children.len() + 1);
        children.push(json!({
          "type":"block_reference", "key":key, "ref":spec
        }));
      }
    }
  }
  serde_json::from_value(json!({
    "schema_version":11,
    "doc-root":{
      "type":"section", "anchor":"Q000000000A",
      "heading":{"level":1,"title":"第一章"},
      "children":children
    }
  }))
  .unwrap()
}

fn median<T>(run: impl Fn() -> T) -> f64 {
  for _ in 0..50 {
    black_box(run());
  }
  let mut times = [0; 101].map(|_| {
    let start = Instant::now();
    drop(black_box(run()));
    start.elapsed()
  });
  times.sort_unstable();
  times[50].as_secs_f64() * 1e6
}

type Packed = BTreeMap<Uuid, Vec<u8>>;

fn expand(
  root: Arc<Document>,
  load: impl Fn(Uuid) -> Arc<Document>,
) -> (Resolved, usize) {
  let mut batches = 0;
  let mut session = Resolver::new(ROOT, "第一章".into(), root);
  loop {
    let keys = session.needed();
    if keys.is_empty() {
      break;
    }
    batches += 1;
    for key in keys {
      session
        .provide(
          key,
          Some(Source {
            title: "設定資料".into(),
            body: Some(load(key)),
          }),
        )
        .unwrap();
    }
  }
  (session.finish().unwrap(), batches)
}

#[derive(Serialize)]
struct Row {
  key: Uuid,
  title: &'static str,
  version: &'static str,
  body: Document,
}

fn originals(sources: &Packed) -> Vec<u8> {
  let rows = sources.iter().map(|(&key, bytes)| Row {
    key,
    title: "設定資料",
    version: "one",
    body: unpack(bytes, MAX_BYTES).unwrap(),
  });
  let mut out = Vec::new();
  serde_json::Serializer::new(&mut out)
    .collect_seq(rows)
    .unwrap();
  out
}

enum ReferenceMetric {
  Header,
  Sample {
    docs: usize,
    copies: usize,
    batches: usize,
    root_zstd: usize,
    root_msgpack: usize,
    sources_zstd: usize,
    sources_json: usize,
    markdown_bytes: usize,
    search_bytes: usize,
    medians_us: [f64; 9],
  },
}

impl fmt::Display for ReferenceMetric {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let Self::Sample {
      docs,
      copies,
      batches,
      root_zstd,
      root_msgpack,
      sources_zstd,
      sources_json,
      markdown_bytes,
      search_bytes,
      medians_us,
    } = self
    else {
      return f.write_str(
        "docs copies batches root.zst root.msgpack sources.zst \
         sources.json md.bytes search.bytes | median us: screen \
         sources source.md source.search core resolve resolved.md \
         resolved.annotated resolved.search",
      );
    };
    write!(
      f,
      "{docs} {copies} {batches} {root_zstd} {root_msgpack} {sources_zstd} \
       {sources_json} {markdown_bytes} {search_bytes} |"
    )?;
    for time in medians_us {
      write!(f, " {time:.2}")?;
    }
    Ok(())
  }
}

#[expect(
  clippy::disallowed_methods,
  reason = "Only reference benchmark counts and timings reach stderr"
)]
fn write_metric(
  metric: ReferenceMetric,
) -> Result<(), Failure> {
  writeln!(io::stderr().lock(), "{metric}")
    .map_err(|_| Failure::Output)
}

// This functional payload is consumed by web/tests/reference-cost.ts.
#[derive(Serialize)]
struct ReferenceFixture {
  copies: usize,
  formula: &'static str,
  key: Uuid,
  sources: Value,
  wire: Vec<u8>,
}

#[expect(
  clippy::disallowed_methods,
  reason = "The --web pipe carries only generated reference cases"
)]
fn write_fixture(
  fixture: ReferenceFixture,
) -> Result<(), Failure> {
  let mut bytes = serde_json::to_vec(&fixture)
    .map_err(|_| Failure::Output)?;
  bytes.push(b'\n');
  io::stdout()
    .lock()
    .write_all(&bytes)
    .map_err(|_| Failure::Output)
}

fn run(mode: Mode) -> Result<(), Failure> {
  let source: Document = serde_json::from_str(include_str!(
    "../tests/fixtures/reference-cost.json"
  ))
  .unwrap();
  let formula =
    json!(source.evaluate_functions())["totalCell0A"]["text"]
      .clone();
  assert!(formula == "49");
  write_metric(ReferenceMetric::Header)?;
  for (docs, copies) in
    [(0, 1), (1, 1), (10, 1), (32, 1), (1, 32)]
  {
    let packed = pack(&root(docs, copies)).unwrap();
    let read = || unpack(&packed, MAX_BYTES).unwrap();
    let screen = || encode(&read()).unwrap();
    let sources: Packed = (1..=docs)
      .map(|n| (id(n), pack(&source).unwrap()))
      .collect();
    let load = |key| {
      Arc::new(unpack(&sources[&key], MAX_BYTES).unwrap())
    };
    let resolve = || expand(Arc::new(read()), load);
    // Share decoded inputs only. The resolver and formula cache are per run.
    let decoded = Arc::new(read());
    let cache: BTreeMap<_, _> =
      sources.keys().map(|&key| (key, load(key))).collect();
    let core =
      || expand(decoded.clone(), |key| cache[&key].clone());

    let (view, batches) = resolve();
    assert_eq!(batches, usize::from(docs != 0));
    assert!(view.diagnostics.is_empty());
    assert_eq!(view.sources.len(), docs * copies * 4);
    let md = view.markdown(&Value::Null).unwrap();
    let nodes = view.searchable_nodes();
    assert_eq!(md.matches("隊長は青葉").count(), docs * copies);
    assert_eq!(md.matches(">49<").count(), docs * copies);
    assert!(!md.contains("cell_ref"));
    assert_eq!(md.matches("出典").count(), docs * copies);
    assert!(!nodes.iter().any(|n| n.text.contains("出典")
      || n.text.contains("cell_ref")));
    assert_eq!(
      nodes.iter().filter(|n| n.text == formula).count(),
      docs * copies
    );

    let search_bytes =
      nodes.iter().map(|n| n.text.len()).sum::<usize>();
    let rows = originals(&sources);
    let raw_us = if docs == 0 {
      0.0
    } else {
      median(|| originals(&sources))
    };
    let source_md = || {
      external::render(
        &Value::Null,
        Some(&json!(read())),
        "document",
        "markdown",
      )
      .unwrap()
    };
    let medians_us = [
      median(screen),
      raw_us,
      median(source_md),
      median(|| searchable_nodes(&read())),
      median(core),
      median(resolve),
      median(|| resolve().0.markdown(&Value::Null).unwrap()),
      median(|| {
        resolve().0.annotated(Default::default()).unwrap()
      }),
      median(|| resolve().0.searchable_nodes()),
    ];
    write_metric(ReferenceMetric::Sample {
      docs,
      copies,
      batches,
      root_zstd: packed.len(),
      root_msgpack: screen().len(),
      sources_zstd: sources.values().map(Vec::len).sum(),
      sources_json: if docs == 0 { 0 } else { rows.len() },
      markdown_bytes: md.len(),
      search_bytes,
      medians_us,
    })?;
    if matches!(mode, Mode::Web) {
      write_fixture(ReferenceFixture {
        copies,
        formula: "49",
        key: ROOT,
        sources: serde_json::from_slice(&rows)
          .map_err(|_| Failure::Output)?,
        wire: screen(),
      })?;
    }
  }
  Ok(())
}

fn main() -> ExitCode {
  support::execute(run)
}
