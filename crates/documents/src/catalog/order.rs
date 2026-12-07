use super::{EntryRow, Namespace, encode, parse_key};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sousarc_model::{
  Entry, GroupVersion, Kind, Placement, Scope, Workshop,
};
use sousarc_store::Batch;
use std::collections::{BTreeMap, HashMap, HashSet};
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
  pub(crate) fn pages(workshop: Uuid, parent: Uuid) -> Self {
    Self {
      workshop,
      parent: Some(parent),
      kind: Kind::Page,
    }
  }

  pub(crate) fn tags(
    workshop: Uuid,
    parent: Option<Uuid>,
  ) -> Self {
    Self {
      workshop,
      parent,
      kind: Kind::Tag,
    }
  }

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

impl OrderRecord {
  pub(crate) fn replace(
    batch: &mut Batch,
    namespace: Namespace,
    group: Group,
    keys: Vec<Uuid>,
  ) -> Result<()> {
    let order = Self {
      group,
      keys,
      revision: Uuid::now_v7().to_string(),
    };
    batch
      .writes
      .push((namespace.order(group), Some(encode(&order)?)));
    Ok(())
  }
}

#[derive(Clone, Default)]
pub(crate) struct Siblings {
  pub(crate) keys: Vec<Uuid>,
  revision: Option<String>,
}

impl Siblings {
  pub(crate) fn revision(&self) -> &str {
    self.revision.as_deref().unwrap_or("0")
  }

  pub(crate) fn without(&self, source: Uuid) -> Vec<Uuid> {
    self
      .keys
      .iter()
      .copied()
      .filter(|&key| key != source)
      .collect()
  }

  pub(crate) fn placed(
    &self,
    source: Uuid,
    anchor: Option<(Uuid, Placement)>,
  ) -> Result<Option<Vec<Uuid>>> {
    if anchor.is_some_and(|(key, _)| key == source) {
      return Ok(None);
    }
    let mut keys = self.without(source);
    let at = match anchor {
      Some((anchor, placement)) => {
        keys
          .iter()
          .position(|&key| key == anchor)
          .context("visible anchor missing")?
          + usize::from(placement == Placement::After)
      }
      None => keys.len(),
    };
    keys.insert(at, source);
    Ok((keys != self.keys).then_some(keys))
  }
}

#[derive(Clone)]
struct Position {
  rank: usize,
  book: Option<Uuid>,
}

#[derive(Clone, Default)]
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
    // 最後のPageが抜けた親も、次に受け取る移動の基準版を公開する。
    for (group, record) in orders {
      if group.kind == Kind::Page
        && let Some(parent) = group.parent
        && view.book(parent).is_some()
        && entries[&parent]
          .entry
          .workshop
          .as_deref()
          .and_then(parse_key)
          == Some(group.workshop)
      {
        view.groups.insert(
          group,
          Siblings {
            keys: Vec::new(),
            revision: Some(record.revision),
          },
        );
      }
    }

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

  pub(super) fn hide_marked(
    &mut self,
    entries: &BTreeMap<Uuid, EntryRow>,
    marks: &HashSet<Uuid>,
  ) {
    // ordered traverses parents before children. Inherit a parent's mark
    // without modifying descendant records or their individual marks.
    let mut hidden = marks.clone();
    self.ordered.retain(|key| {
      if entries
        .get(key)
        .and_then(|row| row.entry.parent.as_deref())
        .and_then(parse_key)
        .is_some_and(|p| hidden.contains(&p))
      {
        hidden.insert(*key);
      }
      !hidden.contains(key)
    });
    self.positions.retain(|key, _| !hidden.contains(key));
    self.groups.retain(|group, siblings| {
      siblings.keys.retain(|key| !hidden.contains(key));
      !group.parent.is_some_and(|p| hidden.contains(&p))
    });
  }

  pub(crate) fn children(
    &self,
    workshop: Uuid,
    parent: Uuid,
    kind: Kind,
  ) -> &[Uuid] {
    self
      .siblings(Group {
        workshop,
        parent: Some(parent),
        kind,
      })
      .map_or(&[], |siblings| siblings.keys.as_slice())
  }

  pub(crate) fn rank(&self, key: Uuid) -> Option<usize> {
    self.positions.get(&key).map(|position| position.rank)
  }

  pub(crate) fn book(&self, key: Uuid) -> Option<Uuid> {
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
