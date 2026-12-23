#![cfg(not(target_arch = "wasm32"))]

use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use serde_json::{Value, json};
use sousarc_ssdf::{
  Document,
  external::{
    Annotated, AnnotatedOptions, Selection, annotated,
    heading_id, image_keys_for_nodes, render,
  },
};
use uuid::Uuid;

const ASSET: &str = "01a1cdde-1b0b-7fde-8102-7cfcf0df912f";

fn key(index: u64) -> String {
  URL_SAFE_NO_PAD.encode(index.to_be_bytes())
}

fn document(blocks: Value) -> Document {
  serde_json::from_value(json!({
    "schema_version":9, "doc-root":{
      "type":"section","anchor":key(0),
      "heading":{"level":1,"title":"Root"},
      "children":blocks
    }
  }))
  .unwrap()
}

fn image(
  n: u64,
  kind: &str,
  alt: &str,
  description: &str,
) -> Value {
  json!({
    "type":kind, "key":key(n), "image_key":ASSET,
    "viewer_enabled":true, "thumbnail":{"width":"24px"},
    "alt":alt, "element_description":description
  })
}

fn read(doc: &Document, selection: Selection<'_>) -> Annotated {
  annotated(Some(doc), selection, AnnotatedOptions::default())
    .unwrap()
    .unwrap()
}

fn node(doc: &Document, n: u64) -> Annotated {
  read(doc, Selection::Node(&key(n)))
}

fn table() -> Value {
  let link = json!({
    "type":"link","key":key(7),"href":"https://example.org/",
    "children":[{
      "type":"ruby","key":key(8),"reading":"つきかげ",
      "children":[{"type":"text","key":key(9),"text":"月影"}]
    }]
  });
  let styled = json!({
    "type":"text_color","color":"#3366cc","key":key(5),
    "children":[{
      "type":"background_color","color":"#fff0aa","key":key(6),
      "children":[link,{"type":"code","key":key(10),"text":"a<&b"}]
    },{"type":"text","key":key(11),"text":"後"}]
  });
  json!({
    "type":"table",
    "header":{"metadata":{"key":key(1),"display_name":"表題"},
              "settings":{"header_position":"first_row"}},
    "body":{"rows":[
      {"type":"table_row","key":key(2),"cols":[
        {"type":"table_cell","key":key(3),"colspan":2,"children":[styled]},
        {"type":"dummy","count":1},
        {"type":"table_cell","key":key(4),"children":[
          {"type":"text","key":key(12),"text":"月影"}
        ]}
      ]},
      {"type":"table_row","key":key(13),"cols":[
        {"type":"table_cell","key":key(14),"children":[]},
        {"type":"table_cell","key":key(15),"colspan":2,"children":[
          image(16,"inline_image","図版","説明")
        ]},
        {"type":"dummy","count":1}
      ]}
    ]}
  })
}

