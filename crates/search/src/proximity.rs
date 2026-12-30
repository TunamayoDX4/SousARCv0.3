//! Relations are projected onto the same visible documents as the search.
//! Candidate field and kind filters only affect the later matching stage.
use crate::{
  Proximity, RelationWeights, SearchContext, SearchDocument,
};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use uuid::Uuid;

pub(crate) fn validate_context(
  context: Option<&SearchContext>,
) -> Result<(), String> {
  let Some(context) = context else {
    return Ok(());
  };
  let RelationWeights {
    parent,
    child,
    tag,
    link,
  } = context.weights;
  if [parent, child, tag, link].into_iter().any(|w| w > 10) {
    return Err(
      "relation weight must be an integer from 0 to 10".into(),
    );
  }
  for key in context
    .anchor_page
    .iter()
    .chain(&context.active_documents)
  {
    Uuid::parse_str(key)
      .map_err(|_| "invalid search context UUID")?;
  }
  Ok(())
}

// Every enabled coefficient is 2*w/25. Its prime exponents uniquely
// identify the rational product, independent of the order or number of
// edges. Equal products therefore have identical costs even on paths
// such as 0.4*0.4 and 0.16 which differ under floating-point multiplication.
type Powers = [i64; 4];
const PRIMES: [u8; 4] = [2, 3, 5, 7];

fn factor(weight: u8) -> Option<Powers> {
  if weight == 0 {
    return None;
  }
  let mut weight = weight;
  let mut exponents = [1, 0, -2, 0]; // 2/25
  for (p, exponent) in PRIMES.into_iter().zip(&mut exponents) {
    while weight.is_multiple_of(p) {
      weight /= p;
      *exponent += 1;
    }
  }
  Some(exponents)
}

#[derive(Clone, Copy, Default)]
struct Path {
  powers: Powers,
  distance: usize,
  cost: f64,
}

impl Path {
  fn extend(self, edge: Powers) -> Self {
    let powers =
      std::array::from_fn(|i| self.powers[i] + edge[i]);
    let [a, b, c, d] = powers.map(|p| p as f64);
    let cost = -(a * std::f64::consts::LN_2
      + b * libm::log(3.0)
      + c * libm::log(5.0)
      + d * libm::log(7.0));
    Self {
      powers,
      distance: self.distance + 1,
      cost,
    }
  }

  // All costs are nonnegative and finite, so their bits sort in numeric
  // order. Retain reachability and the best distance even for products
  // that underflow when rendered as an f64 in the response.
  fn priority(&self) -> (u64, usize) {
    (self.cost.to_bits(), self.distance)
  }
}

#[derive(Clone, Copy)]
struct Edge {
  to: usize,
  weight: u8,
}

type Routes = Vec<Option<(usize, f64)>>;

/// Multi-source Dijkstra minimizing (negative log strength, edge count).
fn strongest_paths(
  edges: &[Vec<Edge>],
  sources: &[usize],
) -> Routes {
  if sources.is_empty() {
    return vec![];
  }
  let factors: [_; 11] =
    std::array::from_fn(|w| factor(w as u8));
  let mut best = vec![None; edges.len()];
  let mut queue = BinaryHeap::new();
  for &source in sources {
    if best[source].is_none() {
      let origin = Path::default();
      best[source] = Some(origin);
      queue.push(Reverse((origin.priority(), source)));
    }
  }
  while let Some(Reverse((priority, from))) = queue.pop() {
    let path = best[from].unwrap();
    if priority != path.priority() {
      continue;
    }
    for edge in &edges[from] {
      // The graph only contains enabled relations.
      let next =
        path.extend(factors[usize::from(edge.weight)].unwrap());
      let priority = next.priority();
      if best[edge.to]
        .is_none_or(|old| priority < old.priority())
      {
        best[edge.to] = Some(next);
        queue.push(Reverse((priority, edge.to)));
      }
    }
  }
  best
    .into_iter()
    .map(|p| p.map(|p| (p.distance, libm::exp(-p.cost))))
    .collect()
}

#[derive(Default)]
struct VisibleRoutes {
  index: HashMap<Uuid, usize>,
  anchor: Routes,
  active: Routes,
}

