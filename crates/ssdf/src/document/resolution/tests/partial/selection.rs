use super::*;
use crate::external::Selection;
use std::num::NonZeroUsize;

fn session(
  doc: &Arc<Document>,
  selection: Selection<'_>,
  purpose: Purpose,
) -> Option<Resolver> {
  Resolver::for_selection(
    id(1),
    "題名".into(),
    doc.clone(),
    purpose,
    selection,
  )
  .unwrap()
}

fn selected(doc: &Arc<Document>, handle: &str) -> Resolver {
  session(doc, Selection::Node(handle), Purpose::Full).unwrap()
}

fn metadata() -> Value {
  json!({"entry":{"title":"題名","key":id(1)},"short_summary":"概要","revision":"42"})
}

#[test]
fn heading_occurrences_and_ids_are_selected_before_imports() {
  let mut second = section(20, vec![paragraph(21, "対象")]);
  second["heading"]["title"] = json!("見出し10");
  let doc = body(vec![
    retrieve(1, 2, "section", 0),
    section(10, vec![retrieve(11, 3, "section", 0)]),
    second,
  ]);
  let occurrence = |n| Selection::Section {
    heading: "見出し10",
    occurrence: NonZeroUsize::new(n).unwrap(),
  };
  let by_id = |n| Selection::SectionById {
    document_key: id(n),
    heading_id: external::heading_id(id(1), &key(20)).unwrap(),
  };
  for missing in [
    occurrence(3),
    by_id(4),
    Selection::Node(&key(42)),
    Selection::Node("bad"),
  ] {
    assert!(session(&doc, missing, Purpose::Full).is_none());
  }
  for choice in
    [occurrence(2), by_id(1), Selection::Node(&key(20))]
  {
    let mut reader =
      session(&doc, choice, Purpose::Full).unwrap();
    assert!(reader.needed().is_empty());
    let view = reader.finish().unwrap();
    assert!(
      view.diagnostics.is_empty() && view.sources.is_empty()
    );
    assert_eq!(
      view.markdown(&metadata()).unwrap(),
      "## 見出し10\n\n対象\n"
    );
    assert_eq!(
      view.render(&metadata(), "text").unwrap(),
      "見出し10\n\n対象"
    );
    let html = view.render(&metadata(), "html").unwrap();
    assert!(html.contains("<title>見出し10</title>"));
    assert!(!html.contains("題名") && !html.contains("概要"));
  }
}

#[test]
fn replacement_blocks_keep_all_siblings_and_only_their_own_issues()
 {
  let insertion = node(
    1,
    json!({"kind":"retrieve","document":id(2),
    "target":{"kind":"blocks","parent":key(0),"keys":[key(3),key(5),key(7)]}}),
  );
  let doc = body(vec![insertion, retrieve(2, 4, "section", 0)]);
  let mut reader = selected(&doc, &key(1));
  assert_eq!(reader.needed(), [id(2)]);
  provide(
    &mut reader,
    2,
    body(vec![
      paragraph(3, "前"),
      retrieve(5, 3, "section", 0),
      paragraph(7, "後"),
      retrieve(9, 4, "section", 0),
    ]),
  );
  assert_eq!(reader.needed(), [id(3)]);
  reader.provide(id(3), None).unwrap();
  let view = reader.finish().unwrap();
  assert_eq!(
    view.diagnostics,
    [Diagnostic {
      node_handle: key(1),
      issue: Issue::Unavailable
    }]
  );
  assert_eq!(view.sources.len(), 1);
  assert_eq!(view.sources[0].node_handle, key(1));
  let expected =
    format!("前\n\n{}\n\n後", Issue::Unavailable.message());
  assert_eq!(
    view.render(&metadata(), "text").unwrap(),
    expected
  );
  assert_eq!(
    view
      .annotated(Default::default())
      .unwrap()
      .markdown
      .trim(),
    expected
  );
  assert_eq!(
    view.markdown(&metadata()).unwrap().trim(),
    expected
  );

  let index = body(vec![node(
    1,
    json!({"kind":"index","document":id(2)}),
  )]);
  let view =
    session(&index, Selection::Node(&key(1)), Purpose::Search)
      .unwrap()
      .finish()
      .unwrap();
  assert!(view.searchable_nodes().is_empty());
  assert!(
    view.markdown(&metadata()).unwrap().trim().is_empty()
  );
  assert!(
    view
      .annotated(Default::default())
      .unwrap()
      .markdown
      .trim()
      .is_empty()
  );
}

