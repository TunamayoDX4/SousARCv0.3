//! Authored references. No fetched text, cached output or access grants belong in this type.
use super::{deserialize_object, deserialize_present};
use serde::{Deserialize, Deserializer, Serialize};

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
#[serde(rename_all = "snake_case")]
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
