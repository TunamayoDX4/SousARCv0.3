#![cfg(not(target_arch = "wasm32"))]

use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use serde_json::{Value, json};
use sousarc_model::{
  DocumentCrumb, DocumentHeader, Entry, Hit, Kind, Tree,
  Workshop,
};
use sousarc_ssdf::{
  Document, encode, from_mock, pack, search_fields, unpack,
};
use std::{collections::HashSet, fs, path::Path};

const MOCK: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/../../src/static-doc/mock/sousarc-v3-mock/src/assets/workshops/sousarc/"
);
const MONEY: &str = "01a1cdde-1b0b-7fde-8102-7cfcf0df912f";
const ROOT_ANCHOR: &str = "dWZKQ9V4jCc";
const SECTION_ANCHOR: &str = "_FbFaMe64-c";
const TABLE_ANCHOR: &str = "7v3sb6c6rds";

fn mock(path: &str) -> Vec<u8> {
  fs::read(Path::new(MOCK).join(path)).unwrap()
}

fn mock_documents() -> Vec<(String, String)> {
  fn append(
    node: &Value,
    key_field: &str,
    docs: &mut Vec<(String, String)>,
  ) {
    docs.push((
      node[key_field].as_str().unwrap().into(),
      node["body_path"].as_str().unwrap().into(),
    ));
    for child in node["child_pages"].as_array().unwrap() {
      append(child, "page_uuid", docs);
    }
  }

  let book: Value =
    serde_json::from_slice(&mock("books/sprite-ideas.json"))
      .unwrap();
  let mut docs = Vec::new();
  append(&book, "book_uuid", &mut docs);
  docs
}

fn node_keys(node: &mut Value, keys: &mut HashSet<String>) {
  let map = node.as_object_mut().unwrap();
  let key_field = match map["type"].as_str().unwrap() {
    "section" | "table" => "anchor",
    _ => "key",
  };
  let key = map.remove(key_field).unwrap();
  let key = key.as_str().unwrap();
  assert_eq!(URL_SAFE_NO_PAD.decode(key).unwrap().len(), 8);
  assert!(keys.insert(key.into()), "duplicate key: {key}");
  if let Some(children) = map.get_mut("children") {
    for child in children.as_array_mut().unwrap() {
      node_keys(child, keys);
    }
  }
}

#[test]
fn all_seven_documents_match_their_mock_and_keep_every_key() {
  let docs = mock_documents();
  assert_eq!(docs.len(), 7);
  let mut keys = HashSet::new();
  for (uuid, path) in docs {
    let source = mock(&path);
    let document = from_mock(&uuid, &source).unwrap();
    let again =
      from_mock(&uuid.to_uppercase(), &source).unwrap();
    let raw = encode(&document).unwrap();
    assert_eq!(encode(&again).unwrap(), raw, "{path}");
    let stored = pack(&document).unwrap();
    assert_eq!(&stored[..4], &[0x28, 0xb5, 0x2f, 0xfd]);
    let restored = unpack(&stored, raw.len()).unwrap();
    assert_eq!(encode(&restored).unwrap(), raw, "{path}");
    assert!(unpack(&stored, raw.len() - 1).is_err(), "{path}");

    let mut actual: Value =
      rmp_serde::from_slice(&raw).unwrap();
    node_keys(&mut actual["doc-root"], &mut keys);
    let expected: Value =
      serde_json::from_slice(&source).unwrap();
    assert_eq!(actual, expected, "{path}");
  }
}

#[test]
fn currency_heading_and_table_cell_point_to_the_same_section() {
  let document =
    from_mock(MONEY, &mock("documents/sprites-money.json"))
      .unwrap();
  let wire = serde_json::to_value(&document).unwrap();
  let root = &wire["doc-root"];
  assert_eq!(root["anchor"], ROOT_ANCHOR);
  assert_eq!(root["children"][1]["anchor"], SECTION_ANCHOR);
  assert_eq!(
    root["children"][1]["children"][1]["anchor"],
    TABLE_ANCHOR
  );

  let fields = search_fields(&document);
  for (expected_field, prefix) in [
    ("heading", "交換札の仕組み"),
    ("body", "交換札には"),
    ("body", "受け取るもの"),
  ] {
    let (field, anchor, _) = fields
      .iter()
      .find(|(_, _, text)| text.starts_with(prefix))
      .unwrap();
    assert_eq!(field, expected_field);
    assert_eq!(anchor, SECTION_ANCHOR);
  }
}

