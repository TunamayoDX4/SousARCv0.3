#![cfg(not(target_arch = "wasm32"))]

use serde_json::{Value, json};
use sousarc_ssdf::{
  Document, WriteDocument, decode_named, encode,
  external::{
    heading_index, node, nodes, render, section_by_id,
  },
  from_mock, pack, search_node_fields, unpack,
  visit_body_link_hrefs, visit_internal_links,
};
use uuid::Uuid;

const DOC: &str = "01a1cdde-1b0b-7fde-8102-7cfcf0df912f";
const TARGET: &str = "8ba90420-3c35-4310-afad-b3b9d28407ab";

fn body(children: Value) -> Value {
  json!({"schema_version":9,"doc-root":{
    "type":"section","heading":{"level":1,"title":"Root"},"children":children
  }})
}

fn import(input: &Value) -> anyhow::Result<Document> {
  from_mock(DOC, &serde_json::to_vec(input)?)
}

fn text(text: &str) -> Value {
  json!({"type":"text","text":text})
}

fn paragraph(inlines: Value) -> Value {
  json!({"type":"paragraph","children":inlines})
}

fn ruby(reading: &str, inlines: Value) -> Value {
  json!({"type":"ruby","reading":reading,"children":inlines})
}

fn color(kind: &str, value: &str, inlines: Value) -> Value {
  json!({"type":kind,"color":value,"children":inlines})
}

fn example() -> Value {
  let href = format!("sarcdoc:{TARGET}#AAAAAAAAAAA");
  let linked = json!({"type":"link","href":href,"children":[text("月影")]});
  let background =
    color("background_color", "#fff0aa", json!([linked]));
  let foreground =
    color("text_color", "#3366cc", json!([background]));
  body(json!([
    {"type":"collapse","title":"場面 <1>","default_close":true,"children":[
      {"type":"box","title":"文書 & 補足","kind":"important","children":[
        {"type":"section","heading":{"level":2,"title":"月夜"},"children":[
          paragraph(json!([ruby("つきかげ", json!([foreground]))])),
          {"type":"table","header":{"metadata":{"display_name":"表題"},"settings":{}},"body":{"rows":[
            {"type":"table_row","cols":[
              {"type":"table_cell","children":[paragraph(json!([ruby("そら", json!([text("空")]))]))]}
            ]}
          ]}}
        ]}
      ]}
    ]}
  ]))
}

#[test]
fn v9_keys_survive_storage_and_drive_links_headings_and_search()
{
  let source = import(&example()).unwrap();
  let bytes = encode(&source).unwrap();
  let doc = unpack(&pack(&source).unwrap(), 4096).unwrap();
  assert_eq!(doc, source);
  assert_eq!(decode_named::<Document>(&bytes).unwrap(), doc);
  let keyed = serde_json::to_value(&doc).unwrap();
  assert_eq!(keyed["schema_version"], 9);
  let root = &keyed["doc-root"];
  let collapse = &root["children"][0];
  let boxed = &collapse["children"][0];
  let nested = &boxed["children"][0];
  let paragraph = &nested["children"][0];
  let ruby = &paragraph["children"][0];
  let foreground = &ruby["children"][0];
  let background = &foreground["children"][0];
  let link = &background["children"][0];
  for (value, parent, kind) in [
    (collapse, &root["anchor"], "collapse"),
    (boxed, &collapse["key"], "box"),
    (ruby, &paragraph["key"], "ruby"),
    (foreground, &ruby["key"], "text_color"),
    (background, &foreground["key"], "background_color"),
  ] {
    let key = value["key"].as_str().unwrap();
    assert_eq!(&node(&doc, key).unwrap().unwrap(), value);
    assert!(nodes(&doc, None).unwrap().contains(&json!({
      "node_handle":key,"parent":parent,"type":kind
    })));
  }

  let doc_id = Uuid::parse_str(DOC).unwrap();
  let headings = heading_index(doc_id, &doc).unwrap();
  assert_eq!(
    headings[1].parent_id,
    Some(headings[0].heading_id)
  );
  assert_eq!(headings[1].depth, 2);
  assert_eq!(
    section_by_id(doc_id, &doc, headings[1].heading_id)
      .unwrap()
      .as_ref(),
    Some(nested)
  );

  let mut search = Vec::new();
  search_node_fields(&doc, |field, anchor, key, text| {
    search.push(json!([field, anchor, key, text]));
  });
  assert!(search.contains(&json!([
    "body",
    root["anchor"],
    collapse["key"],
    "場面 <1>"
  ])));
  assert!(search.contains(&json!([
    "body",
    root["anchor"],
    boxed["key"],
    "文書 & 補足"
  ])));
  assert!(search.contains(&json!([
    "body",
    nested["anchor"],
    paragraph["key"],
    "月影"
  ])));
  assert!(search.contains(&json!([
    "body",
    nested["anchor"],
    paragraph["key"],
    "つきかげ"
  ])));
  let table = &nested["children"][1];
  let table_key = &table["header"]["metadata"]["key"];
  let cell_key = &table["body"]["rows"][0]["cols"][0]["key"];
  assert!(
    search.contains(&json!([
      "table", table_key, table_key, "表題"
    ]))
  );
  for text in ["空", "そら"] {
    assert!(search.contains(&json!([
      "body",
      nested["anchor"],
      cell_key,
      text
    ])));
  }
  assert_eq!(
    doc.collection_snippet("Root").as_deref(),
    Some("場面 <1>\n文書 & 補足\n月夜\n月影\n表題…")
  );

  let target = Uuid::parse_str(TARGET).unwrap();
  let mut targets = Vec::new();
  visit_internal_links(&doc, |target| targets.push(target));
  assert_eq!(targets, [target]);
  let mut copy = doc;
  copy.remap_links(&[(target, doc_id)].into()).unwrap();
  let mut hrefs = Vec::new();
  visit_body_link_hrefs(&copy, |href, key| {
    hrefs.push(json!([href, key]));
  });
  assert_eq!(
    hrefs,
    [json!([
      format!("sarcdoc:{DOC}#AAAAAAAAAAA"),
      link["key"]
    ])]
  );

  let empty = Document::empty_with_title("Root").unwrap();
  assert_eq!(
    serde_json::to_value(empty).unwrap()["schema_version"],
    9
  );
}

