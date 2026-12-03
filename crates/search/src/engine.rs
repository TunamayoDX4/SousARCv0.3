use crate::{
  Analyzer, Evidence, Proximity, SearchDocument, SearchHit,
  SearchRequest, SearchResponse,
  matching::{Field, Lexicon, Sample, Term},
  plan::{self, Expr, Method, Query},
  validate_request,
};

const MAX_DOCUMENTS: usize = 4096;
const MAX_FRAGMENTS: usize = 16384;
const MAX_SOURCE_BYTES: usize = 2 * 1024 * 1024;
const MAX_FRAGMENT_BYTES: usize = 64 * 1024;
const MAX_WORK: usize = 32 * 1024 * 1024;
const SNIPPET_CHARS: usize = 160;

struct Prepared<'a> {
  doc: &'a SearchDocument,
  fields: Vec<Field>,
}

struct Corpus<'a> {
  docs: Vec<Prepared<'a>>,
  incomplete: bool,
}

impl<'a> Corpus<'a> {
  fn prepare(
    request: &SearchRequest,
    documents: &'a [SearchDocument],
    analyzer: Option<&dyn Analyzer>,
    methods: &[(Method, f64)],
    term_count: usize,
    stats: &mut Lexicon,
  ) -> Result<Self, String> {
    let mut docs = Vec::new();
    let mut incomplete = documents.len() > MAX_DOCUMENTS;
    let mut fragments = 0;
    let mut bytes = 0;
    let mut work: usize = 0;
    let vector =
      methods.iter().any(|(m, _)| *m == Method::Vector);
    let mode =
      request.preprocess.as_deref().unwrap_or("whitespace");
    'scan: for doc in documents.iter().take(MAX_DOCUMENTS) {
      if !request.kinds.is_empty()
        && !request.kinds.contains(&doc.entry.kind)
      {
        continue;
      }
      let mut fields = Vec::new();
      for (index, fragment) in doc.fragments.iter().enumerate()
      {
        fragments += 1;
        if fragments > MAX_FRAGMENTS {
          incomplete = true;
          break 'scan;
        }
        if !request.fields.is_empty()
          && !request.fields.contains(&fragment.field)
        {
          continue;
        }
        let len = fragment.text.len();
        if len > MAX_FRAGMENT_BYTES {
          incomplete = true;
          continue 'scan;
        }
        bytes += len;
        if bytes > MAX_SOURCE_BYTES {
          incomplete = true;
          break 'scan;
        }
        let field = Field::new(
          index,
          &fragment.text,
          mode,
          analyzer,
          vector,
          stats,
        )?;
        work = work.saturating_add(
          (1 + field.cost())
            .saturating_mul(methods.len() * term_count),
        );
        if work > MAX_WORK {
          incomplete = true;
          break 'scan;
        }
        fields.push(field);
      }
      // A truncated document could falsely satisfy NOT and skew corpus statistics.
      if !fields.is_empty() {
        for field in &fields {
          stats.observe(field);
        }
        docs.push(Prepared { doc, fields });
      }
    }
    Ok(Self { docs, incomplete })
  }
}

struct Winner {
  term: usize,
  method: Method,
  field: usize,
  sample: Sample,
  contribution: f64,
}

fn boost(field: &str) -> f64 {
  match field {
    "title" => 1.,
    "id" => 0.9,
    "heading" => 0.8,
    "summary" => 0.7,
    "overview" => 0.6,
    _ => 0.5,
  }
}

impl Expr {
  /// Successful branches return the evidence leaves that made them true.
  /// Pushing negation to the leaves also handles double negation.
  fn evaluate(
    &self,
    matched: u32,
    negated: bool,
  ) -> Option<u32> {
    match self {
      Self::Term(i) => {
        let bit = 1 << i;
        ((matched & bit != 0) != negated)
          .then_some(if negated { 0 } else { bit })
      }
      Self::Not(c) => c.evaluate(matched, !negated),
      Self::And(v) | Self::Or(v) => {
        let mut children =
          v.iter().map(|c| c.evaluate(matched, negated));
        if matches!(self, Self::And(_)) != negated {
          children
            .try_fold(0, |mask, child| Some(mask | child?))
        } else {
          children.flatten().reduce(|a, b| a | b)
        }
      }
    }
  }

  fn positive(&self, negated: bool) -> u32 {
    match self {
      Self::Term(i) => {
        if negated {
          0
        } else {
          1 << i
        }
      }
      Self::Not(c) => c.positive(!negated),
      Self::And(v) | Self::Or(v) => {
        v.iter().fold(0, |mask, c| mask | c.positive(negated))
      }
    }
  }
}

struct Ranked<'a> {
  doc: &'a SearchDocument,
  score: f64,
  proximity: Option<Proximity>,
  winners: Vec<Winner>,
  field: usize,
  start: usize,
}

