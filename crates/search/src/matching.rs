use crate::{
  Analyzer, normalize,
  plan::{self, Method},
  text::{Mapped, Word, words},
};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

type Gram = (char, Option<char>);

struct Vector {
  counts: BTreeMap<Gram, u32>,
  norm: f64,
}

impl Vector {
  fn new(text: &str) -> Self {
    let mut counts = BTreeMap::new();
    let mut previous = None;
    for ch in text.chars() {
      *counts.entry((ch, None)).or_insert(0) += 1;
      if let Some(p) = previous {
        *counts.entry((p, Some(ch))).or_insert(0) += 1;
      }
      previous = Some(ch);
    }
    let norm = counts
      .values()
      .map(|&n| f64::from(n).powi(2))
      .sum::<f64>()
      .sqrt();
    Self { counts, norm }
  }

  fn cosine(&self, other: &Self) -> f64 {
    if self.norm == 0. || other.norm == 0. {
      return 0.;
    }
    let dot: f64 = self
      .counts
      .iter()
      .filter_map(|(g, &n)| {
        other
          .counts
          .get(g)
          .map(|&m| f64::from(n) * f64::from(m))
      })
      .sum();
    (dot / (self.norm * other.norm)).clamp(0., 1.)
  }
}

pub(crate) struct Term<'a> {
  pub label: &'a str,
  literals: Vec<String>,
  chars: Vec<char>,
  regex: Option<regex::Regex>,
  vector: Option<Vector>,
  lexical: Vec<usize>,
}

#[derive(Default)]
pub(crate) struct Lexicon {
  groups: BTreeMap<Vec<String>, usize>,
  lookup: BTreeMap<String, Vec<usize>>,
  df: Vec<usize>,
  fragments: usize,
  tokens: usize,
  idf: Vec<f64>,
  bound: f64,
}

impl Lexicon {
  fn intern(&mut self, word: &Word) -> usize {
    let mut forms: Vec<_> = word
      .forms()
      .filter(|s| !s.is_empty())
      .map(str::to_owned)
      .collect();
    forms.sort();
    if let Some(&id) = self.groups.get(&forms) {
      return id;
    }
    let id = self.df.len();
    for form in &forms {
      self.lookup.entry(form.clone()).or_default().push(id);
    }
    self.groups.insert(forms, id);
    self.df.push(0);
    id
  }

  pub fn observe(&mut self, field: &Field) {
    self.fragments += 1;
    self.tokens += field.words.len();
    for id in field.freq.keys() {
      self.df[*id] += 1;
    }
  }

  pub fn finish(&mut self, terms: &[Term], positive: u32) {
    self.idf = self
      .df
      .iter()
      .map(|&df| {
        let df = df as f64;
        libm::log1p(
          (self.fragments as f64 - df + 0.5) / (df + 0.5),
        )
      })
      .collect();
    // A common per-leaf upper bound preserves rare terms' greater weight
    // when the boolean expression combines several BM25 contributions.
    self.bound = terms
      .iter()
      .enumerate()
      .filter(|(i, _)| positive & (1 << i) != 0)
      .map(|(_, t)| {
        t.lexical
          .iter()
          .map(|&id| 2.2 * self.idf[id])
          .sum::<f64>()
      })
      .fold(0., f64::max);
  }
}

impl<'a> Term<'a> {
  pub fn new(
    label: &'a str,
    methods: &[(Method, f64)],
    mode: &str,
    analyzer: Option<&dyn Analyzer>,
    lexicon: &mut Lexicon,
  ) -> Result<Self, String> {
    let has =
      |m| methods.iter().any(|&(method, _)| method == m);
    let value = if mode == "raw" {
      label.to_owned()
    } else {
      normalize(label)
    };
    let mut literals = vec![value.clone()];
    let mut lexical = Vec::new();
    if has(Method::Bm25) || mode == "lindera" {
      let parts = words(label, mode, analyzer)?;
      if let [word] = parts.as_slice()
        && word.surface.value == value
      {
        literals.extend(word.aliases.iter().cloned());
      }
      if has(Method::Bm25) {
        for word in &parts {
          let id = lexicon.intern(word);
          if !lexical.contains(&id) {
            lexical.push(id);
          }
        }
      }
    }
    Ok(Self {
      label,
      chars: value.chars().collect(),
      regex: has(Method::Regex)
        .then(|| plan::regex(label, mode == "raw"))
        .transpose()?,
      vector: has(Method::Vector).then(|| Vector::new(&value)),
      literals,
      lexical,
    })
  }
}

pub(crate) struct Field {
  pub index: usize,
  original: Mapped,
  words: Vec<Word>,
  vector: Option<Vector>,
  freq: BTreeMap<usize, (usize, Range<usize>)>,
}

enum Candidate<'a> {
  Text(&'a Mapped),
  Alias(&'a str, &'a Range<usize>),
}

impl Candidate<'_> {
  fn text(&self) -> &str {
    match self {
      Self::Text(m) => &m.value,
      Self::Alias(s, _) => s,
    }
  }

  fn source(&self, range: Range<usize>) -> Range<usize> {
    match self {
      Self::Text(m) => m.range(range),
      Self::Alias(_, r) => (*r).clone(),
    }
  }
}

