#![cfg(not(target_arch = "wasm32"))]

use serde_json::{Value, json};
use sousarc_model::{CreatePage, EditSnapshot, UpdateDocument};
use sousarc_ssdf::{
  Document, WriteDocument, decode_named, encode, from_mock,
  pack, searchable_nodes, unpack, visit_body_link_hrefs,
  visit_internal_links,
};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

const DOC: &str = "01a1cdde-1b0b-7fde-8102-7cfcf0df912f";
const IMAGE: &str = "01a1cdde-1b0b-7fde-8102-7cfcf0df912e";
const TABLE: &str = "/doc-root/children/0";

fn mock_table(
  rows: Vec<Vec<Value>>,
  position: Option<&str>,
) -> Value {
  let settings = position
    .map_or(json!({}), |p| json!({"header_position": p}));
  let table = json!({"type":"table","header":{"metadata":{},"settings":settings},"body":{"rows":rows.into_iter().map(|cells|json!({"type":"table_row","cols":cells})).collect::<Vec<_>>()}});
  json!({"schema_version":9,"doc-root":{"type":"section","heading":{"level":1,"title":"Example"},"children":[table]}})
}

fn cell(attrs: Value) -> Value {
  let mut cell = json!({"type":"table_cell","children":[]});
  cell
    .as_object_mut()
    .unwrap()
    .extend(attrs.as_object().unwrap().clone());
  cell
}

fn label(name: &str, attrs: Value) -> Value {
  let mut cell = cell(attrs);
  cell["children"] = json!([{"type":"text","text":name}]);
  cell
}

fn dummy(count: u32) -> Value {
  json!({"type":"dummy","count":count})
}

fn merged(h: u32, w: u32) -> Value {
  cell(json!({"rowspan":h,"colspan":w}))
}

fn import(body: &Value) -> anyhow::Result<Document> {
  from_mock(DOC, &serde_json::to_vec(body)?)
}

fn keyed(body: &Value) -> Value {
  serde_json::to_value(import(body).unwrap()).unwrap()
}

fn reject(value: &Value) {
  assert!(
    serde_json::from_value::<Document>(value.clone()).is_err(),
    "JSON accepted {value}"
  );
  assert!(
    decode_named::<WriteDocument>(
      &rmp_serde::to_vec_named(value).unwrap()
    )
    .is_err(),
    "MessagePack accepted {value}"
  );
}

#[test]
fn empty_tables_and_single_span_defaults() {
  for rows in
    [vec![], vec![vec![], vec![]], vec![vec![merged(1, 1)]]]
  {
    let body = mock_table(rows, None);
    let saved = keyed(&body);
    assert_eq!(saved, keyed(&body));
    assert_eq!(saved["schema_version"], 9);
    assert_eq!(
      saved.pointer(TABLE).unwrap()["header"]["settings"],
      json!({})
    );
    if let Some(cell) =
      saved.pointer(&format!("{TABLE}/body/rows/0/cols/0"))
    {
      assert!(cell.get("rowspan").is_none());
      assert!(cell.get("colspan").is_none());
      assert_eq!(cell["children"], json!([]));
    }
    let doc: Document = serde_json::from_value(saved).unwrap();
    assert_eq!(
      unpack(&pack(&doc).unwrap(), 8192).unwrap(),
      doc
    );
  }
  let empty = Document::empty_with_title("Example").unwrap();
  assert_eq!(
    serde_json::to_value(empty).unwrap()["schema_version"],
    10
  );
}

