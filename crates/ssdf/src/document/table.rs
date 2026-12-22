use super::{
  Block, Cell, Inline, ListItem, NodeKey, Row,
  deserialize_nodes, deserialize_object, deserialize_present,
  nonblank_line,
};
use crate::summary_units;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum HeaderPosition {
  FirstRow,
  FirstColumn,
}

impl<'de> Deserialize<'de> for HeaderPosition {
  fn deserialize<D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Self, D::Error> {
    match String::deserialize(deserializer)?.as_str() {
      "first_row" => Ok(Self::FirstRow),
      "first_column" => Ok(Self::FirstColumn),
      other => Err(serde::de::Error::unknown_variant(
        other,
        &["first_row", "first_column"],
      )),
    }
  }
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(transparent)]
pub(super) struct TableIdent(pub(super) String);

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub(super) struct TableMetadata {
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub(super) key: Option<NodeKey>,
  #[serde(
    default,
    deserialize_with = "deserialize_present",
    skip_serializing_if = "Option::is_none"
  )]
  pub(super) id: Option<TableIdent>,
  #[serde(
    default,
    deserialize_with = "deserialize_present",
    skip_serializing_if = "Option::is_none"
  )]
  pub(super) display_name: Option<String>,
  #[serde(
    default,
    deserialize_with = "deserialize_present",
    skip_serializing_if = "Option::is_none"
  )]
  pub(super) description: Option<String>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub(super) struct TableSettings {
  #[serde(
    default,
    deserialize_with = "deserialize_present",
    skip_serializing_if = "Option::is_none"
  )]
  pub(super) header_position: Option<HeaderPosition>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub(super) struct TableHeader {
  #[serde(deserialize_with = "deserialize_object")]
  pub(super) metadata: TableMetadata,
  #[serde(deserialize_with = "deserialize_object")]
  pub(super) settings: TableSettings,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub(super) struct TableBody {
  #[serde(deserialize_with = "deserialize_nodes")]
  pub(super) rows: Vec<Row>,
}

impl TableBody {
  pub(super) fn cells(&self) -> impl Iterator<Item = &Cell> {
    self
      .rows
      .iter()
      .flat_map(|Row::TableRow { cols, .. }| cols)
      .filter(|cell| !matches!(cell, Cell::Dummy { .. }))
  }

  pub(super) fn inlines(
    &self,
  ) -> impl Iterator<Item = &Inline> {
    self.cells().flat_map(|cell| match cell {
      Cell::Inline { children, .. } => children.as_slice(),
      Cell::Function { .. } | Cell::Dummy { .. } => &[],
    })
  }
}

impl Block {
  pub(super) fn visit_tables(
    &mut self,
    visit: &mut impl FnMut(
      &TableHeader,
      &mut TableBody,
    ) -> Result<()>,
  ) -> Result<()> {
    match self {
      Self::Table { header, body } => visit(header, body)?,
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
      | Self::Function(_)
      | Self::Reference { .. }
      | Self::HorizontalRule { .. }
      | Self::Image(_) => {}
    }
    Ok(())
  }
}

impl TableMetadata {
  pub(super) fn validate(
    &self,
    ids: &mut HashSet<String>,
  ) -> Result<()> {
    if let Some(TableIdent(id)) = &self.id {
      ensure!(
        (1..=32).contains(&id.len())
          && id.bytes().all(|b| b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'_')),
        "invalid table id"
      );
      ensure!(
        ids.insert(id.clone()),
        "duplicate table id {id}"
      );
    }
    if let Some(name) = &self.display_name {
      ensure!(
        nonblank_line(name) && summary_units(name) <= 60,
        "invalid table display_name"
      );
    }
    if let Some(description) = &self.description {
      ensure!(
        !description.trim().is_empty()
          && !description.chars().any(|ch| ch.is_control()
            && !matches!(ch, '\t' | '\n' | '\r'))
          && summary_units(description) <= 300,
        "invalid table description"
      );
    }
    Ok(())
  }
}

// The free intervals contain the coordinates not yet covered in the current
// row. Each real cell must begin in the first gap, while each dummy must
// describe the whole occupied run before the next gap. The work depends on
// stored owners and dummy runs, even when many spans cover the same row.
pub(super) fn validate(
  version: u8,
  position: Option<HeaderPosition>,
  rows: &mut [Row],
) -> Result<()> {
  let Some(Row::TableRow { cols, .. }) = rows.first() else {
    return Ok(());
  };
  let width = cols.iter().try_fold(0u64, |width, cell| {
    let count = match cell {
      Cell::Inline { .. } | Cell::Function { .. } => 1,
      Cell::Dummy { count } => u64::from(count.get()),
    };
    width.checked_add(count).context("table width overflow")
  })?;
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
  for (row, Row::TableRow { cols, .. }) in
    rows.iter_mut().enumerate()
  {
    for (start, end) in std::mem::take(&mut expires[row]) {
      release(&mut free, start, end);
    }
    let mut cursor = 0u64;
    for cell in cols {
      if let Cell::Function { formula, .. } = cell {
        ensure!(
          version >= 10,
          "function_cell requires SSDF v10"
        );
        ensure!(
          !(position == Some(HeaderPosition::FirstRow)
            && row == 0
            || position == Some(HeaderPosition::FirstColumn)
              && cursor == 0),
          "a table header cannot be a function_cell"
        );
        formula.validate(version)?;
      }
      match cell {
        Cell::Dummy { count } => {
          let next = free
            .first_key_value()
            .map_or(width, |(&start, _)| start);
          ensure!(
            next.checked_sub(cursor)
              == Some(u64::from(count.get())),
            "invalid table dummy run at row {row}, column {cursor}"
          );
          cursor = next;
        }
        Cell::Inline {
          rowspan, colspan, ..
        }
        | Cell::Function {
          rowspan, colspan, ..
        } => {
          let h = u64::from(rowspan.map_or(1, |n| n.get()));
          let w = u64::from(colspan.map_or(1, |n| n.get()));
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
            col == cursor,
            "missing table dummy run at row {row}, column {cursor}"
          );
          ensure!(
            w <= gap_end - col,
            "colspan overlaps another cell or exceeds table width"
          );
          ensure!(
            !(position == Some(HeaderPosition::FirstRow)
              && row == 0
              && h > 1
              || position == Some(HeaderPosition::FirstColumn)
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
          cursor += 1;
        }
      }
    }
    ensure!(
      cursor == width && free.is_empty(),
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
