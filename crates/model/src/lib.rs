//! API で共有する文書メタデータ。共有キーの外部表現は UUID の文字列。
use serde::{Deserialize, Serialize};

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct User {
  pub key: String,
  pub id: String,
  pub display_name: String,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct Workshop {
  pub key: String,
  pub id: String,
  pub title: String,
}

#[derive(
  Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
  Book,
  Page,
  Tag,
}

#[derive(
  Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
  Global,
  Workshop,
  Book,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct Entry {
  pub key: String,
  pub kind: Kind,
  pub id: Option<String>,
  pub title: String,
  pub parent: Option<String>,
  pub workshop: Option<String>,
  pub scope: Option<Scope>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct DocumentCrumb {
  pub segment: String,
  pub entry: Option<Entry>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct DocumentHeader {
  pub entry: Entry,
  pub breadcrumbs: Vec<DocumentCrumb>,
  pub tags: Vec<Entry>,
  pub summary: Option<String>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct Tree {
  pub workshop: Workshop,
  pub entries: Vec<Entry>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct Hit {
  pub entry: Entry,
  pub field: String,
  pub anchor: Option<String>,
  pub snippet: String,
}
