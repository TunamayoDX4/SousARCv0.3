//! Incremental indexes over the successfully read prefix of each search line.
use super::{
  Axis, Budget, Check, NodeKey, Run, Search, Slot,
  parser::MatchMode,
};
use std::{collections::HashMap, rc::Rc};

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
mod trie;

// Limit both compilation attempts (including failures) and all candidate
// bytes in a snapshot. The normal step budget also covers empty candidates.
const MAX_REGEX_BUILDS: usize = 64;
const MAX_REGEX_BYTES: usize = 1024 * 1024;

pub(super) enum Matcher {
  Literal { term: Rc<str>, prefix: bool },
  Regex(regex::Regex),
}

impl Matcher {
  pub fn new(
    mode: MatchMode,
    term: Rc<str>,
    budget: &mut Budget,
  ) -> Check<Self> {
    if mode != MatchMode::Regex {
      return Ok(Self::Literal {
        term,
        prefix: mode == MatchMode::Prefix,
      });
    }
    if term.chars().nth(1024).is_some() {
      return Err(
        "正規表現は1,024文字以内にしてください".into(),
      );
    }
    if budget.regex_builds >= MAX_REGEX_BUILDS {
      return Err(
        "正規表現のコンパイル回数が上限を超えました".into(),
      );
    }
    budget.regex_builds += 1;
    regex::RegexBuilder::new(&term)
      .nest_limit(32)
      .size_limit(1024 * 1024)
      .dfa_size_limit(1024 * 1024)
      .build()
      .map(Self::Regex)
      .map_err(|_| "正規表現が不正か、複雑すぎます".into())
  }

  pub fn matches(
    &self,
    text: &str,
    budget: &mut Budget,
  ) -> Check<bool> {
    match self {
      Self::Literal { term, prefix } => {
        budget.step(1 + text.len().min(term.len()) / 64)?;
        Ok(if *prefix {
          text.starts_with(term.as_ref())
        } else {
          text == term.as_ref()
        })
      }
      Self::Regex(regex) => {
        if text.len() > MAX_REGEX_BYTES - budget.regex_bytes {
          return Err(
            "正規表現の走査量が上限を超えました".into(),
          );
        }
        budget.regex_bytes += text.len();
        budget.step(1 + text.len() / 64)?;
        Ok(regex.is_match(text))
      }
    }
  }
}

#[derive(Default)]
pub(super) struct Indexes {
  lines: HashMap<(NodeKey, Axis, i64), Line>,
}

#[derive(Default)]
struct Line {
  trie: trie::Trie,
  next: i64,
  usage: usize,
}

#[derive(Clone, Copy)]
struct Hit {
  pos: i64,
  // Maximum dependency depth through this position, excluding the caller.
  usage: usize,
}

#[derive(Clone, Copy, Default)]
struct Matches {
  first: Option<Hit>,
  second: Option<Hit>,
}

impl Matches {
  // A merged owner consumes [hit.pos, end). Two coordinates suffice even
  // when its value is shared by thousands of positions.
  fn record(&mut self, hit: Hit, end: i64) {
    if self.first.is_none() {
      self.first = Some(hit);
      if hit.pos + 1 < end {
        self.second = Some(Hit {
          pos: hit.pos + 1,
          ..hit
        });
      }
    } else if self.second.is_none() {
      self.second = Some(hit);
    }
  }

  fn stop(self, unique: bool) -> Option<Hit> {
    if unique { self.second } else { self.first }
  }
}

impl<'a> Run<'a> {
  pub(super) fn lookup(
    &mut self,
    q: Search,
    depth: &mut usize,
  ) -> Check<Option<Slot<'a>>> {
    let key = (q.table, q.axis, q.find);
    let count = self.tables[&q.table].count(q.axis);
    self.budget.step(1)?;
    // Regex searches always start at the first position. They must not
    // advance or reuse a literal index, even during a nested read.
    let indexed = matches!(q.matcher, Matcher::Literal { .. });
    let (mut found, mut pos, mut usage) = match &q.matcher {
      Matcher::Literal { term, prefix } => {
        let line = self.lookups.lines.entry(key).or_default();
        (
          line.trie.find(term, *prefix, &mut self.budget)?,
          line.next,
          line.usage,
        )
      }
      Matcher::Regex(_) => (Matches::default(), 0, 0),
    };

    // A previous query may have gone further than this one needs.
    let stop = found.stop(q.unique);
    self.reuse_depth(
      stop.map_or(usage, |hit| hit.usage),
      depth,
    )?;
    #[cfg(any(test, feature = "formula-metrics"))]
    if indexed && (stop.is_some() || pos == count) {
      self.metrics.lookup_hits += 1;
    }

    while pos < count && found.stop(q.unique).is_none() {
      self.budget.step(1)?;
      let grid = &self.tables[&q.table];
      let slot =
        grid.along(q.axis, pos, q.find, &mut self.budget)?;
      let end = grid.index(slot, q.axis)
        + match q.axis {
          Axis::Row => slot.height,
          Axis::Column => slot.width,
        };

      // Leave next at this owner across read. A nested search can finish
      // from earlier hits, but trying to extend this line must read the
      // same active cell and trigger Run's cycle check before insertion.
      let value = self.read(slot, &mut usage);
      *depth = (*depth).max(usage + 1);
      let value = value.map_err(|e| e.failure)?;
      #[cfg(any(test, feature = "formula-metrics"))]
      {
        self.metrics.candidates += 1;
      }
      let text = value.text(&mut self.budget)?;
      let hit = Hit { pos, usage };
      if q.matcher.matches(&text, &mut self.budget)? {
        found.record(hit, end);
      }
      if indexed {
        let line = self.lookups.lines.get_mut(&key).unwrap();
        debug_assert_eq!(line.next, pos);
        line.trie.insert(text, hit, end, &mut self.budget)?;
        line.next = end;
        line.usage = usage;
      }
      pos = end;
    }

    if q.unique && found.second.is_some() {
      return Err("検索に一致する位置が複数あります".into());
    }
    found
      .first
      .map(|hit| {
        self.tables[&q.table].along(
          q.axis,
          hit.pos,
          q.result,
          &mut self.budget,
        )
      })
      .transpose()
  }
}
