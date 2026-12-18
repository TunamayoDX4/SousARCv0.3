#![cfg(not(target_arch = "wasm32"))]

use serde_json::{Value, json};
use sousarc_ssdf::{
  Document, decode_named, encode,
  external::{node, nodes, render},
  from_mock, pack, search_node_fields, unpack,
};
use uuid::Uuid;

const DOC: &str = "01a1cdde-1b0b-7fde-8102-7cfcf0df912f";
const IMAGE: &str = "019b2a41-72c4-7000-8000-123456789abc";
const OTHER_IMAGE: &str =
  "019b2a41-72c4-7000-8000-123456789abd";
const ALT: &str = "月影 <figure>";
const DESCRIPTION: &str = "冬毛 & [記録](other)\n生息地";

fn image() -> Value {
  json!({
    "type":"image","image_key": IMAGE,"viewer_enabled": true,
    "alt":ALT,"element_description":DESCRIPTION
  })
}

fn body(children: Value) -> Value {
  json!({"schema_version":9,"doc-root":{
    "type":"section","heading":{"level":1,"title":"Root"},"children":children
  }})
}

fn import(input: &Value) -> anyhow::Result<Document> {
  from_mock(DOC, &serde_json::to_vec(input)?)
}

#[test]
fn collects_unique_assets_and_preserves_v9_through_storage_and_replacement()
 {
  let mut other = image();
  other["image_key"] = json!(OTHER_IMAGE);
  other["viewer_enabled"] = json!(false);
  other["alt"] = json!("");
  other["element_description"] = json!("");
  other["thumbnail"] = json!({"height":"0.001em"});
  let document = import(&body(json!([
    image(),
    {"type":"section","heading":{"level":2,"title":"Nested"},"children":[
      {"type":"quote","children":[
        {"type":"list","ordered":false,"children":[
          {"type":"list_item","children":[
            {"type":"collapse","default_close":true,"children":[
              {"type":"box","kind":"plain","children":[image(), other]}
            ]}
          ]}
        ]}
      ]}
    ]}
  ])))
  .unwrap();
  let expected = [IMAGE, OTHER_IMAGE]
    .map(|key| Uuid::parse_str(key).unwrap())
    .into_iter()
    .collect();
  assert_eq!(document.image_keys(), expected);
  let restored =
    unpack(&pack(&document).unwrap(), 16_384).unwrap();
  assert_eq!(restored, document);
  let wire = encode(&restored).unwrap();
  assert_eq!(
    decode_named::<Document>(&wire).unwrap(),
    document
  );
  let json = serde_json::to_value(&document).unwrap();
  assert_eq!(json["schema_version"], 9);
  assert_eq!(
    json["doc-root"]["children"][0]["image_key"],
    IMAGE
  );
  assert!(
    json["doc-root"]["children"][0]
      .get("thumbnail")
      .is_none()
  );

  let mut previous = document.clone();
  previous.set_explicit_links(Vec::new()).unwrap();
  assert_eq!(
    serde_json::to_value(&previous).unwrap()["schema_version"],
    9
  );
  let empty =
    Document::empty_with_title("Replacement").unwrap();
  assert_eq!(
    serde_json::to_value(&empty).unwrap()["schema_version"],
    9
  );
  assert!(empty.image_keys().is_empty());
}

#[test]
fn validates_leaf_shape_versions_and_field_limits() {
  let current = body(json!([image()]));
  for version in 1..=8 {
    let mut old = current.clone();
    old["schema_version"] = json!(version);
    assert!(import(&old).is_err());
  }
  let keyed =
    serde_json::to_value(import(&current).unwrap()).unwrap();
  for duplicate in [false, true] {
    let mut value = keyed.clone();
    let anchor = value["doc-root"]["anchor"].clone();
    let image = &mut value["doc-root"]["children"][0];
    if duplicate {
      image["key"] = anchor;
    } else {
      image.as_object_mut().unwrap().remove("key");
    }
    assert!(serde_json::from_value::<Document>(value).is_err());
  }

  for field in [
    "image_key",
    "viewer_enabled",
    "alt",
    "element_description",
  ] {
    let mut value = image();
    value.as_object_mut().unwrap().remove(field);
    assert!(import(&body(json!([value]))).is_err(), "{field}");
  }
  for (field, value) in [
    ("children", json!([])),
    ("viewer_enabled", json!("true")),
    (
      "image_key",
      json!("019b2a41-72c4-4000-8000-123456789abc"),
    ),
    (
      "image_key",
      json!("019b2a41-72c4-7000-c000-123456789abc"),
    ),
    ("image_key", json!(IMAGE.to_ascii_uppercase())),
    ("image_key", json!(IMAGE.replace('-', ""))),
    ("alt", Value::Null),
    ("alt", json!("two\nlines")),
    ("alt", json!("two\u{2028}lines")),
    ("alt", json!("森".repeat(31))),
    ("element_description", json!(0)),
    ("element_description", json!("森".repeat(101))),
    ("thumbnail", Value::Null),
    ("thumbnail", json!({})),
    ("thumbnail", json!({"width":null,"height":"1em"})),
    ("thumbnail", json!({"width":"1px","depth":"2px"})),
    ("thumbnail", json!(["1px", "2px"])),
  ] {
    let mut image = image();
    image[field] = value;
    assert!(import(&body(json!([image]))).is_err(), "{image}");
  }
  for width in [
    "0em", "00.000px", ".5px", "1.px", "100000px", "0.0001em",
    "+1px", "-1px", "1e1px", " 1px", "1PX", "1rem", "1px\n",
  ] {
    let mut image = image();
    image["thumbnail"] = json!({"width":width});
    assert!(
      import(&body(json!([image]))).is_err(),
      "{width:?}"
    );
  }
  let mut edge = image();
  edge["alt"] = json!("森".repeat(30));
  edge["element_description"] =
    json!(format!("{}\n{}", "森".repeat(50), "湖".repeat(50)));
  edge["thumbnail"] =
    json!({"width":"99999.999px","height":"00001em"});
  assert!(import(&body(json!([edge]))).is_ok());

  for parent in [
    "section",
    "quote",
    "list_item",
    "collapse",
    "box",
    "table_cell",
  ] {
    assert!(
      Document::validate_edit_child(Some(parent), &image())
        .is_ok(),
      "{parent}"
    );
  }
  for parent in
    ["paragraph", "table", "table_row", "list", "image"]
  {
    assert!(
      Document::validate_edit_child(Some(parent), &image())
        .is_err(),
      "{parent}"
    );
  }
  assert!(
    import(&body(
      json!([{"type":"paragraph","children":[image()]}])
    ))
    .is_err()
  );
  assert!(
    import(&json!({"schema_version":9,"doc-root":image()}))
      .is_err()
  );
}

