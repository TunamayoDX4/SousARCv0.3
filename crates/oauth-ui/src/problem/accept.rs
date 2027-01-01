use axum::http::{HeaderMap, header::ACCEPT};
use std::collections::{BTreeMap, HashMap};

/// Select the representation for a direct authorization error.
/// Missing, malformed or contradictory preferences fall back to JSON.
pub fn prefers_html(headers: &HeaderMap) -> bool {
  let Some(ranges) = ranges(headers) else {
    return false;
  };
  let (html, explicit_html) =
    preference(&ranges, mime::TEXT_HTML_UTF_8);
  let (json, explicit_json) =
    preference(&ranges, mime::APPLICATION_JSON);
  html > json
    || (html > 0
      && html == json
      && explicit_html
      && !explicit_json)
}

#[derive(Eq, Hash, PartialEq)]
struct MediaRange {
  kind: String,
  subtype: String,
  params: BTreeMap<String, String>,
}

#[derive(Eq, Ord, PartialEq, PartialOrd)]
enum Specificity {
  Any,
  Type,
  Exact,
}

// Resolve specificity before comparing weights. In particular, an exact
// rejection must survive a positive wildcard, regardless of field order.
fn preference(
  ranges: &HashMap<MediaRange, u16>,
  target: mime::Mime,
) -> (u16, bool) {
  let best = ranges
    .iter()
    .filter_map(|(range, &weight)| {
      let specificity =
        match (range.kind.as_str(), range.subtype.as_str()) {
          ("*", "*") => Specificity::Any,
          (k, "*") if target.type_() == k => Specificity::Type,
          (k, s)
            if target.type_() == k && target.subtype() == s =>
          {
            Specificity::Exact
          }
          _ => return None,
        };
      if !range.params.iter().all(|(name, value)| {
        target
          .get_param(name.as_str())
          .is_some_and(|v| v == value.as_str())
      }) {
        return None;
      }
      Some((specificity, range.params.len(), weight))
    })
    .max();
  best.map_or((0, false), |(specificity, _, weight)| {
    (weight, specificity == Specificity::Exact)
  })
}

fn ranges(
  headers: &HeaderMap,
) -> Option<HashMap<MediaRange, u16>> {
  let mut ranges = HashMap::new();
  for line in headers.get_all(ACCEPT) {
    let mut input = line.to_str().ok()?.trim();
    while !input.is_empty() {
      if !input.starts_with(',') {
        let (range, weight) = media_range(&mut input)?;
        if ranges
          .insert(range, weight)
          .is_some_and(|old| old != weight)
        {
          return None;
        }
      }
      if !input.is_empty() {
        input = input.strip_prefix(',')?.trim_start();
      }
    }
  }
  Some(ranges)
}

fn media_range(input: &mut &str) -> Option<(MediaRange, u16)> {
  let kind = token(input)?.to_ascii_lowercase();
  *input = input.strip_prefix('/')?;
  let subtype = token(input)?.to_ascii_lowercase();
  if kind == "*" && subtype != "*" {
    return None;
  }
  let mut params = BTreeMap::new();
  let mut weight = None;
  *input = input.trim_start();
  while let Some(rest) = input.strip_prefix(';') {
    *input = rest.trim_start();
    if input.is_empty() || input.starts_with([';', ',']) {
      continue;
    }
    let name = token(input)?.to_ascii_lowercase();
    *input = input.strip_prefix('=')?;
    if name == "q" {
      if weight.is_some() {
        return None;
      }
      weight = Some(qvalue(token(input)?)?);
    } else {
      let mut value = parameter_value(input)?;
      if name == "charset" {
        value.make_ascii_lowercase();
      }
      if params.insert(name, value).is_some() {
        return None;
      }
    }
    *input = input.trim_start();
  }
  Some((
    MediaRange {
      kind,
      subtype,
      params,
    },
    weight.unwrap_or(1000),
  ))
}

fn token<'a>(input: &mut &'a str) -> Option<&'a str> {
  let end = input
    .find(|ch: char| {
      !ch.is_ascii_alphanumeric()
        && !"!#$%&'*+-.^_`|~".contains(ch)
    })
    .unwrap_or(input.len());
  if end == 0 {
    return None;
  }
  let (value, rest) = input.split_at(end);
  *input = rest;
  Some(value)
}

// A quoted parameter can contain commas, semicolons and escaped quotes.
fn parameter_value(input: &mut &str) -> Option<String> {
  let Some(quoted) = input.strip_prefix('"') else {
    return Some(token(input)?.to_owned());
  };
  let mut chars = quoted.chars();
  let mut value = String::new();
  loop {
    match chars.next()? {
      '"' => {
        *input = chars.as_str();
        return Some(value);
      }
      '\\' => value.push(chars.next()?),
      ch => value.push(ch),
    }
  }
}

// RFC 9110 §12.4.2. Thousandths keep comparisons exact across spellings.
fn qvalue(value: &str) -> Option<u16> {
  let (whole, fraction) =
    value.split_once('.').unwrap_or((value, ""));
  let mut weight = match whole {
    "0" => 0,
    "1" => 1000,
    _ => return None,
  };
  if fraction.len() > 3 {
    return None;
  }
  for (digit, unit) in fraction.bytes().zip([100, 10, 1]) {
    if !digit.is_ascii_digit() {
      return None;
    }
    weight += u16::from(digit - b'0') * unit;
  }
  (weight <= 1000).then_some(weight)
}
