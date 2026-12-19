//! Image descriptions are local to a document. A grant is checked at every
//! read, including when a client follows an earlier link.
use serde::{Deserialize, Serialize};

#[derive(
  Debug,
  Clone,
  Copy,
  Default,
  PartialEq,
  Eq,
  Serialize,
  Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum ImageVariant {
  #[default]
  Vision,
  Stored,
}

impl ImageVariant {
  pub fn as_str(self) -> &'static str {
    match self {
      Self::Vision => "vision",
      Self::Stored => "stored",
    }
  }
}

pub const VISION_MAX_BYTES: usize = 2 * 1024 * 1024;

/// Revisions are emitted as canonical decimal strings, including "0".
pub fn valid_revision(value: &str) -> bool {
  value
    .parse::<u64>()
    .is_ok_and(|n| n.to_string() == value)
}

/// Parameters for one image read on both sides of the mTLS boundary.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageQuery {
  pub revision: String,
  #[serde(default)]
  pub variant: ImageVariant,
}

/// Check the catalog for visible insertions without fetching any bytes.
/// Request and response contain document-local node handles only.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageNodes {
  pub revision: String,
  pub nodes: Vec<String>,
}

/// Keep each private QUERY within the existing 128 KiB request budget.
pub const IMAGE_NODE_BATCH: usize = 4096;
