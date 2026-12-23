//! A formula selection must respect the bounds of the outer excerpt,
//! including when a second use of the same value needs the full source.
use super::*;

fn selection(spec: Value) -> Value {
  json!({"type":"block_function","key":key(6),"outputs":[{
    "key":key(7),"kind":"blocks","formula":{"language_version":4,
    "source":"selected().blocks()","input":spec}
  }]})
}

fn manuscript(children: Vec<Value>) -> Value {
  json!({"schema_version":15,"doc-root":section(0, children)})
}

fn document(body: Value) -> Arc<Document> {
  Arc::new(serde_json::from_value(body).unwrap())
}

fn snippet() -> Value {
  node(1, json!({"kind":"snippet","document":id(2)}))
}

fn nested(kind: &str) -> Arc<Document> {
  doc(vec![
    paragraph(4, "本文C"),
    node(1, json!({"kind":kind,"document":id(4)})),
  ])
}

#[test]
fn nested_snippets_and_indexes_never_enter_a_selected_excerpt()
{
  let a = doc(vec![snippet()]);
  for kind in ["snippet", "index"] {
    for imported in [false, true] {
      let mut c =
        serde_json::to_value(nested(kind).as_ref()).unwrap();
      c["metadata"] = json!({"exports":[{"id":id(50),"name":"本文",
        "target":{"kind":"section","key":key(0)}}]});
      let input = if imported {
        json!({"kind":"import","document":id(3),"export_id":id(50)})
      } else {
        retrieve(1, 3, "section", 0)["ref"].clone()
      };
      let b = document(manuscript(vec![selection(input)]));
      for purpose in [
        Purpose::Full,
        Purpose::Search,
        Purpose::Annotated {
          expand_collapses: false,
        },
      ] {
        let mut session = Resolver::for_output(
          id(1),
          "A".into(),
          a.clone(),
          purpose,
        );
        assert_eq!(session.needed(), [id(2)]);
        provide(&mut session, 2, b.clone());
        assert_eq!(session.needed(), [id(3)]);
        provide(&mut session, 3, document(c.clone()));
        assert!(
          session.needed().is_empty(),
          "{kind} {purpose:?}"
        );
        let view = session.finish().unwrap();
        assert!(view.diagnostics.is_empty());
        assert!(
          view
            .markdown(&Value::Null)
            .unwrap()
            .contains("本文C")
        );
        assert!(
          view
            .searchable_nodes()
            .iter()
            .any(|n| n.text == "本文C")
        );
      }
    }
  }
}

