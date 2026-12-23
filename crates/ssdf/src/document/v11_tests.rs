use super::{
  Body, Document, NodeKey, WriteDocument, target_blocks,
};
use crate::{
  decode_named, external, pack, search_fields, unpack,
};
use serde_json::{Value, json};
use uuid::Uuid;

const DOC: &str = "01900123-4567-7000-8000-0000000000af";
const EXPORT: &str = "01900123-4567-7000-8000-0000000000bf";
const COPY: &str = "01900123-4567-7000-8000-0000000000cf";

fn key(n: u64) -> String {
  NodeKey(n.to_be_bytes()).into()
}

fn body(children: Vec<Value>) -> Value {
  json!({"schema_version":11,"doc-root":{
    "type":"section","anchor":key(0),"heading":{"level":1,"title":"本文"},
    "children":children
  }})
}

fn node(n: u64, spec: Value) -> Value {
  json!({"type":"block_reference","key":key(n),"ref":spec})
}

fn definition(target: Value) -> Value {
  json!({"id":EXPORT,"name":"範囲","target":target})
}

fn example() -> Value {
  let target = json!({"kind":"blocks","parent":key(0),"keys":[key(2),key(3)]});
  let mut value = body(vec![
    node(
      1,
      json!({"kind":"import","document":DOC,"export_id":EXPORT}),
    ),
    node(
      2,
      json!({"kind":"retrieve","document":DOC,"target":target}),
    ),
    node(3, json!({"kind":"index","document":DOC,"open":6})),
    node(
      4,
      json!({"kind":"snippet","document":DOC,"mode":"sections","query":"未展開","depth":6,
      "lines":60,"chars":480,"keep_breaks":false,"small_heading":true}),
    ),
    node(5, json!({"kind":"index","open":0})),
  ]);
  value["metadata"] =
    json!({"links":[],"exports":[definition(target)]});
  value
}

fn read(value: &Value) -> Document {
  let document: Document =
    serde_json::from_value(value.clone()).unwrap();
  let stored = pack(&document).unwrap();
  let decoded = unpack(&stored, 1024 * 1024).unwrap();
  assert_eq!(serde_json::to_value(&decoded).unwrap(), *value);
  decoded
}

fn reject(value: Value) {
  let bytes = rmp_serde::to_vec_named(&value).unwrap();
  assert!(
    decode_named::<WriteDocument>(&bytes).is_err(),
    "MessagePack accepted {value}"
  );
  assert!(
    serde_json::from_value::<Document>(value.clone()).is_err(),
    "JSON accepted {value}"
  );
}

#[test]
fn versions_explicit_exports_and_atomic_replacement() {
  const { assert!(crate::SCHEMA_VERSION >= 11) };
  assert_eq!(
    Document::empty_with_title("新規")
      .unwrap()
      .schema_version(),
    10
  );
  for version in [9, 10] {
    let mut plain = body(vec![]);
    plain["schema_version"] = json!(version);
    assert_eq!(
      read(&plain).into_current().schema_version(),
      10
    );
    plain["metadata"] = json!({"exports":[]});
    reject(plain);
    let mut old = body(vec![node(1, json!({"kind":"index"}))]);
    old["schema_version"] = json!(version);
    reject(old);
  }
  let mut plain = body(vec![]);
  plain["schema_version"] = json!(10);
  let write: WriteDocument =
    serde_json::from_value(plain).unwrap();
  assert!(!write.has_exports());
  let mut doc = write.into_document().unwrap();
  let mut exports = read(&example()).exports().to_vec();
  assert!(doc.set_exports(exports.clone()).is_err());
  assert_eq!(doc.schema_version(), 10);
  exports[0].target =
    super::reference::Target::Heading { key: key(0) };
  doc.set_exports(exports.clone()).unwrap();
  doc.set_explicit_links(vec![]).unwrap();
  assert_eq!(doc.exports(), exports);
  assert!(
    doc.set_exports(vec![exports[0].clone(); 2]).is_err()
  );
  assert_eq!(doc.exports(), exports);
  doc.set_exports(vec![]).unwrap();
  let value = serde_json::to_value(doc.into_current()).unwrap();
  assert_eq!(value["schema_version"], 11);
  let write: WriteDocument =
    serde_json::from_value(value).unwrap();
  assert!(write.has_exports() && write.has_explicit_links());
}

