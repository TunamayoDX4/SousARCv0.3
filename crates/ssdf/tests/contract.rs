#![cfg(not(target_arch = "wasm32"))]

use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use serde::Serialize;
use serde_json::{Value, json};
use sousarc_model::{
  CollectionResponse, ConflictingPageId, CreatePage,
  DocumentCrumb, DocumentHeader, EditSnapshot, Entry,
  GroupVersion, Hit, Kind, MoveEntries, MoveEntrySource,
  MovePage, MovePageConflict, MovePageReceipt, PagePlacement,
  Placement, ReorderEntries, SaveReceipt, Scope, SuspendedTag,
  Tree, UpdateDocument, Workshop, external::DocumentLink,
};
use sousarc_ssdf::{
  Document, WriteDocument, decode_named, encode, from_mock,
  pack, pack_with_limit, search_fields, search_node_fields,
  unpack, visit_body_link_hrefs, visit_internal_links,
};
use std::{collections::HashSet, fs, path::Path};

const MOCK: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/../../src/static-doc/mock/sousarc-v3-mock/src/assets/workshops/sousarc/"
);
const MONEY: &str = "01a1cdde-1b0b-7fde-8102-7cfcf0df912f";
const WORKSHOP_KEY: &str =
  "018eeff1-39c3-7001-aaf2-03cd27945b02";
const ROOT_ANCHOR: &str = "dWZKQ9V4jCc";
const SECTION_ANCHOR: &str = "_FbFaMe64-c";
const TABLE_ANCHOR: &str = "7v3sb6c6rds";

fn mock(path: &str) -> Vec<u8> {
  let root = if path.starts_with("documents/") {
    Path::new(concat!(
      env!("CARGO_MANIFEST_DIR"),
      "/../../tests/ssdf-v9"
    ))
  } else {
    Path::new(MOCK)
  };
  fs::read(root.join(path)).unwrap()
}

fn mock_documents() -> Vec<(Entry, String)> {
  fn append(
    node: &Value,
    parent: Option<&str>,
    docs: &mut Vec<(Entry, String)>,
  ) {
    let (prefix, kind) = if parent.is_some() {
      ("page", Kind::Page)
    } else {
      ("book", Kind::Book)
    };
    let key = node[format!("{prefix}_uuid")].as_str().unwrap();
    let entry = Entry {
      key: key.into(),
      kind,
      parent: parent.map(str::to_owned),
      id: node[format!("{prefix}_id")]
        .as_str()
        .map(str::to_owned),
      title: node[format!("{prefix}_title")]
        .as_str()
        .unwrap()
        .into(),
      workshop: Some(WORKSHOP_KEY.into()),
      scope: None,
    };
    docs.push((
      entry,
      node["body_path"].as_str().unwrap().into(),
    ));
    for child in node["child_pages"].as_array().unwrap() {
      append(child, Some(key), docs);
    }
  }

  let book: Value =
    serde_json::from_slice(&mock("books/sprite-ideas.json"))
      .unwrap();
  let mut docs = Vec::new();
  append(&book, None, &mut docs);
  docs
}

// Check durable keys throughout the complete tree, then compare content to
// the keyless template. Dummy runs never carry keys.
fn node_keys(node: &mut Value, keys: &mut HashSet<String>) {
  if node["type"] == "dummy" {
    assert!(node.get("key").is_none());
    return;
  }
  let key = if node["type"] == "table" {
    node["header"]["metadata"]
      .as_object_mut()
      .unwrap()
      .remove("key")
  } else {
    let key_field = if node["type"] == "section" {
      "anchor"
    } else {
      "key"
    };
    node.as_object_mut().unwrap().remove(key_field)
  }
  .unwrap();
  let key = key.as_str().unwrap();
  assert_eq!(URL_SAFE_NO_PAD.decode(key).unwrap().len(), 8);
  assert!(keys.insert(key.into()), "duplicate key: {key}");
  let children = match node["type"].as_str().unwrap() {
    "table" => node["body"].get_mut("rows"),
    "table_row" => node.get_mut("cols"),
    _ => node.get_mut("children"),
  };
  if let Some(children) = children {
    for child in children.as_array_mut().unwrap() {
      node_keys(child, keys);
    }
  }
}

fn expected_seed_render(source: &[u8]) -> Value {
  serde_json::from_slice(source).unwrap()
}

#[test]
fn all_seven_documents_match_their_mock_and_keep_every_key() {
  let docs = mock_documents();
  assert_eq!(docs.len(), 7);
  let mut keys = HashSet::new();
  for (entry, path) in docs {
    let source = mock(&path);
    let document = from_mock(&entry.key, &source).unwrap();
    let again =
      from_mock(&entry.key.to_uppercase(), &source).unwrap();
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
    let expected = expected_seed_render(&source);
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
    root["children"][1]["children"][1]["header"]["metadata"]["key"],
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
    "schema_version": 9,
    "doc-root": {
      "type": "section", "heading": {"level": 1, "title": "見出し"},
      "children": children,
    },
  })
}

#[test]
fn collection_snippet_preserves_body_order_and_limits() {
  let body = mock_body(vec![
    json!({"type":"section","heading":{"level":2,"title":"節の見出し"},"children":[]}),
    json!({"type":"paragraph","children":[{"type":"strong","children":[{"type":"text","text":"段落"}]}]}),
    json!({"type":"table","header":{"metadata":{},"settings":{}},"body":{"rows":[{"type":"table_row","cols":[
      {"type":"table_cell","children":[{"type":"text","text":"セル\n内"}]},
      {"type":"table_cell","children":[{"type":"text","text":"列"}]}
    ]}]}}),
    json!({"type":"list","ordered":false,"children":[{"type":"list_item","children":[
      {"type":"quote","children":[{"type":"paragraph","children":[{"type":"text","text":"リスト"}]}]}
    ]}]}),
    json!({"type":"code_block","language":"text","text":"  コード\r\n\r\n続き"}),
  ]);
  assert_eq!(
    import(&body)
      .unwrap()
      .collection_snippet("見出し")
      .as_deref(),
    Some("節の見出し\n段落\nセル 内\t列\nリスト\n  コード…")
  );
  let long = mock_body(vec![json!({
    "type":"paragraph","children":[{"type":"text","text":"あ".repeat(401)}]
  })]);
  assert_eq!(
    import(&long).unwrap().collection_snippet("見出し"),
    Some(format!("{}…", "あ".repeat(399)))
  );
  let boundary = mock_body(vec![
    json!({"type":"code_block","language":"text","text":format!("1\n2\n3\n4\n{}", "あ".repeat(392))}),
    json!({"type":"paragraph","children":[{"type":"text","text":"  "}]}),
  ]);
  assert_eq!(
    import(&boundary).unwrap().collection_snippet("見出し"),
    Some(format!("1\n2\n3\n4\n{}", "あ".repeat(392)))
  );
  assert_eq!(
    import(&mock_body(vec![]))
      .unwrap()
      .collection_snippet("見出し"),
    None
  );
  assert_eq!(
    import(&mock_body(vec![]))
      .unwrap()
      .collection_snippet("文書タイトル")
      .as_deref(),
    Some("見出し")
  );
}

