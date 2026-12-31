use super::*;
use crate::document::{reference::OwnerCell, table};
use serde_json::{Value, json};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

fn id(n: u64) -> String {
  NodeKey(n.to_be_bytes()).into()
}

fn table(rows: Vec<Value>, settings: Value) -> Block {
  let mut block: Block = serde_json::from_value(json!({
    "type":"table","header":{"metadata":{"key":id(0),"id":"test"},"settings":settings},
    "body":{"rows":rows}
  })).unwrap();
  let Block::Table { header, body } = &mut block else {
    unreachable!()
  };
  table::validate(
    13,
    header.settings.header_position,
    &mut body.rows,
  )
  .unwrap();
  block
}

fn row(n: u64, cols: Vec<Value>) -> Value {
  json!({"type":"table_row","key":id(n),"cols":cols})
}

fn plain(n: u64) -> Value {
  json!({"type":"table_cell","key":id(n),"children":[]})
}

fn dummy(count: u32) -> Value {
  json!({"type":"dummy","count":count})
}

fn formula() -> Value {
  json!({"type":"function_cell","key":id(8),"rowspan":2,"colspan":2,
    "formula":{"language_version":1,"source":"1 + 2"}})
}

fn slot(
  n: u64,
  row: u32,
  col: u32,
  rowspan: u32,
  colspan: u32,
) -> OwnerCell {
  OwnerCell {
    key: id(n),
    row,
    col,
    rowspan,
    colspan,
  }
}

fn rect(
  width: u32,
  height: u32,
  owners: Vec<OwnerCell>,
) -> Target {
  Target::Rect {
    table: id(0),
    width,
    height,
    owners,
  }
}

fn rows(keys: &[u64]) -> Target {
  Target::Row {
    table: id(0),
    keys: keys.iter().copied().map(id).collect(),
  }
}

fn merged() -> Block {
  let mut left = plain(7);
  left["rowspan"] = json!(2);
  table(
    vec![
      row(1, vec![plain(4), plain(5), plain(6)]),
      row(2, vec![left, formula(), dummy(1)]),
      row(3, vec![dummy(3)]),
    ],
    json!({"header_position":"first_row"}),
  )
}

#[test]
fn clips_shared_dummy_runs_and_keeps_original_keys_and_formulas()
 {
  let source = merged();
  let target = rect(2, 2, vec![slot(8, 0, 0, 2, 2)]);
  let expected = table(
    vec![
      row(2, vec![formula(), dummy(1)]),
      row(3, vec![dummy(2)]),
    ],
    json!({}),
  );
  assert_eq!(select(&source, &target), Some(expected));
  let header = json!({"header_position":"first_row"});
  assert_eq!(
    select(&source, &rect(1, 1, vec![slot(5, 0, 0, 1, 1)])),
    Some(table(vec![row(1, vec![plain(5)])], header))
  );
  assert_eq!(
    select(&source, &rows(&[1, 2, 3])),
    Some(source.clone())
  );
  for keys in [[2], [3]] {
    assert!(select(&source, &rows(&keys)).is_none());
  }
  assert!(select(&source, &rows(&[2, 3])).is_some());
}

#[test]
fn follows_moves_and_whole_rows_but_rejects_interior_edits() {
  let header = json!({"header_position":"first_column"});
  let first = row(1, vec![plain(4), plain(5)]);
  let last = row(2, vec![plain(6), plain(7)]);
  let original =
    table(vec![first.clone(), last.clone()], header.clone());
  let rectangle = rect(
    2,
    2,
    vec![
      slot(4, 0, 0, 1, 1),
      slot(5, 0, 1, 1, 1),
      slot(6, 1, 0, 1, 1),
      slot(7, 1, 1, 1, 1),
    ],
  );
  let both = rows(&[1, 2]);
  assert_eq!(
    select(&original, &rectangle),
    Some(original.clone())
  );
  let moved = table(
    vec![
      row(3, vec![plain(8), plain(9), plain(10)]),
      row(1, vec![plain(11), plain(4), plain(5)]),
      row(2, vec![plain(12), plain(6), plain(7)]),
    ],
    header.clone(),
  );
  assert_eq!(
    select(&moved, &rectangle),
    Some(table(vec![first.clone(), last.clone()], json!({})))
  );
  let wider = table(
    vec![
      row(1, vec![plain(4), plain(11), plain(5)]),
      row(2, vec![plain(6), plain(12), plain(7)]),
    ],
    header.clone(),
  );
  assert_eq!(select(&wider, &both), Some(wider.clone()));
  assert!(select(&wider, &rectangle).is_none());
  let taller = table(
    vec![first, row(3, vec![plain(8), plain(9)]), last],
    header,
  );
  assert!(select(&taller, &rectangle).is_none());
  assert!(select(&taller, &both).is_none());
  assert!(select(&original, &rows(&[2, 1])).is_none());
}

