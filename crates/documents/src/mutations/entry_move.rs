use super::{
  Editor, editable, msgpack_body,
  page_move::{conflicting_ids, suspended_tags},
};
use crate::{
  api::{ApiError, ApiResult, Owner, msgpack},
  catalog::{
    Catalog, Group, Namespace, OrderRecord, advance, encode,
    parse_key,
  },
};
use anyhow::Context;
use axum::{
  extract::{Path, Request, State},
  http::StatusCode,
  response::IntoResponse,
};
use sousarc_model::{
  Entry, Kind, MoveEntries, MovePageConflict, MovePageReceipt,
  PagePlacement, Placement,
};
use sousarc_ssdf::decode_named;
use sousarc_store::Batch;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use uuid::Uuid;

const INVALID: ApiError = ApiError(StatusCode::BAD_REQUEST);
const STALE: ApiError = ApiError(StatusCode::CONFLICT);

struct Source {
  key: Uuid,
  parent: Option<Uuid>,
  revision: String,
}

struct EntryMove {
  sources: Vec<Source>,
  parent: Option<Uuid>,
  revision: String,
  anchor: Option<(Uuid, Placement)>,
}

struct Root {
  key: Uuid,
  group: Group,
}

struct MovePlan {
  roots: Vec<Root>,
  destination: Group,
  destination_book: Option<Uuid>,
  departing: BTreeMap<Uuid, HashSet<Uuid>>,
}

pub(super) async fn move_entries(
  Owner { key: owner, .. }: Owner,
  State(state): State<Editor>,
  Path(key): Path<String>,
  request: Request,
) -> ApiResult {
  let workshop = uuid(&key)?;
  let bytes =
    msgpack_body(request, state.request_limit).await?;
  let input: MoveEntries =
    decode_named(&bytes).map_err(|_| INVALID)?;
  let input = EntryMove::parse(input)?;
  let namespace = Namespace::Owner(owner);
  let revision_key = namespace.revision();

  loop {
    let before = state.store.get(&revision_key).await?;
    let catalog = Catalog::load(&state.store, owner).await?;
    let plan = input.plan(&catalog, workshop)?;
    let conflicts = match plan.destination_book {
      Some(book) if !plan.departing.is_empty() => {
        conflicting_ids(
          &catalog,
          plan.departing.values().flatten().copied(),
          book,
        )
      }
      _ => Vec::new(),
    };
    if !conflicts.is_empty() {
      return Ok(
        (
          StatusCode::CONFLICT,
          msgpack(&MovePageConflict { conflicts })?,
        )
          .into_response(),
      );
    }
    let suspended_tags = if plan.departing.is_empty() {
      Vec::new()
    } else {
      suspended_tags(
        &state.store,
        namespace,
        &catalog,
        |book| plan.departing.get(&book),
      )
      .await?
    };
    let receipt = MovePageReceipt { suspended_tags };

    let mut batch = Batch::default();
    input.write(&catalog, namespace, &plan, &mut batch)?;
    if batch.writes.is_empty() {
      if state.store.get(&revision_key).await? == before {
        crate::observe::success(
          super::Logged::DocumentMove,
          super::Stage::Unchanged,
        );
        return msgpack(&receipt);
      }
      continue;
    }
    batch.checks.push((revision_key.clone(), before));
    advance(&mut batch, namespace);
    if state.store.commit(batch).await? {
      crate::observe::success(
        super::Logged::DocumentMove,
        super::Stage::Commit,
      );
      return msgpack(&receipt);
    }
    crate::observe::retry(super::Logged::DocumentMove);
  }
}

fn uuid(key: &str) -> Result<Uuid, ApiError> {
  parse_key(key).ok_or(ApiError::NOT_FOUND)
}

fn parent_of(entry: &Entry) -> Option<Uuid> {
  entry.parent.as_deref().and_then(parse_key)
}

impl EntryMove {
  fn parse(input: MoveEntries) -> Result<Self, ApiError> {
    if input.entries.len() < 2 {
      return Err(INVALID);
    }

    let parent = input
      .destination_parent_key
      .as_deref()
      .map(uuid)
      .transpose()?;
    let anchor =
      input.anchor_key.as_deref().map(uuid).transpose()?;
    let anchor = match (input.placement, anchor) {
      (PagePlacement::Before, Some(key)) => {
        Some((key, Placement::Before))
      }
      (PagePlacement::After, Some(key)) => {
        Some((key, Placement::After))
      }
      (PagePlacement::Last, None) => None,
      _ => return Err(INVALID),
    };
    let mut seen = HashSet::new();
    let mut sources = Vec::with_capacity(input.entries.len());
    for source in input.entries {
      let key = uuid(&source.source_key)?;
      if !seen.insert(key) {
        return Err(INVALID);
      }
      sources.push(Source {
        key,
        parent: source
          .source_parent_key
          .as_deref()
          .map(uuid)
          .transpose()?,
        revision: source.source_revision,
      });
    }
    Ok(Self {
      sources,
      parent,
      revision: input.destination_revision,
      anchor,
    })
  }

