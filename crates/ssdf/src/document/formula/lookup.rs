//! Locate matching coordinates before evaluating the result cell.
use super::{Check, Run, Search, Slot};

#[derive(Default)]
pub(super) struct Indexes {}

impl<'a> Run<'a> {
  pub(super) fn lookup(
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
      if if q.prefix {
        text.starts_with(q.term.as_ref())
      } else {
        text == q.term
      } {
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
