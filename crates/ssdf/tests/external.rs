#![cfg(not(target_arch = "wasm32"))]

use serde_json::{Value, json};
use sousarc_ssdf::{
  Document,
  external::{node, nodes, render},
  from_mock,
};

const DOC: &str = "01a1cdde-1b0b-7fde-8102-7cfcf0df912f";

fn document(children: Value) -> Document {
  let input = json!({"schema_version":9,"doc-root":section(1, "Root", children)});
  from_mock(DOC, &serde_json::to_vec(&input).unwrap()).unwrap()
}

fn section(level: u8, title: &str, children: Value) -> Value {
  json!({"type":"section","heading":{"level":level,"title":title},"children":children})
}

fn text(value: &str) -> Value {
  json!({"type":"text","text":value})
}

fn paragraph(value: &str) -> Value {
  json!({"type":"paragraph","children":[text(value)]})
}

fn key(node: &Value) -> &str {
  node
    .get("anchor")
    .or_else(|| node.get("key"))
    .or_else(|| node.pointer("/header/metadata/key"))
    .unwrap()
    .as_str()
    .unwrap()
}

fn subtree(
  document: &Document,
  body: &Value,
  path: &str,
) -> Value {
  node(document, key(body.pointer(path).unwrap()))
    .unwrap()
    .unwrap()
}

fn markdown_html(source: &str) -> String {
  let mut options = comrak::Options::default();
  options.extension.autolink = true;
  options.extension.table = true;
  options.extension.strikethrough = true;
  // A Markdown consumer may enable raw HTML to see exported complex tables.
  options.render.r#unsafe = true;
  comrak::markdown_to_html(source, &options)
}

#[test]
fn rules_export_as_standalone_blocks_and_keep_literal_dashes() {
  let rule = json!({"type":"horizontal_rule"});
  let doc = document(json!([
    paragraph("before"), rule, paragraph("after"),
    {"type":"code_block","language":"text","text":"-----\n"},
    {"type":"quote","children":[rule]},
    {"type":"list","ordered":false,"children":[
      {"type":"list_item","children":[rule, paragraph("item")]}
    ]}
  ]));
  let body = serde_json::to_value(&doc).unwrap();
  let root = &body["doc-root"];
  let leaf = subtree(&doc, &body, "/doc-root/children/1");
  assert_eq!(leaf, root["children"][1]);
  assert_eq!(
    nodes(&doc, None).unwrap()[3],
    json!({
      "type":"horizontal_rule","node_handle":leaf["key"],"parent":root["anchor"]
    })
  );
  let export = |part, body: &Value, format| {
    render(&Value::Null, Some(body), part, format).unwrap()
  };
  assert_eq!(export("node", &leaf, "markdown"), "---\n");
  assert_eq!(export("node", &leaf, "text"), "---");
  assert!(export("node", &leaf, "html").contains("<hr>"));
  let markdown = export("document", &body, "markdown");
  assert!(
    markdown.contains("before\n\n---\n\nafter"),
    "{markdown}"
  );
  assert!(markdown.contains("\n-----\n"), "{markdown}");
  assert!(markdown.contains("> ---"), "{markdown}");
  for html in [
    export("document", &body, "html"),
    markdown_html(&markdown),
  ] {
    assert_eq!(
      html.matches("<hr").count(),
      3,
      "{markdown}\n{html}"
    );
    assert!(
      html.contains("<li>\n<hr") || html.contains("<li><hr"),
      "{markdown}\n{html}"
    );
  }
  assert_eq!(
    export("document", &body, "text"),
    "Root\n\nbefore\n\n---\n\nafter\n\n-----\n\n\n---\n\n---\n\nitem"
  );
}