fn mock_body(children: Vec<Value>) -> Value {
  json!({
    "schema_version": 1,
    "doc-root": {
      "type": "section", "heading": {"level": 1, "title": "見出し"},
      "children": children,
    },
  })
}

fn import(value: &Value) -> anyhow::Result<Document> {
  from_mock(MONEY, &serde_json::to_vec(value)?)
}

#[test]
fn search_joins_inline_text_in_lists_and_quotes() {
  let body = mock_body(vec![json!({
    "type": "list", "ordered": true, "children": [{
      "type": "list_item", "children": [{
        "type": "quote", "children": [{
          "type": "paragraph", "children": [
            {"type": "text", "text": " 交換"},
            {"type": "strong", "children": [
              {"type": "code", "text": "札"},
              {"type": "emphasis", "children": [{"type": "text", "text": "を"}]}
            ]},
            {"type": "text", "text": "受け取る "},
          ]
        }]
      }]
    }]
  })]);

  assert_eq!(
    search_fields(&import(&body).unwrap()),
    vec![
      ("heading".into(), ROOT_ANCHOR.into(), "見出し".into()),
      (
        "body".into(),
        ROOT_ANCHOR.into(),
        " 交換札を受け取る ".into()
      ),
    ],
  );
}

#[test]
fn stored_keys_survive_moves_and_title_edits() {
  let source = mock("documents/sprites-money.json");
  let mut body =
    serde_json::to_value(from_mock(MONEY, &source).unwrap())
      .unwrap();
  let children =
    body["doc-root"]["children"].as_array_mut().unwrap();
  children.swap(0, 1);
  children[0]["heading"]["title"] = json!("新しい見出し");
  let key_before_move = children[0]["anchor"].clone();

  let document: Document =
    serde_json::from_value(body).unwrap();
  let restored =
    unpack(&pack(&document).unwrap(), 1024 * 1024).unwrap();
  let restored = serde_json::to_value(restored).unwrap();
  assert_eq!(
    restored["doc-root"]["children"][0]["anchor"],
    key_before_move
  );
  assert_eq!(
    restored["doc-root"]["children"][0]["heading"]["title"],
    "新しい見出し"
  );
}

#[test]
fn rejects_invalid_mock_nodes() {
  let baseline = mock_body(vec![
    json!({"type": "paragraph", "children": []}),
  ]);
  assert!(
    from_mock(
      "not-a-uuid",
      &serde_json::to_vec(&baseline).unwrap()
    )
    .is_err()
  );
  for (pointer, invalid) in [
    ("/schema_version", json!(2)),
    ("/doc-root/type", json!("paragraph")),
    ("/doc-root/heading", json!([1, "見出し"])),
    ("/doc-root/heading/level", json!(2)),
    ("/doc-root/heading/level", json!(7)),
    ("/doc-root/heading/title", json!(" ")),
    (
      "/doc-root/children/0",
      json!({"type": "html", "text": "<script>"}),
    ),
    (
      "/doc-root/children/0",
      json!({"type": "list", "ordered": "false", "children": []}),
    ),
    (
      "/doc-root/children/0",
      json!({"type": "table", "caption": null, "children": []}),
    ),
    (
      "/doc-root/children/0",
      json!({"type": "table", "children": [{"type": "table_cell", "children": []}]}),
    ),
    (
      "/doc-root/children/0/children",
      json!([{"type": "paragraph", "children": []}]),
    ),
  ] {
    let mut bad = baseline.clone();
    *bad.pointer_mut(pointer).unwrap() = invalid;
    assert!(import(&bad).is_err(), "{bad}");
  }
  let mut trailing = serde_json::to_vec(&baseline).unwrap();
  trailing.extend(b"{}");
  assert!(from_mock(MONEY, &trailing).is_err());
}

fn unpack_raw(raw: &[u8]) -> anyhow::Result<Document> {
  unpack(&zstd::bulk::compress(raw, 3)?, raw.len())
}