impl Field {
  pub fn new(
    index: usize,
    text: &str,
    mode: &str,
    analyzer: Option<&dyn Analyzer>,
    vector: bool,
    lexicon: &Lexicon,
  ) -> Result<Self, String> {
    let original = Mapped::for_mode(text, mode);
    let words = words(text, mode, analyzer)?;
    let mut freq = BTreeMap::new();
    if !lexicon.df.is_empty() {
      for word in &words {
        // A token can carry the same query concept via lemma and reading.
        let ids: BTreeSet<_> = word
          .forms()
          .filter_map(|s| lexicon.lookup.get(s))
          .flatten()
          .copied()
          .collect();
        for id in ids {
          freq
            .entry(id)
            .or_insert((0, word.source.clone()))
            .0 += 1;
        }
      }
    }
    let vector = vector.then(|| Vector::new(&original.value));
    Ok(Self {
      index,
      original,
      words,
      vector,
      freq,
    })
  }

  pub fn cost(&self) -> usize {
    self.original.value.len()
      + self
        .words
        .iter()
        .map(|w| 32 + w.forms().map(str::len).sum::<usize>())
        .sum::<usize>()
  }

  fn candidates(&self) -> impl Iterator<Item = Candidate<'_>> {
    std::iter::once(Candidate::Text(&self.original)).chain(
      self.words.iter().flat_map(|w| {
        std::iter::once(Candidate::Text(&w.surface)).chain(
          w.aliases
            .iter()
            .map(|s| Candidate::Alias(s, &w.source)),
        )
      }),
    )
  }

  fn literal(
    &self,
    term: &Term,
    method: Method,
  ) -> Option<Sample> {
    let mut ranges = BTreeSet::new();
    for candidate in self.candidates() {
      let s = candidate.text();
      for needle in &term.literals {
        let mut record = |start| {
          let span =
            candidate.source(start..start + needle.len());
          ranges.insert((span.start, span.end));
        };
        match method {
          Method::Exact if s == needle => record(0),
          Method::Prefix if s.starts_with(needle) => record(0),
          Method::Partial => {
            for (i, _) in s.match_indices(needle) {
              record(i);
            }
          }
          _ => (),
        }
      }
    }
    let &(start, end) = ranges.first()?;
    let raw = ranges.len() as f64;
    Some(Sample {
      raw,
      normalized: raw / (1. + raw),
      range: start..end,
    })
  }

  fn bm25(
    &self,
    term: &Term,
    stats: &Lexicon,
  ) -> Option<Sample> {
    let average = stats.tokens as f64 / stats.fragments as f64;
    if average == 0. {
      return None;
    }
    let length_norm =
      1.2 * (0.25 + 0.75 * self.words.len() as f64 / average);
    let mut raw = 0.;
    let mut first = None;
    for &id in &term.lexical {
      let upper = 2.2 * stats.idf[id];
      if let Some((tf, range)) = self.freq.get(&id) {
        raw += upper * *tf as f64 / (*tf as f64 + length_norm);
        if first
          .as_ref()
          .is_none_or(|r: &Range<usize>| r.start > range.start)
        {
          first = Some(range.clone());
        }
      }
    }
    Some(Sample {
      range: first?,
      raw,
      normalized: if stats.bound > 0. {
        (raw / stats.bound).clamp(0., 1.)
      } else {
        0.
      },
    })
  }

  pub fn sample(
    &self,
    term: &Term,
    method: Method,
    stats: &Lexicon,
  ) -> Option<Sample> {
    match method {
      Method::Exact | Method::Prefix | Method::Partial => {
        self.literal(term, method)
      }
      Method::Regex => {
        let regex = term.regex.as_ref()?;
        let range =
          self.candidates().find_map(|candidate| {
            regex
              .find(candidate.text())
              .map(|m| candidate.source(m.range()))
          })?;
        Some(Sample {
          raw: 1.,
          normalized: 1.,
          range,
        })
      }
      Method::Vector => {
        let raw =
          term.vector.as_ref()?.cosine(self.vector.as_ref()?);
        (raw > 0.).then(|| Sample {
          raw,
          normalized: raw,
          range: self
            .original
            .range(0..self.original.value.len()),
        })
      }
      Method::Bm25 => self.bm25(term, stats),
      Method::Distance => {
        let mut best: Option<Sample> = None;
        for candidate in self.candidates() {
          let s = candidate.text();
          if s.is_empty() {
            continue;
          }
          if let Some((edits, similarity)) =
            distance(&term.chars, s)
            && best
              .as_ref()
              .is_none_or(|b| b.normalized < similarity)
          {
            best = Some(Sample {
              raw: edits as f64,
              normalized: similarity,
              range: candidate.source(0..s.len()),
            });
          }
        }
        best
      }
    }
  }
}

pub(crate) struct Sample {
  pub raw: f64,
  pub normalized: f64,
  pub range: Range<usize>,
}

// Banded Levenshtein over Unicode scalars. Rows outside the band cannot
// participate in an alignment within the allowed edit count.
fn distance(
  query: &[char],
  candidate: &str,
) -> Option<(usize, f64)> {
  let cap = (query.len() / 3).min(2);
  let length = candidate.chars().count();
  if query.len().abs_diff(length) > cap {
    return None;
  }
  let inf = cap + 1;
  let mut prev = (0..=query.len()).collect::<Vec<_>>();
  let mut row = vec![inf; prev.len()];
  for (i, ch) in candidate.chars().enumerate() {
    let n = i + 1;
    let lo = n.saturating_sub(cap).max(1);
    let hi = (n + cap).min(query.len());
    row[lo - 1] = if lo == 1 { n } else { inf };
    for j in lo..=hi {
      row[j] = (row[j - 1] + 1)
        .min(prev[j] + 1)
        .min(prev[j - 1] + usize::from(ch != query[j - 1]));
    }
    if hi < query.len() {
      row[hi + 1] = inf;
    }
    std::mem::swap(&mut prev, &mut row);
  }
  let edits = prev[query.len()];
  (edits <= cap).then(|| {
    (
      edits,
      1. - edits as f64 / query.len().max(length) as f64,
    )
  })
}
