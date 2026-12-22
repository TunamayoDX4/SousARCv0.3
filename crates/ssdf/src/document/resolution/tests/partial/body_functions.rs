use super::*;

fn manuscript(children: Vec<Value>) -> Arc<Document> {
  Arc::new(
    serde_json::from_value(json!({
      "schema_version":14, "doc-root":section(0,children)
    }))
    .unwrap(),
  )
}

fn output(
  n: usize,
  kind: &str,
  version: u8,
  source: &str,
) -> Value {
  json!({"key":key(n), "name":format!("出力{n}"), "kind":kind,
    "formula":{"language_version":version,"source":source}})
}

fn in_prose(value: Value) -> Value {
  line(
    json!({"type":"inline_function","key":key(3),"outputs":[value]}),
  )
}

fn block(outputs: Vec<Value>) -> Value {
  json!({"type":"block_function","key":key(6),"outputs":outputs})
}

fn input(method: &str) -> String {
  format!(r#"cell_ref(table("{}"), 0, 0).{method}()"#, key(10))
}

#[test]
fn search_uses_regions_but_diagnostics_identify_individual_outputs()
 {
  let source = manuscript(vec![
    in_prose(output(5, "number", 1, "6 * 4")),
    block(vec![
      output(7, "text", 1, r#""成功""#),
      output(8, "number", 1, "1 / 0"),
      output(
        9,
        "number",
        3,
        &format!(
          r#"result("{}", "{}", "number") + 1"#,
          key(3),
          key(5)
        ),
      ),
    ]),
  ]);
  let view = Resolver::for_output(
    id(1),
    String::new(),
    source.clone(),
    Purpose::Search,
  )
  .finish()
  .unwrap();
  let hits = view.searchable_nodes();
  let text: Vec<_> = hits
    .iter()
    .map(|n| (n.key.clone(), n.text.as_str()))
    .collect();
  assert_eq!(
    text,
    [
      (key(0), "見出し0"),
      (key(1), "開始"),
      (key(3), "24"),
      (key(1), "末尾"),
      (key(6), "成功"),
      (key(6), "25"),
    ]
  );
  for hit in hits {
    assert!(!hit.is_reference);
    assert_eq!(hit.anchor, key(0));
    assert!(
      external::node(&source, &hit.key).unwrap().is_some()
    );
  }
  assert_eq!(
    view.formula_failures,
    [FormulaFailure {
      document: id(1),
      node_handle: key(8),
      cell: key(8),
      issue: Issue::Formula,
      message: "0 で割れません",
    }]
  );
  assert_eq!(
    view.diagnostics,
    [Diagnostic {
      node_handle: key(8),
      issue: Issue::Formula
    }]
  );
  for markdown in [
    view.markdown(&Value::Null).unwrap(),
    view
      .annotated(AnnotatedOptions::default())
      .unwrap()
      .markdown,
  ] {
    assert!(markdown.contains("開始24末尾"), "{markdown}");
    assert!(
      markdown.contains("成功") && markdown.contains("25")
    );
    assert!(
      !markdown.contains("result(")
        && !markdown.contains("1 / 0")
    );
    assert!(!markdown.contains("0 で割れません"));
  }
}

fn sections() -> Value {
  node(
    23,
    json!({"kind":"snippet","document":id(2),"mode":"sections",
    "target":{"kind":"heading","key":key(20)}}),
  )
}

fn selected() -> Arc<Document> {
  manuscript(vec![
    section(
      20,
      vec![
        in_prose(output(
          5,
          "number",
          1,
          &format!("{} + 1", input("number")),
        )),
        block(vec![
          output(7, "number", 1, "1 / 0"),
          output(8, "number", 1, &input("number")),
          output(9, "text", 1, r#""独立""#),
        ]),
      ],
    ),
    calculation_table(cell_read(15, 3, 14)),
  ])
}

#[test]
fn copied_regions_use_the_original_tables_and_keep_the_outer_site()
 {
  let blocks = node(
    22,
    json!({"kind":"retrieve","document":id(2),
    "target":{"kind":"blocks","parent":key(20),"keys":[key(1),key(6)]}}),
  );
  let root = body(vec![
    calculation_table(
      json!({"type":"text","key":key(15),"text":"90"}),
    ),
    retrieve(21, 2, "section", 20),
    blocks,
    sections(),
  ]);
  let mut reader = Resolver::new(id(1), String::new(), root);
  assert_eq!(reader.needed(), [id(2)]);
  provide(&mut reader, 2, selected());
  assert_eq!(reader.needed(), [id(3)]);
  provide(
    &mut reader,
    3,
    body(vec![calculation_table(cell_read(15, 4, 14))]),
  );
  // Only cell 14 was read. Cell 12 in that table would require document 4.
  assert!(reader.needed().is_empty());
  let view = reader.finish().unwrap();
  assert_eq!(view.formula_failures.len(), 3);
  let hits = view.searchable_nodes();
  for site in 21..=23 {
    assert!(view.formula_failures.iter().any(
      |f| f.node_handle == key(site)
        && f.document == id(2)
        && f.cell == key(7)
    ));
    for term in ["16", "15", "独立"] {
      assert!(
        hits.iter().any(|h| h.is_reference
          && h.key == key(site)
          && h.anchor == key(0)
          && h.text.contains(term)),
        "{site}: {term}"
      );
    }
  }
  assert!(
    !hits.iter().any(|h| h.text.contains("計算できません"))
  );
  let md = view.markdown(&Value::Null).unwrap();
  assert_eq!(md.matches("開始16末尾").count(), 3, "{md}");
}

#[test]
fn inaccessible_inputs_do_not_hide_independent_siblings_or_leak_into_search()
 {
  let mut reader =
    Resolver::new(id(1), String::new(), body(vec![sections()]));
  assert_eq!(reader.needed(), [id(2)]);
  provide(&mut reader, 2, selected());
  assert_eq!(reader.needed(), [id(3)]);
  reader.provide(id(3), None).unwrap();
  let view = reader.finish().unwrap();
  for output in [5, 8] {
    assert!(view.formula_failures.iter().any(
      |f| f.node_handle == key(23)
        && f.cell == key(output)
        && f.document == id(2)
        && f.issue == Issue::Unavailable
    ));
  }
  let hits = view.searchable_nodes();
  assert!(hits.iter().any(|n| n.text == "独立"));
  assert!(!hits.iter().any(|n| n.text.contains("できません")
    || n.text.contains("cell_ref")));
}

#[test]
fn list_and_inline_copies_keep_remote_image_origins_ruby_and_distinct_keys()
 {
  let mut table = calculation_table(inline(
    15,
    json!({"kind":"retrieve","document":id(3),
    "target":{"kind":"cell","table":"other00000A","key":"copied0000A"}}),
  ));
  table["body"]["rows"][0]["cols"]
    .as_array_mut()
    .unwrap()
    .truncate(1);
  let source = manuscript(vec![
    section(
      20,
      vec![
        in_prose(output(5, "inline", 1, &input("inner"))),
        block(vec![
          output(
            7,
            "blocks",
            3,
            &format!(
              r#"list_of(column(table("{}"), 0))"#,
              key(10)
            ),
          ),
          output(8, "inline", 1, &input("inner")),
        ]),
      ],
    ),
    table,
  ]);
  let mut reader = Resolver::new(
    id(1),
    String::new(),
    body(vec![
      retrieve(21, 2, "section", 20),
      retrieve(22, 2, "section", 20),
    ]),
  );
  assert_eq!(reader.needed(), [id(2)]);
  provide(&mut reader, 2, source);
  assert_eq!(reader.needed(), [id(3)]);
  provide(
    &mut reader,
    3,
    Arc::new(
      serde_json::from_str(include_str!(
        "../../../../../tests/fixtures/functions.json"
      ))
      .unwrap(),
    ),
  );
  let view = reader.finish().unwrap();
  assert!(
    view.diagnostics.is_empty(),
    "{:?}",
    view.diagnostics
  );
  let annotation =
    view.annotated(AnnotatedOptions::default()).unwrap();
  assert_eq!(annotation.images.len(), 6);
  let mut handles = HashSet::new();
  for image in annotation.images {
    assert_eq!(
      view.image_origin(&image.node_handle),
      Some((id(3), "placeIcon0A".into()))
    );
    assert!(handles.insert(image.node_handle));
  }
  let hits = view.searchable_nodes();
  for site in [21, 22] {
    assert_eq!(
      hits
        .iter()
        .filter(|h| h.key == key(site)
          && h.is_reference
          && h.readings.iter().any(|(_, r)| r == "ほくこう"))
        .count(),
      3
    );
  }
  let serialized = serde_json::to_value(&view.display).unwrap();
  for copy in
    serialized["doc-root"]["children"].as_array().unwrap()
  {
    assert_eq!(copy["children"][1]["type"], "list");
    assert_eq!(copy["children"][2]["type"], "paragraph");
  }
}

fn range(other: &Document) -> Value {
  let target = json!({"kind":"range","parent":key(1),
    "start":{"key":key(3),"offset":0},"end":{"key":key(3),"offset":1}});
  let basis = other
    .range_basis(
      id(2),
      &serde_json::from_value(target.clone()).unwrap(),
    )
    .unwrap();
  inline(
    15,
    json!({"kind":"retrieve","document":id(2),"target":target,"basis":basis}),
  )
}

#[test]
fn ordinary_cells_can_read_a_body_range_and_detect_the_return_path()
 {
  for (target, cycle) in [(14, false), (12, true)] {
    let other = manuscript(vec![
      in_prose(output(5, "number", 1, &input("number"))),
      calculation_table(cell_read(15, 1, target)),
    ]);
    let root = body(vec![calculation_table(range(&other))]);
    let view = read(root, other);
    let hits = view.searchable_nodes();
    if cycle {
      assert!(view.formula_failures.iter().any(|f| f.document
        == id(2)
        && f.cell == key(5)
        && f.node_handle == key(15)
        && f.issue == Issue::Cycle));
      assert!(!hits.iter().any(|h| h.is_reference));
    } else {
      assert!(
        view.diagnostics.is_empty(),
        "{:?}",
        view.diagnostics
      );
      assert!(hits.iter().any(|h| h.key == key(15)
        && h.text == "15"
        && h.is_reference));
      assert!(
        hits.iter().any(|h| h.key == key(13) && h.text == "16")
      );
    }
  }
}

#[test]
fn draft_body_output_reads_a_range_and_propagates_its_error() {
  for (formula, field, expected) in [
    ("2 * 9", "text", "19"),
    ("1 / 0", "message", "0 で割れません"),
  ] {
    let other = manuscript(vec![in_prose(output(
      5, "number", 1, formula,
    ))]);
    let root = manuscript(vec![
      in_prose(output(5, "number", 1, "0")),
      calculation_table(range(&other)),
    ]);
    let mut session = Resolver::calculation(
      id(1),
      root.0.clone(),
      Some((key(5), format!("{} + 1", input("number")))),
    )
    .unwrap();
    assert_eq!(session.step().unwrap().needed, [id(2)]);
    provide(&mut session, 2, other.clone());
    let step =
      serde_json::to_value(session.step().unwrap()).unwrap();
    assert_eq!(
      step["evaluation"]["results"][key(5)][field],
      expected
    );
    let view = read(root, other);
    assert!(
      view
        .searchable_nodes()
        .iter()
        .any(|n| n.key == key(3) && n.text == "0")
    );
    if field == "message" {
      assert!(
        view
          .markdown(&Value::Null)
          .unwrap()
          .contains("本文関数を計算できません")
      );
      assert!(view.formula_failures.iter().any(
        |f| f.node_handle == key(15)
          && f.cell == key(5)
          && f.document == id(2)
          && f.message == expected
      ));
    }
  }
}

#[test]
fn preview_reports_failure_only_for_the_selected_list_export() {
  let list = |output_key, column| {
    output(
      output_key,
      "blocks",
      3,
      &format!(
        r#"list_of(column(table("{}"), {column}))"#,
        key(10)
      ),
    )
  };
  let export = |n| {
    json!({
      "id": id(n), "name": format!("一覧{n}"),
      "target": {"kind":"result", "region":key(6), "output":key(n)}
    })
  };
  let source = Arc::new(
    serde_json::from_value(json!({
      "schema_version":14,
      "metadata":{"exports":[export(7),export(8),export(9)]},
      "doc-root":section(0, vec![
        block(vec![list(7,0), list(8,2), list(9,3)]),
        calculation_table(cell_read(15,3,14)),
      ])
    }))
    .unwrap(),
  );
  let import = |n| {
    node(
      n,
      json!({
        "kind":"import", "document":id(2), "export_id":id(n)
      }),
    )
  };
  let mut session = preview(vec![
    import(7),
    import(8),
    import(9),
    retrieve(10, 2, "section", 0),
  ]);
  assert_eq!(session.needed(), [id(2)]);
  provide(&mut session, 2, source);
  assert_eq!(session.needed(), [id(3)]);
  session.provide(id(3), None).unwrap();
  let views = session.step().unwrap().results;
  assert_eq!(views[&key(7)].issue, Some(Issue::Unavailable));
  assert_eq!(views[&key(9)].issue, Some(Issue::Formula));
  assert_eq!(views[&key(8)].issue, None);
  assert!(matches!(
    views[&key(8)].blocks.as_slice(),
    [Block::List { .. }]
  ));
  // The section still contains readable content alongside the failures.
  assert_eq!(views[&key(10)].issue, None);
}

#[test]
fn excerpt_stops_before_unseen_output_dependencies() {
  let mut snippet = sections();
  snippet["ref"]["lines"] = json!(2);
  let visible = format!(
    r#"result("{}", "{}", "number") + 1"#,
    key(6),
    key(19)
  );
  let source = manuscript(vec![
    section(
      20,
      vec![block(vec![
        output(5, "text", 1, r#""""#),
        output(7, "number", 3, &visible),
        output(8, "number", 1, &input("number")),
        output(9, "number", 1, "1 / 0"),
        output(19, "number", 1, "15"),
      ])],
    ),
    calculation_table(cell_read(15, 3, 14)),
  ]);
  let mut reader =
    Resolver::new(id(1), String::new(), body(vec![snippet]));
  assert_eq!(reader.needed(), [id(2)]);
  provide(&mut reader, 2, source);
  // The first nonempty output needs a later sibling, but not document 3.
  assert!(reader.needed().is_empty());
  let view = reader.finish().unwrap();
  assert!(view.diagnostics.is_empty());
  assert!(view.formula_failures.is_empty());
  assert!(
    view.searchable_nodes().iter().any(|n| n.key == key(23)
      && n.is_reference
      && n.text == "16…")
  );
}
