//! Independent, coordinate-by-coordinate oracle for differential tests.
//! Run with the same shared work and output limits as the indexed engine.
use super::{Bounds, Check, Run, Search, Slot, Stat};
use std::collections::HashSet;

impl Run<'_> {
  pub(super) fn direct_aggregate(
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

impl<'a> Run<'a> {
  pub(super) fn direct_lookup(
    &mut self,
    q: Search,
    depth: &mut usize,
  ) -> Check<Option<Slot<'a>>> {
    let mut found = None;
    for pos in 0..self.tables[&q.table].count(q.axis) {
      let slot = self.tables[&q.table].along(
        q.axis,
        pos,
        q.find,
        &mut self.budget,
      )?;
      self.metrics.candidates += 1;
      let text =
        self.dependency(slot, depth)?.text(&mut self.budget)?;
      self
        .budget
        .step(1 + text.len().min(q.term.len()) / 64)?;
      let matches = if q.prefix {
        text.starts_with(q.term.as_ref())
      } else {
        text == q.term
      };
      if matches {
        if found.replace(pos).is_some() {
          return Err("検索に一致する位置が複数あります");
        }
        if !q.unique {
          break;
        }
      }
    }
    found
      .map(|pos| {
        self.tables[&q.table].along(
          q.axis,
          pos,
          q.result,
          &mut self.budget,
        )
      })
      .transpose()
  }
}