#[test]
fn rejects_bad_ssdf_keys_and_messagepack() {
  let baseline = mock_body(vec![
    json!({"type": "paragraph", "children": []}),
  ]);
  let document = import(&baseline).unwrap();
  let raw = encode(&document).unwrap();

  let stored = pack(&document).unwrap();
  assert!(unpack(&stored, 0).is_err());
  assert!(
    unpack(&stored[..stored.len() - 1], raw.len()).is_err()
  );
  assert!(unpack(b"not a frame", raw.len()).is_err());
  let mut bad = stored;
  bad.extend(b"trailing junk");
  assert!(unpack(&bad, raw.len()).is_err());

  assert!(unpack_raw(&[0x81, 0x00, 0xc0]).is_err()); // Integer map key.
  assert!(unpack_raw(&[0x81, 0xc4, 0x01, b'x', 0xc0]).is_err()); // Binary map key.
  assert!(
    unpack_raw(&rmp_serde::to_vec(&document).unwrap()).is_err()
  );
  assert!(
    unpack_raw(&[raw.as_slice(), &[0xc0]].concat()).is_err()
  );

  let good = serde_json::to_value(&document).unwrap();
  for key in [
    json!(null),
    json!(ROOT_ANCHOR),
    json!("AAAAAAAAAAB"),
    json!("AAAAAAAAAAA="),
    json!(17),
  ] {
    let mut bad = good.clone();
    bad["doc-root"]["children"][0]["key"] = key;
    assert!(
      unpack_raw(&rmp_serde::to_vec_named(&bad).unwrap())
        .is_err(),
      "{bad}"
    );
  }
  let mut missing = good;
  missing["doc-root"]
    .as_object_mut()
    .unwrap()
    .remove("anchor");
  assert!(
    unpack_raw(&rmp_serde::to_vec_named(&missing).unwrap())
      .is_err()
  );
}

#[test]
fn rejects_excessive_nesting_before_decoding_the_tree() {
  let document = import(&mock_body(vec![])).unwrap();
  let mut body = serde_json::to_value(document).unwrap();
  let mut node = json!({"type": "paragraph", "children": []});
  for _ in 0..80 {
    node = json!({"type": "quote", "children": [node]});
  }
  body["doc-root"]["children"] = json!([node]);
  let result =
    unpack_raw(&rmp_serde::to_vec_named(&body).unwrap())
      .unwrap_err();
  assert!(result.to_string().contains("nesting limit"));
  assert!(import(&body).is_err());
}

#[test]
fn write_wasm_fixtures() {
  let Some(dir) = std::env::var_os("SSDF_WASM_FIXTURES") else {
    return;
  };
  let dir = Path::new(&dir);
  fs::create_dir_all(dir).unwrap();
  for (uuid, path) in mock_documents() {
    let source = mock(&path);
    let document = from_mock(&uuid, &source).unwrap();
    let name =
      Path::new(&path).file_stem().unwrap().to_str().unwrap();
    fs::write(
      dir.join(format!("{name}.msgpack")),
      encode(&document).unwrap(),
    )
    .unwrap();
    fs::write(dir.join(format!("{name}.json")), source)
      .unwrap();
  }

  let workshop = Workshop {
    key: MONEY.into(),
    id: "sousarc".into(),
    title: "SousARC".into(),
  };
  let entry = Entry {
    key: MONEY.into(),
    kind: Kind::Page,
    id: None,
    title: "スプライトの通貨".into(),
    parent: None,
    workshop: Some(workshop.key.clone()),
    scope: None,
  };
  let tree = Tree {
    workshop: workshop.clone(),
    entries: vec![entry.clone()],
  };
  let hit = Hit {
    entry: entry.clone(),
    field: "body".into(),
    anchor: Some(SECTION_ANCHOR.into()),
    snippet: "受け取るもの".into(),
  };
  let header = DocumentHeader {
    can_create_child_page: true,
    can_update_document: true,
    entry: entry.clone(),
    breadcrumbs: vec![DocumentCrumb {
      segment: format!("@{}", entry.key),
      entry: None,
    }],
    tags: vec![],
    summary: Some("交換札の仕組み".into()),
  };
  for (kind, expected) in [
    ("workshops", json!([workshop])),
    ("tree", json!(tree)),
    ("entries", json!([entry])),
    ("hits", json!([hit])),
    ("documentHeader", json!(header)),
  ] {
    fs::write(
      dir.join(format!("{kind}.msgpack")),
      rmp_serde::to_vec_named(&expected).unwrap(),
    )
    .unwrap();
    fs::write(
      dir.join(format!("{kind}.json")),
      serde_json::to_vec(&expected).unwrap(),
    )
    .unwrap();
  }
}