#[test]
fn grid_accepts_contiguous_runs_across_owners_and_releases_intervals()
 {
  let rows = vec![
    vec![
      label("A", json!({"rowspan":3})),
      label("B", json!({"colspan":2})),
      dummy(1),
    ],
    vec![
      dummy(1),
      label("C", json!({"rowspan":2,"colspan":2})),
      dummy(1),
    ],
    vec![dummy(3)],
    vec![
      label("D", json!({"rowspan":1,"colspan":1})),
      label("E", json!({"colspan":2})),
      dummy(1),
    ],
  ];
  let doc =
    import(&mock_table(rows, Some("first_column"))).unwrap();
  assert_eq!(
    decode_named::<Document>(&encode(&doc).unwrap()).unwrap(),
    doc
  );
  let value = serde_json::to_value(&doc).unwrap();
  let rows = &value.pointer(TABLE).unwrap()["body"]["rows"];
  assert_eq!(rows[2]["cols"], json!([dummy(3)]));
  let single = &rows[3]["cols"][0];
  assert!(
    single.get("rowspan").is_none()
      && single.get("colspan").is_none()
  );
  let fields = searchable_nodes(&doc);
  assert_eq!(
    fields
      .iter()
      .map(|node| node.text.as_str())
      .collect::<Vec<_>>(),
    ["Example", "A", "B", "C", "D", "E"]
  );
  assert!(fields.iter().all(|node| node.anchor
    == value["doc-root"]["anchor"].as_str().unwrap()));
  assert_eq!(
    fields[3].key,
    rows[1]["cols"][1]["key"].as_str().unwrap()
  );
  // The dummy after a new owner can join a run covered by an older vertical span.
  let rows = vec![
    vec![merged(1, 2), dummy(1), merged(2, 1)],
    vec![merged(1, 2), dummy(2)],
  ];
  assert!(import(&mock_table(rows, None)).is_ok());
}

#[test]
fn rejects_invalid_grid_runs_and_merge_limits() {
  let blank = || cell(json!({}));
  for (rows, position) in [
    (
      vec![vec![merged(2, 1)], vec![dummy(1)]],
      Some("first_row"),
    ),
    (vec![vec![merged(1, 2), dummy(1)]], Some("first_column")),
    (vec![vec![merged(3, 1)], vec![dummy(1)]], None),
    (vec![vec![blank()], vec![]], None),
    (vec![vec![], vec![blank()]], None),
    (vec![vec![dummy(1)]], None),
    (vec![vec![blank(), dummy(1)]], None),
    (vec![vec![merged(1, 2)]], None),
    (vec![vec![merged(1, 3), dummy(1), dummy(1)]], None),
    (vec![vec![merged(1, 2), dummy(2)]], None),
    (
      vec![
        vec![merged(2, 1), blank()],
        vec![blank(), dummy(1)],
      ],
      None,
    ),
    (
      vec![
        vec![blank(), merged(2, 1), blank()],
        vec![merged(1, 2), dummy(1)],
      ],
      None,
    ),
    (
      vec![
        vec![blank(), blank()],
        vec![merged(1, 3), dummy(2)],
      ],
      None,
    ),
    (vec![vec![merged(1, 1001), dummy(1000)]], None),
    (vec![vec![merged(65535, 1)]], None),
    (vec![vec![merged(u32::MAX, u32::MAX), dummy(1)]], None),
    (
      {
        let mut rows = vec![vec![dummy(256)]; 257];
        rows[0] = vec![merged(257, 256), dummy(255)];
        rows
      },
      None,
    ),
    (vec![vec![dummy(u32::MAX)]], None),
  ] {
    assert!(
      import(&mock_table(rows.clone(), position)).is_err(),
      "accepted {rows:?} ({position:?})"
    );
  }
  let mut limit = vec![vec![dummy(256)]; 256];
  limit[0] = vec![merged(256, 256), dummy(255)];
  assert!(import(&mock_table(limit, None)).is_ok());
  // A large rectangle of many vertical owners has only one dummy per subsequent row.
  let mut rows = vec![vec![dummy(131_072)]; 65];
  rows[0] = (0..256)
    .flat_map(|_| [merged(65, 512), dummy(511)])
    .collect();
  assert!(import(&mock_table(rows, None)).is_ok());
}

