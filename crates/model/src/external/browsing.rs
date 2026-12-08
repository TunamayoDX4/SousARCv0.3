//! Wire types shared by public adapters and the browsing-session authority.
use super::super::Kind;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowseScope {
  Document,
  #[default]
  Subtree,
  Global,
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StartSession {
  pub idle_seconds: Option<u64>,
}

#[derive(
  Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize,
)]
#[serde(rename_all = "snake_case")]
pub enum CursorAction {
  Open,
  FirstChild,
  Parent,
  Back,
  Forward,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MoveCursor {
  pub action: CursorAction,
  pub base_revision: u64,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub key: Option<Uuid>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub url: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub handle: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub heading_id: Option<Uuid>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BrowsePosition {
  pub key: Uuid,
  pub kind: Kind,
  pub title: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub heading_id: Option<Uuid>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub node_handle: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub snippet: Option<BrowseSnippet>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub handle: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BrowseSnippet {
  #[serde(rename = "type")]
  pub kind: String,
  pub text: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BrowseSession {
  pub session_code: String,
  pub revision: u64,
  pub idle_seconds: u64,
  pub expires_at: u64,
  pub current: Option<BrowsePosition>,
  pub can_back: bool,
  pub can_forward: bool,
}
