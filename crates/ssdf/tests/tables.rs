#![cfg(not(target_arch = "wasm32"))]

use serde_json::{Value, json};
use sousarc_ssdf::{
  Document, decode_named, encode, from_mock, search_fields,
  unpack,
};

const DOC: &str = "01a1cdde-1b0b-7fde-8102-7cfcf0df912f";

fn legacy_body() -> Value {
  let request: Value = serde_json::from_str(include_str!(
    "fixtures/legacy-table-update.json"
  ))
  .unwrap();
  request["body"].clone()
}

fn mock_table(
  rows: Vec<Vec<Value>>,
  position: Option<&str>,
) -> Value {
  let mut table = json!({"type":"table","children":rows.into_iter().map(|cells|json!({"type":"table_row","children":cells})).collect::<Vec<_>>()});
  if let Some(p) = position {
    table["header_position"] = json!(p);
  }
  json!({"schema_version":if position.is_some() {4} else {1},"doc-root":{"type":"section","heading":{"level":1,"title":"Example"},"children":[table]}})
}

fn cell(attrs: Value) -> Value {
  let mut cell = json!({"type":"table_cell","children":[]});
  cell
    .as_object_mut()
    .unwrap()
    .extend(attrs.as_object().unwrap().clone());
  cell
}

fn import(body: &Value) -> anyhow::Result<Document> {
  from_mock(DOC, &serde_json::to_vec(body)?)
}

#[test]
fn legacy_tables_infer_headers_after_padding_and_keep_empty_tables()
 {
  for (flags, expected) in [
    (vec![], "none"),
    (vec![vec![], vec![]], "none"),
    (vec![vec![false]], "none"),
    (vec![vec![true]], "first_row"),
    (vec![vec![true, true], vec![false]], "first_row"),
    (vec![vec![true, false], vec![true]], "first_column"),
    (vec![vec![true], vec![true]], "first_column"),
    (vec![vec![true, false]], "first_column"),
    (vec![vec![true, true], vec![false, true]], "first_row"),
    (vec![vec![], vec![true, false]], "first_row"),
  ] {
    let width = flags.iter().map(Vec::len).max().unwrap_or(0);
    let rows = flags
      .iter()
      .map(|row| {
        row
          .iter()
          .map(|flag| cell(json!({"header":flag})))
          .collect()
      })
      .collect();
    let mut body = mock_table(rows, None);
    for version in [1, 2, 3] {
      body["schema_version"] = json!(version);
      let doc =
        serde_json::to_value(import(&body).unwrap()).unwrap();
      assert_eq!(doc["schema_version"], 4);
      let table = &doc["doc-root"]["children"][0];
      assert_eq!(
        table["header_position"], expected,
        "{flags:?}"
      );
      let rows = table["children"].as_array().unwrap();
      assert_eq!(rows.len(), flags.len());
      for row in rows {
        let cells = row["children"].as_array().unwrap();
        assert_eq!(cells.len(), width);
        assert!(
          cells.iter().all(|cell| cell.get("header").is_none())
        );
      }
    }
  }
}

#[test]
fn padding_keys_match_across_storage_and_drafts_and_resolve_existing_key_collisions()
 {
  let legacy = legacy_body();
  let convert = |value: &Value| {
    serde_json::to_value(
      serde_json::from_value::<Document>(value.clone())
        .unwrap(),
    )
    .unwrap()
  };
  let expected = convert(&legacy);
  let packed = include_bytes!("fixtures/legacy-table-body.zst");
  assert_eq!(
    serde_json::to_value(unpack(packed, 8192).unwrap())
      .unwrap(),
    expected
  );
  let padding =
    "/doc-root/children/0/children/1/children/1/key";
  let mut draft = legacy.clone();
  draft["doc-root"]["heading"]["title"] = json!("edited");
  assert_eq!(
    convert(&draft).pointer(padding),
    expected.pointer(padding)
  );
  draft["doc-root"]["anchor"] =
    expected.pointer(padding).unwrap().clone();
  let collided = convert(&draft);
  assert_ne!(
    collided.pointer(padding),
    expected.pointer(padding)
  );
  assert_eq!(convert(&draft), collided);
  assert_eq!(convert(&collided), collided);
}

#[test]
fn validates_original_version_before_upgrading_even_inside_a_list()
 {
  let mut body = legacy_body();
  let table = body["doc-root"]["children"][0].take();
  body["doc-root"]["children"] = json!([{"type":"list","key":"AAAAAAAAAAg","ordered":false,"children":[
    {"type":"list_item","key":"AAAAAAAAAAk","children":[table]}]}]);
  let valid = |body: &Value| {
    decode_named::<Document>(
      &rmp_serde::to_vec_named(body).unwrap(),
    )
    .is_ok()
  };
  assert!(valid(&body));
  for extra in [
    json!({"type":"code_block","key":"AAAAAAAAAAo","language":"","text":"test"}),
    json!({"type":"paragraph","key":"AAAAAAAAAAo","children":[{"type":"italic","key":"AAAAAAAAAAs","children":[]}]}),
  ] {
    let mut invalid = body.clone();
    invalid["doc-root"]["children"]
      .as_array_mut()
      .unwrap()
      .push(extra);
    assert!(!valid(&invalid));
  }
  for (offset, field, value) in [
    ("", "header_position", json!("none")),
    ("/children/0/children/0", "rowspan", json!(1)),
    ("/children/0/children/0", "colspan", json!(1)),
    ("/children/0/children/0", "header", Value::Null),
    ("/children/0/children/0", "key", json!("AAAAAAAAAAE")),
  ] {
    let mut invalid = body.clone();
    invalid
      .pointer_mut(&format!(
        "/doc-root/children/0/children/0/children/0{offset}"
      ))
      .unwrap()[field] = value;
    assert!(!valid(&invalid), "{invalid}");
  }
  let mut many_rows = vec![vec![]; 258];
  many_rows[0] = vec![cell(json!({})); 256];
  assert!(import(&mock_table(many_rows, None)).is_err());
}

