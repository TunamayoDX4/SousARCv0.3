//! The editor exchanges drafts, never partially written files, with the
//! standalone save operation and the deployment transaction.
pub(crate) mod draft;
use anyhow::Result;
use sousarc_layout::Role;
use std::path::PathBuf;

mod files;
mod operations;
pub(crate) use files::existing;
pub(crate) use operations::{deployment, manage};

#[derive(Clone, Eq, PartialEq)]
pub(crate) struct Source {
  pub role: Role,
  pub path: PathBuf,
  /// None on creation. Keep the original bytes to detect concurrent edits.
  pub original: Option<String>,
}

#[derive(Clone)]
pub(crate) struct Revision {
  pub source: Source,
  pub text: String,
}

impl Revision {
  pub fn changed(&self) -> bool {
    self.source.original.as_ref() != Some(&self.text)
  }
}

pub(crate) struct Review {
  /// Qualified field names, without secret values.
  pub changes: Vec<String>,
  /// Removing rejected unknown keys requires explicit approval.
  pub deletions: Vec<String>,
  /// Includes unchanged files, so all settings can be validated together.
  pub files: Vec<Revision>,
}

// Aliases come from the original document and stay fixed for one editing
// session. They are never substituted into the stored keys or values.
#[derive(Clone, Default)]
pub(crate) struct StorageLabels {
  aliases: std::collections::BTreeMap<String, String>,
  initial: Option<String>,
}

impl StorageLabels {
  fn label<'a>(&'a self, key: &'a str) -> &'a str {
    self.aliases.get(key).map_or_else(
      || crate::display::label(key),
      String::as_str,
    )
  }
}

pub(crate) enum Kind {
  /// Empty is allowed for optional settings.
  Text,
  /// A server origin or S3 endpoint, edited as a single URL.
  Url,
  /// The name of an environment variable, never the credential itself.
  Environment,
  /// Units to display outside the editable digits.
  Number(&'static str),
  /// Canonical true / false values, displayed as ENABLED / DISABLED.
  Boolean,
  /// The actual string value of each option.
  Choice(Vec<String>),
  StorageChoice {
    values: Vec<String>,
    labels: StorageLabels,
  },
  /// A SocketAddr, edited as IP and port separately.
  Socket,
  /// A destructive action on the draft only. Submit "remove" after
  /// confirmation. No data files are ever migrated or deleted here.
  Remove,
}

pub(crate) enum State {
  Stored,
  Defaulted,
  Required,
  Invalid,
  Conflict { authority: String, content: String },
}

pub(crate) struct Field {
  pub group: &'static str,
  pub label: String,
  pub key: String,
  pub hint: &'static str,
  pub kind: Kind,
  pub state: State,
  pub value: String,
}

impl Field {
  /// The key is a TOML path. Escaped segments may conceal control characters.
  fn display_key(&self) -> &str {
    if self.key.contains('\\') {
      crate::display::HIDDEN
    } else {
      crate::display::label(&self.key)
    }
  }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Tab {
  Common,
  Role(Role),
}

impl Tab {
  fn label(self) -> &'static str {
    match self {
      Self::Common => "共通",
      Self::Role(Role::Authority) => "権威",
      Self::Role(Role::Content) => "コンテンツ提供",
    }
  }
}

pub(crate) trait Form {
  fn tabs(&self) -> Vec<Tab>;
  fn fields(&self, tab: Tab) -> Vec<Field>;
  fn warnings(&self) -> Vec<String>;
  fn set(
    &mut self,
    tab: Tab,
    key: &str,
    value: &str,
  ) -> Result<()>;
  /// Produces a candidate, never writes to disk. Semantic validation is
  /// performed before asking for confirmation and again before saving.
  fn review(&self) -> Result<Review>;
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Decision<T = Vec<Revision>> {
  Back,
  Cancel,
  Accept(T),
}

pub(crate) mod editor;
