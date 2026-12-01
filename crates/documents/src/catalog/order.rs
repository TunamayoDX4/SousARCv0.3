use super::{EntryRow, parse_key};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sousarc_model::{
  Entry, GroupVersion, Kind, Placement, Scope, Workshop,
};
use std::collections::{BTreeMap, HashMap};
use uuid::Uuid;

#[derive(
  Clone,
  Copy,
  PartialEq,
  Eq,
  PartialOrd,
  Ord,
  Serialize,
  Deserialize,
)]
pub(crate) struct Group {
  pub(crate) workshop: Uuid,
  parent: Option<Uuid>,
  kind: Kind,
}

impl Group {
  pub(crate) fn of(entry: &Entry) -> Option<Self> {
    let workshop = parse_key(entry.workshop.as_deref()?)?;
    let parent = match (
      entry.kind,
      entry.scope,
      entry.parent.as_deref(),
    ) {
      (Kind::Book, None, None)
      | (Kind::Tag, Some(Scope::Workshop), None) => None,
      (Kind::Page, None, Some(key))
      | (Kind::Tag, Some(Scope::Book), Some(key)) => {
        Some(parse_key(key)?)
      }
      _ => return None,
    };
    Some(Self {
      workshop,
      parent,
      kind: entry.kind,
    })
  }

  pub(super) fn path(self) -> String {
    let parent = self
      .parent
      .map_or_else(|| "root".to_owned(), |key| key.to_string());
    let kind = match self.kind {
      Kind::Book => "book",
      Kind::Page => "page",
      Kind::Tag => "tag",
    };
    format!("{}/{parent}/{kind}", self.workshop)
  }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct OrderRecord {
  pub(crate) group: Group,
  pub(crate) revision: String,
  pub(crate) keys: Vec<Uuid>,
}

#[derive(Default)]
pub(crate) struct Siblings {
  keys: Vec<Uuid>,
  revision: Option<String>,
}

impl Siblings {
  pub(crate) fn revision(&self) -> &str {
    self.revision.as_deref().unwrap_or("0")
  }

  pub(crate) fn moved(
    &self,
    source: Uuid,
    anchor: Uuid,
    placement: Placement,
  ) -> Result<Option<Vec<Uuid>>> {
    let position = |key| {
      self
        .keys
        .iter()
        .position(|&id| id == key)
        .context("visible sibling missing")
    };
    let from = position(source)?;
    let at = position(anchor)?
      + usize::from(placement == Placement::After);
    if at == from || at == from + 1 {
      return Ok(None);
    }
    let mut keys = self.keys.clone();
    keys.remove(from);
    keys.insert(if from < at { at - 1 } else { at }, source);
    Ok(Some(keys))
  }
}

struct Position {
  rank: usize,
  book: Option<Uuid>,
}

#[derive(Default)]
pub(crate) struct Projection {
  groups: BTreeMap<Group, Siblings>,
  pub(super) ordered: Vec<Uuid>,
  positions: HashMap<Uuid, Position>,
}

impl Projection {
  pub(super) fn build(
    workshops: &BTreeMap<Uuid, Workshop>,
    entries: &BTreeMap<Uuid, EntryRow>,
    global: &BTreeMap<Uuid, EntryRow>,
    mut orders: BTreeMap<Group, OrderRecord>,
  ) -> Self {
    let mut view = Self::default();
    for (&key, row) in entries {
      if let Some(group) = Group::of(&row.entry)
        && workshops.get(&group.workshop).map(|w| &w.key)
          == row.entry.workshop.as_ref()
      {
        view.groups.entry(group).or_default().keys.push(key);
      }
    }
    for (group, siblings) in &mut view.groups {
      let mut ranks = HashMap::new();
      if let Some(order) = orders.remove(group) {
        siblings.revision = Some(order.revision);
        for (rank, key) in order.keys.into_iter().enumerate() {
          ranks.entry(key).or_insert(rank);
        }
      }
      // 保存済みの兄弟を先に並べ、追加分は従来の順序とキーで末尾に置く。
      siblings.keys.sort_by_cached_key(|key| {
        (
          ranks.get(key).copied().unwrap_or(usize::MAX),
          entries[key].sort_key(),
        )
      });
    }

    // 到達可能な親からだけ展開するので、孤児・循環・別の WorkShop の子は現れない。
    let mut stack = Vec::new();
    for &workshop in workshops.keys() {
      let push = |stack: &mut Vec<_>, parent, kind, book| {
        if let Some(siblings) = view.groups.get(&Group {
          workshop,
          parent,
          kind,
        }) {
          stack.extend(
            siblings.keys.iter().rev().map(|&key| (key, book)),
          );
        }
      };
      push(&mut stack, None, Kind::Tag, None);
      push(&mut stack, None, Kind::Book, None);
      while let Some((key, ancestor_book)) = stack.pop() {
        let kind = entries[&key].entry.kind;
        let book = match kind {
          Kind::Book => Some(key),
          Kind::Page => ancestor_book,
          Kind::Tag => None,
        };
        view.positions.insert(
          key,
          Position {
            rank: view.ordered.len(),
            book,
          },
        );
        view.ordered.push(key);
        if kind == Kind::Book {
          push(&mut stack, Some(key), Kind::Tag, None);
        }
        if matches!(kind, Kind::Book | Kind::Page) {
          push(&mut stack, Some(key), Kind::Page, book);
        }
      }
    }
    view.groups.retain(|_, siblings| {
      view.positions.contains_key(&siblings.keys[0])
    });

    let mut shared: Vec<_> = global
      .iter()
      .filter(|(key, row)| {
        let entry = &row.entry;
        !entries.contains_key(key)
          && entry.kind == Kind::Tag
          && entry.scope == Some(Scope::Global)
          && entry.workshop.is_none()
          && entry.parent.is_none()
      })
      .collect();
    shared.sort_unstable_by_key(|(_, row)| row.sort_key());
    for (&key, _) in shared {
      view.positions.insert(
        key,
        Position {
          rank: view.ordered.len(),
          book: None,
        },
      );
      view.ordered.push(key);
    }
    view
  }

  pub(crate) fn rank(&self, key: Uuid) -> Option<usize> {
    self.positions.get(&key).map(|position| position.rank)
  }

  pub(super) fn book(&self, key: Uuid) -> Option<Uuid> {
    self.positions.get(&key)?.book
  }

  pub(crate) fn siblings(
    &self,
    group: Group,
  ) -> Option<&Siblings> {
    self.groups.get(&group)
  }

  pub(crate) fn versions(
    &self,
    workshop: Uuid,
  ) -> Vec<GroupVersion> {
    self
      .groups
      .iter()
      .filter(|(group, _)| group.workshop == workshop)
      .filter_map(|(group, siblings)| {
        Some(GroupVersion {
          parent: group.parent.map(|key| key.to_string()),
          kind: group.kind,
          revision: siblings.revision.clone()?,
        })
      })
      .collect()
  }
}
