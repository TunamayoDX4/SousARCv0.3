use crate::{
  Analyzer, Evidence, NodeHit, Proximity, SearchDocument,
  SearchHit, SearchRequest, SearchResponse,
  SearchResponseWithNodes,
  matching::{Field, Lexicon, Sample, Term},
  plan::{self, Expr, Method, Query},
  validate_request,
};

use std::collections::{BTreeMap, HashMap};

const MAX_DOCUMENTS: usize = 4096;
const MAX_FRAGMENTS: usize = 16384;
const MAX_SOURCE_BYTES: usize = 2 * 1024 * 1024;
const MAX_FRAGMENT_BYTES: usize = 64 * 1024;
const MAX_WORK: usize = 32 * 1024 * 1024;
const SNIPPET_CHARS: usize = 160;

struct Prepared<'a> {
  doc: &'a SearchDocument,
  index: usize,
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
    table_only: bool,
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
    'scan: for (index, doc) in
      documents.iter().take(MAX_DOCUMENTS).enumerate()
    {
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
        if table_only {
          // Group only complete, indexed tables. Preserve fragment positions
          // in the original document for evidence and node handles.
          let mut indices = HashMap::new();
          let mut groups: Vec<Vec<Field>> = Vec::new();
          for field in fields {
            let Some(anchor) =
              doc.fragments[field.index].anchor.as_deref()
            else {
              continue;
            };
            let group =
              *indices.entry(anchor).or_insert(groups.len());
            if group == groups.len() {
              groups.push(Vec::new());
            }
            groups[group].push(field);
          }
          docs.extend(
            groups.into_iter().map(|fields| Prepared {
              doc,
              index,
              fields,
            }),
          );
        } else {
          docs.push(Prepared { doc, index, fields });
        }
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
  supporting: u32,
  field: usize,
  start: usize,
}

struct Scorer<'a, 'query> {
  terms: &'a [Term<'query>],
  methods: &'a [(Method, f64)],
  stats: &'a Lexicon,
  denominator: f64,
}

