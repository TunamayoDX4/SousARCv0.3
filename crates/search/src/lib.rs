//! Storage-independent search request and evidence shared by HTTP and WebAssembly.
mod proximity;

use serde::{Deserialize, Serialize};
use sousarc_model::{Entry, Kind};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SearchRequest {
  pub query: String,
  pub condition: Option<Condition>,
  pub workshop: Option<String>,
  pub book: Option<String>,
  pub preprocess: Option<String>,
  pub methods: Option<BTreeMap<String, f64>>,
  pub fields: Vec<String>,
  pub kinds: Vec<Kind>,
  pub sort: Option<String>,
  pub limit: Option<usize>,
  pub explain: bool,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub context: Option<SearchContext>,
  pub resolution: Resolution,
}

/// Select the server projection before matching. Local snapshots always
/// contain the source projection.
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
#[serde(rename_all = "lowercase", try_from = "String")]
pub enum Resolution {
  #[default]
  Source,
  Resolved,
}

impl TryFrom<String> for Resolution {
  type Error = &'static str;

  fn try_from(value: String) -> Result<Self, Self::Error> {
    match value.as_str() {
      "source" => Ok(Self::Source),
      "resolved" => Ok(Self::Resolved),
      _ => Err("unknown search resolution"),
    }
  }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SearchContext {
  pub active_documents: Vec<String>,
  pub anchor_page: Option<String>,
  pub weights: RelationWeights,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RelationWeights {
  pub parent: u8,
  pub child: u8,
  pub tag: u8,
  pub link: u8,
}

impl Default for RelationWeights {
  fn default() -> Self {
    Self {
      parent: 10,
      child: 5,
      tag: 3,
      link: 1,
    }
  }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Condition {
  Term(String),
  And(Vec<Condition>),
  Or(Vec<Condition>),
  Not(Box<Condition>),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SearchDocument {
  pub entry: Entry,
  pub fragments: Vec<Fragment>,
  pub snippet: String,
  #[serde(default)]
  pub links: Vec<String>,
  #[serde(default)]
  pub tags: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fragment {
  /// Only resolved passages carry a host block key, never a source key.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub reference_key: Option<String>,
  /// For a ruby reading, the base fragment index and the UTF-8 byte offset
  /// of its annotated word. Normal text keeps the original wire format.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub reading_of: Option<(usize, usize)>,
  pub field: String,
  pub anchor: Option<String>,
  pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Token {
  pub surface: String,
  pub base_form: Option<String>,
  pub reading: Option<String>,
  pub part_of_speech: Option<String>,
  pub start: usize,
  pub end: usize,
}

pub trait Analyzer {
  fn analyze(&self, text: &str) -> Result<Vec<Token>, String>;
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SearchResponse {
  pub hits: Vec<SearchHit>,
  pub incomplete: bool,
}

/// Authority search output. The public adapter adds document handles.
#[derive(Debug, Serialize, Deserialize)]
pub struct SearchResponseWithNodes {
  #[serde(flatten)]
  pub response: SearchResponse,
  pub node_hits: Vec<NodeHit>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct NodeHit {
  pub document_key: String,
  /// Exact SSDF key, scoped by the document handle in the public API.
  pub node_handle: String,
  pub field: String,
  pub snippet: String,
  pub score: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SearchHit {
  pub entry: Entry,
  pub field: String,
  pub anchor: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub reference_key: Option<String>,
  pub snippet: String,
  pub score: f64,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub evidence: Vec<Evidence>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub proximity: Option<Proximity>,
}

#[derive(
  Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize,
)]
pub struct Proximity {
  pub anchor_distance: Option<usize>,
  pub active_distance: Option<usize>,
  pub anchor_strength: f64,
  pub active_strength: f64,
  pub bonus: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Evidence {
  pub method: String,
  pub term: String,
  pub field: String,
  pub anchor: Option<String>,
  pub fragment: usize,
  pub start: usize,
  pub end: usize,
  pub raw: f64,
  pub normalized: f64,
  pub contribution: f64,
}

mod engine;
mod matching;
mod plan;
mod profile;
mod text;

pub use engine::{run, run_with_nodes};
pub use plan::validate_request;
pub use profile::SearchProfile;
pub use text::normalize;

/// Sparse term-frequency vectors of normalized Unicode scalar unigrams and
/// adjacent bigrams, compared by cosine against the whole fragment.
pub const VECTOR_MODEL: &str = "character-ngram-tf-cosine-v1";
