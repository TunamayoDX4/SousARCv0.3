//! Storage-independent search request and evidence shared by HTTP and WebAssembly.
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
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fragment {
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

#[derive(Debug, Serialize, Deserialize)]
pub struct SearchHit {
  pub entry: Entry,
  pub field: String,
  pub anchor: Option<String>,
  pub snippet: String,
  pub score: f64,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub evidence: Vec<Evidence>,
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

pub use engine::run;
pub use plan::validate_request;
pub use profile::SearchProfile;
pub use text::normalize;

/// Sparse term-frequency vectors of normalized Unicode scalar unigrams and
/// adjacent bigrams, compared by cosine against the whole fragment.
pub const VECTOR_MODEL: &str = "character-ngram-tf-cosine-v1";
