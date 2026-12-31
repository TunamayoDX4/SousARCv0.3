//! A possible host connection. No remote syntax or implicit I/O in the VM.
use super::*;
use crate::document::{
  reference::Target, target::locate_target,
};
use serde_json::json;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use uuid::Uuid;

const EXPORT: &str = "01900123-4567-7000-8000-000000000003";

/// The host sees authorized snapshots only. It supplies an evaluation
/// namespace, not a bare table that might alias keys in another document.
fn exported_table<'a>(
  visible: &'a HashMap<Uuid, Document>,
  document: Uuid,
  export: &str,
) -> Option<(Run<'a>, NodeKey)> {
  let doc = visible.get(&document)?;
  let target @ Target::Table { .. } =
    doc.export_target(export)?
  else {
    return None;
  };
  let (_, key) = locate_target(&doc.0.root, target)?;
  Some((Run::new(&doc.0, None).0, key))
}

fn age((run, key): &mut (Run<'_>, NodeKey)) -> Rc<str> {
  let mut args = vec![
    Value::Text("名前".into()),
    Value::Text("Beryl".into()),
    Value::Text("年齢".into()),
  ];
  let spec = parser::Lookup {
    axis: Axis::Row,
    relative: false,
    mode: parser::MatchMode::Exact,
    unique: true,
  };
  let query = run.tables[key]
    .search(spec, &mut args, &mut run.budget, &mut run.inputs)
    .unwrap();
  let mut depth = 1;
  let slot = run.lookup(query, &mut depth).unwrap().unwrap();
  run
    .dependency(slot, &mut depth)
    .unwrap()
    .text(&mut run.budget)
    .unwrap()
}

#[test]
fn same_keys_in_distinct_sources_require_an_explicit_table_export()
 {
  let mut input: serde_json::Value =
    serde_json::from_str(include_str!(
      "../../../tests/fixtures/table-functions.json"
    ))
    .unwrap();
  let a = Uuid::from_u128(1);
  let b = Uuid::from_u128(2);
  let mut visible = HashMap::new();
  let target = "/metadata/exports/0/target";
  *input.pointer_mut(target).unwrap() =
    json!({"kind":"table","key":"people0000A"});
  visible
    .insert(a, serde_json::from_value(input.clone()).unwrap());
  assert!(exported_table(&visible, b, EXPORT).is_none());
  assert!(exported_table(&visible, a, "people0000A").is_none());
  *input.pointer_mut("/doc-root/children/0/body/rows/1/cols/1/children/0/children/0/text").unwrap() = json!("42");
  visible
    .insert(b, serde_json::from_value(input.clone()).unwrap());
  {
    let mut left = exported_table(&visible, a, EXPORT).unwrap();
    let mut right =
      exported_table(&visible, b, EXPORT).unwrap();
    assert_eq!(&*age(&mut left), "24");
    assert_eq!(&*age(&mut right), "42");
    assert_eq!(&*age(&mut left), "24");
    assert_eq!(left.0.metrics.lookup_hits, 1);
  }
  visible
    .get_mut(&a)
    .unwrap()
    .set_exports(vec![])
    .unwrap();
  assert!(exported_table(&visible, a, EXPORT).is_none());
  // Even a one-block export that happens to contain a table is not one.
  for other in [
    json!({"kind":"section", "key":"AAAAAAAAAAE"}),
    json!({"kind":"heading", "key":"AAAAAAAAAAE"}),
    json!({"kind":"blocks", "parent":"AAAAAAAAAAE", "keys":["people0000A"]}),
  ] {
    *input.pointer_mut(target).unwrap() = other;
    visible.insert(
      b,
      serde_json::from_value(input.clone()).unwrap(),
    );
    assert!(exported_table(&visible, b, EXPORT).is_none());
  }
}