#[test]
fn nested_siblings_keep_their_parent_in_list_exports() {
  for ordered in [false, true] {
    let item = |label| json!({"type":"list_item","children":[paragraph(label)]});
    let mut parent = item("C");
    parent["children"].as_array_mut().unwrap().push(json!({
      "type":"list", "ordered":ordered,
      "children":[item("D"), item("F")]
    }));
    let doc =
      document(json!([{"type":"list", "ordered":ordered,
        "children":[item("A"), item("B"), parent]}]));
    let body = serde_json::to_value(&doc).unwrap();
    let export = |format| {
      render(&Value::Null, Some(&body), "document", format)
        .unwrap()
    };
    let tag = if ordered { "ol" } else { "ul" };
    for html in
      [export("html"), markdown_html(&export("markdown"))]
    {
      let compact = html
        .replace(['\n', '\r'], "")
        .replace("<p>", "")
        .replace("</p>", "");
      let expected = format!(
        "<{tag}><li>A</li><li>B</li><li>C<{tag}><li>D</li><li>F</li></{tag}></li></{tag}>"
      );
      assert!(compact.contains(&expected), "{html}");
    }
  }
}

#[test]
fn inline_breaks_survive_html_and_markdown_exports() {
  let inlines = json!([
    text("\n左\n\n右\n"),
    {"type":"strong","children":[text("太\n字")]},
    {"type":"emphasis","children":[text("\n端\n")]}, text("続"),
    {"type":"code","text":"\n*<&>*\n\nuser@example.com\n"},
    {"type":"link","href":"https://example.com/","children":[text("参\n照")]}
  ]);
  let body = serde_json::to_value(document(json!([
    {"type":"paragraph","children":inlines},
    {"type":"table","header":{"metadata":{},"settings":{}},"body":{"rows":[
      {"type":"table_row","cols":[{"type":"table_cell","children":inlines}]}
    ]}},
    {"type":"code_block","language":"rust","text":"<literal>\n\nnext\n"}
  ]))).unwrap();
  let markdown =
    render(&Value::Null, Some(&body), "document", "markdown")
      .unwrap();
  for html in [
    render(&Value::Null, Some(&body), "document", "html")
      .unwrap(),
    markdown_html(&markdown),
  ] {
    for expected in [
      "<br>左<br><br>右<br><strong>太<br>字</strong>",
      "<code><br>*&lt;&amp;&gt;*<br><br>user@example.com<br></code>",
      "href=\"https://example.com/\">参<br>照</a>",
    ] {
      assert_eq!(html.matches(expected).count(), 2, "{html}");
    }
    assert_eq!(
      html.matches("><br>端<br></em>続").count(),
      2,
      "{html}"
    );
    assert!(html.contains("&lt;literal&gt;\n\nnext\n</code>"));
  }
}

#[test]
fn listing_is_preorder_and_an_exact_heading_includes_every_matching_subtree_once()
 {
  let body = document(json!([
    paragraph("outside"),
    section(
      2,
      "Match",
      json!([
        paragraph("first"),
        section(3, "Match", json!([paragraph("nested match")])),
        section(
          3,
          "Other",
          json!([paragraph("also a descendant")])
        )
      ])
    ),
    section(
      2,
      "Other",
      json!([section(
        3,
        "Match",
        json!([paragraph("second branch")])
      )])
    ),
    section(2, "match", json!([paragraph("case-sensitive")]))
  ]));
  let source = serde_json::to_value(&body).unwrap();
  let root = &source["doc-root"];
  let all = nodes(&body, None).unwrap();
  let types = all
    .iter()
    .map(|v| v["type"].as_str().unwrap())
    .collect::<Vec<_>>();
  assert_eq!(
    types,
    [
      "section",
      "paragraph",
      "text",
      "section",
      "paragraph",
      "text",
      "section",
      "paragraph",
      "text",
      "section",
      "paragraph",
      "text",
      "section",
      "section",
      "paragraph",
      "text",
      "section",
      "paragraph",
      "text"
    ]
  );
  assert_eq!(
    all[0],
    json!({"node_handle":key(root),"parent":null,"type":"section","heading":"Root"})
  );
  assert_eq!(all[1]["parent"], key(root));
  assert_eq!(all[2]["parent"], key(&root["children"][0]));
  assert!(all[2].get("heading").is_none());
  let expected = all[3..12]
    .iter()
    .chain(&all[13..16])
    .cloned()
    .collect::<Vec<_>>();
  assert_eq!(nodes(&body, Some("Match")).unwrap(), expected);
  assert_eq!(nodes(&body, Some("Root")).unwrap(), all);
  assert_eq!(nodes(&body, Some("match")).unwrap(), all[16..]);
  assert!(nodes(&body, Some("Match ")).unwrap().is_empty());
  let select = |occurrence| {
    sousarc_ssdf::external::section(
      &body,
      "Match",
      std::num::NonZeroUsize::new(occurrence).unwrap(),
    )
    .unwrap()
  };
  assert_eq!(select(1).as_ref(), Some(&root["children"][1]));
  assert_eq!(
    select(2).as_ref(),
    Some(&root["children"][1]["children"][1])
  );
  assert_eq!(
    select(3).as_ref(),
    Some(&root["children"][2]["children"][0])
  );
  assert!(select(4).is_none());
  assert!(node(&body, "AAAAAAAAAAA").unwrap().is_none());
  assert!(node(&body, "malformed").unwrap().is_none());
  assert_eq!(subtree(&body, &source, "/doc-root"), *root);
}