#[test]
fn merged_owners_round_trip_and_appear_once_in_section_search()
{
  let labeled = |name, attrs| {
    let mut owner = cell(attrs);
    owner["children"] = json!([{"type":"text","text":name}]);
    owner
  };
  let rows = vec![
    vec![
      labeled("A", json!({"rowspan":3})),
      labeled("B", json!({"colspan":2})),
    ],
    vec![labeled("C", json!({"rowspan":2,"colspan":2}))],
    vec![],
    vec![
      labeled("D", json!({"rowspan":1,"colspan":1})),
      labeled("E", json!({"colspan":2})),
    ],
  ];
  let doc =
    import(&mock_table(rows, Some("first_column"))).unwrap();
  assert_eq!(
    decode_named::<Document>(&encode(&doc).unwrap()).unwrap(),
    doc
  );
  let value = serde_json::to_value(&doc).unwrap();
  let rows = &value["doc-root"]["children"][0]["children"];
  assert_eq!(rows[2]["children"], json!([]));
  let single = &rows[3]["children"][0];
  assert!(
    single.get("rowspan").is_none()
      && single.get("colspan").is_none()
  );
  let fields = search_fields(&doc);
  assert_eq!(
    fields
      .iter()
      .map(|(_, _, text)| text.as_str())
      .collect::<Vec<_>>(),
    ["Example", "A", "B", "C", "D", "E"]
  );
  assert!(fields.iter().all(|(_, section, _)| section
    == value["doc-root"]["anchor"].as_str().unwrap()));
}

#[test]
fn rejects_invalid_header_regions_holes_overlap_and_excessive_spans()
 {
  let blank = || cell(json!({}));
  let merged =
    |h: u64, w: u64| cell(json!({"rowspan":h,"colspan":w}));
  for (rows, position) in [
    (vec![vec![merged(2, 1)], vec![]], "first_row"),
    (vec![vec![merged(1, 2)]], "first_column"),
    (vec![vec![merged(3, 1)], vec![]], "none"),
    (vec![vec![blank()], vec![]], "none"),
    (vec![vec![], vec![blank()]], "none"),
    (
      vec![
        vec![blank(), merged(2, 1), blank()],
        vec![merged(1, 2)],
      ],
      "none",
    ),
    (vec![vec![blank(), blank()], vec![merged(1, 3)]], "none"),
    (vec![vec![merged(1, 1001)]], "none"),
    (vec![vec![merged(65535, 1)]], "none"),
    (vec![vec![merged(1, u64::MAX)]], "none"),
    (vec![vec![merged(1, u64::MAX), blank()]], "none"),
    (
      {
        let mut rows = vec![vec![]; 257];
        rows[0] = vec![merged(257, 256)];
        rows
      },
      "none",
    ),
  ] {
    assert!(import(&mock_table(rows, Some(position))).is_err());
  }
  let mut limit = vec![vec![]; 256];
  limit[0] = vec![merged(256, 256)];
  assert!(import(&mock_table(limit, Some("none"))).is_ok());
  let baseline = serde_json::to_value(
    import(&mock_table(vec![vec![blank()]], Some("none")))
      .unwrap(),
  )
  .unwrap();
  let reject = |value: &Value| {
    assert!(
      serde_json::from_value::<Document>(value.clone())
        .is_err(),
      "{value}"
    );
    assert!(
      decode_named::<Document>(
        &rmp_serde::to_vec_named(value).unwrap()
      )
      .is_err(),
      "{value}"
    );
  };
  for bad in [
    json!(null),
    json!("other"),
    json!(0),
    json!({"first_row":null}),
  ] {
    let mut v = baseline.clone();
    v["doc-root"]["children"][0]["header_position"] = bad;
    reject(&v);
  }
  let mut missing = baseline.clone();
  missing["doc-root"]["children"][0]
    .as_object_mut()
    .unwrap()
    .remove("header_position");
  reject(&missing);
  for field in ["rowspan", "colspan"] {
    for bad in [
      json!(0),
      json!(-1),
      json!(1.5),
      json!(null),
      json!(true),
      json!("2"),
    ] {
      let mut v = baseline.clone();
      v["doc-root"]["children"][0]["children"][0]["children"]
        [0][field] = bad;
      reject(&v);
    }
  }
  for bad in [json!(false), json!(true), json!(null)] {
    let mut v = baseline.clone();
    v["doc-root"]["children"][0]["children"][0]["children"]
      [0]["header"] = bad;
    reject(&v);
  }
}
