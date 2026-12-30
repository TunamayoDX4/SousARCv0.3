//! Saved, authored links only. Never follow references or formula output.
use super::{Block, Document, Inline, Node, NodeKey};
use crate::document::{Body, internal_address};
use anyhow::Result;
use std::collections::HashSet;
use uuid::Uuid;

impl Document {
  /// Decode with the usual storage limits and validation. On invalid
  /// legacy data, report malformed internal links only if the structure
  /// and all source identities are sound. Never return an invalid body.
  pub fn unpack_for_inspection(
    bytes: &[u8],
    limit: usize,
    malformed: impl FnMut(String, String),
  ) -> Result<Self> {
    Self::unpack_for_inspection_sized(bytes, limit, malformed).0
  }

  /// Account for the actual expansion even if validation fails. Only
  /// charge the full allowance when expansion itself could not finish.
  pub fn unpack_for_inspection_sized(
    bytes: &[u8],
    limit: usize,
    malformed: impl FnMut(String, String),
  ) -> (Result<Self>, usize) {
    let expanded = match crate::storage::expand(bytes, limit) {
      Ok(bytes) => bytes,
      Err(error) => return (Err(error), limit),
    };
    (
      Self::inspect_expanded(&expanded, malformed),
      expanded.len(),
    )
  }

  fn inspect_expanded(
    bytes: &[u8],
    mut malformed: impl FnMut(String, String),
  ) -> Result<Self> {
    let mut body: Body = crate::msgpack::object(bytes)?;
    if let Err(error) = body.validate(true) {
      if body.validate(false).is_ok() {
        walk(
          Node::Block(&body.root),
          None,
          &mut |section, key, address| {
            // Match the health scan's UUIDv7 check even when a
            // different malformed link prevented normal decoding.
            if !internal_address(address).is_ok_and(
              |(id, _)| {
                id.get_version_num() == 7
                  && id.get_variant() == uuid::Variant::RFC4122
              },
            ) {
              malformed(section.into(), key.into());
            }
          },
        );
      }
      return Err(error);
    }
    Ok(Self(body))
  }

  /// Enclosing section, link key, destination document and optional anchor,
  /// in source order. A single wrapper can contain many styled text runs.
  pub fn visit_body_internal_links(
    &self,
    mut visit: impl FnMut(String, String, Uuid, Option<String>),
  ) {
    walk(
      Node::Block(&self.0.root),
      None,
      &mut |section, key, address| {
        let (document, suffix) =
          internal_address(address).expect("validated link");
        visit(
          section.into(),
          key.into(),
          document,
          suffix.strip_prefix('#').map(str::to_owned),
        );
      },
    );
  }

  /// Only these authored destinations are navigable by a normal link.
  pub fn link_anchors(&self) -> HashSet<String> {
    fn collect(node: Node<'_>, anchors: &mut HashSet<String>) {
      match node {
        Node::Block(Block::Section { .. }) => {
          anchors.insert(node.descriptor().0.into());
        }
        Node::Block(Block::Table { .. }) => {
          anchors.insert(node.descriptor().0.into());
          return;
        }
        Node::Block(Block::Paragraph { .. }) => return,
        _ => {}
      }
      for child in node.children() {
        collect(child, anchors);
      }
    }
    let mut anchors = HashSet::new();
    collect(Node::Block(&self.0.root), &mut anchors);
    anchors
  }
}

fn walk(
  node: Node<'_>,
  mut section: Option<NodeKey>,
  visit: &mut impl FnMut(NodeKey, NodeKey, &str),
) {
  match node {
    Node::Block(Block::Section { anchor, .. }) => {
      section = *anchor
    }
    Node::Inline(Inline::Link { href, .. }) => {
      if let Some(address) = href.strip_prefix("sarcdoc:") {
        visit(
          section.expect("root section"),
          node.descriptor().0,
          address,
        );
      }
      return;
    }
    _ => {}
  }
  for child in node.children() {
    walk(child, section, visit);
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn malformed_links_do_not_bypass_validation_or_the_byte_limit()
   {
    let bad = json!({"schema_version":9,"doc-root":{"type":"section","anchor":"AAAAAAAAAAE",
    "heading":{"level":1,"title":"Old"},"children":[
      {"type":"paragraph","key":"AAAAAAAAAAI","children":[
        {"type":"link","key":"AAAAAAAAAAM","href":"sarcdoc:broken","children":[]},
        {"type":"link","key":"AAAAAAAAAAQ","href":"sarcdoc:01900123-4567-7000-8000-000000000001#bad","children":[]},
        {"type":"link","key":"AAAAAAAAAAU","href":"sarcdoc:00000000-0000-0000-0000-000000000000","children":[]},
        {"type":"link","key":"AAAAAAAAAAY","href":"sarcdoc:01900123-4567-7000-8000-000000000001","children":[]}
      ]}
    ]}});
    let bytes = rmp_serde::to_vec_named(&bad).unwrap();
    let packed = zstd::bulk::compress(&bytes, 3).unwrap();
    assert!(crate::unpack(&packed, bytes.len()).is_err());
    let mut found = Vec::new();
    for limit in [bytes.len() - 1, bytes.len()] {
      assert!(
        Document::unpack_for_inspection(
          &packed,
          limit,
          |anchor, key| found.push((anchor, key))
        )
        .is_err()
      );
      if limit < bytes.len() {
        assert!(found.is_empty());
      }
    }
    assert!(
      found
        == [
          ("AAAAAAAAAAE".into(), "AAAAAAAAAAM".into()),
          ("AAAAAAAAAAE".into(), "AAAAAAAAAAQ".into()),
          ("AAAAAAAAAAE".into(), "AAAAAAAAAAU".into())
        ]
    );
  }
}
