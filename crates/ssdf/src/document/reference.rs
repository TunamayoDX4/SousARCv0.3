//! Authored references. No fetched text, cached output or access grants belong in this type.
use super::{
  NodeKey, deserialize_object, deserialize_present,
  nonblank_line,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct OwnerCell {
  pub key: String,
  pub row: u32,
  pub col: u32,
  pub rowspan: u32,
  pub colspan: u32,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
  pub key: String,
  pub offset: u32,
}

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
  Heading {
    key: String,
  },
  Section {
    key: String,
  },
  Table {
    key: String,
  },
  Blocks {
    parent: String,
    keys: Vec<String>,
  },
  Row {
    table: String,
    keys: Vec<String>,
  },
  Rect {
    table: String,
    width: u32,
    height: u32,
    #[serde(deserialize_with = "super::deserialize_nodes")]
    owners: Vec<OwnerCell>,
  },
  Cell {
    table: String,
    key: String,
  },
  Range {
    parent: String,
    #[serde(deserialize_with = "deserialize_object")]
    start: Endpoint,
    #[serde(deserialize_with = "deserialize_object")]
    end: Endpoint,
  },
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
    #[serde(
      default,
      deserialize_with = "deserialize_present",
      skip_serializing_if = "Option::is_none"
    )]
    basis: Option<String>,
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
  pub fn inline(&self) -> bool {
    matches!(self, Self::Cell { .. } | Self::Range { .. })
  }
  pub fn partial(&self) -> bool {
    self.inline()
      || matches!(self, Self::Row { .. } | Self::Rect { .. })
  }
  fn validate(&self) -> Result<()> {
    super::grid_target::validate(self)?;
    match self {
      Self::Cell { table, key } => {
        NodeKey::try_from(table.as_str())?;
        NodeKey::try_from(key.as_str())?;
        ensure!(key != table, "invalid cell key");
      }
      Self::Rect {
        table,
        width,
        height,
        owners,
      } => {
        NodeKey::try_from(table.as_str())?;
        let area = u64::from(*width) * u64::from(*height);
        ensure!(
          (1..=65536).contains(&area)
            && !owners.is_empty()
            && owners.len() as u64 <= area,
          "invalid rectangle dimensions"
        );
      }
      Self::Row { table, keys } => {
        let mut seen =
          HashSet::from([NodeKey::try_from(table.as_str())?]);
        ensure!(
          (1..=65536).contains(&keys.len()),
          "invalid row range"
        );
        for k in keys {
          ensure!(
            seen.insert(NodeKey::try_from(k.as_str())?),
            "duplicate row"
          );
        }
      }
      Self::Range { parent, start, end } => {
        for k in [parent, &start.key, &end.key] {
          NodeKey::try_from(k.as_str())?;
        }
        ensure!(
          parent != &start.key
            && parent != &end.key
            && (start.key != end.key
              || start.offset < end.offset),
          "invalid text range"
        );
      }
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
  pub fn partial(&self) -> bool {
    match self {
      Self::Retrieve { target, .. }
      | Self::Snippet(Snippet {
        target: Some(target),
        ..
      }) => target.partial(),
      _ => false,
    }
  }
  /// Check the authored selection without looking up another document.
  pub(crate) fn validate(&self) -> Result<()> {
    if let Some(document) = self.document() {
      validate_id(document)?;
    }
    match self {
      Self::Import { export_id, .. } => validate_id(export_id)?,
      Self::Retrieve { target, basis, .. } => {
        target.validate()?;
        ensure!(
          match (target, basis) {
            (Target::Range { .. }, Some(s)) =>
              s.len() == 64
                && s.bytes().all(|b| b.is_ascii_digit()
                  || (b'a'..=b'f').contains(&b)),
            (Target::Range { .. }, None) | (_, Some(_)) =>
              false,
            _ => true,
          },
          "invalid retrieval basis"
        );
      }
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
            ) | (
              Target::Table { .. } | Target::Row { .. },
              Mode::Full
            )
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
