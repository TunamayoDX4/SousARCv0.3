mod support;

use anyhow::{Result, ensure};
use serde::Deserialize;
use serde_json::json;
use sousarc_lindera::DictionaryAnalyzer;
use sousarc_model::{Entry, Kind};
use sousarc_search::{
  Fragment, SearchDocument, SearchRequest, normalize, run,
};
use sousarc_ssdf::{
  analyze_overview, from_mock, legacy_overview, search_fields,
};
use std::{
  collections::{BTreeMap, BTreeSet},
  fmt, fs,
  hint::black_box,
  io::{self, Write},
  path::Path,
  time::{Duration, Instant},
};
use support::Dictionary;

const LIMIT: usize = 5;
const ITERATIONS: usize = 100;
const ASSETS: &str = "src/static-doc/mock/sousarc-v3-mock/src/assets/workshops/sousarc";

#[derive(Deserialize)]
struct Sample {
  #[serde(alias = "book_uuid", alias = "page_uuid")]
  key: String,
  #[serde(alias = "book_id", alias = "page_id")]
  id: String,
  #[serde(alias = "book_title", alias = "page_title")]
  title: String,
  summary: String,
  body_path: String,
  child_pages: Vec<Sample>,
}

impl Sample {
  fn append_documents(
    &self,
    fixtures: &Path,
    parent: Option<&str>,
    docs: &mut Vec<SearchDocument>,
  ) -> Result<()> {
    let entry = Entry {
      key: self.key.clone(),
      kind: if parent.is_some() {
        Kind::Page
      } else {
        Kind::Book
      },
      id: Some(self.id.clone()),
      title: self.title.clone(),
      parent: parent.map(str::to_owned),
      workshop: None,
      scope: None,
    };
    let mut fragments = vec![
      Fragment {
        reading_of: None,
        reference_key: None,
        field: "title".into(),
        anchor: None,
        text: self.title.clone(),
      },
      Fragment {
        reading_of: None,
        reference_key: None,
        field: "id".into(),
        anchor: None,
        text: self.id.clone(),
      },
    ];
    let overview =
      analyze_overview(&legacy_overview(&self.summary));
    fragments.extend(overview.blocks.into_iter().map(|text| {
      Fragment {
        reading_of: None,
        reference_key: None,
        field: "overview".into(),
        anchor: None,
        text,
      }
    }));
    let document = from_mock(
      &self.key,
      &fs::read(fixtures.join(&self.body_path))?,
    )?;
    fragments.extend(search_fields(&document).into_iter().map(
      |(field, anchor, text)| Fragment {
        reading_of: None,
        reference_key: None,
        field,
        anchor: Some(anchor),
        text,
      },
    ));
    docs.push(serde_json::from_value(json!({
      "entry": entry,
      "fragments": fragments,
      "snippet": overview.text,
      "links": [],
      "tags": [],
    }))?);
    for child in &self.child_pages {
      child.append_documents(
        fixtures,
        Some(&self.key),
        docs,
      )?;
    }
    Ok(())
  }
}

#[derive(Deserialize)]
struct ResultId {
  entry_key: String,
  anchor: Option<String>,
}

#[derive(Deserialize)]
struct Query {
  query: String,
  category: Category,
  expected: Vec<ResultId>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Category {
  Id,
  PlainTerm,
  Ambiguous,
  MultiTerm,
  Inflection,
  Heading,
  Table,
  Normalization,
  NoMatch,
  NamedEntity,
}

impl Category {
  fn label(self) -> &'static str {
    match self {
      Self::Id => "id",
      Self::PlainTerm => "plain_term",
      Self::Ambiguous => "ambiguous",
      Self::MultiTerm => "multi_term",
      Self::Inflection => "inflection",
      Self::Heading => "heading",
      Self::Table => "table",
      Self::Normalization => "normalization",
      Self::NoMatch => "no_match",
      Self::NamedEntity => "named_entity",
    }
  }
}

#[derive(Clone, Copy)]
enum Method {
  Legacy,
  Auto,
  Lindera(Dictionary),
}

impl Method {
  fn label(self) -> &'static str {
    match self {
      Self::Legacy => "legacy",
      Self::Auto => "auto",
      Self::Lindera(kind) => kind.name(),
    }
  }
}

