//! Resolve a paragraph and a table input from one export, and a list from another.
use serde_json::{Value, json};
use sousarc_ssdf::{
  Document,
  external::AnnotatedOptions,
  resolution::{Issue, Purpose, Resolved, Resolver, Source},
};
use uuid::Uuid;

fn id(n: u8) -> Uuid {
  Uuid::parse_str(&format!("01900123-4567-7000-8000-{n:012}"))
    .unwrap()
}

fn manuscript() -> Value {
  let mut body: Value = serde_json::from_str(include_str!(
    "fixtures/body-functions.json"
  ))
  .unwrap();
  body["metadata"] = json!({"exports":[
    {"id":id(3), "name":"合計", "target":{
      "kind":"result", "region":"region0000A", "output":"output0000A"}},
    {"id":id(4), "name":"一覧", "target":{
      "kind":"result", "region":"region0001A", "output":"output0002A"}}
  ]});
  body
}

fn reader() -> Resolver {
  let mut body: Value = serde_json::from_str(include_str!(
    "fixtures/linked-inputs.json"
  ))
  .unwrap();
  body["schema_version"] = json!(14);
  // Reuse region/output keys from the source in a different document.
  body["doc-root"]["children"].as_array_mut().unwrap().extend([
    json!({"type":"block_function","key":"region0001A","outputs":[{
      "key":"output0001A","kind":"number","formula":{"language_version":1,
      "source":r#"cell_ref(table("scores0000A"), 0, 1).number() + 1"#}
    }]}),
    json!({"type":"block_reference","key":"names00000A","ref":{
      "kind":"import","document":id(2),"export_id":id(4)
    }}),
  ]);
  Resolver::for_output(
    id(1),
    "利用側".into(),
    serde_json::from_value::<Document>(body).unwrap().into(),
    Purpose::Search,
  )
}

fn supply(reader: &mut Resolver, n: u8, data: Value) {
  assert_eq!(reader.needed(), [id(n)]);
  reader
    .provide(
      id(n),
      Some(Source {
        title: format!("文書{n}"),
        body: Some(
          serde_json::from_value::<Document>(data)
            .unwrap()
            .into(),
        ),
      }),
    )
    .unwrap();
}

fn names(view: &Resolved) -> Vec<String> {
  view
    .searchable_nodes()
    .into_iter()
    .filter(|n| n.is_reference && n.key == "names00000A")
    .map(|n| n.text)
    .collect()
}

#[test]
fn source_edits_and_failures_reach_only_dependent_outputs() {
  for age in [24, 25] {
    let mut source = manuscript();
    source["doc-root"]["children"][2]["body"]["rows"][1]["cols"]
      [1]["children"][0]["children"][0]["text"] =
      json!(age.to_string());
    let mut resolver = reader();
    supply(&mut resolver, 2, source);
    let view = resolver.finish().unwrap();
    assert!(view.diagnostics.is_empty());
    assert_eq!(names(&view), ["Beryl", "Mica", "Beryllium"]);
    let hits = view.searchable_nodes();
    for (key, number, imported) in [
      ("inline0000A", age + 48, true),
      ("lookup0000A", age + 48, true),
      ("result0000A", age + 49, false),
      ("region0001A", age + 50, false),
    ] {
      assert!(
        hits.iter().any(|n| n.key == key
          && n.anchor == "reader0000A"
          && n.is_reference == imported
          && n.text == number.to_string()),
        "{key}"
      );
    }
  }

  for issue in [Issue::Cycle, Issue::Incompatible] {
    let mut source = manuscript();
    if issue == Issue::Cycle {
      source["doc-root"]["children"][2]["body"]["rows"][1]["cols"]
        [1]["children"] = json!([{"type":"inline_reference","key":"return0000A","ref":{
        "kind":"retrieve","document":id(1),
        "target":{"kind":"cell","table":"scores0000A","key":"result0000A"}
      }}]);
    } else {
      source["metadata"]["exports"][0]["target"] =
        source["metadata"]["exports"][1]["target"].clone();
    }
    let mut resolver = reader();
    supply(&mut resolver, 2, source);
    let view = resolver.finish().unwrap();
    assert_eq!(names(&view), ["Beryl", "Mica", "Beryllium"]);
    for key in [
      "inline0000A",
      "lookup0000A",
      "result0000A",
      "output0001A",
    ] {
      assert!(
        view
          .diagnostics
          .iter()
          .any(|d| d.node_handle == key && d.issue == issue),
        "{key} {:?}",
        view.diagnostics
      );
    }
    assert!(view.searchable_nodes().iter().all(|n| !matches!(
      n.key.as_str(),
      "inline0000A"
        | "lookup0000A"
        | "result0000A"
        | "region0001A"
    )));
  }
}

#[test]
fn imported_list_tracks_image_origin_through_a_remote_formula_cell()
 {
  let mut source = manuscript();
  source["doc-root"]["children"][2]["body"]["rows"][1]["cols"]
    [0]["children"] = json!([{"type":"inline_reference","key":"return0000A","ref":{
    "kind":"retrieve","document":id(5),
    "target":{"kind":"cell","table":"other00000A","key":"copied0000A"}
  }}]);
  let mut resolver = reader();
  supply(&mut resolver, 2, source);
  supply(
    &mut resolver,
    5,
    serde_json::from_str(include_str!(
      "fixtures/functions.json"
    ))
    .unwrap(),
  );
  let view = resolver.finish().unwrap();
  assert!(view.diagnostics.is_empty());
  let annotated =
    view.annotated(AnnotatedOptions::default()).unwrap();
  assert_eq!(annotated.images.len(), 1);
  assert_eq!(
    view.image_origin(&annotated.images[0].node_handle),
    Some((id(5), "placeIcon0A".into()))
  );
  assert_eq!(
    names(&view),
    ["北港", "帆船", "白", "Mica", "Beryllium"]
  );
}
