use serde_json::{Value, json};
use sousarc_ssdf::{Document, pack, unpack};

fn fixture() -> Value {
  serde_json::from_str(include_str!(
    "fixtures/table-functions.json"
  ))
  .unwrap()
}

#[test]
fn language_two_is_opt_in_and_mixes_with_old_expressions() {
  let input = fixture();
  assert_eq!(sousarc_ssdf::SCHEMA_VERSION, 12);
  let mut doc: Document =
    serde_json::from_value(input.clone()).unwrap();
  let recovered =
    unpack(&pack(&doc).unwrap(), 1 << 20).unwrap();
  assert_eq!(serde_json::to_value(&recovered).unwrap(), input);
  let actual =
    serde_json::to_value(doc.evaluate_functions()).unwrap();
  for (key, text) in [
    ("lookupRow0A", "24"),
    ("lookupCol0A", "18"),
    ("alternate0A", "未登録"),
    ("emptyText0A", ""),
    ("legacyRef0A", "25"),
    ("totalCell0A", "72"),
    ("meanValue0A", "21"),
    ("highValue0A", "30"),
    ("lowValue00A", "18"),
    ("numCount00A", "3"),
    ("allCount00A", "8"),
  ] {
    assert_eq!(
      actual[key]["text"], text,
      "{key}: {}",
      actual[key]
    );
  }
  assert_eq!(
    actual["lookupOne0A"]["children"],
    input["doc-root"]["children"][0]["body"]["rows"][1]["cols"]
      [1]["children"]
  );
  doc.set_exports(vec![]).unwrap();
  assert_eq!(doc.schema_version(), 12);
  let mut old = input.clone();
  old["schema_version"] = json!(11);
  assert!(serde_json::from_value::<Document>(old).is_err());
  for version in [0, 1, 3] {
    let mut bad = input.clone();
    bad["doc-root"]["children"][1]["body"]["rows"][0]["cols"]
      [0]["formula"]["language_version"] = json!(version);
    assert!(serde_json::from_value::<Document>(bad).is_err());
  }
}
