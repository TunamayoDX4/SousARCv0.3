mod support;

use anyhow::{Context, Result, ensure};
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
  fs,
  hint::black_box,
  path::Path,
  time::{Duration, Instant},
};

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
  category: String,
  expected: Vec<ResultId>,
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
  mode: &str,
  dictionary: Option<&DictionaryAnalyzer>,
) -> Result<()> {
  let ids: BTreeMap<_, _> = docs
    .iter()
    .map(|doc| {
      (doc.entry.key.as_str(), doc.entry.id.as_deref().unwrap())
    })
    .collect();
  let mut all_times = Vec::new();
  let mut document_in_top5 = 0;
  let mut section_in_top5 = 0;
  let mut positive_queries = 0;
  for query in queries {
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
    let (hits, mut times) = if mode == "legacy" {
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
      let response = response.map_err(anyhow::Error::msg)?;
      ensure!(
        !response.incomplete,
        "{mode} skipped part of the fixture"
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
    let top5 = hits
      .iter()
      .map(|hit| {
        let id = ids[hit.entry_key.as_str()];
        match &hit.anchor {
          Some(anchor) => format!("{id}#{anchor}"),
          None => id.to_owned(),
        }
      })
      .collect::<Vec<_>>()
      .join(", ");
    let (p50, p95) = percentiles(&mut times);
    all_times.extend(times);
    let show_rank = |rank: Option<usize>| {
      rank.map_or_else(|| "-".into(), |rank| rank.to_string())
    };
    eprintln!(
      "{mode}\t{}\t{}\t{}\t{}\t{p50:.2}\t{p95:.2}\t{top5}",
      query.category,
      query.query,
      show_rank(document_rank),
      show_rank(section_rank),
    );
  }
  let (p50, p95) = percentiles(&mut all_times);
  eprintln!(
    "{mode}: top {LIMIT} known document {document_in_top5}/{positive_queries}, known entry + anchor {section_in_top5}/{positive_queries}, p50 {p50:.2} µs, p95 {p95:.2} µs"
  );
  Ok(())
}

#[test]
#[ignore = "manual release-mode comparison using the two fixture ZIPs"]
fn compare_rank_and_latency() -> Result<()> {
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
  let queries: Vec<Query> = serde_json::from_slice(
    &fs::read(&query_path).with_context(|| {
      format!("read {}", query_path.display())
    })?,
  )?;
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

  eprintln!(
    "method\tcategory\tquery\tdocument_rank\tentry_anchor_rank\tp50_us\tp95_us\ttop5"
  );
  compare_mode(&docs, &queries, &legacy, "legacy", None)?;
  compare_mode(&docs, &queries, &legacy, "auto", None)?;
  for name in ["ipadic", "ipadic-neologd"] {
    let (_temp, dictionary) = support::open_dictionary(name)?;
    compare_mode(
      &docs,
      &queries,
      &legacy,
      name,
      Some(&dictionary),
    )?;
  }
  Ok(())
}
