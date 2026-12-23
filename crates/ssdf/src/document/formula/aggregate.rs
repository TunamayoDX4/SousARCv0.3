//! Numeric statistics over distinct owners in a data rectangle.
use super::{
  Axis, Bounds, Cell, Check, ErrorKind, Failure, Run, Slot,
  Stat,
};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Summaries<'a> {
  ranges: HashMap<Bounds, Scan<'a>>,
}

#[derive(Clone)]
enum Scan<'a> {
  Reading { slot: Slot<'a>, usage: usize },
  Done(Summary),
}

#[derive(Clone)]
struct Summary {
  sum: f64,
  count: usize,
  filled: usize,
  min: f64,
  max: f64,
  usage: usize,
  failure: Option<Failure>,
}

impl Summary {
  fn result(&self, stat: Stat) -> Check<f64> {
    if let Some(failure) = &self.failure {
      return Err(failure.clone());
    }
    // An overflowing sum does not invalidate the other statistics.
    let n = match stat {
      Stat::Count => self.count as f64,
      Stat::CountA => self.filled as f64,
      Stat::Sum => self.sum,
      _ if self.count == 0 => {
        return Err("集計できる数値がありません".into());
      }
      Stat::Min => self.min,
      Stat::Max => self.max,
      Stat::Average => self.sum / self.count as f64,
    };
    if n.is_finite() {
      Ok(n)
    } else {
      Err("計算結果が有限の数値ではありません".into())
    }
  }
}

impl<'a> Run<'a> {
  pub(super) fn aggregate(
    &mut self,
    bounds: Bounds,
    stat: Stat,
    depth: &mut usize,
  ) -> Check<f64> {
    self.budget.step(1)?;
    match self.aggregates.ranges.get(&bounds).cloned() {
      Some(Scan::Done(summary)) => {
        #[cfg(any(test, feature = "formula-metrics"))]
        {
          self.metrics.aggregate_hits += 1;
        }
        self.reuse_depth(summary.usage, depth)?;
        return summary.result(stat);
      }
      Some(Scan::Reading { slot, usage }) => {
        // Recheck the successful prefix before the active or failed
        // owner. Only a shallower caller can get past a depth failure.
        self.reuse_depth(usage, depth)?;
        self.dependency(slot, depth)?;
      }
      None => {}
    }

    self.budget.step(1)?;
    let mut summary = Summary {
      sum: 0.0,
      count: 0,
      filled: 0,
      min: f64::INFINITY,
      max: f64::NEG_INFINITY,
      usage: 0,
      failure: None,
    };
    if let Err(failure) = self.summarize(bounds, &mut summary) {
      // Keep the cursor for stack-dependent failures. A fixed cell
      // error applies to all statistics, including its dependency depth.
      if matches!(
        failure.kind(),
        ErrorKind::Depth | ErrorKind::Cycle
      ) {
        *depth = (*depth).max(summary.usage + 1);
        return Err(failure);
      }
      summary.failure = Some(failure);
    }
    self.reuse_depth(summary.usage, depth)?;
    let result = summary.result(stat);
    self
      .aggregates
      .ranges
      .insert(bounds, Scan::Done(summary));
    result
  }

  fn summarize(
    &mut self,
    bounds: Bounds,
    summary: &mut Summary,
  ) -> Check<()> {
    if bounds.left == bounds.right
      || bounds.top == bounds.bottom
    {
      return Ok(());
    }

    // The first row can be covered from above or from the left.
    // Jump to each owner's right edge, then skip fully covered rows.
    let mut col = bounds.left;
    let mut next_row = bounds.bottom;
    while col < bounds.right {
      let grid = &self.tables[&bounds.table];
      let slot =
        grid.data(bounds.top, col, &mut self.budget)?;
      col = grid.index(slot, Axis::Column) + slot.width;
      next_row =
        next_row.min(grid.index(slot, Axis::Row) + slot.height);
      self.accumulate(bounds, slot, summary)?;
    }

    // Below that, every owner from a previous row is already
    // counted. Disjoint spans have sorted left and right edges.
    for row in next_row..bounds.bottom {
      self.budget.step(1)?;
      let grid = &self.tables[&bounds.table];
      let line = grid.starting_on(row);
      let start = line.partition_point(|&s| {
        grid.index(s, Axis::Column) + s.width <= bounds.left
      });
      let end = line.partition_point(|&s| {
        grid.index(s, Axis::Column) < bounds.right
      });
      for i in start..end {
        let slot =
          self.tables[&bounds.table].starting_on(row)[i];
        self.accumulate(bounds, slot, summary)?;
      }
    }
    Ok(())
  }

  fn accumulate(
    &mut self,
    bounds: Bounds,
    slot: Slot<'a>,
    summary: &mut Summary,
  ) -> Check<()> {
    self.budget.step(1)?;
    #[cfg(any(test, feature = "formula-metrics"))]
    {
      self.metrics.aggregate_cells += 1;
    }
    if matches!(slot.cell, Cell::Function { .. })
      || self.preview.is_some_and(|(key, _)| key == slot.key)
    {
      self.aggregates.ranges.insert(
        bounds,
        Scan::Reading {
          slot,
          usage: summary.usage,
        },
      );
    }
    let value = self
      .read(slot, &mut summary.usage)
      .map_err(|e| e.failure)?;
    if let Some(n) = value.numeric(&mut self.budget)? {
      summary.sum += n;
      summary.count += 1;
      summary.filled += 1;
      summary.min = summary.min.min(n);
      summary.max = summary.max.max(n);
    } else if value.has_image(&mut self.budget)?
      || !value.text(&mut self.budget)?.is_empty()
    {
      summary.filled += 1;
    }
    Ok(())
  }
}
