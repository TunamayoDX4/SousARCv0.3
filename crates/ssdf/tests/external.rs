#![cfg(not(target_arch = "wasm32"))]

use serde_json::{Value, json};
use sousarc_ssdf::{
  Document,
  external::{node, nodes, render},
  from_mock,
};

const DOC: &str = "01a1cdde-1b0b-7fde-8102-7cfcf0df912f";

fn document(version: u8, children: Value) -> Document {
  let input = json!({"schema_version":version,"doc-root":section(1, "Root", children)});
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
  let doc = document(
    6,
    json!([
      paragraph("before"), rule, paragraph("after"),
      {"type":"code_block","language":"text","text":"-----\n"},
      {"type":"quote","children":[rule]},
      {"type":"list","ordered":false,"children":[
        {"type":"list_item","children":[rule, paragraph("item")]}
      ]}
    ]),
  );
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
    let doc = document(
      6,
      json!([{"type":"list", "ordered":ordered,
        "children":[item("A"), item("B"), parent]}]),
    );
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
  let body = serde_json::to_value(document(4, json!([
    {"type":"paragraph","children":inlines},
    {"type":"table","header_position":"none","children":[
      {"type":"table_row","children":[{"type":"table_cell","children":inlines}]}
    ]},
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
  let body = document(
    1,
    json!([
      paragraph("outside"),
      section(
        2,
        "Match",
        json!([
          paragraph("first"),
          section(
            3,
            "Match",
            json!([paragraph("nested match")])
          ),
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
    ]),
  );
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
  document(
    4,
    json!([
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
      {"type":"table","caption":"Caption <&>\n\nline","header_position":"first_column","children":[
        {"type":"table_row","children":[
          {"type":"table_cell","rowspan":2,"children":[text("Left")]},
          {"type":"table_cell","colspan":2,"children":[text("wide")]}
        ]},
        {"type":"table_row","children":[
          {"type":"table_cell","children":[text("one")]},
          {"type":"table_cell","children":[text("two")]}
        ]},
        {"type":"table_row","children":[
          {"type":"table_cell","children":[text("New left")]},
          {"type":"table_cell","colspan":2,"children":[text("last")]}
        ]}
      ]}
    ]),
  )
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
    if let Some(children) = source["children"].as_array() {
      for child in children {
        verify(document, child, rows, Some(key(source)));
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
  assert!(markdown.contains("**bold overview**"));
  assert!(markdown.contains("````rust"));
  let roundtrip = markdown_html(&markdown);
  assert!(roundtrip.contains("<em>emphasis</em>"));
  assert!(roundtrip.contains("<del>old</del>"));

  for html in [&html, &roundtrip] {
    for present in [
      "&lt;Title&gt;",
      "Summary &lt;script&gt;tag&lt;/script&gt;",
      "Overview",
      "bold overview",
      "alt label",
      "href=\"https://example.org\"",
      "Revision",
      "path / Book",
      "Tag",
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
      "<caption>Caption &lt;&amp;&gt;",
      "<th scope=\"row\" rowspan=\"2\">Left</th><td colspan=\"2\">wide</td>",
      "<tr><td>one</td><td>two</td></tr>",
      "<th scope=\"row\">New left</th>",
    ] {
      assert!(
        html.contains(present),
        "missing {present}: {html}"
      );
    }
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
  let row = &body["doc-root"]["children"][1]["children"][0];
  let cell = &row["children"][0];
  for item in [row, cell] {
    let html =
      render(&metadata, Some(item), "node", "html").unwrap();
    assert!(html.contains(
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
  let body = serde_json::to_value(document(2, json!([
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
  let body = serde_json::to_value(document(4, json!([
    {"type":"quote","children":[
      {"type":"table","header_position":"first_row","children":[
        {"type":"table_row","children":[{"type":"table_cell","colspan":2,"children":[text("Header")]}]},
        {"type":"table_row","children":[{"type":"table_cell","rowspan":2,"colspan":2,"children":[text("Data")]}]},
        {"type":"table_row","children":[]}
      ]}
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
    assert!(html.contains("<thead><tr><th scope=\"col\" colspan=\"2\">Header</th></tr></thead>"));
    assert!(html.contains("<tbody><tr><td rowspan=\"2\" colspan=\"2\">Data</td></tr><tr></tr></tbody>"));
  }
}

#[test]
fn legacy_versions_and_absent_body_render_through_the_same_api()
{
  let legacy: Value = serde_json::from_str(include_str!(
    "fixtures/legacy-table-update.json"
  ))
  .unwrap();
  let mut body = legacy["body"].clone();
  let metadata = json!({"title":"Metadata","summary":"Old *literal* summary","revision":"1"});
  for version in 1..=3 {
    let document =
      document(version, json!([paragraph("legacy body")]));
    let source = serde_json::to_value(&document).unwrap();
    assert_eq!(source["schema_version"], version);
    assert_eq!(nodes(&document, None).unwrap().len(), 3);
    assert!(
      render(&metadata, Some(&source), "document", "markdown")
        .unwrap()
        .contains("legacy body")
    );

    body["schema_version"] = json!(version);
    let document: Document =
      serde_json::from_value(body.clone()).unwrap();
    let upgraded = serde_json::to_value(&document).unwrap();
    assert_eq!(upgraded["schema_version"], 4);
    assert_eq!(
      render(&metadata, Some(&body), "document", "html")
        .unwrap(),
      render(&metadata, Some(&upgraded), "document", "html")
        .unwrap()
    );
    let table =
      subtree(&document, &upgraded, "/doc-root/children/0");
    assert!(
      render(&metadata, Some(&table), "node", "html")
        .unwrap()
        .contains("<table")
    );
  }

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
  assert!(
    markdown_html(&markdown).contains("Old *literal* summary")
  );
  assert_eq!(
    render(&metadata, Some(&body), "metadata", "markdown")
      .unwrap(),
    markdown
  );
  assert!(render(&metadata, None, "node", "json").is_err());
  assert!(render(&metadata, None, "invalid", "json").is_err());
  assert!(
    render(&metadata, None, "document", "invalid").is_err()
  );
}
