//! Authored references. No fetched text, cached output or access grants belong in this type.
use super::{
  NodeKey, deserialize_object, deserialize_present,
  nonblank_line,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

pub(crate) const MAX_EXPORTS: usize = 256;
pub(crate) const MAX_BLOCK_KEYS: usize = 128;

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct Export {
  pub id: String,
  pub name: String,
  #[serde(deserialize_with = "deserialize_object")]
  pub target: Target,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(
  tag = "kind",
  rename_all = "snake_case",
  deny_unknown_fields
)]
pub enum Target {
  Heading { key: String },
  Section { key: String },
  Table { key: String },
  Blocks { parent: String, keys: Vec<String> },
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(
  tag = "kind",
  rename_all = "snake_case",
  deny_unknown_fields
)]
pub enum Reference {
  Import {
    document: String,
    export_id: String,
  },
  Retrieve {
    document: String,
    #[serde(deserialize_with = "deserialize_object")]
    target: Target,
  },
  Index {
    #[serde(
      default,
      deserialize_with = "deserialize_present",
      skip_serializing_if = "Option::is_none"
    )]
    document: Option<String>,
    #[serde(
      default,
      deserialize_with = "deserialize_present",
      skip_serializing_if = "Option::is_none"
    )]
    open: Option<u8>,
  },
  Snippet(Snippet),
}

impl Reference {
  pub fn document(&self) -> Option<&str> {
    match self {
      Self::Import { document, .. }
      | Self::Retrieve { document, .. } => Some(document),
      Self::Index { document, .. } => document.as_deref(),
      Self::Snippet(s) => Some(&s.document),
    }
  }
}

#[derive(
  Clone,
  Copy,
  Debug,
  Default,
  PartialEq,
  Eq,
  Serialize,
  Deserialize,
)]
#[serde(rename_all = "snake_case", try_from = "String")]
pub enum Mode {
  #[default]
  Full,
  Headings,
  Sections,
}

fn optional_target<'de, D: Deserializer<'de>>(
  input: D,
) -> Result<Option<Target>, D::Error> {
  deserialize_object(input).map(Some)
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct Snippet {
  pub document: String,
  #[serde(
    default,
    deserialize_with = "optional_target",
    skip_serializing_if = "Option::is_none"
  )]
  pub target: Option<Target>,
  #[serde(
    default,
    deserialize_with = "deserialize_present",
    skip_serializing_if = "Option::is_none"
  )]
  pub mode: Option<Mode>,
  #[serde(
    default,
    deserialize_with = "deserialize_present",
    skip_serializing_if = "Option::is_none"
  )]
  pub query: Option<String>,
  #[serde(
    default,
    deserialize_with = "deserialize_present",
    skip_serializing_if = "Option::is_none"
  )]
  pub depth: Option<u8>,
  #[serde(
    default,
    deserialize_with = "deserialize_present",
    skip_serializing_if = "Option::is_none"
  )]
  pub lines: Option<u8>,
  #[serde(
    default,
    deserialize_with = "deserialize_present",
    skip_serializing_if = "Option::is_none"
  )]
  pub chars: Option<u16>,
  #[serde(
    default,
    deserialize_with = "deserialize_present",
    skip_serializing_if = "Option::is_none"
  )]
  pub keep_breaks: Option<bool>,
  #[serde(
    default,
    deserialize_with = "deserialize_present",
    skip_serializing_if = "Option::is_none"
  )]
  pub small_heading: Option<bool>,
}

impl TryFrom<String> for Mode {
  type Error = &'static str;

  fn try_from(value: String) -> Result<Self, Self::Error> {
    match value.as_str() {
      "full" => Ok(Self::Full),
      "headings" => Ok(Self::Headings),
      "sections" => Ok(Self::Sections),
      _ => Err("invalid SSDF snippet mode"),
    }
  }
}

