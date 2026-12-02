use crate::{Entry, Workshop};
use serde::{Deserialize, Serialize};

#[derive(
  Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum TransferMode {
  Copy,
  Cut,
}

/// The target is the clicked tree row, or None for WorkShop background.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransferTarget {
  #[serde(deserialize_with = "super::enum_name")]
  pub mode: TransferMode,
  pub source_key: String,
  pub workshop_key: String,
  #[serde(deserialize_with = "Option::deserialize")]
  pub target_key: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
  tag = "action",
  rename_all = "snake_case",
  deny_unknown_fields
)]
pub enum LibraryCommand {
  CreateWorkshop {
    request_id: String,
    title: String,
    id: String,
  },
  CreateBook {
    request_id: String,
    workshop_key: String,
    title: String,
    id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    short_summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    overview_markdown: Option<String>,
  },
  CreateTag {
    request_id: String,
    workshop_key: String,
    #[serde(deserialize_with = "Option::deserialize")]
    book_key: Option<String>,
    title: String,
    id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    short_summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    overview_markdown: Option<String>,
  },
  CheckPaste {
    target: TransferTarget,
  },
  Paste {
    request_id: String,
    target: TransferTarget,
    revision: String,
  },
  CheckDelete {
    key: String,
  },
  Delete {
    request_id: String,
    key: String,
    revision: String,
  },
  ListDeleted {
    workshop_key: String,
  },
  Restore {
    request_id: String,
    key: String,
    revision: String,
  },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeletedItem {
  pub entry: Entry,
  pub count: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LibraryResult {
  pub entry: Option<Entry>,
  pub workshop: Option<Workshop>,
  pub revision: String,
  pub count: usize,
  pub deleted: Vec<DeletedItem>,
}