fn complex_document() -> Document {
  document(json!([
    {"type":"quote","children":[
      {"type":"list","ordered":true,"children":[
        {"type":"list_item","children":[
          {"type":"paragraph","children":[
            text("<script>literal</script> [label](javascript:bad) "),
            {"type":"strong","children":[text("bold")]}, text(" "),
            {"type":"emphasis","children":[text("emphasis")]}, text(" "),
            {"type":"italic","children":[text("italic")]}, text(" "),
            {"type":"small","children":[text("small")]}, text(" "),
            {"type":"strike","children":[text("old")]}, text(" "),
            {"type":"code","text":"inline"}, text(" "),
            {"type":"code","text":"`<img>\n[code](javascript:literal)`"}, text(" "),
            {"type":"code","text":""}, text(" "),
            {"type":"link","href":"https://example.com/a(b)?x=1&y=2","children":[text("web")]}, text(" "),
            {"type":"link","href":format!("sarcdoc:{DOC}#AAAAAAAAAAA"),"children":[text("SousARC")]}
          ]},
          {"type":"code_block","language":"rust","text":"let n = 1;\r```\r<script>code</script>"},
          {"type":"code_block","language":"rust\n```\n<script>info</script>","text":"literal info"}
        ]}
      ]}
    ]},
    {"type":"table","header":{
      "metadata":{"id":"moon_1","display_name":"Caption <&>","description":"Detail <&>\nline"},
      "settings":{"header_position":"first_column"}
    },"body":{"rows":[
      {"type":"table_row","cols":[
        {"type":"table_cell","rowspan":2,"children":[text("Left")]},
        {"type":"table_cell","colspan":2,"children":[text("wide")]},
        {"type":"dummy","count":1}
      ]},
      {"type":"table_row","cols":[
        {"type":"dummy","count":1},
        {"type":"table_cell","children":[text("one")]},
        {"type":"table_cell","children":[text("two")]}
      ]},
      {"type":"table_row","cols":[
        {"type":"table_cell","children":[text("New left")]},
        {"type":"table_cell","colspan":2,"children":[text("last")]},
        {"type":"dummy","count":1}
      ]}
    ]}}
  ]))
}