impl<'a> Prepared<'a> {
  fn rank(
    &self,
    terms: &[Term],
    expression: &Expr,
    positive: u32,
    methods: &[(Method, f64)],
    stats: &Lexicon,
  ) -> Option<Ranked<'a>> {
    let mut matched = 0u32;
    let mut winners = Vec::new();
    for (i, term) in terms.iter().enumerate() {
      for &(method, weight) in methods {
        let mut best: Option<Winner> = None;
        for field in &self.fields {
          if let Some(mut sample) =
            field.sample(term, method, stats)
          {
            matched |= 1 << i;
            sample.normalized *=
              boost(&self.doc.fragments[field.index].field);
            if best.as_ref().is_none_or(|b| {
              b.sample.normalized < sample.normalized
            }) {
              let contribution = weight * sample.normalized
                / f64::from(positive.count_ones().max(1));
              best = Some(Winner {
                term: i,
                method,
                field: field.index,
                sample,
                contribution,
              });
            }
          }
        }
        winners.extend(best);
      }
    }
    let supporting = expression.evaluate(matched, false)?;
    winners.retain(|w| supporting & (1 << w.term) != 0);
    let score = winners.iter().map(|w| w.contribution).sum();
    // Choose the field with the greatest combined contribution. Source order
    // breaks ties for both the representative fragment and its excerpt.
    let mut field_scores = std::collections::BTreeMap::new();
    for winner in &winners {
      let field = field_scores
        .entry(winner.field)
        .or_insert((0., usize::MAX));
      field.0 += winner.contribution;
      field.1 = field.1.min(winner.sample.range.start);
    }
    let mut best = (self.fields.first()?.index, 0., 0);
    for (field, (score, start)) in field_scores {
      if score > best.1 {
        best = (field, score, start);
      }
    }
    Some(Ranked {
      doc: self.doc,
      score,
      proximity: None,
      winners,
      field: best.0,
      start: best.2,
    })
  }
}

fn excerpt(text: &str, at: usize) -> String {
  let start = text[..at]
    .char_indices()
    .rev()
    .nth(39)
    .map_or(0, |(i, _)| i);
  text[start..].chars().take(SNIPPET_CHARS).collect()
}

impl Ranked<'_> {
  fn hit(self, terms: &[Term], explain: bool) -> SearchHit {
    let fragment = &self.doc.fragments[self.field];
    let snippet = if !self.doc.snippet.is_empty() {
      self.doc.snippet.chars().take(SNIPPET_CHARS).collect()
    } else if matches!(fragment.field.as_str(), "title" | "id")
    {
      self
        .doc
        .fragments
        .iter()
        .find(|f| f.field == "body" && !f.text.is_empty())
        .map_or_else(
          || excerpt(&fragment.text, self.start),
          |f| excerpt(&f.text, 0),
        )
    } else {
      excerpt(&fragment.text, self.start)
    };
    let evidence = if explain {
      self
        .winners
        .into_iter()
        .map(|w| {
          let f = &self.doc.fragments[w.field];
          Evidence {
            method: w.method.name().into(),
            term: terms[w.term].label.into(),
            field: f.field.clone(),
            anchor: f.anchor.clone(),
            fragment: w.field,
            start: w.sample.range.start,
            end: w.sample.range.end,
            raw: w.sample.raw,
            normalized: w.sample.normalized,
            contribution: w.contribution,
          }
        })
        .collect()
    } else {
      Vec::new()
    };
    SearchHit {
      entry: self.doc.entry.clone(),
      field: fragment.field.clone(),
      anchor: fragment.anchor.clone(),
      snippet,
      score: self.score,
      evidence,
      proximity: self.proximity,
    }
  }
}

/// Runs against the caller's visible, tree-ordered projection. Scope keys
/// describe the projection; the caller selects and authorizes its documents.
pub fn run(
  request: &SearchRequest,
  documents: &[SearchDocument],
  analyzer: Option<&dyn Analyzer>,
) -> Result<SearchResponse, String> {
  validate_request(
    request,
    request.book.is_none() && request.workshop.is_none(),
    analyzer.is_some(),
  )?;
  let (query, expression) = Query::parse(request)?;
  if query.leaves.is_empty() {
    return Ok(SearchResponse {
      hits: vec![],
      incomplete: false,
    });
  }
  let methods = plan::methods(request)?;
  let mode =
    request.preprocess.as_deref().unwrap_or("whitespace");
  let mut stats = Lexicon::default();
  let terms = query
    .leaves
    .into_iter()
    .map(|s| Term::new(s, &methods, mode, analyzer, &mut stats))
    .collect::<Result<Vec<_>, _>>()?;
  let corpus = Corpus::prepare(
    request,
    documents,
    analyzer,
    &methods,
    terms.len(),
    &mut stats,
  )?;
  let positive = expression.positive(false);
  stats.finish(&terms, positive);
  let mut ranked: Vec<_> = corpus
    .docs
    .iter()
    .filter_map(|d| {
      d.rank(&terms, &expression, positive, &methods, &stats)
    })
    .collect();
  if !ranked.is_empty()
    && (request.context.is_some() || request.explain)
  {
    let proximity = crate::proximity::rank_context(
      request.context.as_ref(),
      documents,
    );
    for hit in &mut ranked {
      let relation = proximity(&hit.doc.entry.key, hit.score);
      hit.score += relation.bonus;
      hit.proximity = request.explain.then_some(relation);
    }
  }
  if request.sort.as_deref() != Some("tree") {
    ranked.sort_by(|a, b| b.score.total_cmp(&a.score));
  }
  let hits = ranked
    .into_iter()
    .take(request.limit.unwrap_or(plan::DEFAULT_LIMIT))
    .map(|r| r.hit(&terms, request.explain))
    .collect();
  Ok(SearchResponse {
    hits,
    incomplete: corpus.incomplete,
  })
}