#[test]
fn reusing_a_selected_output_in_both_orders_only_expands_the_full_import()
 {
  let direct =
    selection(retrieve(1, 3, "section", 0)["ref"].clone());
  let again = json!({"type":"block_function","key":key(8),"outputs":[{
    "key":key(9),"kind":"blocks","formula":{"language_version":3,
    "source":format!(r#"result("{}", "{}", "blocks")"#,key(6),key(7))}
  }]});
  let mut b = manuscript(vec![direct, again]);
  b["metadata"] = json!({"exports":[{"id":id(50),"name":"再掲",
    "target":{"kind":"result","region":key(8),"output":key(9)}}]});
  let import = node(
    2,
    json!({"kind":"import","document":id(2),"export_id":id(50)}),
  );
  for reverse in [false, true] {
    let mut children = vec![snippet(), import.clone()];
    if reverse {
      children.reverse();
    }
    for missing in [false, true] {
      let mut session =
        Resolver::new(id(1), "A".into(), doc(children.clone()));
      assert_eq!(session.needed(), [id(2)]);
      provide(&mut session, 2, document(b.clone()));
      assert_eq!(session.needed(), [id(3)]);
      provide(&mut session, 3, nested("snippet"));
      assert_eq!(session.needed(), [id(4)]);
      if missing {
        session.provide(id(4), None).unwrap();
      } else {
        provide(
          &mut session,
          4,
          doc(vec![paragraph(4, "朝焼けD")]),
        );
      }
      let view = session.finish().unwrap();
      let hits = view.searchable_nodes();
      assert_eq!(
        hits
          .iter()
          .filter(|n| n.text == "本文C" && n.key == key(1))
          .count(),
        2
      );
      let sites: Vec<_> = hits
        .iter()
        .filter(|n| n.text == "朝焼けD")
        .map(|n| n.key.clone())
        .collect();
      if missing {
        assert!(sites.is_empty());
        assert_eq!(
          view.diagnostics,
          [Diagnostic {
            node_handle: key(2),
            issue: Issue::Unavailable
          }]
        );
      } else {
        assert_eq!(sites, [key(2)]);
        assert!(view.diagnostics.is_empty());
        assert_eq!(
          view
            .markdown(&Value::Null)
            .unwrap()
            .matches("朝焼けD")
            .count(),
          1
        );
      }
    }
  }
}

fn table(rows: Vec<Vec<Value>>, header: bool) -> Value {
  let rows: Vec<_> = rows.into_iter().enumerate().map(|(i, cols)|
    json!({"type":"table_row","key":key(100+i),"cols":cols})).collect();
  let settings = if header {
    json!({"header_position":"first_row"})
  } else {
    json!({})
  };
  json!({"type":"table","header":{"metadata":{"key":key(10)},"settings":settings},"body":{"rows":rows}})
}

fn text_cell(n: usize, text: &str) -> Value {
  json!({"type":"table_cell","key":key(n),"children":[{"type":"text","key":key(n+1),"text":text}]})
}

fn formula_cell(n: usize, source: &str) -> Value {
  json!({"type":"function_cell","key":key(n),"formula":{"language_version":1,"source":source}})
}

fn through_selection(
  lines: usize,
  chars: usize,
  formula: bool,
  body: Value,
) -> Resolver {
  let mut outer = snippet();
  outer["ref"]["lines"] = json!(lines);
  outer["ref"]["chars"] = json!(chars);
  let mut session =
    Resolver::new(id(1), "A".into(), doc(vec![outer]));
  let mut selector = retrieve(1, 3, "section", 0);
  if formula {
    selector = selection(selector["ref"].clone());
  }
  assert_eq!(session.needed(), [id(2)]);
  provide(
    &mut session,
    2,
    document(manuscript(vec![selector])),
  );
  assert_eq!(session.needed(), [id(3)]);
  provide(&mut session, 3, document(manuscript(vec![body])));
  session
}

#[test]
fn no_request_when_earlier_cells_or_prose_spend_the_character_budget()
 {
  let mut reference = retrieve(20, 4, "section", 0);
  reference["type"] = json!("inline_reference");
  reference["ref"]["target"] =
    json!({"kind":"cell","table":key(10),"key":key(14)});
  let cells = table(
    vec![vec![
      formula_cell(12, "40 + 2"),
      json!({"type":"table_cell","key":key(13),"children":[reference]}),
    ]],
    false,
  );
  let prose = json!({"type":"quote","key":key(9),"children":[
    paragraph(12,"AB"), retrieve(20,4,"section",0)
  ]});
  for block in [cells, prose] {
    for formula in [false, true] {
      let mut session =
        through_selection(6, 2, formula, block.clone());
      assert!(session.needed().is_empty(), "formula={formula}");
      let view = session.finish().unwrap();
      assert!(view.diagnostics.is_empty());
      let md = view.markdown(&Value::Null).unwrap();
      assert!(md.contains("4…") || md.contains("A…"), "{md}");
      let mut more =
        through_selection(6, 3, formula, block.clone());
      assert_eq!(more.needed(), [id(4)]);
      more.provide(id(4), None).unwrap();
      assert_eq!(
        more.finish().unwrap().diagnostics[0].issue,
        Issue::Unavailable
      );
    }
  }
}

#[test]
fn a_clipped_table_spends_the_ellipsis_before_the_next_read() {
  let row =
    (0..9).map(|n| text_cell(12 + 2 * n, "A")).collect();
  let block = json!({"type":"quote","key":key(9),"children":[
    table(vec![row], false), retrieve(40,4,"section",0)
  ]});
  for formula in [false, true] {
    let mut clipped =
      through_selection(6, 9, formula, block.clone());
    assert!(clipped.needed().is_empty());
    let view = clipped.finish().unwrap();
    assert!(view.diagnostics.is_empty());
    assert!(
      view.markdown(&Value::Null).unwrap().contains("A…")
    );
    let mut more =
      through_selection(6, 10, formula, block.clone());
    assert_eq!(more.needed(), [id(4)]);
  }
}

#[test]
fn a_new_section_can_reuse_the_same_selection_with_more_characters()
 {
  // The first insertion only has room for the first cell. At the second,
  // the new heading resets the section limit and both cells must be read.
  let direct =
    selection(retrieve(1, 4, "table", 10)["ref"].clone());
  let again = json!({"type":"block_function","key":key(8),"outputs":[{
    "key":key(9),"kind":"blocks","formula":{"language_version":3,
    "source":format!(r#"result("{}", "{}", "blocks")"#,key(6),key(7))}
  }]});
  let mut outer = snippet();
  outer["ref"]["chars"] = json!(4);
  let mut session =
    Resolver::new(id(1), "A".into(), doc(vec![outer]));
  assert_eq!(session.needed(), [id(2)]);
  provide(
    &mut session,
    2,
    doc(vec![retrieve(1, 3, "section", 0)]),
  );
  assert_eq!(session.needed(), [id(3)]);
  provide(
    &mut session,
    3,
    document(manuscript(vec![
      paragraph(2, "AB"),
      direct,
      section(11, vec![again]),
    ])),
  );
  assert_eq!(session.needed(), [id(4)]);
  provide(
    &mut session,
    4,
    document(manuscript(vec![table(
      vec![vec![
        text_cell(12, "XY"),
        formula_cell(14, "6 * 7"),
      ]],
      false,
    )])),
  );
  let view = session.finish().unwrap();
  assert!(view.diagnostics.is_empty());
  let md = view.markdown(&Value::Null).unwrap();
  assert_eq!(md.matches(">42<").count(), 1, "{md}");
}

#[test]
fn only_visible_cells_can_start_a_read_but_dependencies_keep_original_coordinates()
 {
  for formula in [false, true] {
    for read in [false, true] {
      let mut row = vec![if read {
        formula_cell(12, "cell_ref(self, 0, 8).number() + 1")
      } else {
        text_cell(12, "Z")
      }];
      for n in 1..8 {
        row.push(text_cell(12 + 2 * n, "Z"));
      }
      row.push(json!({"type":"table_cell","key":key(50),"children":[
        {"type":"inline_reference","key":key(51),"ref":{"kind":"retrieve","document":id(4),
          "target":{"kind":"cell","table":key(10),"key":key(14)}}}
      ]}));
      let mut session = through_selection(
        10,
        360,
        formula,
        table(vec![row], false),
      );
      if read {
        assert_eq!(session.needed(), [id(4)]);
        provide(
          &mut session,
          4,
          document(manuscript(vec![table(
            vec![vec![formula_cell(14, "3 * 5")]],
            false,
          )])),
        );
      }
      assert!(session.needed().is_empty());
      let view = session.finish().unwrap();
      assert!(view.diagnostics.is_empty());
      let text = view.markdown(&Value::Null).unwrap();
      assert_eq!(text.contains(">16<"), read, "{text}");
    }
  }
}

#[test]
fn selected_table_uses_the_remaining_lines_columns_and_characters()
 {
  for formula in [false, true] {
    for (rows, cols, header, lines, chars, fails) in [
      (1, 8, false, 10, 360, true),
      (1, 9, false, 10, 360, false),
      (5, 1, false, 10, 360, false),
      (5, 1, true, 10, 360, true),
      (6, 1, true, 10, 360, false),
      (2, 1, false, 3, 360, false),
      (2, 1, false, 4, 360, true),
      (2, 1, false, 4, 2, false),
      (1, 2, false, 4, 2, false),
      (1, 2, false, 4, 3, true),
    ] {
      let cells = (0..rows)
        .map(|r| {
          (0..cols)
            .map(|c| {
              let n = 12 + (r * cols + c) * 2;
              if r + 1 == rows && c + 1 == cols {
                formula_cell(n, "1 / 0")
              } else if header && r == 0 {
                text_cell(n, "題")
              } else {
                text_cell(n, "AB")
              }
            })
            .collect()
        })
        .collect();
      let mut session = through_selection(
        lines,
        chars,
        formula,
        table(cells, header),
      );
      assert!(session.needed().is_empty());
      let view = session.finish().unwrap();
      assert_eq!(
        view
          .diagnostics
          .iter()
          .any(|d| d.issue == Issue::Formula),
        fails,
        "{rows}x{cols}, header={header} lines={lines} chars={chars} formula={formula}"
      );
      if !fails {
        assert!(view.diagnostics.is_empty());
        assert!(
          view.markdown(&Value::Null).unwrap().contains("A")
        );
      }
    }
  }
}