#[test]
fn indexes_image_text_and_exports_keyed_subtrees_without_asset_urls()
 {
  let document = import(&body(json!([image()]))).unwrap();
  let body = serde_json::to_value(&document).unwrap();
  let tree = nodes(&document, None).unwrap();
  let root = tree[0]["node_handle"].as_str().unwrap();
  let key = tree[1]["node_handle"].as_str().unwrap();
  assert_eq!(
    tree[1],
    json!({"node_handle":key,"parent":root,"type":"image"})
  );
  let subtree = node(&document, key).unwrap().unwrap();
  assert_eq!(subtree, body["doc-root"]["children"][0]);
  assert!(node(&document, IMAGE).unwrap().is_none());

  let mut found = Vec::new();
  search_node_fields(
    &document,
    |field, section, source, text| {
      if field == "body" {
        assert_eq!(section, root);
        assert_eq!(source, key);
        found.push(text);
      }
    },
  );
  assert_eq!(found, [ALT, DESCRIPTION]);
  assert_eq!(
    document.collection_snippet("Root").unwrap(),
    format!("{ALT}\n{DESCRIPTION}")
  );

  let export = |part, value: &Value, format| {
    render(&Value::Null, Some(value), part, format).unwrap()
  };
  assert_eq!(
    export("node", &subtree, "text"),
    format!("{ALT}\n\n{DESCRIPTION}")
  );
  assert!(
    export("document", &body, "text")
      .ends_with(&format!("{ALT}\n\n{DESCRIPTION}"))
  );
  let mut options = comrak::Options::default();
  options.render.r#unsafe = true;
  for (part, value) in [("document", &body), ("node", &subtree)]
  {
    let markdown = export(part, value, "markdown");
    for html in [
      export(part, value, "html"),
      comrak::markdown_to_html(&markdown, &options),
    ] {
      assert!(html.contains("月影 &lt;figure&gt;"), "{html}");
      assert!(
        html.contains("冬毛 &amp; [記録](other)"),
        "{html}"
      );
      assert!(html.contains("生息地"), "{html}");
      for hidden in [IMAGE, "/api/v1/images", "<img", "href="] {
        assert!(!html.contains(hidden), "{html}");
      }
    }
    assert!(!markdown.contains(IMAGE), "{markdown}");
  }
  assert!(
    export("node", &subtree, "html").contains("<figcaption>")
  );
}

#[test]
fn table_cell_images_are_keyed_and_walked_once() {
  let doc = import(&body(json!([
    {"type":"table","header":{"metadata":{},"settings":{}},"body":{"rows":[
      {"type":"table_row","cols":[
        {"type":"table_cell","rowspan":2,"colspan":2,"children":[image()]},
        {"type":"dummy","count":1}
      ]},
      {"type":"table_row","cols":[{"type":"dummy","count":2}]}
    ]}}
  ]))).unwrap();
  assert_eq!(
    doc.image_keys().into_iter().collect::<Vec<_>>(),
    [Uuid::parse_str(IMAGE).unwrap()]
  );
  let wire = serde_json::to_value(&doc).unwrap();
  let table = &wire["doc-root"]["children"][0];
  let cell = &table["body"]["rows"][0]["cols"][0];
  let image = &cell["children"][0];
  let image_key = image["key"].as_str().unwrap();
  assert_eq!(
    node(&doc, image_key).unwrap().as_ref(),
    Some(image)
  );
  let mut found = Vec::new();
  search_node_fields(&doc, |field, section, _, text| {
    if field == "body" {
      assert_eq!(
        section,
        wire["doc-root"]["anchor"].as_str().unwrap()
      );
      found.push(text);
    }
  });
  assert_eq!(found, [ALT, DESCRIPTION]);
  let html =
    render(&Value::Null, Some(table), "node", "html").unwrap();
  assert_eq!(html.matches("月影 &lt;figure&gt;").count(), 1);
  assert_eq!(html.matches("<td").count(), 1);
}
