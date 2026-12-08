//! A relation is repeated one layer at a time. Only authorized endpoints
//! enter a frontier, so a hidden intermediate can never connect two results.
use super::{
  AuthorityAccess, Catalog, Cursor, DocumentState, HopRange,
  INVALID, Include, Item, Kind, METADATA_BYTES, ReadError,
  Relation, Serialize, StatusCode, Uuid, authorized_row,
  canonical_key, ensure_index, index, item, json_response,
  permits, tags::TagTraversal,
};
use crate::catalog::{Group, parse_key};
use axum::response::Response;
use std::collections::HashSet;

pub(super) struct Budget(usize);

impl Budget {
  pub(super) fn new() -> Self {
    Self(16_384)
  }

  pub(super) fn charge(&mut self) -> Result<(), ReadError> {
    self.0 = self.0.checked_sub(1).ok_or(ReadError(
      StatusCode::PAYLOAD_TOO_LARGE,
      "traversal_too_large",
    ))?;
    Ok(())
  }
}

#[derive(Clone, Copy)]
struct Reach {
  key: Uuid,
  ancestor: bool,
  rank: usize,
}

#[derive(Serialize)]
struct HopItem<'a> {
  hop: u32,
  #[serde(flatten)]
  item: Item<'a>,
}

#[derive(Serialize)]
struct Page<'a> {
  #[serde(skip_serializing_if = "Option::is_none")]
  ancestors: Option<Vec<HopItem<'a>>>,
  items: Vec<HopItem<'a>>,
  #[serde(skip_serializing_if = "Option::is_none")]
  next_cursor: Option<String>,
}

pub(super) struct Walk<'a> {
  pub(super) state: &'a DocumentState,
  pub(super) catalog: &'a Catalog,
  pub(super) access: &'a AuthorityAccess,
}

pub(super) struct Selection {
  rows: Vec<(u32, Reach)>,
  next_offset: Option<usize>,
}

impl Walk<'_> {
  pub(super) async fn select(
    &self,
    origin: Uuid,
    relation: Relation,
    range: HopRange,
    offset: usize,
    limit: usize,
    budget: &mut Budget,
  ) -> Result<Selection, ReadError> {
    let Self {
      state,
      catalog,
      access,
    } = *self;
    let mut tags = TagTraversal::default();
    let mut links = index::LinkTraversal::new(
      &state.store,
      access.owner,
      catalog,
      &access.grant,
      relation == Relation::IncomingLinks,
    );
    let mut visited = HashSet::from([origin]);
    let mut frontier = vec![Reach {
      key: origin,
      ancestor: false,
      rank: 0,
    }];
    let mut selected = Vec::new();
    let mut total = 0;
    let max = match relation {
      Relation::Siblings
      | Relation::Tags
      | Relation::TagMembers => 1,
      _ => range.max.get(),
    };
    for hop in 1..=max {
      if max < range.min.get() || frontier.is_empty() {
        break;
      }
      let mut next = Vec::new();
      let mut discover = |key, ancestor| {
        if !visited.contains(&key)
          && let Some(rank) = catalog.projection.rank(key)
          && permits(catalog, &access.grant, key)
        {
          visited.insert(key);
          next.push(Reach {
            key,
            ancestor,
            rank,
          });
        }
      };
      for node in frontier {
        let key = node.key;
        let source =
          &authorized_row(catalog, access, key)?.entry;
        match relation {
          Relation::Children => return Err(INVALID),
          Relation::Hierarchy => {
            if (hop == 1 || node.ancestor)
              && let Some(parent) =
                source.parent.as_deref().and_then(canonical_key)
            {
              budget.charge()?;
              discover(parent, true);
            }
            if !node.ancestor
              && let Some(ws) =
                source.workshop.as_deref().and_then(parse_key)
            {
              for kind in [Kind::Page, Kind::Tag] {
                for &child in
                  catalog.projection.children(ws, key, kind)
                {
                  budget.charge()?;
                  discover(child, false);
                }
              }
            }
          }
          Relation::Siblings => {
            let peers = match Group::of(source) {
              Some(group) => catalog
                .projection
                .siblings(group)
                .map_or(&[][..], |s| &s.keys),
              None => catalog.global_tags(),
            };
            for &peer in peers {
              if peer != key {
                budget.charge()?;
                discover(peer, false);
              }
            }
          }
          Relation::Tags
          | Relation::TagMembers
          | Relation::SharedTags => {
            for target in tags
              .neighbors(self, key, source, relation, budget)
              .await?
            {
              discover(target, false);
            }
          }
          Relation::IncomingLinks | Relation::OutgoingLinks => {
            for target in
              links.neighbors(key, || budget.charge()).await?
            {
              discover(target, false);
            }
          }
        }
      }
      next.sort_unstable_by_key(|node| {
        (!node.ancestor, node.rank)
      });
      if hop >= range.min.get() {
        let skip = offset.saturating_sub(total);
        selected.extend(
          next
            .iter()
            .copied()
            .skip(skip)
            .take(limit - selected.len())
            .map(|node| (hop, node)),
        );
        total += next.len();
      }
      frontier = next;
    }
    if offset > 0 && selected.is_empty() {
      return Err(INVALID);
    }
    let end = offset + selected.len();
    Ok(Selection {
      rows: selected,
      next_offset: (end < total).then_some(end),
    })
  }

  pub(super) async fn project(
    &self,
    selection: Selection,
    relation: Relation,
    include: Include,
    cursor: &Cursor,
  ) -> Result<Response, ReadError> {
    let Self {
      state,
      catalog,
      access,
    } = *self;
    let Selection {
      rows: selected,
      next_offset,
    } = selection;
    let mut page = Page {
      ancestors: (relation == Relation::Hierarchy)
        .then(Vec::new),
      items: Vec::new(),
      next_cursor: next_offset
        .map(|offset| cursor.encode(offset)),
    };
    if include.snippet
      && !selected.is_empty()
      && !matches!(
        relation,
        Relation::IncomingLinks | Relation::OutgoingLinks
      )
    {
      ensure_index(state, access).await?;
    }
    for (hop, node) in selected {
      let row = authorized_row(catalog, access, node.key)?;
      let result = HopItem {
        hop,
        item: item(
          &state.store,
          access.owner,
          node.key,
          row,
          include,
        )
        .await?,
      };
      if let Some(ancestors) =
        page.ancestors.as_mut().filter(|_| node.ancestor)
      {
        ancestors.push(result);
      } else {
        page.items.push(result);
      }
    }
    json_response(METADATA_BYTES, &page)
  }
}