#[test]
fn draft_relaxes_only_local_existence_and_render_preserves_keys()
 {
  let mut value = example();
  value["doc-root"]["children"].as_array_mut().unwrap().push(json!({
    "type":"paragraph","key":key(6),"children":[{"type":"text","key":key(7),"text":"本文"}]
  }));
  let rendered = read(&value).into_render().unwrap();
  assert_eq!(serde_json::to_value(rendered).unwrap(), value);
  let draft = |input: &Value| {
    serde_json::from_value::<Body>(input.clone())
      .unwrap()
      .validate_draft()
  };
  value["doc-root"]["children"]
    .as_array_mut()
    .unwrap()
    .remove(1);
  reject(value.clone());
  assert!(draft(&value).is_ok());
  value["metadata"]["exports"][0]["target"]["keys"][0] =
    json!("not a key");
  assert!(draft(&value).is_err());
  let mut value = example();
  value["doc-root"]["children"][2]["ref"]["open"] = json!(7);
  assert!(draft(&value).is_err());
}

#[test]
fn local_targets_require_the_right_kind_and_contiguous_siblings()
 {
  let mut value = body(vec![
    json!({"type":"list","ordered":false,"key":key(1),"children":[
      {"type":"list_item","key":key(2),"children":[
        {"type":"horizontal_rule","key":key(3)},
        {"type":"section","anchor":key(4),"heading":{"level":2,"title":"節"},"children":[
          {"type":"paragraph","key":key(5),"children":[]}
        ]},
        {"type":"table","header":{"metadata":{"key":key(6)},"settings":{}},"body":{"rows":[
          {"type":"table_row","key":key(7),"cols":[{"type":"table_cell","key":key(8),"children":[]}]}
        ]}}
      ]}
    ]}),
  ]);
  for target in [
    json!({"kind":"heading","key":key(4)}),
    json!({"kind":"section","key":key(4)}),
    json!({"kind":"table","key":key(6)}),
    json!({"kind":"blocks","parent":key(2),"keys":[key(4),key(6)]}),
  ] {
    value["metadata"] =
      json!({"exports":[definition(target.clone())]});
    let doc = read(&value);
    let selected =
      target_blocks(&doc.0.root, &doc.exports()[0].target)
        .unwrap();
    let children = &value["doc-root"]["children"][0]["children"]
      [0]["children"];
    let expected = match target["kind"].as_str().unwrap() {
      "table" => json!([children[2]]),
      "blocks" => json!([children[1], children[2]]),
      _ => json!([children[1]]),
    };
    assert_eq!(
      serde_json::to_value(selected).unwrap(),
      expected
    );
  }
  for target in [
    json!({"kind":"table","key":key(4)}),
    json!({"kind":"heading","key":key(6)}),
    json!({"kind":"section","key":key(5)}),
    json!({"kind":"blocks","parent":key(2),"keys":[key(3),key(6)]}),
    json!({"kind":"blocks","parent":key(2),"keys":[key(6),key(4)]}),
    json!({"kind":"blocks","parent":key(1),"keys":[key(3)]}),
    json!({"kind":"blocks","parent":key(2),"keys":[key(4),key(5)]}),
  ] {
    value["metadata"] = json!({"exports":[definition(target)]});
    reject(value.clone());
  }
}