#[test]
fn rejects_legacy_fields_and_malformed_maps_and_scalars() {
  let baseline = keyed(&mock_table(
    vec![vec![label("text", json!({}))]],
    None,
  ));
  for version in 1..=8 {
    let mut old = baseline.clone();
    old["schema_version"] = json!(version);
    reject(&old);
  }
  for path in [
    "header",
    "header/metadata",
    "header/settings",
    "body",
    "body/rows",
    "body/rows/0/cols",
  ] {
    let (parent, field) =
      path.rsplit_once('/').unwrap_or(("", path));
    let mut value = baseline.clone();
    value
      .pointer_mut(
        format!("{TABLE}/{parent}").trim_end_matches('/'),
      )
      .unwrap()
      .as_object_mut()
      .unwrap()
      .remove(field);
    reject(&value);
    for invalid in
      [json!(null), json!("wrong"), json!({"unknown":1})]
    {
      let mut value = baseline.clone();
      *value.pointer_mut(&format!("{TABLE}/{path}")).unwrap() =
        invalid;
      reject(&value);
    }
  }
  for path in [
    "header",
    "header/metadata",
    "header/settings",
    "body",
    "body/rows/0",
    "body/rows/0/cols/0",
  ] {
    let mut value = baseline.clone();
    *value.pointer_mut(&format!("{TABLE}/{path}")).unwrap() =
      json!([]);
    reject(&value);
  }
  // Internally tagged Serde enums can otherwise accept positional node arrays.
  for (path, positional) in [
    (
      "/doc-root".to_string(),
      json!(["section", "AAAAAAAAAAE", {"level":1,"title":"Example"}, []]),
    ),
    (
      format!("{TABLE}/body/rows/0"),
      json!(["table_row", "AAAAAAAAAAI", []]),
    ),
    (
      format!("{TABLE}/body/rows/0/cols/0"),
      json!(["table_cell", "AAAAAAAAAAM", null, null, []]),
    ),
    (
      format!("{TABLE}/body/rows/0/cols/0/children/0"),
      json!(["text", "AAAAAAAAAAQ", "text"]),
    ),
  ] {
    let mut value = baseline.clone();
    *value.pointer_mut(&path).unwrap() = positional;
    reject(&value);
  }
  for field in ["rowspan", "colspan"] {
    for bad in [
      json!(0),
      json!(-1),
      json!(1.5),
      json!(null),
      json!(true),
      json!("2"),
      json!(u64::MAX),
    ] {
      let mut value = baseline.clone();
      value
        .pointer_mut(&format!("{TABLE}/body/rows/0/cols/0"))
        .unwrap()[field] = bad;
      reject(&value);
    }
  }
  for bad in
    [json!(null), json!("none"), json!("other"), json!(0)]
  {
    let mut value = baseline.clone();
    value
      .pointer_mut(&format!("{TABLE}/header/settings"))
      .unwrap()["header_position"] = bad;
    reject(&value);
  }
  for (path, field, bad) in [
    (TABLE.to_string(), "caption", json!("old")),
    (format!("{TABLE}/body/rows/0"), "children", json!([])),
    (
      format!("{TABLE}/body/rows/0/cols/0"),
      "header",
      json!(false),
    ),
  ] {
    let mut value = baseline.clone();
    value.pointer_mut(&path).unwrap()[field] = bad;
    reject(&value);
  }
  let merged = keyed(&mock_table(
    vec![vec![merged(1, 2), dummy(1)]],
    None,
  ));
  for bad in [
    json!(0),
    json!(-1),
    json!(null),
    json!(1.5),
    json!(u64::MAX),
  ] {
    let mut value = merged.clone();
    value
      .pointer_mut(&format!("{TABLE}/body/rows/0/cols/1"))
      .unwrap()["count"] = bad;
    reject(&value);
  }
  let mut value = merged;
  value
    .pointer_mut(&format!("{TABLE}/body/rows/0/cols/1"))
    .unwrap()["key"] = json!("AAAAAAAAAAE");
  reject(&value);
}