#[test]
fn every_listed_node_resolves_to_its_typed_keyed_subtree_and_exports()
 {
  let document = complex_document();
  let source = serde_json::to_value(&document).unwrap();
  let all = nodes(&document, None).unwrap();
  fn verify(
    document: &Document,
    source: &Value,
    rows: &mut impl Iterator<Item = Value>,
    parent: Option<&str>,
  ) {
    let row = rows.next().unwrap();
    assert_eq!(row["parent"], json!(parent));
    assert_eq!(row["type"], source["type"]);
    assert_eq!(row["node_handle"], key(source));
    let subtree = node(document, key(source)).unwrap().unwrap();
    assert_eq!(&subtree, source);
    for format in ["json", "html", "markdown", "text"] {
      let result =
        render(&Value::Null, Some(&subtree), "node", format)
          .unwrap();
      if format == "json" {
        assert_eq!(
          serde_json::from_str::<Value>(&result).unwrap(),
          subtree
        );
      }
    }
    let children = source
      .get("children")
      .or_else(|| source.pointer("/body/rows"))
      .or_else(|| source.get("cols"));
    if let Some(children) = children.and_then(Value::as_array) {
      for child in children {
        if child["type"] != "dummy" {
          verify(document, child, rows, Some(key(source)));
        }
      }
    }
  }
  let mut rows = all.into_iter();
  verify(&document, &source["doc-root"], &mut rows, None);
  assert!(rows.next().is_none());
}

#[test]
fn standalone_formats_preserve_structure_and_only_emit_allowed_active_markup()
 {
  let body = serde_json::to_value(complex_document()).unwrap();
  let metadata = json!({
    "entry":{"title":"<Title>","key":DOC,"kind":"page"},
    "short_summary":"Summary <script>tag</script>",
    "overview_markdown":"## Overview\n\n**bold overview** ![alt label](https://example.com/image.png) [bad](javascript:alert%281%29) [relative](../notes) [safe](https://example.org)\n\n<script>overview</script>",
    "revision":"2",
    "breadcrumbs":[{"segment":"path"},{"entry":{"title":"Book"},"segment":"book"}],
    "tags":[{"title":"Tag"}]
  });
  let html =
    render(&metadata, Some(&body), "document", "html").unwrap();
  assert!(html.starts_with("<!doctype html>"));
  assert!(html.contains("<title>&lt;Title&gt;</title>"));
  assert!(
    html.contains("<em class=\"ssdf-emphasis\">emphasis</em>")
  );
  assert!(html.contains("<s>old</s>"));
  let markdown =
    render(&metadata, Some(&body), "document", "markdown")
      .unwrap();
  assert!(markdown.starts_with("# "));
  let metadata_markdown =
    render(&metadata, None, "metadata", "markdown").unwrap();
  assert!(metadata_markdown.contains("**bold overview**"));
  assert!(markdown.contains("````rust"));
  let roundtrip = markdown_html(&markdown);
  assert!(roundtrip.contains("<em>emphasis</em>"));
  assert!(roundtrip.contains("<del>old</del>"));

  let fields = markdown_html(&metadata_markdown);
  for field in [
    "Summary &lt;script&gt;tag&lt;/script&gt;",
    "Overview",
    "bold overview",
    "alt label",
    "href=\"https://example.org\"",
    "Revision",
    "path / Book",
    "Tag",
  ] {
    assert!(html.contains(field), "{field}");
    assert!(fields.contains(field), "{field}");
    assert!(!roundtrip.contains(field), "{field}");
  }
  for html in [&html, &roundtrip] {
    let compact =
      html.replace(['\n', '\r'], "").replace("&#10;", "");
    for present in [
      "&lt;Title&gt;",
      "<blockquote>",
      "<ol>",
      "<li>",
      "<strong>bold</strong>",
      "<i>italic</i>",
      "<small>small</small>",
      "<code>inline</code>",
      "href=\"https://example.com/a(b)?x=1&amp;y=2\"",
      "sarcdoc:",
      "language-rust",
      "&lt;script&gt;code&lt;/script&gt;",
      "<table",
      "<caption>Caption &lt;&amp;&gt;<br>Detail &lt;&amp;&gt;<br>line</caption>",
      "data-table-id=\"moon_1\"",
      "<th scope=\"row\" rowspan=\"2\">Left</th><td colspan=\"2\">wide</td>",
      "<tr><td>one</td><td>two</td></tr>",
      "<th scope=\"row\">New left</th>",
    ] {
      assert!(
        compact.contains(present),
        "missing {present}: {html}"
      );
    }
  }
  for html in [&html, &roundtrip, &fields] {
    for forbidden in [
      "<script",
      "<img",
      "href=\"javascript:",
      "href=\"../notes",
      "<th scope=\"row\">one",
    ] {
      assert!(
        !html.contains(forbidden),
        "found {forbidden}: {html}"
      );
    }
  }
  let row = &body["doc-root"]["children"][1]["body"]["rows"][0];
  let cell = &row["cols"][0];
  for item in [row, cell] {
    let html =
      render(&metadata, Some(item), "node", "html").unwrap();
    assert!(html.replace('\n', "").contains(
      "<table><tbody><tr><td rowspan=\"2\">Left</td>"
    ));
    assert!(!html.contains("bold overview"));
    assert!(!html.contains("&lt;Title&gt;"));
  }
}

