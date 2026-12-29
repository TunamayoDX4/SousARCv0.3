//! The editor exchanges drafts, never partially written files, with the
//! standalone save operation and the deployment transaction.
pub(crate) mod draft;
use anyhow::{Context, Result, bail};
use sousarc_config::Inspection;
use sousarc_layout::Role;
use std::path::PathBuf;

mod files;
mod operations;
pub(crate) use files::existing;
pub(crate) use operations::{deployment, manage};

/// Compare only the two browser-facing endpoints. The listeners and
/// the internal mTLS destination may have different names and ports.
pub(crate) fn validate_public_url(
  authority: &Inspection,
  content: &Inspection,
) -> Result<()> {
  let public = authority
    .public_url
    .as_ref()
    .context("権威側の公開 URL がありません。")?;
  if public.matches_content(content.public_url.as_ref()) {
    return Ok(());
  }
  if content
    .public_url
    .as_ref()
    .is_some_and(|url| url.origin_url() != public.origin_url())
  {
    bail!(
      "content.public_url と auth.public_origin の公開オリジンが不一致です。ホスト名とポートを確認してください。"
    );
  }
  bail!(
    "content.public_url と auth.public_path の配置パスが不一致です。直下では auth.public_path を省略してください。"
  );
}

pub(crate) fn public_url_guidance(role: Role) -> &'static str {
  match role {
    Role::Authority => {
      "公開 URL の照合。配信側の content.public_url を auth.public_origin と auth.public_path に合わせてください。直下なら content.public_url を省略できます。"
    }
    Role::Content => {
      "公開 URL の照合。権威側では content.public_url のオリジンを auth.public_origin に、末尾の / を除いたパスを auth.public_path に設定してください。直下では auth.public_path を省略します。"
    }
  }
}

pub(crate) fn report_single_service(files: &[Revision]) {
  if let [file] = files {
    println!(
      "未確認  {}",
      public_url_guidance(file.source.role)
    );
  }
}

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
  /// Qualified field names and proposed public URL/path edits, without secrets.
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
  /// Only optional URLs can be removed by confirming an empty input.
  Url { optional: bool },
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