#[test]
fn merged_table_identifies_leaves_once_and_preserves_headers_links_and_ruby()
 {
  let doc = document(json!([table()]));
  let view = read(&doc, Selection::Document);
  assert_eq!(
    json!(view.styles),
    json!([
      {"node_handle":key(5),"type":"text_color","color":"#3366cc","targets":[key(9),key(10),key(11)]},
      {"node_handle":key(6),"type":"background_color","color":"#fff0aa","targets":[key(9),key(10)]}
    ])
  );
  let md = &view.markdown;
  assert!(md.starts_with("# Root"));
  assert!(md.contains("<caption>表題</caption>"));
  assert!(md.contains(r#"<th scope="col" colspan="2"><a href="https://example.org/"><ruby>"#), "{md}");
  assert!(md.contains("<rt>つきかげ</rt></ruby></a>"));
  assert!(md.contains("<code>a&lt;&amp;b</code>"));
  assert_eq!(md.matches("月影").count(), 2);
  assert_eq!(md.matches("〔文字 ").count(), 3);
  for n in [9, 10, 11] {
    assert_eq!(
      md.matches(&format!("〔文字 {}〕", key(n))).count(),
      1
    );
  }
  assert!(!md.contains(&key(12)));
  assert_eq!(view.images.len(), 1);
  assert_eq!(view.images[0].node_handle, key(16));
  assert!(md.contains(&format!("〔画像 {}〕", key(16))));
  assert!(md.contains("<td></td>"));

  let row = node(&doc, 2);
  assert_eq!(json!(row.styles), json!(view.styles));
  assert!(row.markdown.contains("<thead>"));
  assert!(!row.markdown.contains("表題"));
  assert!(row.images.is_empty());
  let cell = node(&doc, 3);
  assert_eq!(cell.markdown.matches("月影").count(), 1);
  assert!(
    cell
      .markdown
      .contains(r#"<th scope="col" colspan="2">"#)
  );
  let data = node(&doc, 13);
  assert!(data.styles.is_empty());
  assert!(!data.markdown.contains("<thead>"));
  assert_eq!(json!(data.images), json!(view.images));
  assert_eq!(
    node(&doc, 14).markdown.trim(),
    "<table><tbody><tr><td></td></tr></tbody></table>"
  );
}

#[test]
fn leaf_and_inner_wrapper_keep_only_in_scope_targets_for_inherited_colors()
 {
  let doc = document(json!([table()]));
  for n in [9, 10] {
    let view = node(&doc, n);
    assert_eq!(view.styles.len(), 2);
    for style in &view.styles {
      assert_eq!(style.targets, [key(n)]);
    }
    assert!(view.markdown.contains(&key(n)));
    assert!(!view.markdown.contains("後"));
    assert!(!view.markdown.contains("<table"));
    assert!(view.images.is_empty());
  }
  let inner = node(&doc, 6);
  assert_eq!(inner.styles.len(), 2);
  for style in &inner.styles {
    assert_eq!(style.targets, [key(9), key(10)]);
  }
  assert_eq!(node(&doc, 11).styles.len(), 1);
  assert!(node(&doc, 12).styles.is_empty());
  let link = node(&doc, 7);
  assert!(link.markdown.contains("](https://example.org/)"));
  assert!(link.markdown.contains("<ruby>月影"));
}

fn nested() -> Document {
  let inner = json!({
    "type":"collapse","key":key(23),"default_close":true,"title":"内側<&>",
    "children":[table(),image(24,"image","非表示","内側の説明")]
  });
  let outer = json!({
    "type":"collapse","key":key(22),"default_close":false,
    "children":[image(25,"image","一段","外側の説明"), inner]
  });
  document(json!([
    {"type":"box","key":key(20),"kind":"note","children":[
      {"type":"quote","key":key(21),"children":[outer]}
    ]},
    {"type":"collapse","key":key(26),"default_close":true,"title":"詳細",
     "children":[image(27,"image","兄弟","兄弟の説明")]}
  ]))
}

#[test]
fn omitted_frames_prune_every_channel_and_direct_selection_opens_only_one_level()
 {
  let doc = nested();
  let closed = read(&doc, Selection::Document);
  assert_eq!(
    json!(closed.collapses),
    json!([
      {"node_handle":key(22),"title":"詳細","default_close":false,"omitted":true},
      {"node_handle":key(26),"title":"詳細","default_close":true,"omitted":true}
    ])
  );
  assert!(closed.markdown.contains("補足"));
  for n in [22, 26] {
    assert!(
      closed
        .markdown
        .contains(&format!("〔折りたたみ {}〕詳細", key(n)))
    );
  }
  assert!(closed.images.is_empty() && closed.styles.is_empty());
  let serialized = json!(closed).to_string();
  for secret in [
    "内側",
    "一段",
    "兄弟",
    "月影",
    ASSET,
    &key(23),
    &key(16),
    "example.org",
  ] {
    assert!(!serialized.contains(secret), "{serialized}");
  }

  let outer = node(&doc, 22);
  assert_eq!(
    json!(outer.collapses),
    json!([
      {"node_handle":key(22),"title":"詳細","default_close":false,"omitted":false},
      {"node_handle":key(23),"title":"内側<&>","default_close":true,"omitted":true}
    ])
  );
  assert!(outer.markdown.contains("内側&lt;&amp;&gt;"));
  assert!(outer.markdown.contains("一段"));
  assert_eq!(outer.images.len(), 1);
  assert!(outer.styles.is_empty());
  let serialized = json!(outer).to_string();
  for secret in [
    "非表示",
    "兄弟",
    "月影",
    &key(16),
    &key(24),
    "example.org",
  ] {
    assert!(!serialized.contains(secret), "{serialized}");
  }
  let inner = node(&doc, 23);
  assert_eq!(inner.collapses.len(), 1);
  assert!(!inner.collapses[0].omitted);
  assert!(inner.markdown.contains("<details open>"));
  assert_eq!(inner.images.len(), 2);
  assert_eq!(inner.styles.len(), 2);

  let all = annotated(
    Some(&doc),
    Selection::Node(&key(20)),
    AnnotatedOptions {
      expand_collapses: true,
      ..Default::default()
    },
  )
  .unwrap()
  .unwrap();
  assert_eq!(all.collapses.len(), 2);
  assert!(all.collapses.iter().all(|c| !c.omitted));
  assert!(all.markdown.contains("月影"));
  assert!(!all.markdown.contains("兄弟"));
  assert_eq!(
    all
      .images
      .iter()
      .map(|i| i.node_handle.clone())
      .collect::<Vec<_>>(),
    [key(25), key(16), key(24)]
  );
  assert_eq!(all.styles.len(), 2);
  assert!(node(&doc, 21).images.is_empty());

  // Old Markdown/HTML exports continue to include the entire body.
  let original = json!(doc);
  for format in ["markdown", "html"] {
    let old =
      render(&Value::Null, Some(&original), "document", format)
        .unwrap();
    assert!(old.contains("非表示") && old.contains("兄弟"));
    assert!(old.contains("background-color: #fff0aa"));
    assert!(!old.contains("〔文字 "));
  }
}

#[test]
fn insertion_metadata_is_local_and_none_keeps_only_the_fallback()
 {
  let doc = document(json!([
    image(1,"image","本文","図の説明"),
    {"type":"paragraph","key":key(2),"children":[
      image(u64::MAX,"inline_image","文中","要素の説明"),
      image(3,"inline_image","","")
    ]},
    image(4,"image","","")
  ]));
  let view = read(&doc, Selection::Document);
  assert_eq!(
    json!(view.images),
    json!([
      {"node_handle":key(1),"type":"image","image_key":ASSET,"alt":"本文","element_description":"図の説明"},
      {"node_handle":key(u64::MAX),"type":"inline_image","image_key":ASSET,"alt":"文中","element_description":"要素の説明"},
      {"node_handle":key(3),"type":"inline_image","image_key":ASSET,"alt":"","element_description":""},
      {"node_handle":key(4),"type":"image","image_key":ASSET,"alt":"","element_description":""}
    ])
  );
  for image in &view.images {
    assert_eq!(
      view
        .markdown
        .matches(&format!("〔画像 {}〕", image.node_handle))
        .count(),
      1
    );
  }
  assert!(!view.markdown.contains(ASSET));
  let only_inline = node(&doc, u64::MAX);
  assert_eq!(
    json!(only_inline.images),
    json!([view.images[1]])
  );
  let none = annotated(
    Some(&doc),
    Selection::Document,
    AnnotatedOptions {
      include_images: false,
      ..Default::default()
    },
  )
  .unwrap()
  .unwrap();
  assert!(none.images.is_empty());
  for expected in ["本文", "図の説明", "文中", "要素の説明"]
  {
    assert!(none.markdown.contains(expected));
  }
  for hidden in [ASSET, "〔画像 ", &key(1), &key(u64::MAX)] {
    assert!(!none.markdown.contains(hidden));
  }
}

#[test]
fn resolution_matches_only_requested_image_nodes_even_inside_closed_frames()
 {
  let doc = nested();
  let id: Uuid = ASSET.parse().unwrap();
  let requested = [
    key(16),
    key(23),
    key(24),
    key(16),
    key(9),
    key(99),
    String::from("INVALID!"),
  ];
  let result = image_keys_for_nodes(&doc, &requested);
  assert_eq!(result.len(), 2);
  assert_eq!(result[&key(16)], id);
  assert_eq!(result[&key(24)], id);
  let single = key(27);
  assert_eq!(
    image_keys_for_nodes(&doc, &[single.as_str()])[&single],
    id
  );
  assert!(
    image_keys_for_nodes(&doc, &[] as &[String]).is_empty()
  );
  assert!(
    image_keys_for_nodes(&doc, &[ASSET, "AAAAAAAAAAB"])
      .is_empty()
  );
}

#[test]
fn both_section_selectors_use_the_same_original_heading_and_restrict_the_view()
 {
  let doc = document(json!([
    {"type":"section","anchor":key(30),"heading":{"level":2,"title":"同名"},
      "children":[image(31,"image","前節","")]},
    {"type":"section","anchor":key(32),"heading":{"level":2,"title":"同名"},
      "children":[table(),{"type":"collapse","key":key(33),"default_close":false,
        "children":[image(34,"image","非表示","")]}]}
  ]));
  let document_key = Uuid::nil();
  let id = heading_id(document_key, &key(32)).unwrap();
  let by_id = read(
    &doc,
    Selection::SectionById {
      document_key,
      heading_id: id,
    },
  );
  let by_title = read(
    &doc,
    Selection::Section {
      heading: "同名",
      occurrence: 2.try_into().unwrap(),
    },
  );
  assert_eq!(json!(by_id), json!(by_title));
  assert_eq!(json!(by_id), json!(node(&doc, 32)));
  assert!(by_id.markdown.starts_with("## 同名"));
  assert!(!by_id.markdown.contains("前節"));
  assert!(by_id.collapses[0].omitted);
  assert_eq!(by_id.images.len(), 1);
  assert_eq!(by_id.styles.len(), 2);
  for missing in [
    Selection::SectionById {
      document_key: ASSET.parse().unwrap(),
      heading_id: id,
    },
    Selection::Section {
      heading: "同名",
      occurrence: 3.try_into().unwrap(),
    },
    Selection::Node(&key(99)),
    Selection::Node("AAAAAAAAAAB"),
  ] {
    assert!(
      annotated(Some(&doc), missing, Default::default())
        .unwrap()
        .is_none()
    );
    assert!(
      annotated(None, missing, Default::default())
        .unwrap()
        .is_none()
    );
  }
  assert_eq!(
    json!(
      annotated(None, Selection::Document, Default::default())
        .unwrap()
    ),
    json!({"markdown":"","styles":[],"collapses":[],"images":[]})
  );
}

#[test]
fn lists_keep_literal_author_text_distinct_from_generated_references()
 {
  let doc = document(json!([
    {"type":"list","key":key(1),"ordered":true,"children":[
      {"type":"list_item","key":key(2),"children":[
        {"type":"paragraph","key":key(3),"children":[
          {"type":"text_color","color":"#010203","key":key(4),"children":[
            {"type":"text","key":key(u64::MAX),"text":"<script>〔文字 AAAAAAAAAAA〕"}
          ]}
        ]},
        {"type":"collapse","key":key(5),"title":"<script>","default_close":false,
          "children":[image(6,"image","秘密","")]}
      ]}
    ]}
  ]));
  let item = node(&doc, 2);
  assert!(item.markdown.trim_start().starts_with("1."));
  assert!(
    item
      .markdown
      .contains(&format!("〔文字 {}〕", key(u64::MAX)))
  );
  assert_eq!(item.styles[0].targets, [key(u64::MAX)]);
  assert!(item.images.is_empty());
  let mut options = comrak::Options::default();
  options.render.r#unsafe = true;
  let html = comrak::markdown_to_html(&item.markdown, &options);
  assert!(!html.contains("<script>"), "{html}");
  assert!(html.contains("&lt;script&gt;"));
  assert!(!html.contains("秘密"));
}

#[test]
fn code_spans_remain_separate_across_color_boundaries() {
  let doc = document(json!([{
    "type":"paragraph","key":key(1),"children":[
      {"type":"code","key":key(2),"text":"a"},
      {"type":"text_color","key":key(3),"color":"#123abc","children":[
        {"type":"code","key":key(4),"text":"b"}
      ]},
      {"type":"code","key":key(5),"text":"c"}
    ]
  }]));
  let view = read(&doc, Selection::Document);
  let mut options = comrak::Options::default();
  options.render.r#unsafe = true;
  let html = comrak::markdown_to_html(&view.markdown, &options);
  for text in ["a", "b", "c"] {
    assert!(
      html.contains(&format!("<code>{text}</code>")),
      "{html}"
    );
  }
  assert_eq!(view.styles[0].targets, [key(4)]);
}

fn first_column_table() -> Document {
  document(json!([{
    "type":"table",
    "header":{"metadata":{"key":key(1),"display_name":"表題"},"settings":{"header_position":"first_column"}},
    "body":{"rows":[
      {"type":"table_row","key":key(2),"cols":[
        {"type":"table_cell","key":key(3),"rowspan":2,"children":[]},
        {"type":"table_cell","key":key(4),"children":[]}
      ]},
      {"type":"table_row","key":key(5),"cols":[
        {"type":"dummy","count":1},
        {"type":"table_cell","key":key(6),"children":[image(7,"inline_image","本文","")]}
      ]}
    ]}
  }]))
}

#[test]
fn first_column_scope_tracks_real_cells_across_a_rowspan() {
  let doc = first_column_table();
  for n in [1, 2, 3] {
    let view = node(&doc, n);
    assert!(
      view
        .markdown
        .contains(r#"<th scope="row" rowspan="2">"#)
    );
  }
  for n in [4, 5, 6] {
    let view = node(&doc, n);
    assert!(!view.markdown.contains("<th"));
    assert!(view.markdown.contains("<td>"));
  }
  assert_eq!(node(&doc, 5).images[0].node_handle, key(7));
}

#[test]
fn projected_static_nodes_match_the_original_annotated_selection()
 {
  use sousarc_ssdf::resolution::{Purpose, Resolver};
  let doc = std::sync::Arc::new(nested());
  for entry in
    sousarc_ssdf::external::nodes(&doc, None).unwrap()
  {
    let handle = entry["node_handle"].as_str().unwrap();
    let selection = Selection::Node(handle);
    let view = Resolver::for_selection(
      Uuid::nil(),
      "文書".into(),
      doc.clone(),
      Purpose::Annotated {
        expand_collapses: false,
      },
      selection,
    )
    .unwrap()
    .unwrap()
    .finish()
    .unwrap();
    let notes = view.annotated(Default::default()).unwrap();
    assert_eq!(
      json!(notes),
      json!(read(&doc, selection)),
      "{entry}"
    );
    for image in notes.images {
      assert_eq!(
        view.image_origin(&image.node_handle),
        Some((Uuid::nil(), image.node_handle))
      );
    }
  }
}

#[test]
fn selected_rows_and_cells_preserve_original_header_coordinates()
 {
  use sousarc_ssdf::resolution::{Purpose, Resolver};
  let doc = std::sync::Arc::new(first_column_table());
  for (n, header) in
    [(2, true), (3, true), (4, false), (5, false), (6, false)]
  {
    let view = Resolver::for_selection(
      Uuid::nil(),
      "文書".into(),
      doc.clone(),
      Purpose::Full,
      Selection::Node(&key(n)),
    )
    .unwrap()
    .unwrap()
    .finish()
    .unwrap();
    for format in ["markdown", "html"] {
      let output =
        view.render(&json!({"title":"文書"}), format).unwrap();
      assert_eq!(
        output.contains("<th scope=\"row\""),
        header,
        "{output}"
      );
      assert!(
        !output.contains("表題") && !output.contains("文書")
      );
    }
    assert_eq!(
      view.annotated(Default::default()).unwrap().markdown,
      node(&doc, n).markdown
    );
  }
}