#[test]
fn markdown_links_keep_their_labels_and_destination_when_reparsed()
 {
  let href = "https://example.com/a><img>?q=&copy;";
  let body = serde_json::to_value(document(json!([
    {"type":"paragraph","children":[
      {"type":"link","href":href,"children":[text(href), text(" remainder")]},
      text(" user@example.com")
    ]}
  ]))).unwrap();
  let markdown =
    render(&Value::Null, Some(&body), "document", "markdown")
      .unwrap();
  let html = markdown_html(&markdown);
  assert!(
    html.contains(
      "href=\"https://example.com/a%3E%3Cimg%3E?q=&amp;copy;\""
    ),
    "{html}"
  );
  assert!(html.contains("remainder</a>"));
  assert!(!html.contains("<img"));
  assert!(!html.contains("mailto:"));

  let bad_link = json!({"type":"link","key":"AAAAAAAAAAA","href":"data:text/html,tag","children":[{"type":"text","key":"AAAAAAAAAAI","text":"blocked target"}]});
  for format in ["html", "markdown"] {
    let export =
      render(&Value::Null, Some(&bad_link), "node", format)
        .unwrap();
    assert!(export.contains("blocked target"));
    assert!(!export.contains("data:"));
  }
}

#[test]
fn a_merged_table_in_a_quote_keeps_a_head_and_covered_rows() {
  let body = serde_json::to_value(document(json!([
    {"type":"quote","children":[
      {"type":"table","header":{"metadata":{},"settings":{"header_position":"first_row"}},"body":{"rows":[
        {"type":"table_row","cols":[{"type":"table_cell","colspan":2,"children":[text("Header")]},{"type":"dummy","count":1}]},
        {"type":"table_row","cols":[{"type":"table_cell","rowspan":2,"colspan":2,"children":[text("Data")]},{"type":"dummy","count":1}]},
        {"type":"table_row","cols":[{"type":"dummy","count":2}]}
      ]}}
    ]}
  ]))).unwrap();
  let markdown =
    render(&Value::Null, Some(&body), "document", "markdown")
      .unwrap();
  for html in [
    render(&Value::Null, Some(&body), "document", "html")
      .unwrap(),
    markdown_html(&markdown),
  ] {
    assert!(html.contains("<blockquote>\n<table"), "{html}");
    let compact = html.replace('\n', "").replace("&#10;", "");
    assert!(compact.contains("<thead><tr><th scope=\"col\" colspan=\"2\">Header</th></tr></thead>"));
    assert!(compact.contains("<tbody><tr><td rowspan=\"2\" colspan=\"2\">Data</td></tr><tr></tr></tbody>"));
  }
}

