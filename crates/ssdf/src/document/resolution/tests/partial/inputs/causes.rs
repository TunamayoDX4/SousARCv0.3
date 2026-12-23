use super::*;

fn number(n: usize, source: &str) -> Value {
  json!({"key":key(n),"name":format!("値{n}"),"kind":"number",
    "formula":{"language_version":3,"source":source}})
}

fn exported(outputs: Vec<Value>) -> Arc<Document> {
  let mut doc = wire(vec![block(outputs)]);
  doc["metadata"] = json!({"exports":[{"id":id(50),"name":"合計",
    "target":{"kind":"result","region":key(6),"output":key(7)}}]});
  Arc::new(serde_json::from_value(doc).unwrap())
}

fn next(n: usize) -> Value {
  json!({"kind":"import","document":id(n),"export_id":id(50)})
}

fn result() -> String {
  format!(
    r#"123 + result("{}", "{}", "number")"#,
    key(6),
    key(8)
  )
}

#[test]
fn ordinary_and_computed_reads_follow_the_same_authored_error()
{
  let root = manuscript(vec![
    json!({"type":"paragraph","key":key(20),"children":[inline(21,import())]}),
    prose(output(
      5,
      "number",
      "selected().number() / 0",
      import(),
    )),
    using_cell(),
    block(vec![
      number(7, &result()),
      output(8, "number", "selected().number() + 1", import()),
    ]),
  ]);
  for (source, doc, cell) in [
    (source_output("1 / 0", "number"), 2, 7),
    (
      exported(vec![number(7, &result()), number(8, "1 / 0")]),
      2,
      8,
    ),
    (
      exported(vec![output(
        7,
        "number",
        "selected().number() + 1",
        next(3),
      )]),
      3,
      7,
    ),
  ] {
    let mut reader =
      Resolver::new(id(1), String::new(), root.clone());
    assert_eq!(reader.needed(), [id(2)]);
    provide(&mut reader, 2, source);
    if doc == 3 {
      assert_eq!(reader.needed(), [id(3)]);
      provide(&mut reader, 3, source_output("1 / 0", "number"));
    }
    let view = reader.finish().unwrap();
    let failures = &view.formula_failures;
    assert_eq!(failures.len(), 5);
    for (f, site) in failures.iter().zip([21, 5, 13, 7, 8]) {
      assert_eq!(f.node_handle, key(site));
      assert_eq!(
        (f.document, &f.cell),
        (id(doc), &key(cell)),
        "{f:?}"
      );
      assert_eq!(f.message, "0 で割れません");
    }
  }
  let view = read(root.clone(), source_output("72", "number"));
  assert_eq!(view.formula_failures.len(), 1);
  let f = &view.formula_failures[0];
  assert_eq!((f.document, &f.cell), (id(1), &key(5)));
  assert!(view.markdown(&Value::Null).unwrap().contains("73"));
  let view = read(root, source_output(r#""非数""#, "text"));
  assert_eq!(view.formula_failures.len(), 4);
  for f in &view.formula_failures {
    assert_eq!((f.document, &f.cell), (id(1), &f.node_handle));
    assert_eq!(f.message, "数値に変換できません");
  }
}

#[test]
fn scans_and_cached_ordinary_cells_keep_external_causes() {
  for ordinary in [true, false] {
    let table = if ordinary {
      calculation_table(inline(15, import()))
    } else {
      using_cell()
    };
    let col = usize::from(!ordinary);
    let sum =
      format!(r#"sum(column(table("{}"), {col}))"#, key(10));
    let lookup = format!(
      r#"lookup_row(table("{}"), {col}, "x", 0).number()"#,
      key(10)
    );
    let cell = format!(
      r#"cell_ref(table("{}"), 0, {col}).number()"#,
      key(10)
    );
    let root = manuscript(vec![
      table,
      block(vec![
        number(7, &sum),
        number(8, &sum),
        number(9, &lookup),
        number(16, &cell),
      ]),
    ]);
    let view = read(root, source_output("1 / 0", "number"));
    assert_eq!(
      view.formula_failures.len(),
      if ordinary { 6 } else { 5 }
    );
    for f in view.formula_failures {
      assert_eq!(
        (f.document, &f.cell),
        (id(2), &key(7)),
        "{f:?}"
      );
    }
  }
}

#[test]
fn selected_blocks_retain_each_failure_in_both_orders() {
  for purpose in [Purpose::Full, Purpose::Search] {
    for reverse in [false, true] {
      for end in [17, 18, 0] {
        let root = manuscript(vec![
          block(vec![output(
            7,
            "blocks",
            "selected().blocks()",
            retrieve(1, 2, "section", 0)["ref"].clone(),
          )]),
          paragraph(20, "独立"),
        ]);
        let mut reader = Resolver::for_output(
          id(1),
          String::new(),
          root,
          purpose,
        );
        let mut children = vec![
          block(vec![number(7, "1 / 0"), number(8, "2 / 0")]),
          line(inline(3, next(3))),
        ];
        if reverse {
          children.reverse();
        }
        assert_eq!(reader.needed(), [id(2)]);
        provide(&mut reader, 2, manuscript(children));
        if end == 0 {
          assert_eq!(reader.needed(), [id(3)]);
          reader.provide(id(3), None).unwrap();
        } else {
          for n in 3..=17 {
            assert_eq!(reader.needed(), [id(n)]);
            provide(
              &mut reader,
              n,
              if n == end {
                source_output("72", "number")
              } else {
                exported(vec![output(
                  7,
                  "number",
                  "selected().number() + 1",
                  next(n + 1),
                )])
              },
            );
          }
        }
        let view = reader.finish().unwrap();
        assert_eq!(view.limited(), end == 18);
        assert_eq!(
          view
            .diagnostics
            .iter()
            .any(|d| d.issue == Issue::Unavailable),
          end == 0
        );
        for cell in [7, 8] {
          assert!(
            view.formula_failures.iter().any(|f| f.document
              == id(2)
              && f.cell == key(cell)
              && f.node_handle == key(7)
              && f.message == "0 で割れません"),
            "{:?}",
            view.formula_failures
          );
        }
        assert!(
          view
            .searchable_nodes()
            .iter()
            .any(|n| n.text == "独立")
        );
      }
    }
  }
}

#[test]
fn denied_selection_identifies_the_last_readable_input_binding()
{
  let root = manuscript(vec![block(vec![
    number(7, &result()),
    output(8, "number", "selected().number()", import()),
  ])]);
  let mut reader = Resolver::new(id(1), String::new(), root);
  assert_eq!(reader.needed(), [id(2)]);
  reader.provide(id(2), None).unwrap();
  let view = reader.finish().unwrap();
  assert_eq!(view.formula_failures.len(), 2);
  for (f, site) in view.formula_failures.iter().zip([7, 8]) {
    assert_eq!(f.node_handle, key(site));
    assert_eq!(f.issue, Issue::Unavailable);
    assert_eq!((f.document, &f.cell), (id(1), &key(8)));
  }
}

#[test]
fn verified_ranges_and_cells_keep_the_original_formula_through_another_document()
 {
  let mut table = using_cell();
  table["body"]["rows"][0]["cols"][1]["formula"]["input"] =
    next(3);
  let middle = manuscript(vec![
    prose(output(5, "number", "selected().number()", next(3))),
    table,
  ]);
  let target = json!({"kind":"range","parent":key(1),
    "start":{"key":key(3),"offset":0},"end":{"key":key(3),"offset":1}});
  let basis = middle
    .range_basis(
      id(2),
      &serde_json::from_value(target.clone()).unwrap(),
    )
    .unwrap();
  let range = json!({"kind":"retrieve","document":id(2),"target":target,"basis":basis});
  for input in [range, cell_read(2, 2, 13)["ref"].clone()] {
    let root = manuscript(vec![
      line(inline(3, input.clone())),
      block(vec![output(
        7,
        "number",
        "selected().number()",
        input,
      )]),
    ]);
    let mut reader = Resolver::new(id(1), String::new(), root);
    assert_eq!(reader.needed(), [id(2)]);
    provide(&mut reader, 2, middle.clone());
    assert_eq!(reader.needed(), [id(3)]);
    provide(&mut reader, 3, source_output("1 / 0", "number"));
    let view = reader.finish().unwrap();
    assert_eq!(view.formula_failures.len(), 2);
    for (f, site) in view.formula_failures.iter().zip([3, 7]) {
      assert_eq!(f.node_handle, key(site));
      assert_eq!((f.document, &f.cell), (id(3), &key(7)));
    }
  }
}