  fn plan(
    &self,
    catalog: &Catalog,
    workshop: Uuid,
  ) -> Result<MovePlan, ApiError> {
    if !catalog.workshops.contains_key(&workshop) {
      return Err(ApiError::NOT_FOUND);
    }
    let local = |key| {
      let entry = &editable(catalog, key)?.entry;
      if entry.workshop.as_deref().and_then(parse_key)
        != Some(workshop)
      {
        return Err(ApiError::NOT_FOUND);
      }
      Ok(entry)
    };
    let mut entries = Vec::with_capacity(self.sources.len());
    for source in &self.sources {
      let entry = local(source.key)?;
      if let Some(parent) = source.parent {
        local(parent)?;
      }
      entries.push(entry);
    }
    let parent = self.parent.map(local).transpose()?;
    let anchor =
      self.anchor.map(|(key, _)| local(key)).transpose()?;

    let kind = entries[0].kind;
    if entries.iter().any(|entry| entry.kind != kind) {
      return Err(INVALID);
    }
    let view = catalog.retained();
    let (destination, destination_book) = if kind == Kind::Page
    {
      let parent = parent
        .filter(|entry| {
          matches!(entry.kind, Kind::Book | Kind::Page)
        })
        .ok_or(INVALID)?;
      let key = uuid(&parent.key)?;
      (
        Group::pages(workshop, key),
        Some(view.book(key).ok_or(INVALID)?),
      )
    } else {
      let anchor = anchor
        .filter(|entry| {
          entry.kind == kind && parent_of(entry) == self.parent
        })
        .ok_or(INVALID)?;
      (Group::of(anchor).ok_or(INVALID)?, None)
    };

    let mut roots = Vec::with_capacity(entries.len());
    for (entry, source) in
      entries.into_iter().zip(&self.sources)
    {
      if parent_of(entry) != source.parent {
        return Err(STALE);
      }
      let group = Group::of(entry).ok_or(INVALID)?;
      if kind != Kind::Page && group != destination {
        return Err(INVALID);
      }
      // A visible entry belongs to its retained sibling group.
      let siblings = view
        .siblings(group)
        .context("visible source group missing")?;
      if siblings.revision() != source.revision {
        return Err(STALE);
      }
      roots.push(Root {
        key: source.key,
        group,
      });
    }
    if view
      .siblings(destination)
      .map_or("0", |group| group.revision())
      != self.revision
    {
      return Err(STALE);
    }
    if anchor.is_some_and(|entry| {
      Group::of(entry) != Some(destination)
    }) {
      return Err(INVALID);
    }

    roots.sort_unstable_by_key(|root| view.rank(root.key));
    let mut moved = HashSet::new();
    let mut departing: BTreeMap<_, HashSet<_>> =
      BTreeMap::new();
    for root in &roots {
      // Preorder means a selected descendant is already in an earlier branch.
      if moved.contains(&root.key) {
        return Err(INVALID);
      }
      let branch = catalog.subtree(root.key, true);
      moved.extend(branch.iter().copied());
      if let Some(new_book) = destination_book {
        let old_book = view.book(root.key).ok_or(INVALID)?;
        if old_book != new_book {
          departing.entry(old_book).or_default().extend(branch);
        }
      }
    }
    if self.parent.is_some_and(|key| moved.contains(&key))
      || self
        .anchor
        .is_some_and(|(key, _)| moved.contains(&key))
    {
      return Err(INVALID);
    }
    Ok(MovePlan {
      roots,
      destination,
      destination_book,
      departing,
    })
  }

  fn write(
    &self,
    catalog: &Catalog,
    namespace: Namespace,
    plan: &MovePlan,
    batch: &mut Batch,
  ) -> anyhow::Result<()> {
    let view = catalog.retained();
    let selected: HashSet<_> =
      plan.roots.iter().map(|root| root.key).collect();
    let mut origins = BTreeSet::new();
    for root in &plan.roots {
      if root.group != plan.destination {
        let parent = self
          .parent
          .context("moving a Page requires a parent")?;
        batch.writes.push((
          namespace.page_parent(root.key),
          Some(encode(&parent)?),
        ));
        origins.insert(root.group);
      }
    }
    for group in origins {
      let siblings = view
        .siblings(group)
        .context("visible source group missing")?;
      let keys = siblings
        .keys
        .iter()
        .copied()
        .filter(|key| !selected.contains(key))
        .collect();
      OrderRecord::replace(batch, namespace, group, keys)?;
    }

    let previous = view
      .siblings(plan.destination)
      .map_or(&[][..], |group| group.keys.as_slice());
    let mut keys: Vec<_> = previous
      .iter()
      .copied()
      .filter(|key| !selected.contains(key))
      .collect();
    let at = match self.anchor {
      Some((anchor, placement)) => {
        keys
          .iter()
          .position(|&key| key == anchor)
          .context("visible anchor missing")?
          + usize::from(placement == Placement::After)
      }
      None => keys.len(),
    };
    keys.splice(at..at, plan.roots.iter().map(|root| root.key));
    if keys != previous {
      OrderRecord::replace(
        batch,
        namespace,
        plan.destination,
        keys,
      )?;
    }
    Ok(())
  }
}
