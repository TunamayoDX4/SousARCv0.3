use crate::{Analyzer, Token};
use std::ops::Range;
use unicode_normalization::{
  UnicodeNormalization,
  char::{
    canonical_combining_class, compose, decompose_compatible,
  },
};

/// Literal normalization shared with the persistent legacy prefix index.
pub fn normalize(text: &str) -> String {
  text
    .nfkc()
    .flat_map(char::to_lowercase)
    .collect::<String>()
    .trim()
    .to_owned()
}

struct Scalar {
  ch: char,
  source: Range<usize>,
}

/// The original UTF-8 cover of every normalized scalar. Compatibility
/// expansions share an origin. Canonical composition joins origins and
/// canonical ordering moves each mark together with its origin.
pub(crate) struct Mapped {
  pub value: String,
  offset: usize,
  origins: Vec<(usize, Range<usize>)>,
}

impl Mapped {
  pub fn for_mode(text: &str, mode: &str) -> Self {
    if mode == "raw" {
      Self {
        value: text.to_owned(),
        offset: 0,
        origins: Vec::new(),
      }
    } else {
      Self::new(text, 0)
    }
  }

  pub fn new(text: &str, offset: usize) -> Self {
    if text.is_ascii() {
      return Self {
        value: text.trim().to_ascii_lowercase(),
        offset: offset + text.len() - text.trim_start().len(),
        origins: Vec::new(),
      };
    }
    let mut scalars = Vec::new();
    for (i, ch) in text.char_indices() {
      decompose_compatible(ch, |part| {
        scalars.push(Scalar {
          ch: part,
          source: offset + i..offset + i + ch.len_utf8(),
        })
      });
    }
    // Stable order among equal combining classes.
    for marks in scalars
      .split_mut(|s| canonical_combining_class(s.ch) == 0)
    {
      marks.sort_by_key(|s| canonical_combining_class(s.ch));
    }
    let mut composed: Vec<Scalar> = Vec::new();
    let mut starter: Option<usize> = None;
    let mut last_class = 0;
    for scalar in scalars {
      let class = canonical_combining_class(scalar.ch);
      if let Some(i) = starter
        && (last_class == 0 || last_class < class)
        && let Some(ch) = compose(composed[i].ch, scalar.ch)
      {
        let base = &mut composed[i];
        base.ch = ch;
        base.source.start =
          base.source.start.min(scalar.source.start);
        base.source.end =
          base.source.end.max(scalar.source.end);
        continue;
      }
      if class == 0 {
        starter = Some(composed.len());
      }
      last_class = class;
      composed.push(scalar);
    }
    let mut value = String::new();
    let mut origins = Vec::new();
    let mut trimmed = (0, 0);
    for s in composed {
      for ch in s.ch.to_lowercase() {
        if value.is_empty() && ch.is_whitespace() {
          continue;
        }
        origins.push((value.len(), s.source.clone()));
        value.push(ch);
        if !ch.is_whitespace() {
          trimmed = (value.len(), origins.len());
        }
      }
    }
    value.truncate(trimmed.0);
    origins.truncate(trimmed.1);
    Self {
      value,
      origins,
      offset,
    }
  }

  pub fn range(&self, range: Range<usize>) -> Range<usize> {
    if self.origins.is_empty() {
      return self.offset + range.start
        ..self.offset + range.end;
    }
    let first =
      self.origins.partition_point(|(i, _)| *i < range.start);
    let last =
      self.origins.partition_point(|(i, _)| *i < range.end);
    if first == last {
      let point = self.origins.get(first).map_or_else(
        || self.origins.last().unwrap().1.end,
        |(_, r)| r.start,
      );
      return point..point;
    }
    let spans = &self.origins[first..last];
    spans.iter().fold(spans[0].1.clone(), |acc, (_, span)| {
      acc.start.min(span.start)..acc.end.max(span.end)
    })
  }
}

pub(crate) struct Word {
  pub surface: Mapped,
  pub aliases: Vec<String>,
  pub source: Range<usize>,
}

impl Word {
  pub fn forms(&self) -> impl Iterator<Item = &str> {
    std::iter::once(self.surface.value.as_str())
      .chain(self.aliases.iter().map(String::as_str))
  }
}

fn word(text: &str, source: Range<usize>) -> Word {
  Word {
    surface: Mapped::new(&text[source.clone()], source.start),
    aliases: vec![],
    source,
  }
}

pub(crate) fn words(
  text: &str,
  mode: &str,
  analyzer: Option<&dyn Analyzer>,
) -> Result<Vec<Word>, String> {
  if mode == "raw" {
    return Ok(if text.is_empty() {
      Vec::new()
    } else {
      vec![Word {
        surface: Mapped::for_mode(text, mode),
        aliases: Vec::new(),
        source: 0..text.len(),
      }]
    });
  }
  if mode == "lindera" {
    let tokens =
      analyzer.ok_or("missing dictionary")?.analyze(text)?;
    let mut result =
      Vec::with_capacity(tokens.len().min(text.len()));
    let mut prev = 0;
    let mut remaining =
      text.len().saturating_mul(16).saturating_add(1024);
    for Token {
      surface,
      base_form,
      reading,
      start,
      end,
      ..
    } in tokens
    {
      if start < prev
        || start >= end
        || text.get(start..end).is_none()
      {
        return Err("invalid analyzer token offsets".into());
      }
      prev = end;
      let mut token = word(text, start..end);
      for form in [Some(surface), base_form, reading]
        .into_iter()
        .flatten()
      {
        remaining = remaining
          .checked_sub(form.len())
          .ok_or("analyzer token forms exceed source budget")?;
        let value = normalize(&form);
        if !value.is_empty()
          && value != "*"
          && value != token.surface.value
          && !token.aliases.contains(&value)
        {
          token.aliases.push(value);
        }
      }
      result.push(token);
    }
    return Ok(result);
  }
  let parts: Box<dyn Iterator<Item = &str> + '_> = match mode {
    "identity" => Box::new(std::iter::once(text)),
    "lines" => Box::new(text.lines()),
    _ => Box::new(text.split_whitespace()),
  };
  Ok(
    parts
      .filter_map(|part| {
        let part = part.trim();
        if part.is_empty() {
          return None;
        }
        let start =
          part.as_ptr() as usize - text.as_ptr() as usize;
        Some(word(text, start..start + part.len()))
      })
      .collect(),
  )
}