#[test]
fn each_formatted_type_requires_v9_and_a_unique_key() {
  let single = || json!([text("base")]);
  for (block, pointer) in [
    (
      json!({"type":"collapse","default_close":false,"children":[]}),
      "/doc-root/children/0",
    ),
    (
      json!({"type":"box","kind":"plain","children":[]}),
      "/doc-root/children/0",
    ),
    (
      paragraph(json!([ruby("reading", single())])),
      "/doc-root/children/0/children/0",
    ),
    (
      paragraph(json!([color(
        "text_color",
        "#000000",
        single()
      )])),
      "/doc-root/children/0/children/0",
    ),
    (
      paragraph(json!([color(
        "background_color",
        "#ffffff",
        single()
      )])),
      "/doc-root/children/0/children/0",
    ),
  ] {
    let mut input = body(json!([block]));
    let mut keyed =
      serde_json::to_value(import(&input).unwrap()).unwrap();
    for version in 1..=8 {
      input["schema_version"] = json!(version);
      keyed["schema_version"] = json!(version);
      assert!(import(&input).is_err(), "{input}");
      assert!(
        serde_json::from_value::<WriteDocument>(keyed.clone())
          .is_err(),
        "{keyed}"
      );
    }

    keyed["schema_version"] = json!(9);
    let root_key = keyed["doc-root"]["anchor"].clone();
    assert_eq!(
      keyed.pointer(pointer).unwrap()["key"]
        .as_str()
        .unwrap()
        .len(),
      11
    );
    let target = keyed.pointer_mut(pointer).unwrap();
    target.as_object_mut().unwrap().remove("key");
    assert!(
      serde_json::from_value::<Document>(keyed.clone())
        .is_err()
    );
    keyed.pointer_mut(pointer).unwrap()["key"] = root_key;
    assert!(serde_json::from_value::<Document>(keyed).is_err());
  }
}

