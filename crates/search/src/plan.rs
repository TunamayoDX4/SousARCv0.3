use crate::{Condition, SearchRequest, normalize};
use regex::{Regex, RegexBuilder};

pub(crate) const FIELDS: &[&str] =
  &["title", "id", "heading", "summary", "overview", "body"];
const MAX_TERMS: usize = 16;
const MAX_QUERY_BYTES: usize = 2048;
pub(crate) const DEFAULT_LIMIT: usize = 50;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
  Exact,
  Prefix,
  Partial,
  Regex,
  Distance,
  Bm25,
  Vector,
}

impl Method {
  pub fn name(self) -> &'static str {
    match self {
      Self::Exact => "exact",
      Self::Prefix => "prefix",
      Self::Partial => "partial",
      Self::Regex => "regex",
      Self::Distance => "distance",
      Self::Bm25 => "bm25",
      Self::Vector => "vector",
    }
  }
}

pub(crate) fn methods(
  request: &SearchRequest,
) -> Result<Vec<(Method, f64)>, String> {
  use Method::*;
  let Some(weights) = &request.methods else {
    return Ok(vec![
      (Exact, 1.0),
      (Prefix, 0.5),
      (Partial, 0.25),
    ]);
  };
  if weights.len() > 7 {
    return Err("too many methods".into());
  }
  let mut result = Vec::new();
  for (key, &weight) in weights {
    let method =
      [Exact, Prefix, Partial, Regex, Distance, Bm25, Vector]
        .into_iter()
        .find(|m| m.name() == key)
        .ok_or("unknown search method")?;
    if !weight.is_finite() || !(0.0..=100.).contains(&weight) {
      return Err("invalid method weight".into());
    }
    if weight > 0. {
      result.push((method, weight));
    }
  }
  if result.is_empty() {
    return Err("enable at least one search method".into());
  }
  Ok(result)
}

pub(crate) fn regex(pattern: &str) -> Result<Regex, String> {
  RegexBuilder::new(pattern)
    .case_insensitive(true)
    .size_limit(256 * 1024)
    .dfa_size_limit(128 * 1024)
    .nest_limit(32)
    .build()
    .map_err(|e| format!("invalid search regex: {e}"))
}

// Leaves are interned so a repeated condition cannot increase its score.
pub(crate) enum Expr {
  Term(usize),
  And(Vec<Expr>),
  Or(Vec<Expr>),
  Not(Box<Expr>),
}

#[derive(Default)]
pub(crate) struct Query<'a> {
  pub leaves: Vec<&'a str>,
  nodes: usize,
  bytes: usize,
}

impl<'a> Query<'a> {
  fn term(&mut self, text: &'a str) -> Result<Expr, String> {
    self.bytes = self.bytes.saturating_add(text.len());
    if text.len() > 256 || self.bytes > MAX_QUERY_BYTES {
      return Err("search term too long".into());
    }
    let text = text.trim();
    if normalize(text).is_empty() {
      return Err("empty search condition".into());
    }
    if let Some(i) = self.leaves.iter().position(|&s| s == text)
    {
      return Ok(Expr::Term(i));
    }
    if self.leaves.len() == MAX_TERMS {
      return Err("too many search terms".into());
    }
    self.leaves.push(text);
    Ok(Expr::Term(self.leaves.len() - 1))
  }

  fn expr(
    &mut self,
    cond: &'a Condition,
    depth: usize,
  ) -> Result<Expr, String> {
    self.nodes += 1;
    if depth > 8 || self.nodes > 64 {
      return Err("search condition too complex".into());
    }
    Ok(match cond {
      Condition::Term(s) => self.term(s)?,
      Condition::Not(c) => {
        Expr::Not(Box::new(self.expr(c, depth + 1)?))
      }
      Condition::Or(v) | Condition::And(v) => {
        if v.is_empty() || v.len() > MAX_TERMS {
          return Err("invalid search condition arity".into());
        }
        let children = v
          .iter()
          .map(|c| self.expr(c, depth + 1))
          .collect::<Result<_, _>>()?;
        if matches!(cond, Condition::Or(_)) {
          Expr::Or(children)
        } else {
          Expr::And(children)
        }
      }
    })
  }

  pub fn parse(
    request: &'a SearchRequest,
  ) -> Result<(Self, Expr), String> {
    let mut query = Self::default();
    if request.query.len() > MAX_QUERY_BYTES {
      return Err("query too long".into());
    }
    let expr = if let Some(c) = &request.condition {
      if !request.query.is_empty() {
        return Err("choose query or condition".into());
      }
      query.expr(c, 0)?
    } else {
      let mut terms = Vec::new();
      for text in request.query.split_whitespace() {
        if terms.len() == MAX_TERMS {
          return Err("too many search terms".into());
        }
        terms.push(query.term(text)?);
      }
      Expr::And(terms)
    };
    Ok((query, expr))
  }
}

/// Checks a request before dictionary loading or corpus reads. The caller
/// determines scope and whether the deployment has a usable dictionary.
pub fn validate_request(
  request: &SearchRequest,
  cross_scope: bool,
  has_dictionary: bool,
) -> Result<(), String> {
  for key in [request.book.as_ref(), request.workshop.as_ref()]
    .into_iter()
    .flatten()
  {
    uuid::Uuid::parse_str(key)
      .map_err(|_| "invalid scope UUID")?;
  }
  let mode =
    request.preprocess.as_deref().unwrap_or("whitespace");
  if !matches!(
    mode,
    "identity" | "whitespace" | "lines" | "lindera"
  ) {
    return Err("unknown search preprocessing".into());
  }
  if mode == "lindera" && !has_dictionary {
    return Err("missing dictionary".into());
  }
  let methods = methods(request)?;
  if cross_scope
    && (mode != "whitespace"
      || request.methods.iter().flat_map(|m| m.keys()).any(
        |k| {
          !matches!(k.as_str(), "exact" | "prefix" | "partial")
        },
      ))
  {
    return Err("unsupported cross-scope search".into());
  }
  if !matches!(
    request.sort.as_deref(),
    None | Some("tree" | "relevance")
  ) {
    return Err("unknown search sort".into());
  }
  if request.limit.is_some_and(|n| !(1..=200).contains(&n)) {
    return Err("invalid search result limit".into());
  }
  if request.fields.len() > FIELDS.len()
    || request
      .fields
      .iter()
      .any(|f| !FIELDS.contains(&f.as_str()))
    || request.kinds.len() > 3
  {
    return Err("invalid field or kind filter".into());
  }
  let (query, _) = Query::parse(request)?;
  if methods.iter().any(|(m, _)| *m == Method::Regex) {
    for term in query.leaves {
      regex(term)?;
    }
  }
  Ok(())
}