#[test]
fn v9_document_and_absent_body_render_through_the_same_api() {
  let body = serde_json::to_value(complex_document()).unwrap();
  let metadata = json!({"title":"Metadata","summary":"Old *literal* summary","revision":"1"});
  assert_eq!(body["schema_version"], 9);
  assert!(
    render(&metadata, Some(&body), "document", "html")
      .unwrap()
      .contains("<table")
  );

  let document =
    render(&metadata, None, "document", "json").unwrap();
  assert_eq!(
    serde_json::from_str::<Value>(&document).unwrap(),
    json!({"metadata":metadata,"body":null})
  );
  let metadata_only =
    render(&metadata, Some(&body), "metadata", "json").unwrap();
  assert_eq!(
    serde_json::from_str::<Value>(&metadata_only).unwrap(),
    metadata
  );
  let full =
    render(&metadata, Some(&body), "document", "json").unwrap();
  assert_eq!(
    serde_json::from_str::<Value>(&full).unwrap(),
    json!({"metadata":metadata,"body":body})
  );
  let markdown =
    render(&metadata, None, "document", "markdown").unwrap();
  assert_eq!(markdown, "# Metadata\n");
  let fields =
    render(&metadata, Some(&body), "metadata", "markdown")
      .unwrap();
  assert!(
    markdown_html(&fields).contains("Old *literal* summary")
  );
  for format in ["html", "text"] {
    let empty =
      render(&metadata, None, "document", format).unwrap();
    assert!(empty.contains("Old *literal* summary"));
    assert!(empty.contains("Revision"));
  }
  assert!(render(&metadata, None, "node", "json").is_err());
  assert!(render(&metadata, None, "invalid", "json").is_err());
  assert!(
    render(&metadata, None, "document", "invalid").is_err()
  );
}