#[test]
fn a_selected_cell_reads_only_actual_inputs_in_the_full_manuscript()
 {
  let doc = body(vec![
    calculation_table(cell_read(15, 2, 14)),
    retrieve(16, 3, "section", 0),
  ]);
  let mut constant = selected(&doc, &key(14));
  assert!(constant.needed().is_empty());
  let value = constant.finish().unwrap();
  assert_eq!(value.render(&metadata(), "text").unwrap(), "15");
  assert!(value.diagnostics.is_empty());
  let mut reader = selected(&doc, &key(13));
  assert_eq!(reader.needed(), [id(2)]);
  provide(
    &mut reader,
    2,
    body(vec![calculation_table(cell_read(15, 3, 14))]),
  );
  let view = reader.finish().unwrap();
  assert_eq!(view.render(&metadata(), "text").unwrap(), "16");
  for format in ["markdown", "html"] {
    let output = view.render(&metadata(), format).unwrap();
    assert!(
      output.contains("<tr><td>16</td></tr>"),
      "{output}"
    );
    assert!(
      !output.contains("題名") && !output.contains("概要")
    );
  }
  assert_eq!(view.searchable_nodes().len(), 1);
  let mut failed = selected(&doc, &key(13));
  assert_eq!(failed.needed(), [id(2)]);
  failed.provide(id(2), None).unwrap();
  let failed = failed.finish().unwrap();
  assert_eq!(
    failed.diagnostics,
    [Diagnostic {
      node_handle: key(13),
      issue: Issue::Unavailable
    }]
  );
  assert_eq!(failed.formula_failures[0].cell, key(13));
}

#[test]
fn selected_inline_replacement_keeps_remote_image_and_can_be_empty()
 {
  let doc = body(vec![
    line(inline(
      3,
      json!({"kind":"retrieve","document":id(2),
    "target":{"kind":"cell","table":"other00000A","key":"copied0000A"}}),
    )),
    retrieve(5, 3, "section", 0),
  ]);
  let mut reader = selected(&doc, &key(3));
  assert_eq!(reader.needed(), [id(2)]);
  provide(
    &mut reader,
    2,
    Arc::new(
      serde_json::from_str(include_str!(
        "../../../../../tests/fixtures/functions.json"
      ))
      .unwrap(),
    ),
  );
  let view = reader.finish().unwrap();
  assert!(view.diagnostics.is_empty());
  let presentation =
    view.annotated(Default::default()).unwrap();
  assert_eq!(presentation.images.len(), 1);
  assert_eq!(
    view.image_origin(&presentation.images[0].node_handle),
    Some((id(2), "placeIcon0A".into()))
  );
  for format in ["markdown", "html", "text"] {
    let output = view.render(&metadata(), format).unwrap();
    assert!(
      output.contains("北港") && output.contains("帆船"),
      "{output}"
    );
    for excluded in
      ["開始", "末尾", "題名", "概要", "計算できません"]
    {
      assert!(!output.contains(excluded), "{output}");
    }
  }
  let doc = body(vec![line(cell_read(3, 2, 12))]);
  let mut reader = selected(&doc, &key(3));
  assert_eq!(reader.needed(), [id(2)]);
  let mut table = calculation_table(Value::Null);
  table["body"]["rows"][0]["cols"][0]["children"] = json!([]);
  provide(&mut reader, 2, body(vec![table]));
  let view = reader.finish().unwrap();
  assert!(view.diagnostics.is_empty());
  assert!(
    view.markdown(&metadata()).unwrap().trim().is_empty()
  );
  assert!(view.render(&metadata(), "text").unwrap().is_empty());
  assert!(
    view
      .render(&metadata(), "html")
      .unwrap()
      .contains("<body>\n</body>")
  );
  assert!(
    view
      .annotated(Default::default())
      .unwrap()
      .markdown
      .trim()
      .is_empty()
  );
}