#[test]
fn v9_enforces_attributes_child_types_and_nesting() {
  let collapse = json!({"type":"collapse","default_close":true,"children":[]});
  let boxed =
    json!({"type":"box","kind":"plain","children":[]});
  let base = json!([text("base")]);
  let annotated = ruby("reading", base.clone());
  let foreground = color("text_color", "#abcdef", base.clone());
  let background =
    color("background_color", "#012345", base.clone());
  for (mut node, field, invalid) in [
    (collapse.clone(), "default_close", json!("true")),
    (collapse.clone(), "title", Value::Null),
    (collapse.clone(), "children", base.clone()),
    (boxed.clone(), "kind", json!("alert")),
    (boxed.clone(), "kind", json!(0)),
    (boxed.clone(), "title", json!("plain\rtext")),
    (boxed, "children", base.clone()),
  ] {
    node[field] = invalid;
    assert!(import(&body(json!([node]))).is_err(), "{node}");
  }
  for field in ["default_close", "children"] {
    let mut node = collapse.clone();
    node.as_object_mut().unwrap().remove(field);
    assert!(import(&body(json!([node]))).is_err(), "{node}");
  }

  for value in [
    "",
    " \u{3000}",
    "x\ny",
    "x\ty",
    "x\u{7f}y",
    "x\u{2028}y",
    "x\u{2029}y",
  ] {
    let mut frame = collapse.clone();
    frame["title"] = json!(value);
    assert!(import(&body(json!([frame]))).is_err(), "{frame}");
    let node = ruby(value, base.clone());
    assert!(
      import(&body(json!([paragraph(json!([node]))]))).is_err(),
      "{node}"
    );
  }

  for node in [
    ruby("reading", json!([])),
    ruby(
      "reading",
      json!([{"type":"strong","children":[text("")]}]),
    ),
    ruby("reading", json!([{"type":"code","text":"a\nb"}])),
    ruby(
      "reading",
      json!([{"type":"strong","children":[text("a\u{2029}b")]}]),
    ),
    ruby("reading", json!([collapse])),
    ruby(
      "reading",
      json!([{"type":"strong","children":[annotated]}]),
    ),
    color(
      "text_color",
      "#ffffff",
      json!([background, foreground]),
    ),
    color(
      "background_color",
      "#123456",
      json!([color(
        "text_color",
        "#000000",
        json!([background])
      )]),
    ),
  ] {
    assert!(
      import(&body(json!([paragraph(json!([node]))]))).is_err(),
      "{node}"
    );
  }
  for bad in [
    "#abc",
    "#ABCDEF",
    "#12345678",
    "123456",
    " #123456",
    "#12345g",
  ] {
    for kind in ["text_color", "background_color"] {
      let node = color(kind, bad, base.clone());
      assert!(
        import(&body(json!([paragraph(json!([node]))])))
          .is_err(),
        "{node}"
      );
    }
  }
  let mut bad_table = example();
  bad_table["doc-root"]["children"][0]["children"][0]["children"]
    [0]["children"][1]["body"]["rows"][0]["cols"][0]["rowspan"] =
    json!(2);
  assert!(import(&bad_table).is_err());
}

#[test]
fn v9_exports_frames_ruby_and_colors_as_document_and_subtrees()
{
  let mut input = example();
  input["doc-root"]["children"].as_array_mut().unwrap().extend([
    json!({"type":"quote","children":[
      {"type":"collapse","default_close":false,"children":[
        {"type":"code_block","language":"","text":"one\n\ntwo"}
      ]}
    ]}),
    paragraph(json!([ruby("<rt> & *", json!([text("親")]))])),
  ]);
  let doc = import(&input).unwrap();
  let body = serde_json::to_value(&doc).unwrap();
  let export = |part, value: &Value, format| {
    render(&Value::Null, Some(value), part, format).unwrap()
  };
  let markdown = export("document", &body, "markdown");
  let mut options = comrak::Options::default();
  options.render.r#unsafe = true;
  for html in [
    export("document", &body, "html"),
    comrak::markdown_to_html(&markdown, &options),
  ] {
    for fragment in [
      "<details>",
      "<summary>場面 &lt;1&gt;</summary>",
      "data-kind=\"important\">",
      "<header>文書 &amp; 補足</header>",
      "<ruby><span style=\"color: #3366cc\"><span style=\"background-color: #fff0aa\">",
      "月影</a></span></span><rt>つきかげ</rt></ruby>",
      "<ruby>空<rt>そら</rt></ruby>",
      "<details open>",
      "<summary>詳細</summary>",
      "<ruby>親<rt>&lt;rt&gt; &amp; *</rt></ruby>",
    ] {
      assert!(html.contains(fragment), "{fragment}\n{html}");
    }
  }
  let plaintext = export("document", &body, "text");
  assert!(
    plaintext
      .contains("月影（つきかげ）\n\n表題\n\n空（そら）")
  );
  let collapse = &body["doc-root"]["children"][0];
  let boxed = &collapse["children"][0];
  let ruby =
    &boxed["children"][0]["children"][0]["children"][0];
  let foreground = &ruby["children"][0];
  let background = &foreground["children"][0];
  for (value, tag) in [
    (collapse, "<details>"),
    (boxed, "<aside"),
    (ruby, "<ruby>"),
    (foreground, "color: #3366cc"),
    (background, "background-color: #fff0aa"),
  ] {
    assert!(export("node", value, "html").contains(tag));
    assert!(export("node", value, "markdown").contains(tag));
  }
  assert_eq!(export("node", ruby, "text"), "月影（つきかげ）");
}