#[test]
fn v9_table_handles_and_exports_survive_covered_coordinates() {
  const TABLE: &str = "AAAAAAAAAAE";
  const ROW: &str = "AAAAAAAAAAg";
  const CELL: &str = "AAAAAAAAAAk";
  const TEXT: &str = "AAAAAAAAAAs";
  const IMAGE: &str = "AAAAAAAAAAw";
  const ASSET: &str = "019b2a41-72c4-7000-8000-123456789abc";
  let body = json!({"schema_version":9,"doc-root":{
    "type":"section","anchor":"AAAAAAAAAAA","heading":{"level":1,"title":"Root"},"children":[
      {"type":"table","header":{"metadata":{"key":TABLE,"id":"moon","display_name":"Moons","description":"Observation details"},"settings":{}},"body":{"rows":[
        {"type":"table_row","key":"AAAAAAAAAAI","cols":[
          {"type":"table_cell","key":"AAAAAAAAAAM","rowspan":2,"colspan":2,"children":[
            {"type":"text","key":"AAAAAAAAAAU","text":"Merged"}
          ]},
          {"type":"dummy","count":1},
          {"type":"table_cell","key":"AAAAAAAAAAY","children":[]}
        ]},
        {"type":"table_row","key":ROW,"cols":[
          {"type":"dummy","count":2},
          {"type":"table_cell","key":CELL,"children":[
            {"type":"text","key":TEXT,"text":"First line\n"},
            {"type":"inline_image","key":IMAGE,"image_key":ASSET,"viewer_enabled":true,"alt":"Moon <image>","element_description":"Image & details"},
            {"type":"text","key":"AAAAAAAAAA4","text":"\nLast line"}
          ]}
        ]}
      ]}}
    ]
  }});
  let document: Document =
    serde_json::from_value(body.clone()).unwrap();
  let table = subtree(&document, &body, "/doc-root/children/0");
  let row = &table["body"]["rows"][1];
  let cell = &row["cols"][1];
  let listed = nodes(&document, None).unwrap();
  assert_eq!(listed.len(), 11);
  for (handle, parent, kind, expected) in [
    (TABLE, "AAAAAAAAAAA", "table", &table),
    (ROW, TABLE, "table_row", row),
    (CELL, ROW, "table_cell", cell),
    (TEXT, CELL, "text", &cell["children"][0]),
    (IMAGE, CELL, "inline_image", &cell["children"][1]),
    ("AAAAAAAAAA4", CELL, "text", &cell["children"][2]),
  ] {
    assert!(listed.contains(
      &json!({"node_handle":handle,"parent":parent,"type":kind})
    ));
    assert_eq!(
      node(&document, handle).unwrap().as_ref(),
      Some(expected)
    );
  }
  assert!(listed.iter().all(|item| item["type"] != "dummy"));
  assert_eq!(nodes(&document, Some("Root")).unwrap(), listed);
  let export = |item: &Value, format| {
    render(&Value::Null, Some(item), "node", format).unwrap()
  };
  for item in [&table, row, cell] {
    for html in [
      export(item, "html"),
      markdown_html(&export(item, "markdown")),
    ] {
      let compact = html.replace('\n', "").replace("&#10;", "");
      assert!(compact.contains("First line<br><span class=\"ssdf-inline-image\">Moon &lt;image&gt; Image &amp; details</span><br>Last line"), "{html}");
      assert!(!html.contains(ASSET));
      assert!(!html.contains("<img"));
    }
    let text = export(item, "text");
    assert!(!text.contains(ASSET));
    let mut cursor = 0;
    for expected in [
      "First line",
      "Moon <image>",
      "Image & details",
      "Last line",
    ] {
      assert_eq!(text.matches(expected).count(), 1, "{text}");
      cursor +=
        text[cursor..].find(expected).unwrap() + expected.len();
    }
  }
  let html = export(&table, "html");
  assert!(html.contains(&format!(
    "<table id=\"{TABLE}\" data-table-id=\"moon\">"
  )));
  assert!(html.contains(
    "<caption>Moons<br>Observation details</caption>"
  ));
  assert_eq!(html.matches("<td").count(), 3);
  let plain = export(&table, "text");
  for expected in
    ["Moons", "moon", "Observation details", "Merged"]
  {
    assert_eq!(plain.matches(expected).count(), 1, "{plain}");
  }
  assert_eq!(
    export(cell, "text"),
    "First line\nMoon <image> Image & details\nLast line"
  );
  let image = &cell["children"][1];
  assert_eq!(
    export(image, "text"),
    "Moon <image> Image & details"
  );
  for html in [
    export(image, "html"),
    markdown_html(&export(image, "markdown")),
  ] {
    assert!(html.contains("<span class=\"ssdf-inline-image\">Moon &lt;image&gt; Image &amp; details</span>"), "{html}");
    assert!(!html.contains(ASSET));
    assert!(!html.contains("<img"));
  }
  let snippet = document.collection_snippet("Root").unwrap();
  assert!(
    snippet.contains(
      "First line Moon <image> Image & details Last line"
    ),
    "{snippet}"
  );
  for format in ["html", "markdown", "text"] {
    assert!(
      render(
        &Value::Null,
        Some(&row["cols"][0]),
        "node",
        format
      )
      .is_err()
    );
  }
}

#[test]
fn paragraph_inline_and_block_images_have_distinct_exports() {
  const ASSET: &str = "019b2a41-72c4-7000-8000-123456789abc";
  let image = json!({
    "type":"inline_image","image_key":ASSET,"viewer_enabled":false,
    "alt":"<moon>", "element_description":"Description & details"
  });
  let mut block = image.clone();
  block["type"] = json!("image");
  let doc = document(json!([
    {"type":"paragraph","children":[text("Before "),image,text(" after")]},
    block,
    {"type":"table","header":{"metadata":{},"settings":{}},"body":{"rows":[
      {"type":"table_row","cols":[{"type":"table_cell","children":[image]}]}
    ]}}
  ]));
  let body = serde_json::to_value(&doc).unwrap();
  let paragraph = &body["doc-root"]["children"][0];
  let inline = &paragraph["children"][1];
  assert_eq!(
    node(&doc, key(inline)).unwrap().as_ref(),
    Some(inline)
  );
  assert!(nodes(&doc, None).unwrap().contains(&json!({
    "type":"inline_image","parent":key(paragraph),"node_handle":key(inline)
  })));
  let export = |format| {
    render(&Value::Null, Some(&body), "document", format)
      .unwrap()
  };
  let span = "<span class=\"ssdf-inline-image\">&lt;moon&gt; Description &amp; details</span>";
  let markdown = export("markdown");
  for html in [export("html"), markdown_html(&markdown)] {
    assert!(
      html.contains(&format!("Before {span} after")),
      "{html}"
    );
    assert!(
      html.contains(&format!("<td>{span}</td>")),
      "{html}"
    );
    assert!(!html.contains(ASSET));
    assert!(!html.contains("<img"));
  }
  let html = export("html");
  assert!(html.contains("<figure>"));
  assert!(html.contains(
    "<figcaption>Description &amp; details</figcaption>"
  ));
  for format in ["markdown", "text"] {
    assert!(!export(format).contains(ASSET));
  }
  assert_eq!(
    export("text"),
    "Root\n\nBefore <moon> Description & details after\n\n<moon>\n\nDescription & details\n\n<moon> Description & details"
  );
}

