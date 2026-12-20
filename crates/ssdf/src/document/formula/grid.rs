//! Sparse lookup over the validated SSDF grid. A dummy run advances the
//! coordinate without allocating an entry for each covered position.
use super::{
  Budget, Check, Value,
  parser::{Axis, Reference},
};
use crate::document::{
  Cell, NodeKey, Row, TableBody, TableHeader,
  table::HeaderPosition,
};
use std::{cell::OnceCell, collections::HashMap, rc::Rc};

// A table has at most one header axis. None marks a name spanning multiple coordinates.
type HeaderNames = HashMap<Rc<str>, Option<i64>>;
// A block of 2^level columns maps to (row, slot) pairs in row order.
type SpanLevel = HashMap<i64, Vec<(usize, usize)>>;

#[derive(Clone, Copy)]
pub(super) struct Slot<'a> {
  pub key: NodeKey,
  pub cell: &'a Cell,
  pub table: NodeKey,
  row: i64,
  col: i64,
  height: i64,
  width: i64,
}

pub(super) struct Grid<'a> {
  key: NodeKey,
  rows: Vec<Vec<Slot<'a>>>,
  spans: Vec<SpanLevel>,
  width: i64,
  skip_rows: i64,
  skip_cols: i64,
  names: OnceCell<Check<HeaderNames>>,
}

pub(super) type Tables<'a> = HashMap<NodeKey, Grid<'a>>;

const RANGE: &str = "参照先が範囲外です";
const NO_HEADER: &str = "この方向に見出しがありません";

impl<'a> Grid<'a> {
  pub fn new(
    header: &TableHeader,
    body: &'a TableBody,
  ) -> Self {
    let key = header.metadata.key.expect("validated table");
    let position = header.settings.header_position;
    let mut width = 0;
    let mut spans = Vec::new();
    let rows = body
      .rows
      .iter()
      .enumerate()
      .map(|(row, Row::TableRow { cols, .. })| {
        let mut col = 0;
        let mut slots = Vec::new();
        for cell in cols {
          match cell {
            Cell::Dummy { count } => {
              col += i64::from(count.get())
            }
            Cell::Inline {
              key: cell_key,
              rowspan,
              colspan,
              ..
            }
            | Cell::Function {
              key: cell_key,
              rowspan,
              colspan,
              ..
            } => {
              slots.push(Slot {
                key: cell_key.expect("validated cell"),
                table: key,
                cell,
                row: row as i64,
                col,
                height: i64::from(
                  rowspan.map_or(1, |v| v.get()),
                ),
                width: i64::from(
                  colspan.map_or(1, |v| v.get()),
                ),
              });
              col += 1;
            }
          }
        }
        width = col;
        for (index, slot) in slots.iter().enumerate() {
          if slot.height > 1 {
            index_span(&mut spans, slot, (row, index));
          }
        }
        slots
      })
      .collect();
    Self {
      key,
      rows,
      spans,
      width,
      skip_rows: i64::from(
        position == Some(HeaderPosition::FirstRow),
      ),
      skip_cols: i64::from(
        position == Some(HeaderPosition::FirstColumn),
      ),
      names: OnceCell::new(),
    }
  }

  pub fn slots(&self) -> impl Iterator<Item = Slot<'a>> + '_ {
    self.rows.iter().flatten().copied()
  }

  pub fn count(&self, axis: Axis) -> i64 {
    match axis {
      Axis::Row => self.rows.len() as i64 - self.skip_rows,
      Axis::Column => self.width - self.skip_cols,
    }
    .max(0)
  }

  pub fn index(&self, slot: Slot<'_>, axis: Axis) -> i64 {
    match axis {
      Axis::Row => slot.row - self.skip_rows,
      Axis::Column => slot.col - self.skip_cols,
    }
  }

