//! Numeric statistics over distinct owners in a data rectangle.
use super::{Bounds, Check, Run, Stat};
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct Summaries {}

impl Run<'_> {
  pub(super) fn aggregate(
    &mut self,
    bounds: Bounds,
    stat: Stat,
    depth: &mut usize,
  ) -> Check<f64> {
    let mut seen = HashSet::new();
    let mut sum = 0.0f64;
    let mut count = 0usize;
    let mut filled = 0usize;
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for row in bounds.top..bounds.bottom {
      self.budget.step(1)?;
      for col in bounds.left..bounds.right {
        let slot = self.tables[&bounds.table].data(
          row,
          col,
          &mut self.budget,
        )?;
        if !seen.insert(slot.key) {
          continue;
        }
        self.metrics.aggregate_cells += 1;
        let value = self.dependency(slot, depth)?;
        if value.has_image(&mut self.budget)?
          || !value.text(&mut self.budget)?.is_empty()
        {
          filled += 1;
        }
        if let Some(n) = value.numeric(&mut self.budget)? {
          sum += n;
          count += 1;
          min = min.min(n);
          max = max.max(n);
        }
      }
    }
    let n = match stat {
      Stat::Count => count as f64,
      Stat::CountA => filled as f64,
      Stat::Sum => sum,
      _ if count == 0 => {
        return Err("集計できる数値がありません");
      }
      Stat::Min => min,
      Stat::Max => max,
      Stat::Average => sum / count as f64,
    };
    if n.is_finite() {
      Ok(n)
    } else {
      Err("計算結果が有限の数値ではありません")
    }
  }
}
