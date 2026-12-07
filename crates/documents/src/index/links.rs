//! Forward postings keep each authored target and its occurrences. Reverse
//! postings use the literal document key or a digest of the reader origin and
//! address. Moving or renaming a target never requires rewriting its sources.

mod paths;
use paths::ReaderPaths;

use super::{
  Catalog, Document, EntryRow, Namespace, decode, encode,
  visit_index,
};
use crate::external::{
  canonical_key, https_read_path, permits,
};
use anyhow::{Context, Result};
use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sousarc_model::{Scope, external::ExternalAccess};
use sousarc_ssdf::{
  visit_body_link_hrefs, visit_overview_link_hrefs,
};
use sousarc_store::{Record, SharedStore};
use std::collections::{HashMap, HashSet};
use url::Url;
use uuid::Uuid;

#[derive(Eq, PartialEq, Hash, Serialize, Deserialize)]
enum Target {
  Document(Uuid),
  Reader { origin: String, address: String },
}

impl Target {
  fn parse(href: &str) -> Option<(Self, Option<String>)> {
    if let Some(id) = href.strip_prefix("sarcdoc:") {
      let (key, anchor) = match id.split_once('#') {
        Some((key, anchor)) => {
          if anchor.len() != 11
            || URL_SAFE_NO_PAD
              .decode_slice(anchor, &mut [0; 8])
              .ok()?
              != 8
          {
            return None;
          }
          (key, Some(anchor.to_owned()))
        }
        None => (id, None),
      };
      return Some((
        Self::Document(canonical_key(key)?),
        anchor,
      ));
    }
    let authority =
      href.strip_prefix("https://")?.split_once('/')?.0;
    let origin =
      reader_origin(&format!("https://{authority}"))?;
    let address = https_read_path(href, &origin)?;
    Some((Self::Reader { origin, address }, None))
  }

  fn index_key(&self) -> String {
    match self {
      Self::Document(key) => key.to_string(),
      Self::Reader { origin, address } => {
        let mut hash = Sha256::new();
        hash.update(origin.as_bytes());
        hash.update([0]);
        hash.update(address.as_bytes());
        format!(
          "url-{}",
          URL_SAFE_NO_PAD.encode(hash.finalize())
        )
      }
    }
  }
}

fn reader_origin(url: &str) -> Option<String> {
  let url = Url::parse(url).ok()?;
  (url.scheme() == "https")
    .then(|| url.origin().ascii_serialization())
}

#[derive(Serialize)]
struct Occurrence {
  node: Option<String>,
  anchor: Option<String>,
}

#[derive(Serialize)]
struct Posting {
  target: Target,
  occurrences: Vec<Occurrence>,
}

// Relation reads skip decoding the authored occurrences.
#[derive(Deserialize)]
struct Destination {
  target: Target,
}

#[derive(Default)]
struct Postings(HashMap<Target, Vec<Occurrence>>);

impl Postings {
  fn add(&mut self, href: &str, node: Option<String>) {
    if let Some((target, anchor)) = Target::parse(href) {
      self
        .0
        .entry(target)
        .or_default()
        .push(Occurrence { node, anchor });
    }
  }

  fn append(
    &mut self,
    out: &mut Vec<Record>,
    prefix: &str,
    source: Uuid,
    field: &str,
  ) -> Result<()> {
    for (target, occurrences) in self.0.drain() {
      let id = target.index_key();
      out.push((
        format!("{prefix}!out/{source}/{field}/{id}"),
        encode(&Posting {
          target,
          occurrences,
        })?,
      ));
      out.push((
        format!("{prefix}!in/{id}/{source}/{field}"),
        Vec::new(),
      ));
    }
    Ok(())
  }
}

pub(super) fn append_records(
  records: &mut Vec<Record>,
  namespace: Namespace,
  source: Uuid,
  row: &EntryRow,
  body: Option<&Document>,
) -> Result<()> {
  let prefix = namespace.index();
  let mut postings = Postings::default();
  if let Some(body) = body {
    visit_body_link_hrefs(body, |href, node| {
      postings.add(href, node)
    });
    postings.append(records, &prefix, source, "body")?;
    for link in body.explicit_links() {
      postings.add(&link.href, None);
    }
    postings.append(records, &prefix, source, "explicit")?;
  }
  if let Some(markdown) = &row.overview_markdown {
    visit_overview_link_hrefs(markdown, |href| {
      postings.add(href, None)
    });
    postings.append(records, &prefix, source, "overview")?;
  }
  Ok(())
}

