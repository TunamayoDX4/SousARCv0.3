//! A bulk read is always scoped to an explicit selection.
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const MAX_DOCUMENTS: usize = 256;
pub const MAX_BYTES: usize = 32 * 1024 * 1024;

#[derive(
  Clone,
  Copy,
  Debug,
  Default,
  Deserialize,
  Serialize,
  Eq,
  PartialEq,
)]
#[serde(rename_all = "lowercase")]
pub enum Resolution {
  Source,
  #[default]
  Resolved,
}

/// Wire contract shared by browser and authenticated internal requests.
/// Exactly one of root (tree order) and keys (caller order) is required.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExportRequest {
  #[serde(skip_serializing_if = "Option::is_none")]
  pub root: Option<Uuid>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub keys: Option<Vec<Uuid>>,
  #[serde(default)]
  pub resolution: Resolution,
  #[serde(default)]
  pub strict: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
  pub stamp: String,
}
