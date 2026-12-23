//! Resolve selections against a validated, keyed source table. Coordinates
//! include headers. Formulas are projected later using the original table.
use super::{
  Block, Cell, NodeKey, Row, TableBody, reference::Target,
  table::HeaderPosition,
};
use anyhow::{Result, ensure};
use std::{collections::HashSet, num::NonZeroU32};

const LIMIT: usize = 65_536;

fn key(text: &str) -> Option<NodeKey> {
  NodeKey::try_from(text).ok()
}

/// Structural checks must also work for retrievals with no readable source.
pub(super) fn validate(target: &Target) -> Result<()> {
  let (table, keys) = match target {
    Target::Row { table, keys } => {
      ensure!(
        (1..=LIMIT).contains(&keys.len()),
        "invalid row range"
      );
      (table, keys.as_slice())
    }
    Target::Cell { table, key } => {
      (table, std::slice::from_ref(key))
    }
    Target::Rect {
      table,
      width,
      height,
      owners,
    } => {
      let area = u64::from(*width) * u64::from(*height);
      ensure!(
        (1..=LIMIT as u64).contains(&area)
          && !owners.is_empty()
          && owners.len() <= area as usize,
        "invalid rectangle dimensions"
      );
      let mut seen =
        HashSet::from([NodeKey::try_from(table.as_str())?]);
      let mut covered = vec![false; area as usize];
      let mut previous = None;
      for owner in owners {
        let (row, col, h, w) =
          (owner.row, owner.col, owner.rowspan, owner.colspan);
        ensure!(
          seen.insert(NodeKey::try_from(owner.key.as_str())?)
            && previous.is_none_or(|p| p < (row, col))
            && row < *height
            && col < *width
            && (1..=65_534).contains(&h)
            && (1..=1_000).contains(&w)
            && h <= height - row
            && w <= width - col,
          "invalid rectangle owner"
        );
        previous = Some((row, col));
        for r in row..row + h {
          for c in col..col + w {
            let slot = &mut covered[(r * width + c) as usize];
            ensure!(!*slot, "overlapping rectangle owners");
            *slot = true;
          }
        }
      }
      ensure!(
        covered.into_iter().all(|x| x),
        "incomplete rectangle"
      );
      return Ok(());
    }
    _ => return Ok(()),
  };
  let mut seen =
    HashSet::from([NodeKey::try_from(table.as_str())?]);
  for k in keys {
    ensure!(
      seen.insert(NodeKey::try_from(k.as_str())?),
      "duplicate grid key"
    );
  }
  Ok(())
}

fn owner(cell: &Cell) -> Option<(NodeKey, u32, u32)> {
  match cell {
    Cell::Inline {
      key,
      rowspan,
      colspan,
      ..
    }
    | Cell::Function {
      key,
      rowspan,
      colspan,
      ..
    } => Some((
      (*key)?,
      rowspan.map_or(1, NonZeroU32::get),
      colspan.map_or(1, NonZeroU32::get),
    )),
    Cell::Dummy { .. } => None,
  }
}

pub(super) fn cell<'a>(
  block: &'a Block,
  target: &Target,
) -> Option<&'a Cell> {
  let Block::Table { header, body } = block else {
    return None;
  };
  let Target::Cell { table, key: wanted } = target else {
    return None;
  };
  let wanted = key(wanted)?;
  if header.metadata.key? != key(table)?
    || Some(wanted) == header.metadata.key
  {
    return None;
  }
  body
    .cells()
    .find(|c| owner(c).is_some_and(|(k, _, _)| k == wanted))
}

// Real origins consume one column. The rest of each span is encoded
// as part of a dummy run, possibly shared with other spans.
fn advance(cell: &Cell) -> u64 {
  match cell {
    Cell::Dummy { count } => u64::from(count.get()),
    _ => 1,
  }
}

fn origin(
  rows: &[Row],
  first: NodeKey,
) -> Option<(usize, u64)> {
  for (row, Row::TableRow { cols, .. }) in
    rows.iter().enumerate()
  {
    let mut col = 0;
    for cell in cols {
      if owner(cell).is_some_and(|(k, _, _)| k == first) {
        return Some((row, col));
      }
      col += advance(cell);
    }
  }
  None
}

pub(super) fn select(
  block: &Block,
  target: &Target,
) -> Option<Block> {
  let Block::Table { header, body } = block else {
    return None;
  };
  validate(target).ok()?;
  let rows = &body.rows;
  let (top, left, height, width, mut expected) = match target {
    Target::Row { table, keys }
      if header.metadata.key? == key(table)? =>
    {
      let first = key(keys.first()?)?;
      let top = rows.iter().position(
        |Row::TableRow { key, .. }| *key == Some(first),
      )?;
      let selected = rows.get(top..top + keys.len())?;
      for (Row::TableRow { key: k, .. }, text) in
        selected.iter().zip(keys)
      {
        if *k != Some(key(text)?) {
          return None;
        }
      }
      let Row::TableRow { cols, .. } = selected.first()?;
      let width = cols.iter().map(advance).sum::<u64>();
      if width == 0 || width > (LIMIT / keys.len()) as u64 {
        return None;
      }
      (top, 0, keys.len(), width, None)
    }
    Target::Rect {
      table,
      width,
      height,
      owners,
    } if header.metadata.key? == key(table)? => {
      let (top, left) =
        origin(rows, key(&owners.first()?.key)?)?;
      (
        top,
        left,
        *height as usize,
        u64::from(*width),
        Some(owners.iter()),
      )
    }
    _ => return None,
  };
  let right = left + width;
  let mut result = Vec::with_capacity(height);
  let mut area = 0u64;
  for (r, Row::TableRow { key: row_key, cols }) in
    rows.get(top..top + height)?.iter().enumerate()
  {
    let mut out = Vec::new();
    let mut col = 0;
    for cell in cols {
      let start = col;
      col += advance(cell);
      if col <= left {
        continue;
      }
      if start >= right {
        break;
      }
      if matches!(cell, Cell::Dummy { .. }) {
        let n = col.min(right) - start.max(left);
        out.push(Cell::Dummy {
          count: NonZeroU32::new(n as u32)?,
        });
        continue;
      }
      let (k, h, w) = owner(cell)?;
      if h as usize > height - r || u64::from(w) > right - start
      {
        return None;
      }
      if let Some(iter) = &mut expected {
        let o = iter.next()?;
        if (k, r, start - left, h, w)
          != (
            key(&o.key)?,
            o.row as usize,
            u64::from(o.col),
            o.rowspan,
            o.colspan,
          )
        {
          return None;
        }
      }
      area += u64::from(h) * u64::from(w);
      out.push(cell.clone());
    }
    result.push(Row::TableRow {
      key: *row_key,
      cols: out,
    });
  }
  // A merge starting above or to the left leaves uncovered slots.
  if area != width * height as u64
    || expected.is_some_and(|mut it| it.next().is_some())
  {
    return None;
  }
  let mut header = header.clone();
  header.settings.header_position =
    header.settings.header_position.filter(|pos| match pos {
      HeaderPosition::FirstRow => top == 0,
      HeaderPosition::FirstColumn => left == 0,
    });
  Some(Block::Table {
    header,
    body: TableBody { rows: result },
  })
}

#[cfg(test)]
mod tests;