fn reader_address(
  catalog: &Catalog,
  user_id: &str,
  row: &EntryRow,
) -> Option<String> {
  let crumbs = catalog.breadcrumbs(user_id, &row.entry);
  // The locator compares whole segments with path.split('/').
  if crumbs.iter().any(|crumb| crumb.segment.contains('/')) {
    return None;
  }
  let address = crumbs
    .into_iter()
    .map(|crumb| crumb.segment)
    .collect::<Vec<_>>()
    .join("/");
  Some(address)
}

// Walk the catalog once in its parent-before-child order. Intern just the
// prefixes referenced by this source, so even deep trees and repeated paths
// do not require rebuilding full ancestor addresses per catalog row.
fn resolve_paths(
  catalog: &Catalog,
  user_id: &str,
  paths: &HashSet<String>,
  found: &mut HashSet<Uuid>,
) {
  if paths.is_empty() {
    return;
  }
  let mut segments = HashMap::new();
  let mut destinations = HashMap::new();
  let max_segments =
    catalog.visible().count().saturating_add(2);
  for path in paths {
    let Some((root, _)) = path.split_once('/') else {
      continue;
    };
    if (root != user_id && root != "@global")
      || path
        .split('/')
        .take(max_segments.saturating_add(1))
        .count()
        > max_segments
    {
      continue;
    }
    let mut parent = 0;
    for segment in path.split('/') {
      let next = segments.len() + 1;
      parent =
        *segments.entry((parent, segment)).or_insert(next);
    }
    destinations.insert(parent, (0usize, None));
  }

  let user_root = segments.get(&(0, user_id));
  let global_root = segments.get(&(0, "@global"));
  let mut parents = HashMap::new();
  for (key, row) in catalog.visible() {
    let parent = if row.entry.scope == Some(Scope::Global) {
      global_root
    } else if let Some(id) = &row.entry.parent {
      super::parse_key(id)
        .and_then(|parent| parents.get(&parent))
    } else {
      // The locator reserves @global as a root even for a legacy user ID.
      user_root.filter(|_| user_id != "@global").and_then(
        |root| {
          let ws = catalog.workshops.get(&super::parse_key(
            row.entry.workshop.as_deref()?,
          )?)?;
          segments.get(&(*root, ws.id.as_str()))
        },
      )
    };
    let Some(&parent) = parent else { continue };
    let fallback;
    let segment =
      match row.entry.id.as_deref().filter(|s| !s.is_empty()) {
        Some(id) => id,
        None => {
          fallback = format!("@{key}");
          &fallback
        }
      };
    if let Some(&node) = segments.get(&(parent, segment)) {
      parents.insert(key, node);
      if let Some((count, candidate)) =
        destinations.get_mut(&node)
      {
        *count += 1;
        *candidate = Some(key);
      }
    }
  }
  // Uniqueness precedes grant filtering, as in Catalog::at_address.
  found.extend(
    destinations
      .into_values()
      .filter_map(|(count, key)| key.filter(|_| count == 1)),
  );
}

pub(crate) struct LinkTraversal<'a> {
  store: &'a SharedStore,
  owner: Uuid,
  catalog: &'a Catalog,
  access: &'a ExternalAccess,
  incoming: bool,
  origin: Option<String>,
  // A direct request resolves only the reader paths in its single posting
  // list. Traversals lazily build the reusable lookup on first reader use.
  multihop: bool,
  paths: Option<ReaderPaths>,
  resolved: HashMap<String, Option<Uuid>>,
}

impl<'a> LinkTraversal<'a> {
  pub(crate) fn new(
    store: &'a SharedStore,
    owner: Uuid,
    catalog: &'a Catalog,
    access: &'a ExternalAccess,
    incoming: bool,
  ) -> Self {
    Self {
      store,
      owner,
      catalog,
      access,
      incoming,
      origin: reader_origin(&access.public_origin),
      multihop: true,
      paths: None,
      resolved: HashMap::new(),
    }
  }

