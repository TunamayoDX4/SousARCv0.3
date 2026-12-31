use super::{Body, Document, deserialize_object};
use serde_json::json;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

#[test]
fn draft_allows_temporary_text_but_requires_v9_structure_and_keys()
 {
  let draft = json!({
    "schema_version":9,
    "doc-root":{"type":"section","anchor":"AAAAAAAAAAE","heading":{"level":1,"title":""},"children":[
      {"type":"collapse","key":"AAAAAAAAAAI","title":"","default_close":false,"children":[
        {"type":"table","header":{"metadata":{"key":"AAAAAAAAAAM","id":"!","display_name":"","description":" "},"settings":{}},"body":{"rows":[
          {"type":"table_row","key":"AAAAAAAAAAQ","cols":[
            {"type":"table_cell","key":"AAAAAAAAAAU","colspan":2,"children":[
              {"type":"link","key":"AAAAAAAAAAc","href":"","children":[]}
            ]},
            {"type":"dummy","count":1}
          ]}
        ]}}
      ]}
    ]},
    "metadata":{"links":[{"href":""}]}
  });
  let validate = |input: &serde_json::Value| {
    deserialize_object::<_, Body>(input)?
      .validate_draft()
      .map_err(serde_json::Error::custom)
  };
  use serde::de::Error;
  assert_eq!(
    serde_json::to_value(validate(&draft).unwrap()).unwrap(),
    draft
  );
  assert!(
    serde_json::from_value::<Document>(draft.clone()).is_err()
  );
  let mut wrong_version = draft.clone();
  wrong_version["schema_version"] = json!(8);
  assert!(validate(&wrong_version).is_err());
  let row_path = "/doc-root/children/0/children/0/body/rows/0";
  let mut broken_grid = draft.clone();
  broken_grid.pointer_mut(row_path).unwrap()["cols"][1]["count"] =
    json!(2);
  assert!(validate(&broken_grid).is_err());
  let mut duplicate = draft.clone();
  duplicate.pointer_mut(row_path).unwrap()["key"] =
    json!("AAAAAAAAAAE");
  assert!(validate(&duplicate).is_err());
}

#[test]
fn rendering_keeps_section_and_table_anchor_and_discards_editor_keys()
 {
  let body = json!({"schema_version":9,"doc-root":{"type":"section","anchor":"AAAAAAAAAAE","heading":{"level":1,"title":"Example"},"children":[
    {"type":"table","header":{"metadata":{"key":"AAAAAAAAAAI"},"settings":{}},"body":{"rows":[
      {"type":"table_row","key":"AAAAAAAAAAM","cols":[{"type":"table_cell","key":"AAAAAAAAAAQ","colspan":2,"children":[{"type":"text","key":"AAAAAAAAAAU","text":"月影"}]},{"type":"dummy","count":1}]}
    ]}}
  ]}});
  let doc: Document = serde_json::from_value(body).unwrap();
  let rendered =
    serde_json::to_value(doc.into_render().unwrap()).unwrap();
  let table = &rendered["doc-root"]["children"][0];
  assert_eq!(rendered["doc-root"]["anchor"], "AAAAAAAAAAE");
  assert_eq!(table["header"]["metadata"]["key"], "AAAAAAAAAAI");
  let row = &table["body"]["rows"][0];
  assert!(row.get("key").is_none());
  assert!(row["cols"][0].get("key").is_none());
  assert!(row["cols"][0]["children"][0].get("key").is_none());
  assert_eq!(row["cols"][1], json!({"type":"dummy","count":1}));
}