#[test]
fn reference_nodes_are_editable_leaves_and_only_show_local_markers()
 {
  let value = example();
  let doc = read(&value);
  let first = &value["doc-root"]["children"][0];
  Document::validate_edit_child(Some("section"), first)
    .unwrap();
  assert!(
    Document::validate_edit_child(Some("paragraph"), first)
      .is_err()
  );
  assert!(
    Document::validate_edit_child(
      Some("block_reference"),
      first
    )
    .is_err()
  );
  let nodes = external::nodes(&doc, None).unwrap();
  assert_eq!(nodes.len(), 6);
  assert_eq!(
    nodes[1],
    json!({"type":"block_reference","node_handle":key(1),"parent":key(0)})
  );
  assert_eq!(
    external::node(&doc, &key(1)).unwrap().as_ref(),
    Some(first)
  );
  assert_eq!(doc.collection_snippet("本文"), None);
  assert_eq!(
    search_fields(&doc),
    vec![("heading".into(), key(0), "本文".into())]
  );
  assert!(doc.image_keys().is_empty());
  let meta = json!({"title":"記録"});
  for format in ["markdown", "text", "html"] {
    let output =
      external::render(&meta, Some(&value), "document", format)
        .unwrap();
    for (n, label) in
      [(1, "輸入"), (2, "取寄"), (3, "目次"), (4, "スニペット")]
    {
      assert!(
        output.contains(&format!("〔{label} {}〕", key(n))),
        "{output}"
      );
    }
    assert!(
      !output.contains(DOC)
        && !output.contains(EXPORT)
        && !output.contains("未展開")
    );
    let subtree =
      external::render(&meta, Some(first), "node", format)
        .unwrap();
    assert!(subtree.contains("輸入") && !subtree.contains(DOC));
  }
  let annotated = external::annotated(
    Some(&doc),
    external::Selection::Node(&key(1)),
    Default::default(),
  )
  .unwrap()
  .unwrap();
  assert_eq!(
    annotated.markdown.trim(),
    format!("〔輸入 {}〕", key(1))
  );
}

#[test]
fn remap_only_document_ids_including_nested_references() {
  let mut value = example();
  value["metadata"] = json!({"exports":[definition(json!({"kind":"heading","key":key(0)}))]});
  let children = value["doc-root"]["children"].take();
  value["doc-root"]["children"] =
    json!([{"type":"quote","key":key(6),"children":children}]);
  let mut doc = read(&value);
  let id = |s: &str| Uuid::parse_str(s).unwrap();
  doc
    .remap_links(
      &[(id(DOC), id(COPY)), (id(EXPORT), id(COPY))].into(),
    )
    .unwrap();
  for n in 0..4 {
    value["doc-root"]["children"][0]["children"][n]["ref"]["document"] =
      json!(COPY);
  }
  assert_eq!(serde_json::to_value(&doc).unwrap(), value);
  assert!(
    doc
      .remap_links(&[(id(COPY), Uuid::nil())].into())
      .is_err()
  );
}

#[test]
fn limits_apply_to_whole_document_and_unicode_scalar_counts() {
  let mut value = body(
    (1..=512)
      .map(|n| node(n, json!({"kind":"index"})))
      .collect(),
  );
  let exports = (1..=256)
    .map(|n| {
      json!({
        "id":format!("01900123-4567-7000-8000-{n:012x}"),
        "name":"🗺".repeat(128),
        "target":{"kind":"heading","key":key(0)}
      })
    })
    .collect::<Vec<_>>();
  value["metadata"] = json!({"exports":exports});
  let range = (1..=128).map(key).collect::<Vec<_>>();
  value["metadata"]["exports"][0]["target"] =
    json!({"kind":"blocks","parent":key(0),"keys":range});
  read(&value);
  let mut too_many = value.clone();
  too_many["doc-root"]["children"][511] = json!({
    "type":"quote","key":key(512),"children":[node(513,json!({"kind":"index"})),node(514,json!({"kind":"index"}))]
  });
  reject(too_many);
  let mut too_many = value.clone();
  let mut extra =
    definition(json!({"kind":"heading","key":key(0)}));
  extra["id"] = json!("01900123-4567-7000-8000-000000000101");
  too_many["metadata"]["exports"]
    .as_array_mut()
    .unwrap()
    .push(extra);
  reject(too_many);
  value["metadata"]["exports"][0]["target"]["keys"]
    .as_array_mut()
    .unwrap()
    .push(json!(key(129)));
  reject(value);
}

