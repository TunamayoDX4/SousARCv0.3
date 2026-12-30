//! Types shared by the public document adapter and its authenticated authority.
use crate::{DocumentHeader, Entry, Kind, User};
use serde::{Deserialize, Serialize};

pub mod batch;

/// Use the same scheme and space handling for dispatch and verification.
/// The caller still has to check header count and validate the credential.
pub fn bearer_token(value: &str) -> Option<&str> {
  let (scheme, value) = value.split_once(' ')?;
  let token = value.trim_start_matches(' ');
  (scheme.eq_ignore_ascii_case("Bearer")
    && !token.is_empty()
    && !token.bytes().any(|b| b.is_ascii_whitespace()))
  .then_some(token)
}

/// Budget for JSON mutation receipts, based on the configured document
/// request limit. A legacy MessagePack title can grow to six times its
/// original size through JSON escapes. Leave room for the receipt fields.
pub fn mutation_receipt_limit(
  document_request_limit: usize,
) -> usize {
  document_request_limit
    .saturating_mul(6)
    .saturating_add(1024)
}

/// The authority's Page creation receipt leaves room for the public adapter
/// to append the JSON field for its 11-character URL-safe document handle.
pub fn created_page_receipt_limit(
  document_request_limit: usize,
) -> usize {
  mutation_receipt_limit(document_request_limit)
    - b",\"document_handle\":\"00000000000\"".len()
}

#[derive(
  Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq,
)]
#[serde(rename_all = "lowercase")]
pub enum TargetKind {
  Book,
  Workshop,
}

impl TargetKind {
  /// Keep enclosing containers outside a Book grant out of public entries.
  pub fn project_entry(self, entry: &mut Entry) {
    if self == Self::Book {
      entry.workshop = None;
      if entry.kind == Kind::Book {
        entry.parent = None;
      }
    }
  }
}

#[derive(
  Clone, Debug, Serialize, Deserialize, PartialEq, Eq,
)]
#[serde(deny_unknown_fields)]
pub struct GrantTarget {
  pub kind: TargetKind,
  pub key: String,
}

/// Server-only request extension. Store guards are checked again on mutation.
#[derive(Clone, Debug)]
pub struct ExternalAccess {
  pub user: User,
  pub grant_id: String,
  /// URL-safe name of the personal token when browsing sessions are enabled.
  pub session_name: Option<String>,
  pub target: Option<GrantTarget>,
  pub read: bool,
  pub write: bool,
  /// Explicit permission for both image variants. Requires document read.
  pub images: bool,
  /// Effective permission for multi-document export, including the server switch.
  pub batch_export: bool,
  pub expires_at: u64,
  pub public_origin: String,
  /// Empty at the origin root, otherwise a canonical public mount.
  pub public_path: String,
  pub checks: Vec<(String, Option<Vec<u8>>)>,
}

impl ExternalAccess {
  pub fn public_base(&self) -> String {
    format!("{}{}", self.public_origin, self.public_path)
  }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Locator {
  pub url: Option<String>,
  pub key: Option<String>,
  pub workshop_key: Option<String>,
  pub book_key: Option<String>,
  pub kind: Option<Kind>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DocumentVersion {
  pub key: String,
  /// Optimistic editing revision.
  pub revision: String,
  /// Covers metadata and visibility changes as well as body updates.
  pub version: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DocumentSnapshot<D> {
  #[serde(flatten)]
  pub version: DocumentVersion,
  pub metadata: DocumentHeader,
  pub body: Option<D>,
}

/// A durable authored link in SSDF metadata. Document handles are temporary.
#[derive(
  Clone, Debug, Eq, PartialEq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct DocumentLink {
  pub href: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub label: Option<String>,
}

/// One direct relationship selected for a document navigation request.
#[derive(
  Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
  Hierarchy,
  Children,
  Siblings,
  Tags,
  TagMembers,
  SharedTags,
  OutgoingLinks,
  IncomingLinks,
}

pub mod browsing;
pub mod images;

mod hops;
pub use hops::{HopRange, Hops, default_max_relation_hops};

#[test]
fn bearer_dispatch_accepts_only_spaces_between_scheme_and_token()
 {
  for token in
    ["sarc_oauth_test", "sarc_mcp_test", "sarc_pat_test"]
  {
    for scheme in ["Bearer ", "bEaReR  ", "BEARER    "] {
      assert!(
        bearer_token(&format!("{scheme}{token}"))
          == Some(token)
      );
    }
  }
  for value in [
    "Basic abc",
    "Bearer",
    "Bearer  ",
    "Bearer\tabc",
    "Bearer \tabc",
    "Bearer abc def",
  ] {
    assert!(bearer_token(value).is_none());
  }
}
