//! Cross-layer checks for persisted source, addressing, and calculated projections.
use serde_json::{Value, json};
use sousarc_ssdf::{
  Document, external, pack,
  reference::{Endpoint, Target},
  resolution::Resolver,
  searchable_nodes, unpack,
};
use uuid::Uuid;

fn fixture() -> Value {
  serde_json::from_str(include_str!(
    "fixtures/body-functions.json"
  ))
  .unwrap()
}

fn load(body: &Value) -> Document {
  let document: Document =
    serde_json::from_value(body.clone()).unwrap();
  let saved = pack(&document).unwrap();
  let restored = unpack(&saved, 1 << 20).unwrap();
  assert_eq!(serde_json::to_value(&restored).unwrap(), *body);
  restored
}

#[test]
fn definitions_survive_reorder_rename_edit_and_reopen() {
  let mut data = fixture();
  for age in ["24", "25"] {
    let nodes = &mut data["doc-root"]["children"];
    if age == "25" {
      let owner = &mut nodes[0]["children"][1];
      owner["name"] = json!("年齢統計");
      owner["outputs"][0]["name"] = json!("総和");
      nodes[1]["outputs"].as_array_mut().unwrap().reverse();
    }
    nodes[2]["body"]["rows"][1]["cols"][1]["children"][0]["children"]
      [0]["text"] = json!(age);
    let document = load(&data);
    let values =
      serde_json::to_value(document.evaluate_functions())
        .unwrap();
    let sum = age.parse::<u32>().unwrap() + 18 + 30;
    for (key, value) in [
      ("output0000A", sum),
      ("totalCell0A", sum + 1),
      ("output0001A", sum + 2),
    ] {
      assert_eq!(
        values[key],
        json!({"kind":"number","text":value.to_string()}),
        "{key}"
      );
    }
    assert_eq!(values["output0002A"]["kind"], "blocks");
    let list = &values["output0002A"]["children"][0];
    assert_eq!(list["type"], "list");
    let names: Vec<_> = list["children"]
      .as_array()
      .unwrap()
      .iter()
      .map(|item| {
        item["children"][0]["children"][0]["text"]
          .as_str()
          .unwrap()
      })
      .collect();
    assert_eq!(names, ["Beryl", "Mica", "Beryllium"]);
    assert_eq!(serde_json::to_value(document).unwrap(), data);
  }
}

#[test]
fn function_is_one_leaf_and_a_real_node_in_source_search_and_export()
 {
  let data = fixture();
  let doc = load(&data);
  let key =
    Uuid::parse_str("01900123-4567-7000-8000-000000000001")
      .unwrap();
  let range = |offset| Target::Range {
    parent: "summary000A".into(),
    start: Endpoint {
      key: "region0000A".into(),
      offset: 0,
    },
    end: Endpoint {
      key: "region0000A".into(),
      offset,
    },
  };
  assert!(doc.range_basis(key, &range(1)).is_some());
  assert!(doc.range_basis(key, &range(2)).is_none());
  let mut visited = Vec::new();
  doc.visit_formulas(|section, output| {
    assert_eq!(section, "AAAAAAAAAAE");
    visited.push(output);
  });
  assert_eq!(
    visited,
    [
      "output0000A",
      "output0001A",
      "output0002A",
      "totalCell0A"
    ]
  );

  let nodes = searchable_nodes(&doc);
  for (handle, label, syntax) in [
    ("region0000A", "合計年齢", "sum"),
    ("region0001A", "対象者一覧", "list_of"),
  ] {
    assert!(
      nodes.iter().any(|n| n.key == handle && n.text == label)
    );
    let definition =
      external::node(&doc, handle).unwrap().unwrap();
    let source = external::render(
      &json!({}),
      Some(&definition),
      "node",
      "text",
    )
    .unwrap();
    assert!(source.contains(syntax));
    assert!(!source.contains("72"));
    for format in ["markdown", "html"] {
      let output = external::render(
        &json!({}),
        Some(&definition),
        "node",
        format,
      )
      .unwrap();
      assert!(output.replace("\\_", "_").contains(syntax));
    }
  }
  assert!(
    external::node(&doc, "output0000A").unwrap().is_none()
  );
  let mut resolver =
    Resolver::new(key, "統計".into(), doc.into());
  assert!(resolver.needed().is_empty());
  let resolved = resolver.finish().unwrap();
  assert!(resolved.diagnostics.is_empty());
  let markdown = resolved.markdown(&json!({})).unwrap();
  assert!(markdown.contains("合計は72です。"), "{markdown}");
  assert!(
    !markdown.contains("list_of")
      && !markdown.contains("result(")
  );
  let nodes = resolved.searchable_nodes();
  for (handle, term) in [
    ("region0000A", "72"),
    ("region0001A", "74"),
    ("region0001A", "Beryllium"),
    ("totalCell0A", "73"),
  ] {
    assert!(
      nodes.iter().any(|n| n.key == handle
        && n.text == term
        && !n.is_reference),
      "{handle} {term}"
    );
  }
}