#[test]
fn strict_wire_shape_versions_and_ids() {
  for (pointer, bad) in [
    ("/metadata/exports", json!(null)),
    (
      "/metadata/exports/0",
      json!([EXPORT,"範囲",{"kind":"section","key":key(0)}]),
    ),
    ("/metadata/exports/0/id", json!(EXPORT.to_uppercase())),
    ("/metadata/exports/0/name", json!("   ")),
    ("/metadata/exports/0/name", json!("先\u{2028}後")),
    ("/metadata/exports/0/name", json!("字".repeat(129))),
    ("/metadata/exports/0/target", json!(null)),
    ("/doc-root/children/0/key", json!(null)),
    ("/doc-root/children/0/key", json!(key(0))),
    ("/doc-root/children/0/ref", json!(["index"])),
    (
      "/doc-root/children/0/ref/document",
      json!(DOC.replace('-', "")),
    ),
    (
      "/doc-root/children/0/ref/document",
      json!(DOC.replace("-7000-", "-4000-")),
    ),
    (
      "/doc-root/children/0/ref/export_id",
      json!(EXPORT.replace("-8000-", "-c000-")),
    ),
    (
      "/doc-root/children/1/ref/target",
      json!(["heading", key(0)]),
    ),
    (
      "/doc-root/children/1/ref/target/parent",
      json!("AAAAAAAAAAB"),
    ),
    ("/doc-root/children/1/ref/target/keys", json!([])),
    ("/doc-root/children/1/ref/target/keys", json!([key(0)])),
    (
      "/doc-root/children/1/ref/target/keys",
      json!([key(1), key(1)]),
    ),
    ("/doc-root/children/1/ref/target/keys", json!([{}])),
    ("/doc-root/children/2/ref/document", json!(null)),
    ("/doc-root/children/2/ref/open", json!(null)),
    ("/doc-root/children/2/ref/open", json!(7)),
  ] {
    let mut value = example();
    *value.pointer_mut(pointer).unwrap() = bad;
    reject(value);
  }
  for path in [
    "/doc-root/children/0",
    "/doc-root/children/1/ref",
    "/doc-root/children/3/ref",
    "/metadata/exports/0",
    "/metadata/exports/0/target",
  ] {
    let mut value = example();
    value.pointer_mut(path).unwrap()["result"] =
      json!("保存しない");
    reject(value);
  }
  let mut duplicate_id = example();
  duplicate_id["metadata"]["exports"]
    .as_array_mut()
    .unwrap()
    .push(definition(json!({"kind":"heading","key":key(0)})));
  reject(duplicate_id);
  let duplicate = example().to_string().replace(
    r#""kind":"index""#,
    r#""kind":"index","kind":"index""#,
  );
  assert!(
    serde_json::from_str::<Document>(&duplicate).is_err()
  );
  for spec in [
    json!({"kind":"import","document":DOC}),
    json!({"kind":"retrieve","document":DOC,"target":{"kind":"rect","key":key(0)}}),
    json!({"kind":"import","document":DOC,"export_id":EXPORT,"target":{"kind":"section","key":key(0)}}),
    json!({"kind":"snippet"}),
  ] {
    reject(body(vec![node(1, spec)]));
  }
}

#[test]
fn snippet_options_match_mode_and_target() {
  let heading = json!({"kind":"heading","key":key(42)});
  let table = json!({"kind":"table","key":key(43)});
  let snippet = |mut options: Value| {
    options["kind"] = json!("snippet");
    options["document"] = json!(DOC);
    body(vec![node(1, options)])
  };
  for options in [
    json!({}),
    json!({"target":table}),
    json!({"mode":"headings","target":heading}),
    json!({"mode":"sections","target":heading}),
    json!({"mode":"sections","query":"🗺".repeat(256),"depth":1,"lines":1,"chars":1}),
  ] {
    read(&snippet(options));
  }
  for options in [
    json!({"mode":"full","query":""}),
    json!({"query":"禁止"}),
    json!({"mode":"headings","query":"字".repeat(257)}),
    json!({"mode":"headings","target":heading,"depth":1}),
    json!({"mode":"sections","target":heading,"query":""}),
    json!({"mode":"full","target":heading}),
    json!({"mode":"headings","target":table}),
    json!({"mode":"sections","target":{"kind":"section","key":key(0)}}),
    json!({"mode":{"full":null}}),
    json!({"mode":"unknown"}),
    json!({"depth":0}),
    json!({"depth":7}),
    json!({"lines":0}),
    json!({"lines":61}),
    json!({"chars":0}),
    json!({"chars":481}),
  ] {
    reject(snippet(options));
  }
  for field in [
    "mode",
    "target",
    "query",
    "depth",
    "chars",
    "lines",
    "keep_breaks",
    "small_heading",
  ] {
    reject(snippet(json!({field:null})));
  }
}