#[test]
fn split_preserves_only_the_surviving_owner_for_inline_references()
 {
  let source = merged();
  let split = table(
    vec![
      row(2, vec![plain(8), plain(9)]),
      row(3, vec![plain(10), plain(11)]),
    ],
    json!({}),
  );
  let one = Target::Cell {
    table: id(0),
    key: id(8),
  };
  assert!(matches!(
    cell(&source, &one),
    Some(Cell::Function { .. })
  ));
  assert!(matches!(
    cell(&split, &one),
    Some(Cell::Inline { .. })
  ));
  assert!(
    cell(
      &source,
      &Target::Cell {
        table: id(0),
        key: id(9)
      }
    )
    .is_none()
  );
  assert!(
    cell(
      &source,
      &Target::Cell {
        table: id(20),
        key: id(8)
      }
    )
    .is_none()
  );
  assert!(
    select(&split, &rect(2, 2, vec![slot(8, 0, 0, 2, 2)]))
      .is_none()
  );
  assert!(
    select(&source, &rect(1, 1, vec![slot(8, 0, 0, 1, 1)]))
      .is_none()
  );
  let mut wrong = rows(&[1]);
  if let Target::Row { table, .. } = &mut wrong {
    *table = id(20);
  }
  assert!(select(&source, &wrong).is_none());
}

#[test]
fn validates_wire_shape_and_bounds_before_source_lookup() {
  let a = slot(1, 0, 0, 1, 1);
  let b = slot(2, 0, 1, 1, 1);
  for invalid in [
    rows(&[]),
    rows(&[0]),
    rows(&[1, 1]),
    Target::Cell {
      table: id(0),
      key: id(0),
    },
    Target::Cell {
      table: "bad".into(),
      key: id(1),
    },
    rect(0, 2, vec![]),
    rect(u32::MAX, u32::MAX, vec![a.clone()]),
    rect(2, 1, vec![b.clone(), a.clone()]),
    rect(2, 1, vec![a.clone()]),
    rect(2, 1, vec![slot(1, 0, 0, 1, 2), b]),
    rect(2, 1, vec![a.clone(), slot(1, 0, 1, 1, 1)]),
    rect(1, 1, vec![slot(0, 0, 0, 1, 1)]),
    rect(
      1,
      1,
      vec![OwnerCell {
        key: "AAAAAAAAAAB".into(),
        ..a
      }],
    ),
    rect(1, 1, vec![slot(1, u32::MAX, 0, 1, 1)]),
    rect(1, 1, vec![slot(1, 0, 0, 0, 1)]),
    rect(1, 1, vec![slot(1, 0, 0, 1, u32::MAX)]),
    rect(1001, 1, vec![slot(1, 0, 0, 1, 1001)]),
    rect(1, 65535, vec![slot(1, 0, 0, 65535, 1)]),
    rect(256, 257, vec![slot(1, 0, 0, 257, 256)]),
  ] {
    assert!(validate(&invalid).is_err());
  }
  validate(&rect(256, 256, vec![slot(1, 0, 0, 256, 256)]))
    .unwrap();
}

#[test]
fn enforces_area_limit_even_for_compressed_rows() {
  let mut wide = plain(2);
  wide["colspan"] = json!(256);
  wide["rowspan"] = json!(256);
  let mut input = vec![row(1, vec![wide, dummy(255)])];
  input.extend((3..=257).map(|n| row(n, vec![dummy(256)])));
  let mut extra = plain(259);
  extra["colspan"] = json!(256);
  input.push(row(258, vec![extra, dummy(255)]));
  let source = table(input, json!({}));
  let mut keys = vec![1];
  keys.extend(3..=257);
  assert!(select(&source, &rows(&keys)).is_some());
  keys.push(258);
  assert!(select(&source, &rows(&keys)).is_none());
}
