use super::{posting_key, reader_hash};
use crate::catalog::{Catalog, entry_segment, parse_key};
use sha2::Digest;
use sousarc_model::Scope;
use std::collections::HashMap;
use uuid::Uuid;

// Multihop reads reuse one catalog address trie. An incoming lookup also
// needs the reverse posting digest, so extend the parent hash by one segment
// instead of repeatedly rebuilding deep breadcrumb strings.
#[derive(Default)]
pub(super) struct ReaderPaths {
  segments: Vec<HashMap<String, usize>>,
  endpoints: HashMap<usize, Option<Uuid>>,
  reverse: HashMap<Uuid, String>,
}

impl ReaderPaths {
  pub(super) fn build(
    catalog: &Catalog,
    user: &str,
    reverse_base: Option<&str>,
  ) -> Self {
    let mut paths = Self::default();
    paths.segments.push(HashMap::new());
    let mut hashes = Vec::new();
    if let Some(base) = reverse_base {
      hashes.push(reader_hash(base));
    }
    let mut intern = |parent: usize, segment: &str| {
      if segment.contains('/') {
        return None;
      }
      if let Some(node) = paths.segments[parent].get(segment) {
        return Some(*node);
      }
      let next = paths.segments.len();
      paths.segments[parent].insert(segment.to_owned(), next);
      paths.segments.push(HashMap::new());
      if reverse_base.is_some() {
        let mut hash = hashes[parent].clone();
        if parent != 0 {
          hash.update(b"/");
        }
        hash.update(segment.as_bytes());
        hashes.push(hash);
      }
      Some(next)
    };
    let global = intern(0, "@global");
    let mut workshops = HashMap::new();
    if user != "@global"
      && let Some(root) = intern(0, user)
    {
      for (key, ws) in &catalog.workshops {
        if let Some(node) = intern(root, &ws.id) {
          workshops.insert(*key, node);
        }
      }
    }
    let mut parents = HashMap::new();
    for (key, row) in catalog.visible() {
      let entry = &row.entry;
      let parent = if entry.scope == Some(Scope::Global) {
        global
      } else if let Some(id) = &entry.parent {
        parse_key(id).and_then(|id| parents.get(&id).copied())
      } else {
        entry
          .workshop
          .as_deref()
          .and_then(parse_key)
          .and_then(|id| workshops.get(&id).copied())
      };
      let Some(parent) = parent else { continue };
      let Some(node) = intern(parent, &entry_segment(entry))
      else {
        continue;
      };
      parents.insert(key, node);
      paths
        .endpoints
        .entry(node)
        .and_modify(|k| *k = None)
        .or_insert(Some(key));
    }
    if reverse_base.is_some() {
      for (&node, &key) in &paths.endpoints {
        if let Some(key) = key {
          paths
            .reverse
            .insert(key, posting_key(hashes[node].clone()));
        }
      }
    }
    paths
  }

  pub(super) fn reverse(&self, key: Uuid) -> Option<String> {
    self.reverse.get(&key).cloned()
  }

  pub(super) fn resolve(&self, address: &str) -> Option<Uuid> {
    let node =
      address.split('/').try_fold(0, |parent, s| {
        self.segments[parent].get(s).copied()
      })?;
    self.endpoints.get(&node).copied().flatten()
  }
}