#[test]
fn directly_selected_collapse_opens_exactly_one_level_before_reads()
 {
  let inner = json!({"type":"collapse","key":key(10),"title":"内","default_close":true,
    "children":[retrieve(11,3,"section",0)]});
  let doc = body(vec![
    json!({"type":"collapse","key":key(1),"title":"外","default_close":true,
    "children":[retrieve(2,2,"section",0),inner]}),
  ]);
  let purpose = Purpose::Annotated {
    expand_collapses: false,
  };
  let whole = session(&doc, Selection::Document, purpose)
    .unwrap()
    .finish()
    .unwrap();
  assert!(
    whole.annotated(Default::default()).unwrap().collapses[0]
      .omitted
  );
  let mut reader =
    session(&doc, Selection::Node(&key(1)), purpose).unwrap();
  assert_eq!(reader.needed(), [id(2)]);
  provide(&mut reader, 2, body(vec![paragraph(3, "対象")]));
  let view = reader.finish().unwrap();
  let notes = view.annotated(Default::default()).unwrap();
  assert!(notes.markdown.contains("対象"));
  assert_eq!(notes.collapses.len(), 2);
  assert!(
    !notes.collapses[0].omitted && notes.collapses[1].omitted
  );
  let mut inner =
    session(&doc, Selection::Node(&key(10)), purpose).unwrap();
  assert_eq!(inner.needed(), [id(3)]);
  let mut expanded = session(
    &doc,
    Selection::Node(&key(1)),
    Purpose::Annotated {
      expand_collapses: true,
    },
  )
  .unwrap();
  assert_eq!(expanded.needed(), [id(2), id(3)]);
}

#[test]
fn ordered_item_keeps_its_marker_and_ignores_sibling_inputs() {
  let doc = body(vec![json!({
    "type":"list","key":key(1),"ordered":true,"children":[
      {"type":"list_item","key":key(2),"children":[paragraph(3,"本文")]},
      {"type":"list_item","key":key(5),"children":[retrieve(6,2,"section",0)]}
    ]
  })]);
  let view = selected(&doc, &key(2)).finish().unwrap();
  assert_eq!(view.render(&metadata(), "text").unwrap(), "本文");
  assert!(
    view
      .render(&metadata(), "html")
      .unwrap()
      .contains("<ol>")
  );
  assert_eq!(
    view.annotated(Default::default()).unwrap().markdown,
    external::annotated(
      Some(&doc),
      Selection::Node(&key(2)),
      Default::default()
    )
    .unwrap()
    .unwrap()
    .markdown
  );
}

#[test]
fn a_reference_replaced_by_one_collapse_does_not_open_it() {
  let doc = body(vec![node(
    1,
    json!({"kind":"retrieve","document":id(2),
    "target":{"kind":"blocks","parent":key(0),"keys":[key(1)]}}),
  )]);
  let mut reader = session(
    &doc,
    Selection::Node(&key(1)),
    Purpose::Annotated {
      expand_collapses: false,
    },
  )
  .unwrap();
  assert_eq!(reader.needed(), [id(2)]);
  provide(
    &mut reader,
    2,
    body(vec![json!({"type":"collapse","key":key(1),
    "default_close":true,"title":"内","children":[retrieve(2,3,"section",0)]})]),
  );
  let view = reader.finish().unwrap();
  assert!(view.diagnostics.is_empty());
  let notes = view.annotated(Default::default()).unwrap();
  assert_eq!(notes.collapses.len(), 1);
  assert!(notes.collapses[0].omitted);
}
