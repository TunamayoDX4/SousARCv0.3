//! Merge sibling order independently of block contents. Compute this
//! before resolving deletions, so choices never change conflict keys.
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Order<'a> {
  pub keys: Vec<&'a str>,
  pub moved: BTreeSet<&'a str>,
}

type Gap<'a> = (Option<&'a str>, Option<&'a str>);

struct Sequence<'a> {
  common: Vec<&'a str>,
  gaps: BTreeMap<Gap<'a>, Vec<&'a str>>,
}

impl<'a> Sequence<'a> {
  fn new(keys: &[&'a str], shared: &BTreeSet<&str>) -> Self {
    let mut common = Vec::new();
    let mut gaps = BTreeMap::new();
    let mut run = Vec::new();
    for &key in keys {
      if shared.contains(key) {
        gaps.insert(
          (common.last().copied(), Some(key)),
          std::mem::take(&mut run),
        );
        common.push(key);
      } else {
        run.push(key);
      }
    }
    gaps.insert((common.last().copied(), None), run);
    Self { common, gaps }
  }

  fn inserts(
    &self,
    base: &BTreeMap<&str, usize>,
  ) -> BTreeSet<Gap<'a>> {
    self
      .gaps
      .iter()
      .filter_map(|(&gap, run)| {
        run.iter().any(|k| !base.contains_key(k)).then_some(gap)
      })
      .collect()
  }

  // A deleted block that crossed another old sibling on the other
  // side is a deletion versus move, even if its text did not change.
  fn mark_moves(
    keys: &[&'a str],
    base: &BTreeMap<&str, usize>,
    moved: &mut BTreeSet<&'a str>,
  ) {
    let mut high = 0;
    let mut low = usize::MAX;
    for &key in keys {
      if let Some(&n) = base.get(key) {
        if n < high {
          moved.insert(key);
        }
        high = high.max(n);
      }
    }
    for &key in keys.iter().rev() {
      if let Some(&n) = base.get(key) {
        if n > low {
          moved.insert(key);
        }
        low = low.min(n);
      }
    }
  }

  // Keep the selected order, splicing in the other side's unique
  // blocks before their next shared sibling (or at the end).
  fn weave(self, other: Self) -> Vec<&'a str> {
    let by_next = |seq: Self| {
      seq
        .gaps
        .into_iter()
        .map(|((_, next), run)| (next, run))
        .collect::<BTreeMap<_, _>>()
    };
    let common = self.common.clone();
    let mut first = by_next(self);
    let mut second = by_next(other);
    let mut result = vec![];
    for next in common.into_iter().map(Some).chain([None]) {
      result.extend(first.remove(&next).unwrap_or_default());
      result.extend(second.remove(&next).unwrap_or_default());
      result.extend(next);
    }
    result
  }
}

pub(super) fn merge<'a>(
  base: &[&'a str],
  current: &[&'a str],
  incoming: &[&'a str],
  choose_incoming: impl FnOnce() -> bool,
) -> Order<'a> {
  // The usual text-only edit needs no gap or inversion indexes.
  if current == incoming {
    return Order {
      keys: current.to_vec(),
      moved: BTreeSet::new(),
    };
  }
  let positions: BTreeMap<_, _> = base
    .iter()
    .copied()
    .enumerate()
    .map(|(n, k)| (k, n))
    .collect();
  let mut moved = BTreeSet::new();
  Sequence::mark_moves(current, &positions, &mut moved);
  Sequence::mark_moves(incoming, &positions, &mut moved);

  let mut shared: BTreeSet<_> =
    current.iter().copied().collect();
  let other: BTreeSet<_> = incoming.iter().copied().collect();
  shared.retain(|k| other.contains(k));
  let old: Vec<_> = base
    .iter()
    .copied()
    .filter(|key| shared.contains(key))
    .collect();
  let left = Sequence::new(current, &shared);
  let right = Sequence::new(incoming, &shared);
  let a = left.inserts(&positions);
  let b = right.inserts(&positions);
  // Only the side without a reorder needs to have its insertion
  // gaps checked against the new order. The reordering side may
  // have inserted into gaps it created itself.
  let incompatible = if left.common == right.common {
    false
  } else if left.common == old {
    a.iter().any(|gap| !right.gaps.contains_key(gap))
  } else if right.common == old {
    b.iter().any(|gap| !left.gaps.contains_key(gap))
  } else {
    true
  };
  let conflict = incompatible || !a.is_disjoint(&b);
  let take = if conflict {
    choose_incoming()
  } else {
    left.common == old
  };
  let keys = if take {
    right.weave(left)
  } else {
    left.weave(right)
  };
  Order { keys, moved }
}