#[test]
fn validates_metadata_ids_keys_and_cell_children() {
  let baseline = keyed(&mock_table(
    vec![vec![label("text", json!({}))]],
    None,
  ));
  let metadata_path = format!("{TABLE}/header/metadata");
  for (field, bad_values) in [
    (
      "id",
      vec![
        json!(""),
        json!("a.b"),
        json!("あ"),
        json!("a".repeat(33)),
        json!(null),
      ],
    ),
    (
      "display_name",
      vec![
        json!(" "),
        json!("a\nb"),
        json!("x\t"),
        json!("あ".repeat(31)),
        json!(null),
      ],
    ),
    (
      "description",
      vec![
        json!(" \t\n"),
        json!("x\u{0000}"),
        json!("あ".repeat(151)),
        json!(null),
      ],
    ),
  ] {
    for bad in bad_values {
      let mut value = baseline.clone();
      value.pointer_mut(&metadata_path).unwrap()[field] = bad;
      reject(&value);
    }
  }
  let mut duplicate = mock_table(vec![], None);
  duplicate.pointer_mut(&metadata_path).unwrap()["id"] =
    json!("same_ID-1");
  let table = duplicate.pointer(TABLE).unwrap().clone();
  duplicate["doc-root"]["children"] =
    json!([table, {"type":"quote","children":[table]}]);
  assert!(import(&duplicate).is_err());
  duplicate["doc-root"]["children"][1]["children"][0]["header"]
    ["metadata"]["id"] = json!("same_ID-2");
  assert!(import(&duplicate).is_ok());
  let key_paths = [
    metadata_path.clone(),
    format!("{TABLE}/body/rows/0"),
    format!("{TABLE}/body/rows/0/cols/0"),
    format!("{TABLE}/body/rows/0/cols/0/children/0"),
  ];
  for path in key_paths {
    let mut value = baseline.clone();
    value
      .pointer_mut(&path)
      .unwrap()
      .as_object_mut()
      .unwrap()
      .remove("key");
    reject(&value);
    let mut value = baseline.clone();
    let root_key = value["doc-root"]["anchor"].clone();
    value.pointer_mut(&path).unwrap()["key"] = root_key;
    reject(&value);
  }
  for children in [
    json!([{"type":"paragraph","children":[]}]),
    json!([{"type":"image","image_key":IMAGE,"viewer_enabled":true,"alt":"","element_description":""}]),
    json!([{"type":"quote","children":[]}]),
    json!([{"type":"section","heading":{"level":2,"title":"no"},"children":[]}]),
  ] {
    let body = mock_table(
      vec![vec![cell(json!({"children":children}))]],
      None,
    );
    assert!(import(&body).is_err());
  }
  assert!(
    Document::validate_edit_child(
      Some("table_cell"),
      &json!({"type":"text","text":"inline"})
    )
    .is_ok()
  );
  assert!(
    Document::validate_edit_child(
      Some("table_cell"),
      &json!({"type":"paragraph","children":[]})
    )
    .is_err()
  );
  assert!(
    Document::validate_edit_child(
      Some("table_cell"),
      &json!({"type":"quote","children":[]})
    )
    .is_err()
  );
  assert!(
    Document::validate_edit_child(Some("table_row"), &dummy(1))
      .is_err()
  );
}