  fn at(
    &self,
    row: i64,
    col: i64,
    budget: &mut Budget,
  ) -> Check<Slot<'a>> {
    if !(0..self.width).contains(&col)
      || !(0..self.rows.len() as i64).contains(&row)
    {
      return Err(RANGE);
    }
    // Most cells, including horizontal merges, start on this row.
    let index = row as usize;
    let line = &self.rows[index];
    budget.step(1)?;
    let end = line.partition_point(|slot| slot.col <= col);
    if end > 0 {
      let slot = line[end - 1];
      if slot.col + slot.width > col {
        return Ok(slot);
      }
    }
    // Each block is fully covered by every span indexed there. Their
    // row ranges are disjoint, so only one predecessor can own this cell.
    for (level, blocks) in self.spans.iter().enumerate() {
      budget.step(1)?;
      let Some(entries) = blocks.get(&(col >> level)) else {
        continue;
      };
      let end = entries.partition_point(|&(r, _)| r <= index);
      if end > 0 {
        let (r, i) = entries[end - 1];
        let slot = self.rows[r][i];
        if slot.row + slot.height > row {
          return Ok(slot);
        }
      }
    }
    Err(RANGE)
  }

  fn has_header(&self, axis: Axis) -> bool {
    match axis {
      Axis::Row => self.skip_cols == 1,
      Axis::Column => self.skip_rows == 1,
    }
  }

  fn named(
    &self,
    axis: Axis,
    name: &str,
    budget: &mut Budget,
  ) -> Check<i64> {
    if name.is_empty() {
      return Err("空の見出し名は使えません");
    }
    if !self.has_header(axis) {
      return Err(NO_HEADER);
    }
    budget.step(1 + name.len() / 64)?;
    let names = self
      .names
      .get_or_init(|| self.header_names(axis, budget));
    match names.as_ref().map_err(|e| *e)?.get(name) {
      Some(Some(index)) => Ok(*index),
      Some(None) => {
        Err("同じ見出しが複数あります。番号で指定してください")
      }
      None => Err("一致する見出しがありません"),
    }
  }

  fn header_names(
    &self,
    axis: Axis,
    budget: &mut Budget,
  ) -> Check<HeaderNames> {
    let mut names = HeaderNames::new();
    // Only the first row or the first column can contribute names. Count
    // coordinates, not just owners: a merged header is ambiguous on its own.
    let rows = match axis {
      Axis::Column => self.rows.len().min(1),
      Axis::Row => self.rows.len(),
    };
    for line in &self.rows[..rows] {
      budget.step(1)?;
      for slot in line {
        if matches!(axis, Axis::Row) && slot.col != 0 {
          break;
        }
        budget.step(1)?;
        let Cell::Inline { children, .. } = slot.cell else {
          return Err(NO_HEADER);
        };
        let name = budget.text(slot.key, children)?;
        if !name.is_empty() {
          let single = slot.height == 1 && slot.width == 1;
          names
            .entry(name)
            .and_modify(|i| *i = None)
            .or_insert_with(|| {
              single.then(|| self.index(*slot, axis))
            });
        }
      }
    }
    Ok(names)
  }

  fn coordinate(
    &self,
    axis: Axis,
    value: Value<'_>,
    budget: &mut Budget,
  ) -> Check<i64> {
    match value {
      Value::Text(name) => self.named(axis, &name, budget),
      _ => value.integer(),
    }
  }

  fn data(
    &self,
    row: i64,
    col: i64,
    budget: &mut Budget,
  ) -> Check<Slot<'a>> {
    if row < 0 || col < 0 {
      return Err(RANGE);
    }
    self.at(row + self.skip_rows, col + self.skip_cols, budget)
  }

  pub fn resolve(
    &self,
    from: Slot<'a>,
    reference: Reference,
    operands: &mut Vec<Value<'a>>,
    budget: &mut Budget,
  ) -> Check<Slot<'a>> {
    let last = operands.pop().expect("typed coordinate");
    match reference {
      Reference::Header(_, axis) => {
        if !self.has_header(axis) {
          return Err(NO_HEADER);
        }
        let i = last.integer()?;
        match axis {
          Axis::Row => self.at(i, 0, budget),
          Axis::Column => self.at(0, i, budget),
        }
      }
      Reference::Absolute(_) => {
        let first = operands.pop().expect("typed coordinate");
        let row = self.coordinate(Axis::Row, first, budget)?;
        let col =
          self.coordinate(Axis::Column, last, budget)?;
        self.data(row, col, budget)
      }
      Reference::Offset => {
        debug_assert_eq!(self.key, from.table);
        let dr =
          operands.pop().expect("typed offset").integer()?;
        let dc = last.integer()?;
        self.data(
          self.index(from, Axis::Row) + dr,
          self.index(from, Axis::Column) + dc,
          budget,
        )
      }
    }
  }
}

// Cover [col, end) with the largest aligned power-of-two blocks that
// fit. A colspan of at most 1,000 needs at most ten levels, regardless
// of its rowspan. Neither wide dummy runs nor tall spans are expanded.
fn index_span(
  spans: &mut Vec<SpanLevel>,
  slot: &Slot<'_>,
  owner: (usize, usize),
) {
  let mut col = slot.col;
  let end = col + slot.width;
  while col < end {
    let level =
      col.trailing_zeros().min((end - col).ilog2()) as usize;
    if spans.len() <= level {
      spans.resize_with(level + 1, HashMap::new);
    }
    spans[level]
      .entry(col >> level)
      .or_default()
      .push(owner);
    col += 1 << level;
  }
}
