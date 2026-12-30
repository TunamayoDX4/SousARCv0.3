use super::{Body, Document, WriteDocument, reference::Export};
use crate::{decode_named, pack, unpack};
use serde_json::{Value, json};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

const DOC: &str = "01900123-4567-7000-8000-000000000001";
const EXPORT: &str = "01900123-4567-7000-8000-000000000002";

fn original() -> Value {
  serde_json::from_str(include_str!(
    "../../tests/fixtures/functions.json"
  ))
  .unwrap()
}

fn write(input: &Value) -> anyhow::Result<Document> {
  let bytes = rmp_serde::to_vec_named(input)?;
  decode_named::<WriteDocument>(&bytes)?.into_document()
}

#[test]
fn partial_exports_upgrade_atomically_and_stale_targets_survive_only_as_drafts()
 {
  for target in [
    json!({"kind":"cell","table":"people0000A","key":"ageCell000A"}),
    json!({"kind":"row","table":"people0000A","keys":["dataRow000A"]}),
    json!({"kind":"rect","table":"people0000A","width":1,"height":1,
      "owners":[{"key":"ageCell000A","row":0,"col":0,"rowspan":1,"colspan":1}]}),
    json!({"kind":"range","parent":"ageCell000A",
      "start":{"key":"ageText000A","offset":0},"end":{"key":"ageText000A","offset":1}}),
  ] {
    let mut doc = write(&original()).unwrap();
    let export: Export = serde_json::from_value(
      json!({"id":EXPORT,"name":"一部","target":target}),
    )
    .unwrap();
    doc.set_exports(vec![export.clone()]).unwrap();
    assert_eq!(doc.schema_version(), 13);
    let mut body = json!(doc);
    assert_eq!(write(&body).unwrap(), doc);
    assert_eq!(
      unpack(&pack(&doc).unwrap(), 1024 * 1024).unwrap(),
      doc
    );
    body["schema_version"] = json!(12);
    assert!(write(&body).is_err());
    body["schema_version"] = json!(13);
    body["doc-root"]["children"] = json!([]);
    assert!(write(&body).is_err());
    let draft = serde_json::from_value::<Body>(body.clone())
      .unwrap()
      .validate_draft()
      .unwrap();
    assert_eq!(json!(draft), body);
    doc.set_exports(vec![]).unwrap();
    assert_eq!(doc.into_current().schema_version(), 13);
    let mut blank = Document::empty_with_title("新規").unwrap();
    assert!(blank.set_exports(vec![export]).is_err());
    assert_eq!(blank.schema_version(), 10);
    assert!(blank.exports().is_empty());
  }
}

#[test]
fn keyed_references_share_the_limit_and_require_their_authored_version()
 {
  let mut body = original();
  body["schema_version"] = json!(13);
  let inline = json!({"type":"inline_reference","key":"inline0000A",
    "ref":{"kind":"import","document":DOC,"export_id":EXPORT}});
  let path = "/doc-root/children/0/body/rows/1/cols/0/children";
  *body.pointer_mut(path).unwrap() = json!([inline]);
  let snippet = |n| {
    json!({"type":"block_reference","key":format!("Q{n:09}A"),
    "ref":{"kind":"snippet","document":DOC,"target":{"kind":"row","table":"people0000A","keys":["dataRow000A"]}}})
  };
  let mut v12 = body.clone();
  v12["schema_version"] = json!(12);
  assert!(write(&v12).is_err());
  *v12.pointer_mut(path).unwrap() = json!([]);
  v12["doc-root"]["children"]
    .as_array_mut()
    .unwrap()
    .push(snippet(0));
  assert!(write(&v12).is_err());
  body["doc-root"]["children"]
    .as_array_mut()
    .unwrap()
    .extend((0..511).map(snippet));
  assert_eq!(json!(write(&body).unwrap()), body);
  body["doc-root"]["children"]
    .as_array_mut()
    .unwrap()
    .push(snippet(511));
  assert!(write(&body).is_err());
}

#[test]
fn only_range_retrievals_carry_a_basis_and_no_projection_is_persisted()
 {
  let mut body = original();
  body["schema_version"] = json!(13);
  let target = json!({"kind":"range","parent":"ageCell000A",
    "start":{"key":"ageText000A","offset":0},"end":{"key":"ageText000A","offset":1}});
  let path = "/doc-root/children/0/body/rows/1/cols/0/children";
  let valid = json!({"type":"inline_reference","key":"inline0000A","ref":{
    "kind":"retrieve","document":DOC,"target":target,"basis":"a".repeat(64)
  }});
  *body.pointer_mut(path).unwrap() = json!([valid]);
  assert_eq!(json!(write(&body).unwrap()), body);
  for bad in [
    json!(null),
    json!("a".repeat(63)),
    json!("A".repeat(64)),
    json!("g".repeat(64)),
  ] {
    let mut node = valid.clone();
    node["ref"]["basis"] = bad;
    *body.pointer_mut(path).unwrap() = json!([node]);
    assert!(write(&body).is_err());
  }
  for spec in [
    json!({"kind":"retrieve","document":DOC,"target":target}),
    json!({"kind":"retrieve","document":DOC,"target":target,"basis":"a".repeat(64),"text":"cached"}),
    json!({"kind":"retrieve","document":DOC,"target":{"kind":"cell","table":"people0000A","key":"ageCell000A"},"basis":"a".repeat(64)}),
    json!({"kind":"retrieve","document":DOC,"target":{"kind":"row","table":"people0000A","keys":["dataRow000A"]}}),
    json!({"kind":"index"}),
  ] {
    *body.pointer_mut(path).unwrap() = json!([{"type":"inline_reference","key":"inline0000A","ref":spec}]);
    assert!(write(&body).is_err());
  }
  for parent in ["paragraph", "table_cell"] {
    Document::validate_edit_child(Some(parent), &valid)
      .unwrap();
  }
  for parent in
    ["section", "link", "strong", "ruby", "inline_reference"]
  {
    assert!(
      Document::validate_edit_child(Some(parent), &valid)
        .is_err()
    );
  }
}