#[test]
fn table_metadata_cell_inlines_images_and_links_are_visited() {
  let target = Uuid::parse_str(DOC).unwrap();
  let image = json!({"type":"inline_image","image_key":IMAGE,"alt":"Image alt","element_description":"Image description","viewer_enabled":true});
  let href = format!("sarcdoc:{target}#AAAAAAAAAAE");
  let first = cell(json!({"rowspan":2,"colspan":2,"children":[
    {"type":"ruby","reading":"つき","children":[{"type":"text","text":"月"}]},
    image,
    {"type":"link","href":href,"children":[{"type":"text","text":"reference"}]}
  ]}));
  let mut body = mock_table(
    vec![
      vec![first, dummy(1), cell(json!({"children":[image]}))],
      vec![dummy(2), cell(json!({}))],
    ],
    None,
  );
  body.pointer_mut(&format!("{TABLE}/header/metadata")).unwrap().as_object_mut().unwrap().extend(json!({"id":"Moon_1","display_name":"月の名前","description":"観測\n用\t説明"}).as_object().unwrap().clone());
  body["metadata"] = json!({"links":[{"href":href}]});
  let doc = import(&body).unwrap();
  let value = serde_json::to_value(&doc).unwrap();
  let table_key = value
    .pointer(&format!("{TABLE}/header/metadata/key"))
    .unwrap()
    .as_str()
    .unwrap();
  let cell_key = value
    .pointer(&format!("{TABLE}/body/rows/0/cols/0/key"))
    .unwrap()
    .as_str()
    .unwrap();
  let image_key = value
    .pointer(&format!(
      "{TABLE}/body/rows/0/cols/0/children/1/key"
    ))
    .unwrap()
    .as_str()
    .unwrap();
  let section_key =
    value["doc-root"]["anchor"].as_str().unwrap();
  let nodes = searchable_nodes(&doc);
  let metadata: Vec<_> = nodes
    .iter()
    .filter(|node| node.field == "table")
    .collect();
  assert_eq!(
    metadata
      .iter()
      .map(|n| n.text.as_str())
      .collect::<Vec<_>>(),
    ["Moon_1", "月の名前", "観測\n用\t説明"]
  );
  assert!(
    metadata
      .iter()
      .all(|n| n.anchor == table_key && n.key == table_key)
  );
  let ruby = nodes.iter().find(|n| n.text == "月").unwrap();
  assert_eq!(ruby.readings, [(0, "つき".into())]);
  assert_eq!(ruby.key, cell_key);
  let image_node =
    nodes.iter().find(|n| n.text == "Image alt").unwrap();
  assert_eq!(image_node.key, image_key);
  assert!(
    nodes
      .iter()
      .filter(|n| n.field == "body")
      .all(|n| n.anchor == section_key)
  );
  assert_eq!(
    nodes.iter().filter(|n| n.text == "reference").count(),
    1
  );
  assert_eq!(
    doc.image_keys(),
    BTreeSet::from([Uuid::parse_str(IMAGE).unwrap()])
  );
  assert_eq!(
    doc.collection_snippet("Example").unwrap(),
    "月の名前\n月 Image alt Image description reference\tImage alt Image description"
  );
  let mut targets = Vec::new();
  visit_internal_links(&doc, |key| targets.push(key));
  assert_eq!(targets, [target]);
  let mut hrefs = Vec::new();
  visit_body_link_hrefs(&doc, |href, key| {
    hrefs.push((href.to_owned(), key))
  });
  assert_eq!(hrefs.len(), 1);
  assert_eq!(hrefs[0].0, href);
  assert!(hrefs[0].1.is_some());
  let mut copied = doc.clone();
  let copy = Uuid::parse_str(IMAGE).unwrap();
  copied
    .remap_links(&BTreeMap::from([(target, copy)]))
    .unwrap();
  let mut targets = Vec::new();
  visit_internal_links(&copied, |key| targets.push(key));
  assert_eq!(targets, [copy]);
  assert_eq!(
    copied.explicit_links()[0].href,
    format!("sarcdoc:{copy}#AAAAAAAAAAE")
  );
}

#[test]
fn named_map_table_body_round_trips_inside_write_and_snapshot()
{
  let body = keyed(&mock_table(
    vec![vec![merged(1, 2), dummy(1)]],
    None,
  ));
  let update = json!({"request_id":"request","base_revision":"base","body":body});
  let create = json!({"parent_key":"parent","request_id":"request","id":null,"title":"Example","body":body});
  let entry = json!({"key":"entry","kind":"page","id":"page","title":"Example","parent":null,"workshop":null,"scope":null});
  let snapshot =
    json!({"entry":entry,"body":body,"revision":"base"});
  let msgpack =
    |value: &Value| rmp_serde::to_vec_named(value).unwrap();
  let update: UpdateDocument<WriteDocument> =
    decode_named(&msgpack(&update)).unwrap();
  let create: CreatePage<WriteDocument> =
    decode_named(&msgpack(&create)).unwrap();
  let snapshot: EditSnapshot<Document> =
    decode_named(&msgpack(&snapshot)).unwrap();
  let doc = snapshot.body.unwrap();
  assert_eq!(
    update.body.unwrap().into_document().unwrap(),
    doc
  );
  assert_eq!(create.body.into_document().unwrap(), doc);
  let mut invalid = body.clone();
  invalid.pointer_mut(&format!("{TABLE}/body")).unwrap()["rows"] =
    json!({});
  let invalid_update = json!({"request_id":"request","base_revision":"base","body":invalid});
  assert!(
    decode_named::<UpdateDocument<WriteDocument>>(&msgpack(
      &invalid_update
    ))
    .is_err()
  );
}