fn import(value: &Value) -> anyhow::Result<Document> {
  from_mock(MONEY, &serde_json::to_vec(value)?)
}

#[test]
fn horizontal_rules_are_keyed_v9_leaves_without_search_text() {
  let body = mock_body(vec![
    json!({"type":"quote","children":[{"type":"horizontal_rule"}]}),
    json!({"type":"paragraph","children":[{"type":"text","text":"本文"}]}),
  ]);
  let mut doc = import(&body).unwrap();
  assert_eq!(
    doc.collection_snippet("見出し").as_deref(),
    Some("本文")
  );
  let mut hits = vec![];
  search_node_fields(&doc, |_, _, _, text| hits.push(text));
  assert_eq!(hits, ["見出し", "本文"]);
  assert_eq!(search_fields(&doc).len(), 2);
  let mut keyed = serde_json::to_value(&doc).unwrap();
  for version in 1..=8 {
    keyed["schema_version"] = json!(version);
    assert!(
      serde_json::from_value::<WriteDocument>(keyed.clone())
        .is_err()
    );
    assert!(import(&keyed).is_err());
  }
  keyed["schema_version"] = json!(9);
  let rule = &keyed["doc-root"]["children"][0]["children"][0];
  assert_eq!(rule["key"].as_str().unwrap().len(), 11);
  for invalid in [
    json!({"type":"horizontal_rule"}),
    json!({"type":"horizontal_rule","key":"invalid"}),
    json!({"type":"horizontal_rule","key":keyed["doc-root"]["anchor"]}),
    json!({"type":"horizontal_rule","key":rule["key"],"children":[]}),
    json!({"type":"horizontal_rule","key":rule["key"],"text":"---"}),
  ] {
    let mut bad = keyed.clone();
    bad["doc-root"]["children"][0]["children"][0] = invalid;
    assert!(serde_json::from_value::<Document>(bad).is_err());
  }
  for links in [
    vec![DocumentLink {
      href: format!("sarcdoc:{MONEY}"),
      label: None,
    }],
    vec![],
  ] {
    doc.set_explicit_links(links.clone()).unwrap();
    let stored = unpack(&pack(&doc).unwrap(), 4096).unwrap();
    assert_eq!(stored.explicit_links(), links);
    let saved = serde_json::to_value(stored).unwrap();
    assert_eq!(saved["schema_version"], 9);
    assert_eq!(saved["doc-root"], keyed["doc-root"]);
  }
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
    (
      "/schema_version",
      json!(sousarc_ssdf::SCHEMA_VERSION + 1),
    ),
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

#[test]
fn rejects_old_versions_even_without_tables() {
  let valid =
    serde_json::to_value(import(&mock_body(vec![])).unwrap())
      .unwrap();
  for version in 1..=8 {
    let mut invalid = valid.clone();
    invalid["schema_version"] = json!(version);
    assert!(
      serde_json::from_value::<Document>(invalid.clone())
        .is_err()
    );
    assert!(
      serde_json::from_value::<WriteDocument>(invalid.clone())
        .is_err()
    );
    assert!(
      decode_named::<Document>(
        &rmp_serde::to_vec_named(&invalid).unwrap()
      )
      .is_err()
    );
    assert!(import(&invalid).is_err());
  }
  let legacy_request: Value = serde_json::from_str(
    include_str!("fixtures/legacy-table-update.json"),
  )
  .unwrap();
  assert!(
    serde_json::from_value::<Document>(
      legacy_request["body"].clone()
    )
    .is_err()
  );
  assert!(
    decode_named::<UpdateDocument<WriteDocument>>(
      &rmp_serde::to_vec_named(&legacy_request).unwrap()
    )
    .is_err()
  );
  assert!(
    unpack(
      include_bytes!("fixtures/legacy-table-body.zst"),
      8192
    )
    .is_err()
  );
}

#[test]
fn v9_table_named_wire_requires_unique_keys_and_complete_shape()
{
  let input = mock_body(vec![json!({
    "type":"table",
    "header":{"metadata":{"id":"moon_1","display_name":"月の名前","description":"観測用の呼び名"},"settings":{}},
    "body":{"rows":[
      {"type":"table_row","cols":[
        {"type":"table_cell","rowspan":2,"colspan":2,"children":[{"type":"text","text":"月影"}]},
        {"type":"dummy","count":1}
      ]},
      {"type":"table_row","cols":[{"type":"dummy","count":2}]}
    ]}
  })]);
  let document = import(&input).unwrap();
  assert_eq!(document, import(&input).unwrap());
  let raw = encode(&document).unwrap();
  let keyed = serde_json::to_value(&document).unwrap();
  assert_eq!(decode_named::<Value>(&raw).unwrap(), keyed);
  assert_eq!(decode_named::<Document>(&raw).unwrap(), document);
  let mut stripped = keyed.clone();
  let mut keys = HashSet::new();
  node_keys(&mut stripped["doc-root"], &mut keys);
  assert_eq!(keys.len(), 6); // root, table, two rows, cell, text
  assert_eq!(stripped, input);

  let table = "/doc-root/children/0";
  let reject = |invalid: Value| {
    assert!(
      serde_json::from_value::<Document>(invalid.clone())
        .is_err(),
      "{invalid}"
    );
    assert!(
      decode_named::<WriteDocument>(
        &rmp_serde::to_vec_named(&invalid).unwrap()
      )
      .is_err(),
      "{invalid}"
    );
  };
  for (path, field) in [
    ("", "header"),
    ("/header", "metadata"),
    ("/header", "settings"),
    ("/header/metadata", "key"),
    ("", "body"),
    ("/body", "rows"),
    ("/body/rows/0", "key"),
    ("/body/rows/0", "cols"),
    ("/body/rows/0/cols/0", "key"),
    ("/body/rows/0/cols/0", "children"),
    ("/body/rows/0/cols/0/children/0", "key"),
    ("/body/rows/0/cols/1", "count"),
  ] {
    let mut invalid = keyed.clone();
    invalid
      .pointer_mut(&format!("{table}{path}"))
      .unwrap()
      .as_object_mut()
      .unwrap()
      .remove(field);
    reject(invalid);
  }
  let root = keyed["doc-root"]["anchor"].clone();
  for path in [
    "/header/metadata/key",
    "/body/rows/0/key",
    "/body/rows/0/cols/0/key",
    "/body/rows/0/cols/0/children/0/key",
  ] {
    let mut invalid = keyed.clone();
    *invalid.pointer_mut(&format!("{table}{path}")).unwrap() =
      root.clone();
    reject(invalid);
  }
  let mut invalid = keyed.clone();
  invalid["doc-root"]["children"][0]["body"]["rows"][0]["cols"]
    [1]["key"] = json!("AAAAAAAAAAA");
  reject(invalid);

  let table_key = keyed
    .pointer(&format!("{table}/header/metadata/key"))
    .unwrap()
    .as_str()
    .unwrap();
  let fields = search_fields(&document);
  for text in ["moon_1", "月の名前", "観測用の呼び名"]
  {
    assert!(fields.contains(&(
      "table".into(),
      table_key.into(),
      text.into()
    )));
  }
  let nodes =
    sousarc_ssdf::external::nodes(&document, None).unwrap();
  assert_eq!(nodes.len(), 6);
  assert!(nodes.iter().all(|node| node["type"] != "dummy"));
  assert_eq!(
    sousarc_ssdf::external::node(&document, table_key)
      .unwrap()
      .as_ref(),
    keyed.pointer(table)
  );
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

fn link_code_body() -> Value {
  mock_body(vec![
    json!({"type":"paragraph","children":[{"type":"link","href":format!("sarcdoc:{MONEY}#{TABLE_ANCHOR}"),
      "children":[{"type":"strong","children":[{"type":"text","text":"交換札"}]},{"type":"code","text":"の表"}]}]}),
    json!({"type":"code_block","language":"markdown","text":"# 見出し\n\n本文 **装飾**\n"}),
  ])
}

#[test]
fn copy_redirects_only_internal_document_keys_and_preserves_anchors()
 {
  let mut source = link_code_body();
  let other_id = "ef6fd6b1-e8c8-41ac-9214-55399af28315";
  let children = source["doc-root"]["children"][0]["children"]
    .as_array_mut()
    .unwrap();
  for href in [
    format!("sarcdoc:{MONEY}"),
    format!("sarcdoc:{other_id}"),
    format!("https://example.com/{MONEY}"),
  ] {
    children.push(json!({"type":"link","href":href,"children":[{"type":"text","text":MONEY}]}));
  }
  let mut doc = import(&source).unwrap();
  let mut expected = serde_json::to_value(&doc).unwrap();
  let copy = uuid::Uuid::from_u128(7);
  doc
    .remap_links(&[(MONEY.parse().unwrap(), copy)].into())
    .unwrap();
  let links =
    &mut expected["doc-root"]["children"][0]["children"];
  links[0]["href"] =
    json!(format!("sarcdoc:{copy}#{TABLE_ANCHOR}"));
  links[1]["href"] = json!(format!("sarcdoc:{copy}"));
  assert_eq!(serde_json::to_value(&doc).unwrap(), expected);
}

#[test]
fn v9_preserves_keys_version_code_and_link_search_text() {
  let document = import(&link_code_body()).unwrap();
  let raw = encode(&document).unwrap();
  assert_eq!(decode_named::<Document>(&raw).unwrap(), document);
  assert_eq!(
    unpack(
      &pack_with_limit(&document, raw.len()).unwrap(),
      raw.len()
    )
    .unwrap(),
    document
  );
  assert!(pack_with_limit(&document, raw.len() - 1).is_err());
  assert_eq!(
    search_fields(&document),
    [
      ("heading".into(), ROOT_ANCHOR.into(), "見出し".into()),
      ("body".into(), ROOT_ANCHOR.into(), "交換札の表".into()),
      ("body".into(), ROOT_ANCHOR.into(), "# 見出し".into()),
      (
        "body".into(),
        ROOT_ANCHOR.into(),
        "本文 **装飾**".into()
      ),
    ]
  );
  let mut value = serde_json::to_value(document).unwrap();
  let mut without_keys = value.clone();
  node_keys(&mut without_keys["doc-root"], &mut HashSet::new());
  assert_eq!(without_keys, link_code_body());
  value["doc-root"]["children"] = json!([]);
  let emptied = decode_named::<Document>(
    &rmp_serde::to_vec_named(&value).unwrap(),
  )
  .unwrap();
  assert_eq!(
    serde_json::to_value(emptied).unwrap()["schema_version"],
    9
  );
}

#[test]
fn styled_text_preserves_keys_search_and_copy_targets() {
  let mut body = link_code_body();
  let inline = &mut body["doc-root"]["children"][0]["children"];
  for style in ["strike", "small", "italic"] {
    *inline =
      json!([{"type": style, "children": inline.take()}]);
  }

  let mut document = import(&body).unwrap();
  let raw = encode(&document).unwrap();
  assert_eq!(decode_named::<Document>(&raw).unwrap(), document);
  assert_eq!(
    search_fields(&document),
    search_fields(&import(&link_code_body()).unwrap())
  );
  let original = MONEY.parse().unwrap();
  let copy = uuid::Uuid::from_u128(7);
  document
    .remap_links(&[(original, copy)].into())
    .unwrap();
  let mut targets = Vec::new();
  visit_internal_links(&document, |key| targets.push(key));
  assert_eq!(targets, [copy]);
  document
    .remap_links(&[(copy, original)].into())
    .unwrap();
  assert_eq!(encode(&document).unwrap(), raw);

  for style in ["italic", "small", "strike"] {
    let mut old = mock_body(vec![json!({
      "type": "paragraph", "children": [{"type":style,"children":[]}]
    })]);
    for version in [1, 2] {
      old["schema_version"] = json!(version);
      assert!(import(&old).is_err(), "{style} in v{version}");
    }
  }
}

#[test]
fn internal_links_visit_typed_nodes_at_every_depth() {
  let mut body = link_code_body();
  let children =
    body["doc-root"]["children"].as_array_mut().unwrap();
  let link = children[0]["children"][0].clone();
  let internal = format!("sarcdoc:{MONEY}");
  let nested_link = json!({
    "type": "emphasis",
    "children": [{"type": "strong", "children": [link]}],
  });
  children.push(json!({
    "type": "quote",
    "children": [{
      "type": "list", "ordered": false,
      "children": [{"type": "list_item", "children": [{
        "type": "paragraph", "children": [nested_link],
      }]}],
    }],
  }));
  children.push(json!({
    "type": "table", "header":{"metadata":{},"settings":{}}, "body":{"rows":[{"type": "table_row", "cols": [{
      "type": "table_cell", "children": [
        {"type": "link", "href": format!("sarcdoc:{WORKSHOP_KEY}"), "children": []},
        {"type": "link", "href": format!("https://example.test/{internal}"), "children": []},
        {"type": "text", "text": internal},
        {"type": "code", "text": internal},
      ],
    }]}]},
  }));
  children.push(json!({"type": "code_block", "language": "markdown", "text": internal}));
  let document = import(&body).unwrap();
  let mut targets = Vec::new();
  visit_internal_links(&document, |key| targets.push(key));
  assert_eq!(
    targets,
    [MONEY, MONEY, WORKSHOP_KEY]
      .map(|key| key.parse::<uuid::Uuid>().unwrap())
  );
  let mut hrefs = Vec::new();
  visit_body_link_hrefs(&document, |href, key| {
    hrefs.push((href.to_owned(), key.unwrap()))
  });
  let nodes =
    sousarc_ssdf::external::nodes(&document, None).unwrap();
  assert_eq!(hrefs.len(), 4);
  assert_eq!(hrefs[2].0, format!("sarcdoc:{WORKSHOP_KEY}"));
  assert_eq!(
    hrefs[3].0,
    format!("https://example.test/{internal}")
  );
  let keys: Vec<_> = nodes
    .iter()
    .filter(|node| node["type"] == "link")
    .map(|node| node["node_handle"].as_str().unwrap())
    .collect();
  assert_eq!(
    hrefs
      .iter()
      .map(|(_, key)| key.as_str())
      .collect::<Vec<_>>(),
    keys
  );
  visit_internal_links(
    &import(&mock_body(Vec::new())).unwrap(),
    |_| panic!("unexpected link"),
  );
}

#[test]
fn version_keys_and_link_targets_are_checked_before_writing() {
  let baseline =
    serde_json::to_value(import(&link_code_body()).unwrap())
      .unwrap();
  for index in [0, 1] {
    let mut invalid = baseline.clone();
    invalid["schema_version"] = json!(1);
    invalid["doc-root"]["children"]
      .as_array_mut()
      .unwrap()
      .remove(index);
    assert!(
      decode_named::<Document>(
        &rmp_serde::to_vec_named(&invalid).unwrap()
      )
      .is_err()
    );
  }
  let link = "/doc-root/children/0/children/0";
  for target in [
    "javascript:alert(1)",
    "data:text/plain,example",
    "https:",
    "http://",
    "relative/uri",
    "//example.test",
    "https://invalid host",
    "http://host/whitespace here",
    "http://host/\\path",
    "sarcdoc:invalid",
    "sarcdoc:01A1CDDE-1B0B-7FDE-8102-7CFCF0DF912F",
    "sarcdoc:01a1cdde1b0b7fde81027cfcf0df912f",
    "sarcdoc:01a1cdde-1b0b-7fde-8102-7cfcf0df912f#",
    "sarcdoc:01a1cdde-1b0b-7fde-8102-7cfcf0df912f#AAAAAAAAAAB",
  ] {
    let mut bad = baseline.clone();
    bad.pointer_mut(link).unwrap()["href"] = json!(target);
    assert!(
      decode_named::<Document>(
        &rmp_serde::to_vec_named(&bad).unwrap()
      )
      .is_err(),
      "{target}"
    );
  }
  for target in [
    "https://例え.テスト/道#a",
    "HtTp://localhost:80/test",
    &format!("sarcdoc:{MONEY}"),
  ] {
    let mut good = baseline.clone();
    good.pointer_mut(link).unwrap()["href"] = json!(target);
    assert!(
      decode_named::<Document>(
        &rmp_serde::to_vec_named(&good).unwrap()
      )
      .is_ok(),
      "{target}"
    );
  }
  let mut nested = link_code_body();
  nested.pointer_mut(link).unwrap()["children"][0]["children"] = json!([{"type":"link","href":"https://example.test","children":[]}]);
  assert!(import(&nested).is_err());
  let mut bad_key = baseline;
  bad_key["doc-root"]["children"][1]["key"] =
    json!(ROOT_ANCHOR);
  assert!(
    decode_named::<Document>(
      &rmp_serde::to_vec_named(&bad_key).unwrap()
    )
    .is_err()
  );
}

fn write_fixture(
  dir: &Path,
  name: &str,
  value: &impl Serialize,
) {
  fs::write(
    dir.join(format!("{name}.msgpack")),
    rmp_serde::to_vec_named(value).unwrap(),
  )
  .unwrap();
  fs::write(
    dir.join(format!("{name}.json")),
    serde_json::to_vec(value).unwrap(),
  )
  .unwrap();
}

#[test]
fn write_requests_require_named_maps_and_exactly_one_value() {
  let request = UpdateDocument {
    links: None,
    tag_changes: Default::default(),
    short_summary: None,
    overview_markdown: None,
    request_id: MONEY.into(),
    base_revision: "0".into(),
    title: None,
    body: Some(import(&link_code_body()).unwrap()),
  };
  let wire = rmp_serde::to_vec_named(&request).unwrap();
  assert_eq!(
    decode_named::<UpdateDocument<Document>>(&wire).unwrap(),
    request
  );
  let mut extra = wire.clone();
  extra.push(0xc0);
  assert!(
    decode_named::<UpdateDocument<Document>>(&extra).is_err()
  );
  assert!(
    decode_named::<UpdateDocument<Document>>(
      &wire[..wire.len() - 1]
    )
    .is_err()
  );
  assert!(
    decode_named::<UpdateDocument<Document>>(
      &rmp_serde::to_vec(&request).unwrap()
    )
    .is_err()
  );
  let mut bad = serde_json::to_value(&request).unwrap();
  bad["unknown"] = json!(1);
  assert!(
    decode_named::<UpdateDocument<Document>>(
      &rmp_serde::to_vec_named(&bad).unwrap()
    )
    .is_err()
  );
}

#[test]
fn editor_tags_use_boolean_records_and_optional_named_arrays() {
  let (mut snapshot, _, mut update) =
    write_envelopes(import(&link_code_body()).unwrap());
  let legacy = rmp_serde::to_vec_named(&update).unwrap();
  let old_json = serde_json::to_value(&update).unwrap();
  assert!(old_json.get("tag_changes").is_none());
  let old: UpdateDocument<Document> =
    serde_json::from_value(old_json.clone()).unwrap();
  assert!(old.tag_changes.is_empty());
  let mut empty = old_json;
  empty["tag_changes"] = json!({});
  let empty: UpdateDocument<Document> =
    serde_json::from_value(empty).unwrap();
  assert_eq!(rmp_serde::to_vec_named(&empty).unwrap(), legacy);

  update.tag_changes =
    [(MONEY.into(), true), (WORKSHOP_KEY.into(), false)].into();
  let json = serde_json::to_value(&update).unwrap();
  assert_eq!(
    json["tag_changes"],
    json!({MONEY: true, WORKSHOP_KEY: false})
  );
  assert_eq!(
    decode_named::<UpdateDocument<Document>>(
      &rmp_serde::to_vec_named(&update).unwrap()
    )
    .unwrap(),
    update
  );
  for invalid in [
    json!(null),
    json!([]),
    json!([{}]),
    json!({MONEY: 1}),
    json!({MONEY: "false"}),
    json!({MONEY: null}),
  ] {
    let mut value = json.clone();
    value["tag_changes"] = invalid;
    assert!(
      serde_json::from_value::<UpdateDocument<Document>>(
        value.clone()
      )
      .is_err()
    );
    assert!(
      decode_named::<UpdateDocument<Document>>(
        &rmp_serde::to_vec_named(&value).unwrap()
      )
      .is_err()
    );
  }
  let old_snapshot = serde_json::to_value(&snapshot).unwrap();
  assert!(old_snapshot.get("tags").is_none());
  assert_eq!(
    serde_json::from_value::<EditSnapshot<Document>>(
      old_snapshot
    )
    .unwrap()
    .tags,
    None
  );
  for tags in [vec![], vec![snapshot.entry.clone()]] {
    snapshot.tags = Some(tags);
    assert_eq!(
      decode_named::<EditSnapshot<Document>>(
        &rmp_serde::to_vec_named(&snapshot).unwrap()
      )
      .unwrap(),
      snapshot
    );
  }
}

fn depth_body(quotes: u64, section: bool) -> Value {
  let key =
    |number: u64| URL_SAFE_NO_PAD.encode(number.to_be_bytes());
  let mut leaf = if section {
    json!({"type":"section","anchor":key(0),"heading":{"level":2,"title":"末端"},"children":[]})
  } else {
    json!({"type":"paragraph","key":key(0),"children":[]})
  };
  for id in 1..=quotes {
    leaf =
      json!({"type":"quote","key":key(id),"children":[leaf]});
  }
  let mut body = mock_body(vec![leaf]);
  body["doc-root"]["anchor"] = json!(key(quotes + 1));
  body
}

fn write_envelopes<D: Clone>(
  body: D,
) -> (EditSnapshot<D>, CreatePage<D>, UpdateDocument<D>) {
  let (entry, _) = mock_documents().remove(1);
  (
    EditSnapshot {
      tags: None,
      short_summary: None,
      overview_markdown: None,
      entry: entry.clone(),
      body: Some(body.clone()),
      revision: "0".into(),
    },
    CreatePage {
      short_summary: None,
      overview_markdown: None,
      parent_key: entry.key,
      request_id: MONEY.into(),
      id: None,
      title: "深い本文".into(),
      body: body.clone(),
    },
    UpdateDocument {
      links: None,
      tag_changes: Default::default(),
      short_summary: None,
      overview_markdown: None,
      request_id: MONEY.into(),
      base_revision: "0".into(),
      title: None,
      body: Some(body),
    },
  )
}

#[test]
fn maximum_v9_depth_can_be_wrapped_without_extending_the_document_limit()
 {
  // 最深値までの段数は外側のマップを含めてそれぞれ128・129。
  for (valid, source) in [
    (true, depth_body(61, true)),
    (false, depth_body(62, false)),
  ] {
    let raw = rmp_serde::to_vec_named(&source).unwrap();
    assert_eq!(decode_named::<Document>(&raw).is_ok(), valid);
    let (snapshot, create, update) = write_envelopes(source);
    assert_eq!(
      decode_named::<EditSnapshot<Document>>(
        &rmp_serde::to_vec_named(&snapshot).unwrap()
      )
      .is_ok(),
      valid
    );
    assert_eq!(
      decode_named::<CreatePage<Document>>(
        &rmp_serde::to_vec_named(&create).unwrap()
      )
      .is_ok(),
      valid
    );
    assert_eq!(
      decode_named::<UpdateDocument<Document>>(
        &rmp_serde::to_vec_named(&update).unwrap()
      )
      .is_ok(),
      valid
    );
  }
  let source = depth_body(61, true);
  for other in [
    json!({"body": {}, "metadata": source}),
    json!({"other": {"body": source}}),
  ] {
    assert!(
      decode_named::<Value>(
        &rmp_serde::to_vec_named(&other).unwrap()
      )
      .is_err()
    );
  }
}

fn move_entries_request() -> MoveEntries {
  MoveEntries {
    entries: [MONEY, WORKSHOP_KEY]
      .map(|source_key| MoveEntrySource {
        source_key: source_key.into(),
        source_parent_key: None,
        source_revision: "group".into(),
      })
      .into(),
    destination_parent_key: None,
    destination_revision: "group".into(),
    placement: PagePlacement::Before,
    anchor_key: Some(
      "01a1cdde-1b0b-7a36-8d65-29143df2e2f1".into(),
    ),
  }
}

#[test]
fn move_entries_requires_named_fields_at_both_levels() {
  let request = move_entries_request();
  let wire = rmp_serde::to_vec_named(&request).unwrap();
  let fields = json!({
    "entries": [
      {"source_key": MONEY, "source_parent_key": null, "source_revision": "group"},
      {"source_key": WORKSHOP_KEY, "source_parent_key": null, "source_revision": "group"}
    ],
    "destination_parent_key": null,
    "destination_revision": "group",
    "placement": "before",
    "anchor_key": "01a1cdde-1b0b-7a36-8d65-29143df2e2f1"
  });
  assert_eq!(decode_named::<Value>(&wire).unwrap(), fields);
  assert_eq!(
    decode_named::<MoveEntries>(&wire).unwrap(),
    request
  );
  let reject = |value: Value| {
    let bytes = rmp_serde::to_vec_named(&value).unwrap();
    assert!(
      decode_named::<MoveEntries>(&bytes).is_err(),
      "{value}"
    );
  };
  for field in fields.as_object().unwrap().keys() {
    let mut missing = fields.clone();
    missing.as_object_mut().unwrap().remove(field);
    reject(missing);
  }
  for field in fields["entries"][0].as_object().unwrap().keys()
  {
    let mut missing = fields.clone();
    missing["entries"][0]
      .as_object_mut()
      .unwrap()
      .remove(field);
    reject(missing);
  }
  let mut invalid = fields.clone();
  invalid["extra"] = json!(true);
  reject(invalid);
  let mut invalid = fields.clone();
  invalid["entries"][0]["extra"] = json!(true);
  reject(invalid);
  let mut invalid = fields.clone();
  invalid["entries"][0] = json!([MONEY, null, "group"]);
  reject(invalid);
  let mut invalid = fields;
  invalid["placement"] = json!(0);
  reject(invalid);
  assert!(
    decode_named::<MoveEntries>(
      &rmp_serde::to_vec(&request).unwrap()
    )
    .is_err()
  );
  assert!(
    decode_named::<MoveEntries>(
      &[wire.clone(), vec![0xc0]].concat()
    )
    .is_err()
  );

  let mut duplicate = wire.clone();
  duplicate[0] += 1;
  duplicate.extend(
    rmp_serde::to_vec_named("destination_revision").unwrap(),
  );
  duplicate.extend(rmp_serde::to_vec_named("group").unwrap());
  assert!(decode_named::<MoveEntries>(&duplicate).is_err());
  let source =
    rmp_serde::to_vec_named(&request.entries[0]).unwrap();
  let offset = wire
    .windows(source.len())
    .position(|part| part == source)
    .unwrap();
  let mut duplicate = wire;
  duplicate[offset] += 1;
  let extra = [
    rmp_serde::to_vec_named("source_revision").unwrap(),
    rmp_serde::to_vec_named("group").unwrap(),
  ]
  .concat();
  duplicate.splice(
    offset + source.len()..offset + source.len(),
    extra,
  );
  assert!(decode_named::<MoveEntries>(&duplicate).is_err());
}

#[test]
fn write_wasm_fixtures() {
  let Some(dir) = std::env::var_os("SSDF_WASM_FIXTURES") else {
    return;
  };
  let dir = Path::new(&dir);
  let edit = dir.join("edit");
  let writes = dir.join("writes");
  fs::create_dir_all(&edit).unwrap();
  fs::create_dir_all(&writes).unwrap();
  let boundary: Document = decode_named(
    &rmp_serde::to_vec_named(&depth_body(61, true)).unwrap(),
  )
  .unwrap();
  let (snapshot, create, update) = write_envelopes(boundary);
  write_fixture(&writes, "boundary-snapshot", &snapshot);
  write_fixture(&writes, "boundary-create", &create);
  write_fixture(&writes, "boundary-update", &update);
  let (too_deep, _, _) = write_envelopes(depth_body(62, false));
  write_fixture(&writes, "too-deep", &too_deep);
  for (entry, path) in mock_documents() {
    let source = mock(&path);
    let document = from_mock(&entry.key, &source).unwrap();
    let name =
      Path::new(&path).file_stem().unwrap().to_str().unwrap();
    fs::write(
      dir.join(format!("{name}.msgpack")),
      encode(&document).unwrap(),
    )
    .unwrap();
    fs::write(
      dir.join(format!("{name}.json")),
      serde_json::to_vec(&expected_seed_render(&source))
        .unwrap(),
    )
    .unwrap();
    let snapshot = EditSnapshot {
      tags: None,
      short_summary: None,
      overview_markdown: None,
      entry,
      revision: "0".into(),
      body: Some(document.clone()),
    };
    write_fixture(&edit, name, &snapshot);
    let update = UpdateDocument {
      links: None,
      tag_changes: Default::default(),
      short_summary: None,
      overview_markdown: None,
      request_id: MONEY.into(),
      base_revision: "0".into(),
      title: None,
      body: Some(document),
    };
    fs::write(
      edit.join(format!("{name}.update")),
      rmp_serde::to_vec_named(&update).unwrap(),
    )
    .unwrap();
  }

  let workshop = Workshop {
    key: WORKSHOP_KEY.into(),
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
    order_versions: vec![GroupVersion {
      parent: None,
      kind: Kind::Book,
      revision: "1".into(),
    }],
  };
  write_fixture(
    &writes,
    "reorder",
    &ReorderEntries {
      source_key: MONEY.into(),
      anchor_key: WORKSHOP_KEY.into(),
      placement: Placement::Before,
      base_revision: "1".into(),
    },
  );
  write_fixture(
    &writes,
    "movePage",
    &MovePage {
      source_key: MONEY.into(),
      source_parent_key: WORKSHOP_KEY.into(),
      destination_parent_key: WORKSHOP_KEY.into(),
      anchor_key: None,
      placement: PagePlacement::Last,
      source_revision: "0".into(),
      destination_revision: "0".into(),
    },
  );
  write_fixture(
    &writes,
    "movePageReceipt",
    &MovePageReceipt {
      suspended_tags: vec![SuspendedTag {
        page_key: MONEY.into(),
        tag_key: WORKSHOP_KEY.into(),
      }],
    },
  );
  let batch = move_entries_request();
  write_fixture(&writes, "moveEntries", &batch);
  write_fixture(
    &writes,
    "moveEntriesLast",
    &MoveEntries {
      entries: batch
        .entries
        .into_iter()
        .map(|mut entry| {
          entry.source_parent_key = batch.anchor_key.clone();
          entry
        })
        .collect(),
      destination_parent_key: Some(WORKSHOP_KEY.into()),
      placement: PagePlacement::Last,
      anchor_key: None,
      ..batch
    },
  );
  write_fixture(
    &writes,
    "moveEntriesReceipt",
    &MovePageReceipt {
      suspended_tags: vec![],
    },
  );
  write_fixture(
    &writes,
    "movePageConflict",
    &MovePageConflict {
      conflicts: vec![ConflictingPageId {
        id: "sprites-money".into(),
      }],
    },
  );
  let hit = Hit {
    entry: entry.clone(),
    field: "body".into(),
    anchor: Some(SECTION_ANCHOR.into()),
    snippet: "受け取るもの".into(),
  };
  let header = DocumentHeader {
    short_summary: None,
    overview_markdown: None,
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
  let link_code = import(&link_code_body()).unwrap();
  let snapshot = EditSnapshot {
    tags: None,
    short_summary: None,
    overview_markdown: None,
    entry: entry.clone(),
    body: Some(link_code.clone()),
    revision: "1".into(),
  };
  let old_request: Value = serde_json::from_str(include_str!(
    "fixtures/legacy-table-update.json"
  ))
  .unwrap();
  let legacy_body = &old_request["body"];
  write_fixture(&writes, "legacy-body", legacy_body);
  write_fixture(
    &writes,
    "legacy-snapshot",
    &EditSnapshot {
      tags: None,
      short_summary: None,
      overview_markdown: None,
      entry: entry.clone(),
      revision: "0".into(),
      body: Some(legacy_body),
    },
  );
  let merged = mock_body(vec![json!({
    "type":"table","header":{"metadata":{"display_name":"Merged","id":"merged","description":"Two rows"},"settings":{"header_position":"first_column"}},
    "body":{"rows":[
      {"type":"table_row","cols":[
        {"type":"table_cell","rowspan":2,"children":[{"type":"text","text":"Row heading"}]},
        {"type":"table_cell","colspan":2,"rowspan":2,"children":[{"type":"text","text":"Merged body"}]},
        {"type":"dummy","count":1}
      ]},
      {"type":"table_row","cols":[{"type":"dummy","count":3}]}
    ]}
  })]);
  let (merged_snapshot, _, merged_update) =
    write_envelopes(import(&merged).unwrap());
  write_fixture(&writes, "merged-snapshot", &merged_snapshot);
  write_fixture(&writes, "merged-update", &merged_update);
  write_fixture(
    &writes,
    "merged-body",
    merged_snapshot.body.as_ref().unwrap(),
  );
  for (name, data) in [
    ("functions", include_str!("fixtures/functions.json")),
    (
      "body-functions",
      include_str!("fixtures/body-functions.json"),
    ),
    (
      "direct-inputs",
      include_str!("fixtures/direct-inputs.json"),
    ),
    (
      "linked-inputs",
      include_str!("fixtures/linked-inputs.json"),
    ),
    (
      "table-functions",
      include_str!("fixtures/table-functions.json"),
    ),
  ] {
    let functions: Document =
      serde_json::from_str(data).unwrap();
    let (snapshot, _, update) =
      write_envelopes(functions.clone());
    write_fixture(&writes, &format!("{name}-body"), &functions);
    write_fixture(
      &writes,
      &format!("{name}-results"),
      &functions.evaluate_functions(),
    );
    write_fixture(
      &writes,
      &format!("{name}-snapshot"),
      &snapshot,
    );
    write_fixture(&writes, &format!("{name}-update"), &update);
  }
  let references: Value = serde_json::from_str(include_str!(
    "fixtures/references.json"
  ))
  .unwrap();
  for (name, body) in [
    ("references", &references["body"]),
    ("exports", &references["sources"][0]["body"]),
  ] {
    let (snapshot, _, update) = write_envelopes(
      serde_json::from_value::<Document>(body.clone()).unwrap(),
    );
    write_fixture(
      &writes,
      &format!("{name}-snapshot"),
      &snapshot,
    );
    write_fixture(&writes, &format!("{name}-update"), &update);
  }
  let mut linked = merged_snapshot.body.unwrap();
  linked
    .set_explicit_links(vec![
      DocumentLink {
        href: format!("sarcdoc:{MONEY}#{TABLE_ANCHOR}"),
        label: Some("通貨".into()),
      },
      DocumentLink {
        href: "https://example.test/?read=author%2Fbook".into(),
        label: None,
      },
    ])
    .unwrap();
  let (linked_snapshot, _, linked_update) =
    write_envelopes(linked.clone());
  write_fixture(&writes, "linked-snapshot", &linked_snapshot);
  write_fixture(&writes, "linked-body", &linked);
  write_fixture(&writes, "linked-update", &linked_update);
  let mut ruled = serde_json::to_value(linked).unwrap();
  ruled["doc-root"]["children"]
    .as_array_mut()
    .unwrap()
    .push(json!({"type":"horizontal_rule"}));
  let ruled = import(&ruled).unwrap();
  let (rule_snapshot, _, rule_update) =
    write_envelopes(ruled.clone());
  write_fixture(&writes, "rule-body", &ruled);
  write_fixture(&writes, "rule-snapshot", &rule_snapshot);
  write_fixture(&writes, "rule-update", &rule_update);
  let mut formatted = serde_json::to_value(&ruled).unwrap();
  formatted["doc-root"]["children"]
    .as_array_mut()
    .unwrap()
    .push(json!({
      "type":"collapse","default_close":true,"children":[
        {"type":"box","kind":"important","children":[
          {"type":"paragraph","children":[
            {"type":"ruby","reading":"つきかげ","children":[
              {"type":"text_color","color":"#3366cc","children":[
                {"type":"background_color","color":"#fff0aa","children":[
                  {"type":"text","text":"月影"}
                ]}
              ]}
            ]}
          ]}
        ]}
      ]
    }));
  let formatted = import(&formatted).unwrap();
  let (formatted_snapshot, _, formatted_update) =
    write_envelopes(formatted.clone());
  write_fixture(&writes, "format-body", &formatted);
  write_fixture(
    &writes,
    "format-snapshot",
    &formatted_snapshot,
  );
  write_fixture(&writes, "format-update", &formatted_update);
  let mut illustrated =
    serde_json::to_value(formatted).unwrap();
  illustrated["doc-root"]["children"]
    .as_array_mut()
    .unwrap()
    .push(json!({
      "type":"image",
      "image_key":"019b2a41-72c4-7000-8000-123456789abc",
      "viewer_enabled":true,
      "alt":"月影の全身図",
      "element_description":"北方の個体。\n冬毛の姿。",
      "thumbnail":{"width":"320px","height":"20em"}
    }));
  let mut image = illustrated["doc-root"]["children"]
    .as_array()
    .unwrap()
    .last()
    .unwrap()
    .clone();
  image["type"] = json!("inline_image");
  illustrated["doc-root"]["children"][0]["body"]["rows"][0]["cols"][1]["children"]
    .as_array_mut().unwrap().extend([
      image.clone(),
      json!({"type":"text","text":"画像の続き"}),
    ]);
  illustrated["doc-root"]["children"].as_array_mut().unwrap().insert(1, json!({
    "type":"paragraph","children":[{"type":"text","text":"画像の前"}, image, {"type":"text","text":"画像の後"}]
  }));
  let illustrated = import(&illustrated).unwrap();
  let (image_snapshot, _, image_update) =
    write_envelopes(illustrated.clone());
  write_fixture(&writes, "image-body", &illustrated);
  write_fixture(&writes, "image-snapshot", &image_snapshot);
  write_fixture(&writes, "image-update", &image_update);
  write_fixture(&writes, "snapshot", &snapshot);
  let mut tag = entry.clone();
  tag.key = MONEY.into();
  tag.kind = Kind::Tag;
  tag.scope = Some(Scope::Workshop);
  write_fixture(
    &writes,
    "tagged-snapshot",
    &EditSnapshot {
      tags: Some(vec![tag]),
      ..snapshot.clone()
    },
  );
  write_fixture(
    &writes,
    "empty-tags-snapshot",
    &EditSnapshot {
      tags: Some(vec![]),
      ..snapshot.clone()
    },
  );
  write_fixture(
    &writes,
    "tag-update",
    &UpdateDocument::<Document> {
      request_id: MONEY.into(),
      base_revision: "1".into(),
      title: None,
      body: None,
      short_summary: None,
      overview_markdown: None,
      links: None,
      tag_changes: [
        (MONEY.into(), true),
        (WORKSHOP_KEY.into(), false),
      ]
      .into(),
    },
  );
  write_fixture(
    &writes,
    "empty-snapshot",
    &EditSnapshot::<Document> {
      body: None,
      ..snapshot
    },
  );
  write_fixture(&writes, "body", &link_code);
  write_fixture(
    &writes,
    "create",
    &CreatePage {
      short_summary: None,
      overview_markdown: None,
      parent_key: WORKSHOP_KEY.into(),
      request_id: MONEY.into(),
      id: None,
      title: "Markdownの例".into(),
      body: link_code.clone(),
    },
  );
  write_fixture(
    &writes,
    "update",
    &UpdateDocument {
      links: None,
      tag_changes: Default::default(),
      short_summary: None,
      overview_markdown: None,
      request_id: MONEY.into(),
      base_revision: "1".into(),
      title: None,
      body: Some(link_code),
    },
  );
  write_fixture(
    &writes,
    "title",
    &UpdateDocument::<Document> {
      links: None,
      tag_changes: Default::default(),
      short_summary: None,
      overview_markdown: None,
      request_id: MONEY.into(),
      base_revision: "1".into(),
      title: Some("新しい名前".into()),
      body: None,
    },
  );
  let mut collection: CollectionResponse =
    serde_json::from_str(include_str!(
      "../../../web/tests/fixtures/document-collection.json"
    ))
    .unwrap();
  write_fixture(dir, "collection", &collection);
  collection.order_revision = None;
  let item = &mut collection.items[0];
  item.overview_markdown = None;
  item.snippet = None;
  item.tags = vec![Entry {
    key: MONEY.into(),
    kind: Kind::Tag,
    id: Some("places".into()),
    title: "場所".into(),
    parent: item.entry.parent.clone(),
    workshop: item.entry.workshop.clone(),
    scope: Some(Scope::Book),
  }];
  write_fixture(&writes, "collection-basic", &collection);
  for (kind, expected) in [
    ("workshops", json!([workshop])),
    ("tree", json!(tree)),
    ("entries", json!([entry])),
    ("hits", json!([hit])),
    ("documentHeader", json!(header)),
    (
      "saveReceipt",
      json!(SaveReceipt {
        entry: entry.clone(),
        revision: "2".into()
      }),
    ),
  ] {
    write_fixture(dir, kind, &expected);
  }
}