#[test]
fn body_function_wire_rejects_invalid_locations_and_durable_keys()
 {
  let original = fixture();
  let inline =
    &original["doc-root"]["children"][0]["children"][1];
  let block = &original["doc-root"]["children"][1];
  let mut detached = inline.clone();
  detached["key"] = json!("function00A");
  detached["outputs"][0]["key"] = json!("detached00A");
  let mut blocks = block["outputs"][1].clone();
  blocks["key"] = json!("detached00A");
  assert!(
    Document::validate_edit_child(Some("paragraph"), inline)
      .is_ok()
  );
  assert!(
    Document::validate_edit_child(Some("list_item"), block)
      .is_ok()
  );
  for parent in ["strong", "table_cell", "link", "ruby"] {
    assert!(
      Document::validate_edit_child(Some(parent), inline)
        .is_err()
    );
  }
  for (pointer, value) in [
    ("/schema_version", json!(13)),
    (
      "/doc-root/children/0/children/1/outputs/0/key",
      json!("Cell000001A"),
    ),
    (
      "/doc-root/children/1/outputs/0/key",
      json!("output0000A"),
    ),
    ("/doc-root/children/1/outputs", json!([])),
    ("/doc-root/children/1/outputs/0/name", Value::Null),
    ("/doc-root/children/1/outputs/0/kind", json!("text")),
    (
      "/doc-root/children/2/body/rows/1/cols/0/children",
      json!([detached]),
    ),
    (
      "/doc-root/children/0/children/1/outputs",
      json!([blocks]),
    ),
  ] {
    let mut data = original.clone();
    *data.pointer_mut(pointer).unwrap() = value;
    assert!(
      serde_json::from_value::<Document>(data).is_err(),
      "{pointer}"
    );
  }
  for field in ["value", "result", "diagnostic"] {
    let mut data = original.clone();
    data["doc-root"]["children"][1]["outputs"][0][field] =
      json!("74");
    assert!(serde_json::from_value::<Document>(data).is_err());
  }
}

const ORIGIN: &str = "01900123-4567-7000-8000-000000000002";
const EXPORT: &str = "01900123-4567-7000-8000-000000000011";

fn published(region: &str, output: &str) -> Value {
  let mut source = fixture();
  source["metadata"] = json!({"exports":[{
    "id":EXPORT,"name":"公開する結果",
    "target":{"kind":"result","region":region,"output":output}
  }]});
  source
}

fn consumer(block: bool) -> Value {
  let mut consumer = fixture();
  consumer["schema_version"] = json!(13);
  let import = json!({"kind":"import","document":ORIGIN,"export_id":EXPORT});
  consumer["doc-root"]["children"] = if block {
    json!([{"type":"block_reference","key":"import0000A","ref":import}])
  } else {
    json!([{"type":"paragraph","key":"summary000A","children":[
      {"type":"inline_reference","key":"import0000A","ref":import}
    ]}])
  };
  consumer
}

