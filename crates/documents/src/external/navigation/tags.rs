use super::traversal::{Budget, Walk};
use super::{
  AuthorityAccess, Catalog, Entry, Kind, ReadError, Relation,
  SharedStore, Uuid, canonical_key, permits,
};
use crate::{
  catalog::{Group, Namespace, parse_key},
  external::scoped_tag_rows,
};
use anyhow::Context;
use sousarc_model::external::TargetKind;
use std::collections::{BTreeMap, HashSet};

const ASSIGNMENT_BATCH: usize = 128;

pub(super) async fn tag_relations(
  store: &SharedStore,
  catalog: &Catalog,
  access: &AuthorityAccess,
  key: Uuid,
  source: &Entry,
  relation: Relation,
) -> Result<HashSet<Uuid>, ReadError> {
  let mut targets = HashSet::new();
  if relation == Relation::TagMembers {
    if source.kind == Kind::Tag {
      collect_members(
        store,
        catalog,
        access,
        key,
        source,
        &mut targets,
        || Ok(()),
      )
      .await?;
    }
    return Ok(targets);
  }
  if matches!(source.kind, Kind::Book | Kind::Page) {
    for (tag, row) in
      scoped_tag_rows(store, catalog, access, key, source)
        .await?
    {
      if relation == Relation::Tags {
        targets.insert(tag);
      } else {
        collect_members(
          store,
          catalog,
          access,
          tag,
          &row.entry,
          &mut targets,
          || Ok(()),
        )
        .await?;
      }
    }
  }
  Ok(targets)
}

async fn collect_members(
  store: &SharedStore,
  catalog: &Catalog,
  access: &AuthorityAccess,
  tag_key: Uuid,
  tag: &Entry,
  targets: &mut HashSet<Uuid>,
  mut charge: impl FnMut() -> Result<(), ReadError>,
) -> Result<(), ReadError> {
  // Even Global Tag assignments belong to the current owner. Read each
  // selected tag's prefix in bounded batches, regardless of its fan-out.
  let prefix =
    Namespace::Owner(access.owner).assignments(tag_key);
  let mut before = None;
  loop {
    let page = store
      .scan_before(&prefix, before.as_deref(), ASSIGNMENT_BATCH)
      .await?;
    let more = page.len() == ASSIGNMENT_BATCH;
    for (record, _) in &page {
      charge()?;
      if let Some(key) =
        record.strip_prefix(&prefix).and_then(canonical_key)
        && permits(catalog, &access.grant, key)
        && catalog.entry(key).is_some_and(|row| {
          catalog.can_assign(tag, &row.entry)
        })
      {
        targets.insert(key);
      }
    }
    if !more {
      break;
    }
    before = page
      .last()
      .and_then(|(key, _)| key.strip_prefix(&prefix))
      .map(str::to_owned);
    before
      .as_ref()
      .context("assignment scan returned a foreign key")?;
  }
  Ok(())
}

// Once a visible mediator has been expanded, its entire permitted member
// set has been discovered. Later BFS nodes need only test the remaining
// assignable tags in their book, workshop and global groups.
#[derive(Default)]
pub(super) struct TagTraversal {
  remaining: BTreeMap<Option<Group>, Vec<Uuid>>,
}

impl TagTraversal {
  pub(super) async fn neighbors(
    &mut self,
    walk: &Walk<'_>,
    key: Uuid,
    source: &Entry,
    relation: Relation,
    budget: &mut Budget,
  ) -> Result<HashSet<Uuid>, ReadError> {
    let Walk {
      state,
      catalog,
      access,
    } = *walk;
    let store = &state.store;
    let mut targets = HashSet::new();
    if relation == Relation::TagMembers {
      if source.kind == Kind::Tag {
        collect_members(
          store,
          catalog,
          access,
          key,
          source,
          &mut targets,
          || budget.charge(),
        )
        .await?;
      }
      return Ok(targets);
    }
    if source.kind == Kind::Tag {
      return Ok(targets);
    }
    let Some(ws) =
      source.workshop.as_deref().and_then(parse_key)
    else {
      return Ok(targets);
    };
    let scope =
      access.grant.target.as_ref().map(|target| target.kind);
    let mut groups = Vec::with_capacity(3);
    if let Some(book) = catalog.projection.book(key) {
      groups.push(Some(Group::tags(ws, Some(book))));
    }
    if scope != Some(TargetKind::Book) {
      groups.push(Some(Group::tags(ws, None)));
    }
    if scope.is_none() {
      groups.push(None);
    }
    for group in groups {
      let pending = self.remaining.remove(&group);
      let tags =
        pending.as_deref().unwrap_or_else(|| match group {
          Some(group) => catalog
            .projection
            .siblings(group)
            .map_or(&[], |s| &s.keys),
          None => catalog.global_tags(),
        });
      let mut remaining = Vec::new();
      for &tag in tags {
        let Some(row) = catalog.entry(tag) else {
          continue;
        };
        if !catalog.can_assign(&row.entry, source)
          || !permits(catalog, &access.grant, tag)
        {
          continue;
        }
        budget.charge()?;
        if store
          .get(
            &Namespace::Owner(access.owner)
              .assignment(tag, key),
          )
          .await?
          .is_none()
        {
          remaining.push(tag);
        } else if relation == Relation::Tags {
          targets.insert(tag);
        } else {
          collect_members(
            store,
            catalog,
            access,
            tag,
            &row.entry,
            &mut targets,
            || budget.charge(),
          )
          .await?;
        }
      }
      self.remaining.insert(group, remaining);
    }
    Ok(targets)
  }
}