enum SearchMetric {
  Header,
  Load(Dictionary, Duration),
  Query {
    method: Method,
    category: Category,
    number: usize,
    document_rank: Option<usize>,
    section_rank: Option<usize>,
    p50: f64,
    p95: f64,
    hits: usize,
  },
  Summary {
    method: Method,
    document_in_top5: usize,
    section_in_top5: usize,
    positive_queries: usize,
    p50: f64,
    p95: f64,
  },
}

impl fmt::Display for SearchMetric {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Header => f.write_str(
        "method\tcategory\tquery_no\tdocument_rank\tentry_anchor_rank\tp50_us\tp95_us\thits",
      ),
      Self::Load(kind, elapsed) => write!(
        f,
        "{} load: {:.3} ms",
        kind.name(),
        elapsed.as_secs_f64() * 1_000.0
      ),
      Self::Query {
        method,
        category,
        number,
        document_rank,
        section_rank,
        p50,
        p95,
        hits,
      } => {
        let rank = |rank: Option<usize>| {
          rank.map_or_else(|| "-".into(), |n| n.to_string())
        };
        write!(
          f,
          "{}\t{}\t{number}\t{}\t{}\t{p50:.2}\t{p95:.2}\t{hits}",
          method.label(),
          category.label(),
          rank(*document_rank),
          rank(*section_rank)
        )
      }
      Self::Summary {
        method,
        document_in_top5,
        section_in_top5,
        positive_queries,
        p50,
        p95,
      } => write!(
        f,
        "{}: top {LIMIT} known document {document_in_top5}/{positive_queries}, \
         known entry + anchor {section_in_top5}/{positive_queries}, \
         p50 {p50:.2} µs, p95 {p95:.2} µs",
        method.label()
      ),
    }
  }
}

#[expect(
  clippy::disallowed_methods,
  reason = "Only fixed search categories, counts, ranks and timings reach stderr"
)]
fn write_metric(metric: SearchMetric) -> io::Result<()> {
  writeln!(io::stderr().lock(), "{metric}")
}

struct LegacyRow<'a> {
  entry_key: &'a str,
  anchor: Option<&'a str>,
  text: String,
}