impl Scorer<'_, '_> {
  fn winners<'field>(
    &self,
    doc: &SearchDocument,
    fields: impl Iterator<Item = &'field Field> + Clone,
    terms: u32,
  ) -> Vec<Winner> {
    let mut winners = Vec::new();
    for (i, term) in self.terms.iter().enumerate() {
      if terms & (1 << i) == 0 {
        continue;
      }
      for &(method, weight) in self.methods {
        let mut best: Option<Winner> = None;
        for field in fields.clone() {
          if let Some(mut sample) =
            field.sample(term, method, self.stats)
          {
            sample.normalized *=
              boost(&doc.fragments[field.index].field);
            if best.as_ref().is_none_or(|b| {
              b.sample.normalized < sample.normalized
            }) {
              let contribution =
                weight * sample.normalized / self.denominator;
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
    winners
  }
}

fn representative(
  winners: &[Winner],
  fallback: usize,
) -> (usize, usize) {
  // Choose the fragment with the greatest combined contribution. Source
  // order breaks ties for both the fragment and its excerpt.
  let mut field_scores = BTreeMap::new();
  for winner in winners {
    let field = field_scores
      .entry(winner.field)
      .or_insert((0., usize::MAX));
    field.0 += winner.contribution;
    field.1 = field.1.min(winner.sample.range.start);
  }
  let mut best = (fallback, 0., 0);
  for (field, (score, start)) in field_scores {
    if score > best.1 {
      best = (field, score, start);
    }
  }
  (best.0, best.2)
}

impl<'a> Prepared<'a> {
  fn rank(
    &self,
    expression: &Expr,
    scorer: &Scorer<'_, '_>,
  ) -> Option<Ranked<'a>> {
    let mut winners =
      scorer.winners(self.doc, self.fields.iter(), u32::MAX);
    let matched =
      winners.iter().fold(0, |mask, w| mask | (1 << w.term));
    let supporting = expression.evaluate(matched, false)?;
    winners.retain(|w| supporting & (1 << w.term) != 0);
    let score = winners.iter().map(|w| w.contribution).sum();
    let (field, start) =
      representative(&winners, self.fields.first()?.index);
    Some(Ranked {
      doc: self.doc,
      score,
      proximity: None,
      winners,
      supporting,
      field,
      start,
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

// Match evidence still points at the reading. The visible result should
// quote the original phrase, even when a long paragraph precedes it.
fn hit_excerpt(
  doc: &SearchDocument,
  index: usize,
  start: usize,
) -> String {
  let fragment = &doc.fragments[index];
  if let Some((base, offset)) = fragment.reading_of
    && let Some(source) = doc.fragments.get(base)
    && source.text.is_char_boundary(offset)
  {
    return excerpt(&source.text, offset);
  }
  excerpt(&fragment.text, start)
}

impl Ranked<'_> {
  fn hit(self, terms: &[Term], explain: bool) -> SearchHit {
    let fragment = &self.doc.fragments[self.field];
    let snippet = if fragment.field == "table"
      || fragment.reference_key.is_some()
    {
      hit_excerpt(self.doc, self.field, self.start)
    } else if !self.doc.snippet.is_empty() {
      self.doc.snippet.chars().take(SNIPPET_CHARS).collect()
    } else if matches!(fragment.field.as_str(), "title" | "id")
    {
      self
        .doc
        .fragments
        .iter()
        .find(|f| f.field == "body" && !f.text.is_empty())
        .map_or_else(
          || hit_excerpt(self.doc, self.field, self.start),
          |f| excerpt(&f.text, 0),
        )
    } else {
      hit_excerpt(self.doc, self.field, self.start)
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
      reference_key: fragment.reference_key.clone(),
      snippet,
      score: self.score,
      evidence,
      proximity: self.proximity,
    }
  }
}

struct RankedNode<'a> {
  doc: &'a SearchDocument,
  key: &'a str,
  field: usize,
  start: usize,
  score: f64,
}

impl<'a> Prepared<'a> {
  fn rank_nodes(
    &self,
    keys: &'a [Option<String>],
    supporting: u32,
    scorer: &Scorer<'_, '_>,
    output: &mut Vec<RankedNode<'a>>,
  ) {
    if supporting == 0 {
      return;
    }

    // Group related fragments (e.g. code lines) by the real node key.
    // Keep the order of first occurrence for stable tree ties.
    let mut indices = HashMap::new();
    let mut groups: Vec<(&str, Vec<&Field>)> = Vec::new();
    for field in &self.fields {
      let Some(key) = keys[field.index].as_deref() else {
        continue;
      };
      let index = *indices.entry(key).or_insert(groups.len());
      if index == groups.len() {
        groups.push((key, Vec::new()));
      }
      groups[index].1.push(field);
    }
    for (key, fields) in groups {
      // A document can satisfy a branch across several nodes. Only the
      // positive terms in successful document branches contribute here.
      let winners = scorer.winners(
        self.doc,
        fields.iter().copied(),
        supporting,
      );
      if !winners.is_empty() {
        let (field, start) =
          representative(&winners, fields[0].index);
        output.push(RankedNode {
          doc: self.doc,
          key,
          field,
          start,
          score: winners.iter().map(|w| w.contribution).sum(),
        });
      }
    }
  }
}

impl RankedNode<'_> {
  fn hit(self) -> NodeHit {
    let fragment = &self.doc.fragments[self.field];
    NodeHit {
      document_key: self.doc.entry.key.clone(),
      node_handle: self.key.into(),
      field: fragment.field.clone(),
      snippet: hit_excerpt(self.doc, self.field, self.start),
      score: self.score,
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
  Ok(run_search(request, documents, analyzer, None)?.response)
}

/// Also ranks real fragment nodes across matching documents. For each document,
/// supply the exact SSDF key of each fragment, or None for metadata. Keys and
/// fragments must be aligned. The result limit applies independently to nodes.
pub fn run_with_nodes(
  request: &SearchRequest,
  documents: &[SearchDocument],
  analyzer: Option<&dyn Analyzer>,
  node_keys: &[Vec<Option<String>>],
) -> Result<SearchResponseWithNodes, String> {
  if documents.len() != node_keys.len()
    || documents
      .iter()
      .zip(node_keys)
      .any(|(doc, keys)| doc.fragments.len() != keys.len())
  {
    return Err(
      "search node keys do not match fragments".into(),
    );
  }
  run_search(request, documents, analyzer, Some(node_keys))
}

fn run_search(
  request: &SearchRequest,
  documents: &[SearchDocument],
  analyzer: Option<&dyn Analyzer>,
  node_keys: Option<&[Vec<Option<String>>]>,
) -> Result<SearchResponseWithNodes, String> {
  validate_request(
    request,
    request.book.is_none() && request.workshop.is_none(),
    analyzer.is_some(),
  )?;
  let (query, expression) = Query::parse(request)?;
  if query.leaves.is_empty() {
    return Ok(SearchResponseWithNodes {
      response: SearchResponse {
        hits: vec![],
        incomplete: false,
      },
      node_hits: vec![],
    });
  }
  let methods = plan::methods(request)?;
  let table_only = !request.fields.is_empty()
    && request.fields.iter().all(|field| field == "table");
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
    table_only,
    &mut stats,
  )?;
  let positive = expression.positive(false);
  stats.finish(&terms, positive);
  let scorer = Scorer {
    terms: &terms,
    methods: &methods,
    stats: &stats,
    denominator: f64::from(positive.count_ones().max(1)),
  };
  let mut ranked = Vec::new();
  let mut nodes = Vec::new();
  for doc in &corpus.docs {
    if let Some(hit) = doc.rank(&expression, &scorer) {
      if let Some(keys) = node_keys {
        if table_only {
          // A table is itself a search result even for a purely negative
          // expression. All its metadata fragments have the same node key.
          if let Some(key) =
            keys[doc.index][hit.field].as_deref()
          {
            nodes.push(RankedNode {
              doc: hit.doc,
              key,
              field: hit.field,
              start: hit.start,
              score: hit.score,
            });
          }
        } else {
          doc.rank_nodes(
            &keys[doc.index],
            hit.supporting,
            &scorer,
            &mut nodes,
          );
        }
      }
      ranked.push(hit);
    }
  }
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
    nodes.sort_by(|a, b| b.score.total_cmp(&a.score));
  }
  let limit = request.limit.unwrap_or(plan::DEFAULT_LIMIT);
  let hits = ranked
    .into_iter()
    .take(limit)
    .map(|r| r.hit(&terms, request.explain))
    .collect();
  Ok(SearchResponseWithNodes {
    response: SearchResponse {
      hits,
      incomplete: corpus.incomplete,
    },
    node_hits: nodes
      .into_iter()
      .take(limit)
      .map(RankedNode::hit)
      .collect(),
  })
}