fn imported(
  block: bool,
  source: Option<Value>,
) -> sousarc_ssdf::resolution::Resolved {
  let root =
    Uuid::parse_str("01900123-4567-7000-8000-000000000001")
      .unwrap();
  let source_id = Uuid::parse_str(ORIGIN).unwrap();
  let mut resolver = Resolver::new(
    root,
    "利用先".into(),
    load(&consumer(block)).into(),
  );
  assert_eq!(resolver.needed(), [source_id]);
  resolver
    .provide(
      source_id,
      source.map(|data| sousarc_ssdf::resolution::Source {
        title: "人物の統計".into(),
        body: Some(load(&data).into()),
      }),
    )
    .unwrap();
  assert!(resolver.needed().is_empty());
  resolver.finish().unwrap()
}

#[test]
fn explicit_exports_materialize_only_one_typed_result() {
  use sousarc_ssdf::resolution::Issue;
  for (region, output, expected, block) in [
    ("region0000A", "output0000A", "72", false),
    ("region0001A", "output0001A", "74", false),
    ("region0001A", "output0002A", "Beryllium", true),
  ] {
    let mut data = published(region, output);
    if block {
      // A failed sibling must not be included or turn the list into an error.
      data["doc-root"]["children"][1]["outputs"][0]["formula"] =
        json!({"language_version":1,"source":"1 / 0"});
      data["doc-root"]["children"][1]["outputs"]
        .as_array_mut()
        .unwrap()
        .reverse();
    }
    let resolved = imported(block, Some(data.clone()));
    assert!(
      resolved.diagnostics.is_empty(),
      "{:?}",
      resolved.diagnostics
    );
    assert!(resolved.formula_failures.is_empty());
    let display = resolved.markdown(&json!({})).unwrap();
    assert!(display.contains(expected), "{display}");
    for other in
      ["合計は", "72", "74", "Beryllium", "list_of", "result("]
    {
      if other != expected {
        assert!(!display.contains(other), "{display}");
      }
    }
    let mismatch = imported(!block, Some(data));
    assert_eq!(
      mismatch.diagnostics[0].issue,
      Issue::Incompatible
    );
  }
}

#[test]
fn export_identity_is_not_rebound_by_name_or_reader_request() {
  use sousarc_ssdf::resolution::Issue;
  let mut source = published("region0001A", "output0002A");
  let output =
    &mut source["doc-root"]["children"][1]["outputs"][1];
  output["name"] = json!("改名");
  assert!(
    imported(true, Some(source.clone()))
      .diagnostics
      .is_empty()
  );
  source["doc-root"]["children"][1]["outputs"][1]["key"] =
    json!("detached00A");
  assert!(
    serde_json::from_value::<Document>(source.clone())
      .unwrap_err()
      .to_string()
      .contains("invalid SSDF export target")
  );
  source["metadata"]["exports"][0]["target"]["region"] =
    json!("region0000A");
  source["metadata"]["exports"][0]["target"]["output"] =
    json!("output0001A");
  assert!(
    serde_json::from_value::<Document>(source.clone())
      .unwrap_err()
      .to_string()
      .contains("invalid SSDF export target")
  );
  assert_eq!(
    imported(false, Some(fixture())).diagnostics[0].issue,
    Issue::MissingExport
  );
  assert_eq!(
    imported(false, None).diagnostics[0].issue,
    Issue::Unavailable
  );

  let mut legacy = consumer(true);
  legacy["metadata"] = source["metadata"].clone();
  assert!(
    serde_json::from_value::<Document>(legacy)
      .unwrap_err()
      .to_string()
      .contains("require SSDF v14")
  );
  for block in [true, false] {
    let mut request = consumer(block);
    request["schema_version"] = json!(14);
    let parent = &mut request["doc-root"]["children"][0];
    let node = if block {
      parent
    } else {
      &mut parent["children"][0]
    };
    node["ref"] = json!({"kind":"retrieve","document":ORIGIN,
      "target":source["metadata"]["exports"][0]["target"]});
    assert!(
      serde_json::from_value::<Document>(request).is_err()
    );
  }
}