impl VisibleRoutes {
  fn build(
    context: &SearchContext,
    documents: &[SearchDocument],
  ) -> Self {
    let mut index = HashMap::new();
    for doc in documents {
      if let Ok(key) = Uuid::parse_str(&doc.entry.key) {
        let next = index.len();
        index.entry(key).or_insert(next);
      }
    }
    let visible = |key: &str| {
      index.get(&Uuid::parse_str(key).ok()?).copied()
    };
    let anchor =
      context.anchor_page.as_deref().and_then(visible);
    let active: Vec<_> = context
      .active_documents
      .iter()
      .filter_map(|s| visible(s))
      .collect();
    if anchor.is_none() && active.is_empty() {
      return Self::default();
    }

    let mut edges = vec![Vec::new(); index.len()];
    let mut connect =
      |from, target: &str, forward, backward| {
        let Some(to) = visible(target) else { return };
        if to == from {
          return;
        }
        if forward > 0 {
          edges[from].push(Edge {
            to,
            weight: forward,
          });
        }
        if backward > 0 {
          edges[to].push(Edge {
            to: from,
            weight: backward,
          });
        }
      };
    let w = context.weights;
    for doc in documents {
      let Some(from) = visible(&doc.entry.key) else {
        continue;
      };
      if let Some(parent) = &doc.entry.parent {
        connect(from, parent, w.parent, w.child);
      }
      for tag in &doc.tags {
        connect(from, tag, w.tag, w.tag);
      }
      for link in &doc.links {
        connect(from, link, w.link, w.link);
      }
    }
    Self {
      index,
      anchor: strongest_paths(&edges, anchor.as_slice()),
      active: strongest_paths(&edges, &active),
    }
  }

  fn for_hit(&self, key: &str, score: f64) -> Proximity {
    let id = Uuid::parse_str(key)
      .ok()
      .and_then(|k| self.index.get(&k));
    let route = |paths: &Routes| {
      id.and_then(|&i| paths.get(i).copied().flatten())
    };
    let anchor = route(&self.anchor);
    let active = route(&self.active);
    let anchor_strength = anchor.map_or(0., |(_, s)| s);
    let active_strength = active.map_or(0., |(_, s)| s);
    Proximity {
      anchor_distance: anchor.map(|(d, _)| d),
      active_distance: active.map(|(d, _)| d),
      anchor_strength,
      active_strength,
      bonus: score
        * (0.20 * anchor_strength).max(0.10 * active_strength),
    }
  }
}

/// Index the complete authorized projection once for both traversals. The
/// returned lookup only adds evidence to documents that matched the query.
pub(crate) fn rank_context(
  context: Option<&SearchContext>,
  documents: &[SearchDocument],
) -> impl Fn(&str, f64) -> Proximity + use<> {
  let routes = context
    .filter(|c| {
      c.anchor_page.is_some() || !c.active_documents.is_empty()
    })
    .map(|c| VisibleRoutes::build(c, documents));
  move |key, score| {
    routes.as_ref().map_or_else(Proximity::default, |r| {
      r.for_hit(key, score)
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  #[test]
  fn equal_products_choose_fewer_edges_and_propagate_that_distance()
   {
    // 0.4 * 0.4 = 0.16. Multiplying these as floats favors the longer path.
    let graph = vec![
      vec![
        Edge { to: 1, weight: 5 },
        Edge { to: 2, weight: 2 },
      ],
      vec![
        Edge { to: 2, weight: 5 },
        Edge { to: 0, weight: 10 },
      ],
      vec![Edge { to: 3, weight: 3 }],
      vec![],
    ];
    let routes = strongest_paths(&graph, &[0]);
    assert_eq!(routes[0], Some((0, 1.)));
    let (distance, strength) = routes[2].unwrap();
    assert_eq!(distance, 1);
    assert!((strength - 0.16).abs() < 1e-14);
    assert_eq!(routes[3].unwrap().0, 2);
    let routes = strongest_paths(&graph, &[0, 2, 0]);
    assert_eq!(routes[2], Some((0, 1.)));
    assert_eq!(routes[3].unwrap().0, 1);
  }

  #[test]
  fn paths_remain_reachable_when_the_output_strength_underflows()
   {
    let mut graph = vec![vec![]; 1001];
    for (i, edges) in graph.iter_mut().take(1000).enumerate() {
      edges.push(Edge {
        to: i + 1,
        weight: 1,
      });
    }
    // The shortcut gains one edge but is still far below f64::MIN_POSITIVE.
    graph[900].push(Edge { to: 902, weight: 1 });
    let routes = strongest_paths(&graph, &[0]);
    assert_eq!(routes[1000], Some((999, 0.)));
  }
}