  pub(crate) async fn neighbors<E: From<anyhow::Error>>(
    &mut self,
    key: Uuid,
    charge: impl FnMut() -> Result<(), E>,
  ) -> Result<HashSet<Uuid>, E> {
    if !self.access.read
      || !permits(self.catalog, self.access, key)
    {
      return Ok(HashSet::new());
    }
    let row = self
      .catalog
      .entry(key)
      .context("missing link endpoint")?;
    if self.incoming {
      self.incoming_sources(key, row, charge).await
    } else {
      self.outgoing_targets(key, row, charge).await
    }
  }

  async fn incoming_sources<E: From<anyhow::Error>>(
    &mut self,
    key: Uuid,
    row: &EntryRow,
    mut charge: impl FnMut() -> Result<(), E>,
  ) -> Result<HashSet<Uuid>, E> {
    let mut found = HashSet::new();
    let (catalog, access, owner) =
      (self.catalog, self.access, self.owner);
    let mut targets = vec![key.to_string()];
    if let Some(origin) = self.origin.as_deref() {
      let reader = if self.multihop {
        self
          .paths
          .get_or_insert_with(|| {
            ReaderPaths::build(
              catalog,
              &access.user.id,
              origin,
              true,
            )
          })
          .reverse(key)
      } else {
        reader_address(catalog, &access.user.id, row)
          .filter(|address| {
            catalog
              .at_address(&access.user.id, address)
              .is_some_and(|(id, _)| id == key)
          })
          .map(|address| {
            Target::Reader {
              origin: origin.to_owned(),
              address,
            }
            .index_key()
          })
      };
      targets.extend(reader);
    }
    for id in targets {
      for ns in [Namespace::Owner(owner), Namespace::Global] {
        visit_index(
          self.store,
          &format!("{}!in/{id}/", ns.index()),
          |suffix, _| {
            charge()?;
            let (source, _) = suffix
              .split_once('/')
              .context("invalid reverse link posting")?;
            if let Some(source) = canonical_key(source)
              && catalog
                .entry(source)
                .is_some_and(|row| row.namespace(owner) == ns)
              && source != key
              && permits(catalog, access, source)
            {
              found.insert(source);
            }
            Ok::<_, E>(())
          },
        )
        .await?;
      }
    }
    Ok(found)
  }

  async fn outgoing_targets<E: From<anyhow::Error>>(
    &mut self,
    key: Uuid,
    row: &EntryRow,
    mut charge: impl FnMut() -> Result<(), E>,
  ) -> Result<HashSet<Uuid>, E> {
    let mut found = HashSet::new();
    let catalog = self.catalog;
    let access = self.access;
    let mut direct_paths = HashSet::new();
    let prefix = format!(
      "{}!out/{key}/",
      row.namespace(self.owner).index()
    );
    visit_index(self.store, &prefix, |_, bytes| {
      charge()?;
      match decode::<Destination>(bytes)?.target {
        Target::Document(id) => {
          found.insert(id);
        }
        Target::Reader {
          origin: stored,
          address,
        } if Some(&stored) == self.origin.as_ref() => {
          if self.multihop {
            let paths = self.paths.get_or_insert_with(|| {
              ReaderPaths::build(
                catalog,
                &access.user.id,
                &stored,
                false,
              )
            });
            let id =
              self.resolved.entry(address).or_insert_with_key(
                |address| paths.resolve(address),
              );
            found.extend(*id);
          } else {
            direct_paths.insert(address);
          }
        }
        _ => {}
      }
      Ok::<_, E>(())
    })
    .await?;
    resolve_paths(
      catalog,
      &access.user.id,
      &direct_paths,
      &mut found,
    );
    found.retain(|&id| {
      id != key
        && catalog.entry(id).is_some_and(|row| {
          canonical_key(&row.entry.key).is_some()
        })
        && permits(catalog, access, id)
    });
    Ok(found)
  }
}

pub(crate) async fn linked_documents(
  store: &SharedStore,
  owner: Uuid,
  catalog: &Catalog,
  access: &ExternalAccess,
  key: Uuid,
  incoming: bool,
) -> Result<HashSet<Uuid>> {
  let mut links =
    LinkTraversal::new(store, owner, catalog, access, incoming);
  links.multihop = false;
  links.neighbors(key, || Ok(())).await
}