#[test]
fn whole_reading_formats_keep_the_title_and_deduplicate_only_an_equal_h1()
 {
  use sousarc_ssdf::resolution::Purpose;
  let data = fixture();
  let body = std::sync::Arc::new(load(&data));
  let view = Resolver::for_selection(
    Uuid::nil(),
    "人物の統計".into(),
    body,
    Purpose::Full,
    external::Selection::Document,
  )
  .unwrap()
  .unwrap()
  .finish()
  .unwrap();
  for title in ["人物の統計", "集計"] {
    let metadata = json!({"entry":{"title":title,"key":"key-field"},
      "short_summary":"概要","revision":"7","overview_markdown":"説明"});
    let source = |format| {
      external::render(
        &metadata,
        Some(&data),
        "document",
        format,
      )
      .unwrap()
    };
    let resolved =
      |format| view.render(&metadata, format).unwrap();
    assert_eq!(
      view.markdown(&metadata).unwrap(),
      resolved("markdown")
    );
    for md in [source("markdown"), resolved("markdown")] {
      assert!(md.starts_with(&format!("# {title}\n")));
      assert_eq!(md.matches("# 人物の統計\n").count(), 1);
      for excluded in ["概要", "key-field", "Revision", "説明"]
      {
        assert!(!md.contains(excluded), "{md}");
      }
    }
    for format in ["html", "text"] {
      for output in [source(format), resolved(format)] {
        for expected in [
          title,
          "人物の統計",
          "概要",
          "key-field",
          "Revision",
          "説明",
        ] {
          assert!(output.contains(expected), "{output}");
        }
      }
    }
    for format in ["html", "markdown", "text"] {
      assert!(source(format).contains("sum("));
      let output = resolved(format);
      assert!(
        output.contains("合計は72です。")
          && !output.contains("sum("),
        "{output}"
      );
    }
    assert!(view.render(&metadata, "json").is_err());
  }
}

#[test]
fn selected_regions_and_function_cells_keep_their_complete_formula_environment()
 {
  use sousarc_ssdf::resolution::Purpose;
  let data = fixture();
  let body = std::sync::Arc::new(load(&data));
  for (handle, expected) in [
    ("region0000A", "72"),
    ("summary000A", "合計は72です。"),
    ("region0001A", "74\n\nBeryl\n\nMica\n\nBeryllium"),
    ("totalCell0A", "73"),
    ("Cell000029A", "73"),
  ] {
    let mut reader = Resolver::for_selection(
      Uuid::nil(),
      "題名".into(),
      body.clone(),
      Purpose::Full,
      external::Selection::Node(handle),
    )
    .unwrap()
    .unwrap();
    assert!(reader.needed().is_empty());
    let view = reader.finish().unwrap();
    let metadata = json!({"title":"題名","summary":"概要"});
    assert!(view.diagnostics.is_empty());
    assert_eq!(
      view.render(&metadata, "text").unwrap(),
      expected
    );
    let markdown = view.markdown(&metadata).unwrap();
    assert_eq!(
      view.annotated(Default::default()).unwrap().markdown,
      markdown
    );
    for output in
      [markdown, view.render(&metadata, "html").unwrap()]
    {
      for term in expected.split("\n\n") {
        assert!(output.contains(term), "{output}");
      }
      for excluded in [
        "題名",
        "概要",
        "人物の統計",
        "プロフィール",
        "再利用",
        "list_of",
        "sum(",
      ] {
        assert!(!output.contains(excluded), "{output}");
      }
    }
  }
  assert_eq!(json!(&*body), data);
}
