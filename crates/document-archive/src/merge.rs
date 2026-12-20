//! Three-way merge after document and asset IDs have been remapped.
//! Only the keyed structure and digests are retained between transfers.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sousarc_ssdf::Document;
use std::{borrow::Cow, collections::BTreeMap};

mod body;
mod diff;
mod order;
#[cfg(test)]
mod tests;

#[derive(
  Debug, Clone, Serialize, Deserialize, PartialEq, Eq,
)]
pub struct Content {
  pub title: String,
  pub short_summary: Option<String>,
  pub overview_markdown: Option<String>,
  pub body: Option<Document>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Conflict {
  pub key: String,
  pub label: String,
  pub diff: Vec<Change>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Change {
  pub kind: &'static str,
  pub text: String,
}

type Hash = [u8; 32];

fn hash(value: &impl Serialize) -> Result<Hash> {
  Ok(Sha256::digest(serde_json::to_vec(value)?).into())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Base {
  title: Hash,
  short_summary: Hash,
  overview_markdown: Hash,
  body: Option<body::Body<Hash>>,
}

pub fn baseline(content: &Content) -> Result<Base> {
  Ok(Base {
    title: hash(&content.title)?,
    short_summary: hash(&content.short_summary)?,
    overview_markdown: hash(&content.overview_markdown)?,
    body: body::snapshot(content.body.as_ref())?,
  })
}

/// Return the preview and *all* conflicts, including those already
/// resolved. The caller checks the keys before allowing application.
pub fn resolve(
  base: &Base,
  current: &Content,
  incoming: &Content,
  choices: &BTreeMap<String, String>,
) -> Result<(Content, Vec<Conflict>)> {
  ensure!(
    choices
      .values()
      .all(|v| matches!(v.as_str(), "current" | "incoming")),
    "invalid merge choice"
  );
  let mut merge = Merge {
    choices,
    conflicts: vec![],
    budget: diff::BUDGET,
  };
  let content = Content {
    title: merge.field(
      "title",
      "タイトル",
      base.title,
      &current.title,
      &incoming.title,
      |s| s.as_str().into(),
    )?,
    short_summary: merge.field(
      "short_summary",
      "一言要約",
      base.short_summary,
      &current.short_summary,
      &incoming.short_summary,
      |s| s.as_deref().unwrap_or_default().into(),
    )?,
    overview_markdown: merge.field(
      "overview_markdown",
      "概要",
      base.overview_markdown,
      &current.overview_markdown,
      &incoming.overview_markdown,
      |s| s.as_deref().unwrap_or_default().into(),
    )?,
    body: merge.body(
      base.body.as_ref(),
      current.body.as_ref(),
      incoming.body.as_ref(),
    )?,
  };
  Ok((content, merge.conflicts))
}

struct Merge<'a> {
  choices: &'a BTreeMap<String, String>,
  conflicts: Vec<Conflict>,
  budget: usize,
}

impl Merge<'_> {
  /// A missing choice provisionally selects the current side.
  fn conflict(
    &mut self,
    key: String,
    label: String,
    current: &str,
    incoming: &str,
  ) -> bool {
    let take_incoming =
      self.choices.get(&key).is_some_and(|v| v == "incoming");
    self.conflicts.push(Conflict {
      key,
      label,
      diff: diff::changes(current, incoming, &mut self.budget),
    });
    take_incoming
  }

  fn field<T: Clone + Eq + Serialize>(
    &mut self,
    key: &str,
    label: &str,
    base: Hash,
    current: &T,
    incoming: &T,
    text: fn(&T) -> Cow<'_, str>,
  ) -> Result<T> {
    if current == incoming || hash(incoming)? == base {
      return Ok(current.clone());
    }
    if hash(current)? == base
      || self.conflict(
        key.into(),
        label.into(),
        &text(current),
        &text(incoming),
      )
    {
      Ok(incoming.clone())
    } else {
      Ok(current.clone())
    }
  }
}
