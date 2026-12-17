use super::{Block, Cell, ListItem, NodeKey, Row};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum HeaderPosition {
  FirstRow,
  FirstColumn,
  None,
}

impl<'de> Deserialize<'de> for HeaderPosition {
  fn deserialize<D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Self, D::Error> {
    match String::deserialize(deserializer)?.as_str() {
      "first_row" => Ok(Self::FirstRow),
      "first_column" => Ok(Self::FirstColumn),
      "none" => Ok(Self::None),
      other => Err(serde::de::Error::unknown_variant(
        other,
        &["first_row", "first_column", "none"],
      )),
    }
  }
}

impl Block {
  pub(super) fn visit_tables(
    &mut self,
    visit: &mut impl FnMut(
      &mut Option<HeaderPosition>,
      &mut [Row],
    ) -> Result<()>,
  ) -> Result<()> {
    match self {
      Self::Table {
        header_position,
        children,
        ..
      } => visit(header_position, children)?,
      Self::Section { children, .. }
      | Self::Quote { children, .. }
      | Self::Collapse { children, .. }
      | Self::Box { children, .. } => {
        for child in children {
          child.visit_tables(visit)?;
        }
      }
      Self::List { children, .. } => {
        for ListItem::ListItem { children, .. } in children {
          for child in children {
            child.visit_tables(visit)?;
          }
        }
      }
      Self::Paragraph { .. }
      | Self::Code { .. }
      | Self::HorizontalRule { .. }
      | Self::Image { .. } => {}
    }
    Ok(())
  }
}

pub(super) fn validate(
  version: u8,
  position: Option<HeaderPosition>,
  rows: &mut [Row],
) -> Result<()> {
  if version < 4 {
    ensure!(
      position.is_none(),
      "header_position requires SSDF v4"
    );
    for Row::TableRow { children, .. } in rows {
      for Cell::TableCell {
        header,
        rowspan,
        colspan,
        ..
      } in children
      {
        ensure!(
          rowspan.is_none() && colspan.is_none(),
          "cell spans require SSDF v4"
        );
        // The v1–v3 DTO always serialized this field, including its implicit false default.
        header.get_or_insert(false);
      }
    }
    return Ok(());
  }
  let position = position
    .context("missing table header_position in SSDF v4")?;
  validate_rectangle(position, rows)
}

// Available column intervals for the current row. A cell must start in the
// first gap and fit completely there. Its columns become available again only
// when its rowspan ends. Work and memory depend on owner cells, not span area.
fn validate_rectangle(
  position: HeaderPosition,
  rows: &mut [Row],
) -> Result<()> {
  let Some(Row::TableRow { children, .. }) = rows.first()
  else {
    return Ok(());
  };
  let width = children.iter().try_fold(
    0u64,
    |width, Cell::TableCell { colspan, .. }| {
      width
        .checked_add(colspan.map_or(1, |n| n.get()))
        .context("table width overflow")
    },
  )?;
  ensure!(
    width < (1 << 53),
    "table width exceeds the exact coordinate range"
  );
  let height = rows.len();
  let mut expires = vec![Vec::new(); height];
  let mut free = BTreeMap::new();
  if width != 0 {
    free.insert(0, width);
  }
  for (row, Row::TableRow { children, .. }) in
    rows.iter_mut().enumerate()
  {
    for (start, end) in std::mem::take(&mut expires[row]) {
      release(&mut free, start, end);
    }
    for Cell::TableCell {
      header,
      rowspan,
      colspan,
      ..
    } in children
    {
      ensure!(
        header.is_none(),
        "cell.header is invalid in SSDF v4"
      );
      let h = rowspan.map_or(1, |n| n.get());
      let w = colspan.map_or(1, |n| n.get());
      // Native HTMLTableCellElement span limits and the maximum number of
      // editable cells that unmerging a single owner can create.
      ensure!(
        h <= 65_534 && w <= 1_000 && h * w <= 65_536,
        "table cell span exceeds its limit"
      );
      ensure!(
        h <= (height - row) as u64,
        "rowspan exceeds table height"
      );
      let (col, gap_end) = free
        .pop_first()
        .context("table row exceeds its width")?;
      ensure!(
        w <= gap_end - col,
        "colspan overlaps another cell or exceeds table width"
      );
      ensure!(
        !(position == HeaderPosition::FirstRow
          && row == 0
          && h > 1
          || position == HeaderPosition::FirstColumn
            && col == 0
            && w > 1),
        "cell spans both header and data coordinates"
      );
      let end = col + w;
      if end < gap_end {
        free.insert(end, gap_end);
      }
      let next = row + h as usize;
      if next < height {
        expires[next].push((col, end));
      }
      if h == 1 {
        *rowspan = None;
      }
      if w == 1 {
        *colspan = None;
      }
    }
    ensure!(
      free.is_empty(),
      "uncovered table coordinate at row {row}"
    );
  }
  Ok(())
}

fn release(
  free: &mut BTreeMap<u64, u64>,
  mut start: u64,
  mut end: u64,
) {
  if let Some((&left, &right)) = free.range(..start).next_back()
    && right == start
  {
    free.remove(&left);
    start = left;
  }
  if let Some(right) = free.remove(&end) {
    end = right;
  }
  free.insert(start, end);
}

// A ragged legacy body can imply quadratically many new stored nodes. Bound
// newly synthesized cells across the document, leaving existing cells intact.
pub(super) const MAX_PADDING_CELLS: usize = 65_536;

pub(super) fn upgrade(
  rows: &mut [Row],
  keys: &mut HashSet<NodeKey>,
  remaining: &mut usize,
) -> Result<HeaderPosition> {
  let width = rows
    .iter()
    .map(|Row::TableRow { children, .. }| children.len())
    .max()
    .unwrap_or(0);
  let mut any_header = false;
  let mut first_column = !(rows.len() == 1 && width == 1);
  for Row::TableRow { children, .. } in rows.iter() {
    *remaining = remaining
      .checked_sub(width - children.len())
      .context("legacy table padding exceeds document limit")?;
    first_column &= !children.is_empty();
    for (col, Cell::TableCell { header, .. }) in
      children.iter().enumerate()
    {
      let is_header = *header == Some(true);
      any_header |= is_header;
      first_column &= is_header == (col == 0);
    }
  }
  for Row::TableRow { key, children } in rows {
    for Cell::TableCell { header, .. } in &mut *children {
      *header = None;
    }
    let row = key.expect("validated row key");
    for col in children.len()..width {
      children.push(Cell::TableCell {
        key: Some(padding_key(row, col, keys)),
        header: None,
        rowspan: None,
        colspan: None,
        children: Vec::new(),
      });
    }
  }
  Ok(if !any_header {
    HeaderPosition::None
  } else if first_column {
    HeaderPosition::FirstColumn
  } else {
    HeaderPosition::FirstRow
  })
}

fn padding_key(
  row: NodeKey,
  col: usize,
  keys: &mut HashSet<NodeKey>,
) -> NodeKey {
  let mut seed = Sha256::new();
  seed.update(b"sousarc-ssdf-table-padding-v4\0");
  seed.update(row.0);
  seed.update((col as u64).to_be_bytes());
  for attempt in 0u64.. {
    let mut hash = seed.clone();
    hash.update(attempt.to_be_bytes());
    let key = NodeKey(hash.finalize()[..8].try_into().unwrap());
    if keys.insert(key) {
      return key;
    }
  }
  unreachable!("all 64-bit keys exhausted")
}