#[test]
fn inline_reference_subtree_exports_only_the_authored_marker() {
  let leaf = json!({"type":"inline_reference","key":"AAAAAAAAAAI","ref":{
    "kind":"import","document":DOC,"export_id":"01900123-4567-7000-8000-000000000001"
  }});
  let body = json!({"schema_version":13,"doc-root":{
    "type":"section","anchor":"AAAAAAAAAAA","heading":{"level":1,"title":"Root"},
    "children":[{"type":"paragraph","key":"AAAAAAAAAAE","children":[
      {"type":"text","key":"AAAAAAAAAAM","text":"前"},leaf,
      {"type":"text","key":"AAAAAAAAAAQ","text":"後"}
    ]}]
  }});
  let doc: Document =
    serde_json::from_value(body.clone()).unwrap();
  let part =
    subtree(&doc, &body, "/doc-root/children/0/children/1");
  assert_eq!(part, leaf);
  assert_eq!(
    nodes(&doc, None).unwrap()[3]["type"],
    "inline_reference"
  );
  for format in ["text", "html", "markdown"] {
    let output =
      render(&Value::Null, Some(&part), "node", format)
        .unwrap();
    assert!(
      output.contains("〔輸入 AAAAAAAAAAI〕"),
      "{output}"
    );
    assert!(!output.contains(DOC));
  }
  let text =
    render(&Value::Null, Some(&body), "document", "text")
      .unwrap();
  assert!(text.contains("前〔輸入 AAAAAAAAAAI〕後"));
}

#[test]
fn selected_resolved_output_preserves_each_authored_subtree() {
  use sousarc_ssdf::{
    external::{Selection, annotated},
    resolution::{Purpose, Resolver},
  };
  use std::sync::Arc;
  let doc = Arc::new(complex_document());
  for item in nodes(&doc, None).unwrap() {
    let handle = item["node_handle"].as_str().unwrap();
    let selection = Selection::Node(handle);
    let expected =
      annotated(Some(&doc), selection, Default::default())
        .unwrap()
        .unwrap();
    let mut resolver = Resolver::for_selection(
      uuid::Uuid::parse_str(DOC).unwrap(),
      "Root".into(),
      doc.clone(),
      Purpose::Annotated {
        expand_collapses: false,
      },
      selection,
    )
    .unwrap()
    .unwrap();
    assert!(resolver.needed().is_empty());
    let resolved = resolver.finish().unwrap();
    assert!(resolved.diagnostics.is_empty());
    assert!(resolved.sources.is_empty());
    let source = node(&doc, handle).unwrap().unwrap();
    assert_eq!(
      resolved.render(&Value::Null, "text").unwrap(),
      render(&Value::Null, Some(&source), "node", "text")
        .unwrap(),
      "{handle}: {}",
      item["type"]
    );
    let actual =
      resolved.annotated(Default::default()).unwrap();
    assert_eq!(
      serde_json::to_value(actual).unwrap(),
      serde_json::to_value(expected).unwrap(),
      "{handle}: {}",
      item["type"]
    );
  }
}