fn legacy_top5(
  index: &[LegacyRow<'_>],
  query: &str,
) -> Vec<ResultId> {
  let query = normalize(query);
  if query.is_empty() {
    return Vec::new();
  }
  // The index is already in tree and fragment order, as in the legacy GET.
  let mut seen = BTreeSet::new();
  index
    .iter()
    .filter(|row| {
      row.text.starts_with(&query)
        && seen.insert((row.entry_key, row.anchor))
    })
    .take(LIMIT)
    .map(|row| ResultId {
      entry_key: row.entry_key.to_owned(),
      anchor: row.anchor.map(str::to_owned),
    })
    .collect()
}

fn measure<T>(
  mut search: impl FnMut() -> T,
) -> (T, Vec<Duration>) {
  let result = black_box(search());
  let mut elapsed = Vec::with_capacity(ITERATIONS);
  for _ in 0..ITERATIONS {
    let start = Instant::now();
    let output = black_box(search());
    elapsed.push(start.elapsed());
    drop(output);
  }
  (result, elapsed)
}

fn percentiles(times: &mut [Duration]) -> (f64, f64) {
  times.sort_unstable();
  let micros = |percent: usize| {
    let index = (times.len() * percent).div_ceil(100) - 1;
    times[index].as_secs_f64() * 1_000_000.0
  };
  (micros(50), micros(95))
}

fn compare_mode(
  docs: &[SearchDocument],
  queries: &[Query],
  legacy: &[LegacyRow<'_>],
  method: Method,
  dictionary: Option<&DictionaryAnalyzer>,
) -> Result<()> {
  let mut all_times = Vec::new();
  let mut document_in_top5 = 0;
  let mut section_in_top5 = 0;
  let mut positive_queries = 0;
  for (index, query) in queries.iter().enumerate() {
    let mut request = SearchRequest {
      query: query.query.clone(),
      book: Some(docs[0].entry.key.clone()),
      limit: Some(LIMIT),
      ..SearchRequest::default()
    };
    if dictionary.is_some() {
      request.preprocess = Some("lindera".into());
      request.methods =
        Some(BTreeMap::from([("bm25".into(), 1.0)]));
    }
    let (hits, mut times) = if matches!(method, Method::Legacy)
    {
      measure(|| legacy_top5(legacy, &query.query))
    } else {
      let (response, times) = measure(|| {
        run(
          &request,
          docs,
          dictionary
            .map(|d| d as &dyn sousarc_search::Analyzer),
        )
      });
      let response = response
        .map_err(|_| anyhow::anyhow!("search failed"))?;
      ensure!(
        !response.incomplete,
        "search skipped part of the fixture"
      );
      let hits = response
        .hits
        .into_iter()
        .map(|hit| ResultId {
          entry_key: hit.entry.key,
          anchor: hit.anchor,
        })
        .collect();
      (hits, times)
    };
    let first_rank = |match_anchor: bool| {
      hits
        .iter()
        .position(|hit| {
          query.expected.iter().any(|expected| {
            hit.entry_key == expected.entry_key
              && (!match_anchor
                || hit.anchor == expected.anchor)
          })
        })
        .map(|index| index + 1)
    };
    let document_rank = first_rank(false);
    let section_rank = first_rank(true);
    if !query.expected.is_empty() {
      positive_queries += 1;
      document_in_top5 += usize::from(document_rank.is_some());
      section_in_top5 += usize::from(section_rank.is_some());
    }
    let (p50, p95) = percentiles(&mut times);
    all_times.extend(times);
    write_metric(SearchMetric::Query {
      method,
      category: query.category,
      number: index + 1,
      document_rank,
      section_rank,
      p50,
      p95,
      hits: hits.len(),
    })?;
  }
  let (p50, p95) = percentiles(&mut all_times);
  write_metric(SearchMetric::Summary {
    method,
    document_in_top5,
    section_in_top5,
    positive_queries,
    p50,
    p95,
  })?;
  Ok(())
}

fn compare_fixtures() -> Result<()> {
  let root =
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
  let assets = root.join(ASSETS);
  let corpus: Sample = serde_json::from_slice(&fs::read(
    assets.join("books/sprite-ideas.json"),
  )?)?;
  let mut docs = Vec::new();
  corpus.append_documents(
    &root.join("tests/ssdf-v9"),
    None,
    &mut docs,
  )?;
  let query_path =
    root.join("tests/search-fixtures/queries.json");
  let queries: Vec<Query> =
    serde_json::from_slice(&fs::read(query_path)?)?;
  ensure!(!queries.is_empty(), "missing judged queries");
  let legacy: Vec<_> = docs
    .iter()
    .flat_map(|doc| {
      doc.fragments.iter().map(|fragment| LegacyRow {
        entry_key: &doc.entry.key,
        anchor: fragment.anchor.as_deref(),
        text: normalize(&fragment.text),
      })
    })
    .collect();

  write_metric(SearchMetric::Header)?;
  compare_mode(&docs, &queries, &legacy, Method::Legacy, None)?;
  compare_mode(&docs, &queries, &legacy, Method::Auto, None)?;
  for kind in Dictionary::ALL {
    let (_temp, dictionary, elapsed) =
      support::open_dictionary(kind)?;
    write_metric(SearchMetric::Load(kind, elapsed))?;
    compare_mode(
      &docs,
      &queries,
      &legacy,
      Method::Lindera(kind),
      Some(&dictionary),
    )?;
  }
  Ok(())
}

#[test]
#[ignore = "manual release-mode comparison using the two fixture ZIPs"]
fn compare_rank_and_latency() {
  support::protect_panics();
  assert!(
    compare_fixtures().is_ok(),
    "search comparison failed"
  );
}

#[test]
fn search_metrics_reject_unlisted_categories() {
  let unknown = r#"{"query":"private","category":"private\ntext","expected":[]}"#;
  assert!(serde_json::from_str::<Query>(unknown).is_err());
}

#[test]
fn search_metrics_only_render_fixed_labels_and_numbers() {
  let metric = SearchMetric::Query {
    method: Method::Lindera(Dictionary::Ipadic),
    category: Category::PlainTerm,
    number: 2,
    document_rank: Some(1),
    section_rank: None,
    p50: 1.25,
    p95: 2.0,
    hits: 3,
  };
  assert!(
    metric.to_string()
      == "ipadic\tplain_term\t2\t1\t-\t1.25\t2.00\t3"
  );
}