fn validate_id(text: &str) -> Result<()> {
  let id = Uuid::parse_str(text)?;
  ensure!(
    id.get_variant() == uuid::Variant::RFC4122
      && id.get_version_num() == 7
      && id.to_string() == text,
    "expected canonical SSDF reference UUIDv7"
  );
  Ok(())
}

impl Export {
  pub(super) fn validate(&self) -> Result<()> {
    validate_id(&self.id)?;
    ensure!(
      nonblank_line(&self.name)
        && self.name.chars().count() <= 128,
      "invalid SSDF export name"
    );
    self.target.validate()
  }
}

impl Target {
  fn validate(&self) -> Result<()> {
    match self {
      Self::Heading { key }
      | Self::Section { key }
      | Self::Table { key } => {
        NodeKey::try_from(key.as_str())?;
      }
      Self::Blocks { parent, keys } => {
        ensure!(
          (1..=MAX_BLOCK_KEYS).contains(&keys.len()),
          "invalid SSDF block range length"
        );
        let mut seen =
          HashSet::from([NodeKey::try_from(parent.as_str())?]);
        for key in keys {
          ensure!(
            seen.insert(NodeKey::try_from(key.as_str())?),
            "duplicate SSDF block range key"
          );
        }
      }
    }
    Ok(())
  }
}

impl Reference {
  /// Check the authored selection without looking up another document.
  pub(crate) fn validate(&self) -> Result<()> {
    if let Some(document) = self.document() {
      validate_id(document)?;
    }
    match self {
      Self::Import { export_id, .. } => validate_id(export_id)?,
      Self::Retrieve { target, .. } => target.validate()?,
      Self::Index { open, .. } => {
        ensure!(
          open.is_none_or(|n| n <= 6),
          "invalid SSDF index open level"
        );
      }
      Self::Snippet(snippet) => snippet.validate()?,
    }
    Ok(())
  }

  pub(super) fn remap(
    &mut self,
    copies: &BTreeMap<Uuid, Uuid>,
  ) -> Result<()> {
    let document = match self {
      Self::Import { document, .. }
      | Self::Retrieve { document, .. }
      | Self::Index {
        document: Some(document),
        ..
      }
      | Self::Snippet(Snippet { document, .. }) => document,
      Self::Index { document: None, .. } => return Ok(()),
    };
    if let Some(copy) = copies.get(&Uuid::parse_str(document)?)
    {
      let replacement = copy.to_string();
      validate_id(&replacement)?;
      *document = replacement;
    }
    Ok(())
  }

  pub(super) fn marker(&self, key: Option<NodeKey>) -> String {
    let label = match self {
      Self::Import { .. } => "輸入",
      Self::Retrieve { .. } => "取寄",
      Self::Index { .. } => "目次",
      Self::Snippet(_) => "スニペット",
    };
    match key {
      Some(key) => format!("〔{label} {}〕", String::from(key)),
      None => format!("〔{label}〕"),
    }
  }
}

impl Snippet {
  fn validate(&self) -> Result<()> {
    let mode = self.mode.unwrap_or_default();
    if let Some(target) = &self.target {
      target.validate()?;
      ensure!(
        self.query.is_none()
          && self.depth.is_none()
          && matches!(
            (target, mode),
            (
              Target::Heading { .. },
              Mode::Headings | Mode::Sections
            ) | (Target::Table { .. }, Mode::Full)
          ),
        "invalid SSDF snippet target or options"
      );
    }
    ensure!(
      self
        .query
        .as_ref()
        .is_none_or(|query| mode != Mode::Full
          && query.chars().count() <= 256),
      "invalid SSDF snippet query"
    );
    ensure!(
      self.depth.is_none_or(|n| (1..=6).contains(&n))
        && self.lines.is_none_or(|n| (1..=60).contains(&n))
        && self.chars.is_none_or(|n| (1..=480).contains(&n)),
      "invalid SSDF snippet limits"
    );
    Ok(())
  }
}
