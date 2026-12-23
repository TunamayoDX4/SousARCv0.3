use super::*;

mod body_functions;
mod inputs;
mod selection;

fn body(children: Vec<Value>) -> Arc<Document> {
  Arc::new(serde_json::from_value(json!({"schema_version":13,"doc-root":section(0,children)})).unwrap())
}

fn inline(n: usize, spec: Value) -> Value {
  json!({"type":"inline_reference","key":key(n),"ref":spec})
}

fn line(child: Value) -> Value {
  let mut p = paragraph(1, "開始");
  p["children"].as_array_mut().unwrap().extend([
    child,
    json!({"type":"text","key":key(4),"text":"末尾"}),
  ]);
  p
}

fn dataset(age: &str) -> Value {
  let mut data: Value = serde_json::from_str(include_str!(
    "../../../../tests/fixtures/table-functions.json"
  ))
  .unwrap();
  data["doc-root"]["children"][0]["body"]["rows"][1]["cols"]
    [1]["children"][0]["children"][0]["text"] = json!(age);
  data
}

fn read(root: Arc<Document>, other: Arc<Document>) -> Resolved {
  let mut reader = Resolver::new(id(1), "A".into(), root);
  assert_eq!(reader.needed(), [id(2)]);
  provide(&mut reader, 2, other);
  reader.finish().unwrap()
}

#[test]
fn selection_matches_in_native_and_web_and_stale_text_disappears()
 {
  let other = body(vec![paragraph(5, "北👨‍👩‍👦風の町")]);
  let target = json!({"kind":"range","parent":key(5),"start":{"key":key(6),"offset":1},"end":{"key":key(6),"offset":3}});
  let basis = other
    .range_basis(
      id(2),
      &serde_json::from_value(target.clone()).unwrap(),
    )
    .unwrap();
  let insertion = inline(
    3,
    json!({"kind":"retrieve","document":id(2),"target":target,"basis":basis}),
  );
  let document = body(vec![line(insertion.clone())]);
  let serialized = sousarc_roundtrip(&document);
  assert!(
    !serde_json::to_string(&serialized)
      .unwrap()
      .contains("風")
  );
  assert_eq!(
    crate::searchable_nodes(&serialized)
      .iter()
      .map(|n| &*n.text)
      .collect::<Vec<_>>(),
    ["見出し0", "開始", "末尾"]
  );
  let view = read(document.clone(), other.clone());
  let md = view.markdown(&json!({})).unwrap();
  assert!(md.contains("開始👨‍👩‍👦風末尾"), "{md}");
  let hits = view.searchable_nodes();
  assert_eq!(hits.iter().filter(|n| n.is_reference).count(), 1);
  assert!(hits.iter().any(|n| n.is_reference
    && n.text == "👨‍👩‍👦風"
    && n.key == key(3)
    && n.anchor == key(0)));
  assert_eq!(view.sources[0].anchor, Some(key(0)));
  let mut preview = Resolver::preview(
    id(1),
    document.0.clone(),
    serde_json::from_value(json!([insertion])).unwrap(),
  )
  .unwrap();
  assert_eq!(preview.step().unwrap().needed, [id(2)]);
  provide(&mut preview, 2, other);
  let results =
    serde_json::to_value(preview.step().unwrap().results)
      .unwrap();
  assert_eq!(results[key(3)]["inlines"][0]["text"], "👨‍👩‍👦風");
  assert_eq!(results[key(3)]["anchor"], key(5));
  for replacement in
    ["東👨‍👩‍👦風の町", "北👨‍👩‍👦風の町北👨‍👩‍👦風の町", "北"]
  {
    let view = read(
      document.clone(),
      body(vec![paragraph(5, replacement)]),
    );
    assert_eq!(view.diagnostics[0].issue, Issue::Reselect);
    assert!(!view.markdown(&json!({})).unwrap().contains("風"));
    assert!(
      !view.searchable_nodes().iter().any(|n| n.is_reference)
    );
  }
}

fn sousarc_roundtrip(doc: &Document) -> Document {
  crate::decode_named(&crate::encode(doc).unwrap()).unwrap()
}

#[test]
fn row_rectangle_and_row_snippet_use_the_original_formula_context()
 {
  let row = json!({"kind":"row","table":"report0000A","keys":["Cell000031A"]});
  let rect = json!({"kind":"rect","table":"report0000A","width":1,"height":1,
    "owners":[{"key":"totalCell0A","row":0,"col":0,"rowspan":1,"colspan":1}]});
  let other: Document =
    serde_json::from_value(dataset("24")).unwrap();
  let root = body(vec![
    node(
      1,
      json!({"kind":"retrieve","document":id(2),"target":row}),
    ),
    node(
      2,
      json!({"kind":"retrieve","document":id(2),"target":rect}),
    ),
    node(
      3,
      json!({"kind":"snippet","document":id(2),"target":row,"mode":"full"}),
    ),
  ]);
  let view = read(root, Arc::new(other));
  assert!(
    view.diagnostics.is_empty(),
    "{:?}",
    view.diagnostics
  );
  let md = view.markdown(&json!({})).unwrap();
  assert_eq!(md.matches(">72<").count(), 3, "{md}");
  assert_eq!(md.matches(">21<").count(), 2, "{md}");
  assert!(!md.contains("Beryl") && !md.contains("未登録"));
  let hits = view.searchable_nodes();
  for n in 1..=3 {
    assert!(hits.iter().any(|h| h.is_reference
      && h.key == key(n)
      && h.text == "72"));
  }
}

fn import(n: usize) -> Value {
  inline(
    n,
    json!({"kind":"import","document":id(2),"export_id":id(3)}),
  )
}

#[test]
fn typed_insertion_checks_export_kind_and_never_reveals_denied_titles()
 {
  let root = body(vec![line(import(3))]);
  let view = read(
    root.clone(),
    Arc::new(serde_json::from_value(dataset("24")).unwrap()),
  );
  assert_eq!(view.diagnostics[0].issue, Issue::Incompatible);
  let mut session = Resolver::new(id(1), "A".into(), root);
  assert_eq!(session.needed(), [id(2)]);
  session.provide(id(2), None).unwrap();
  let view = session.finish().unwrap();
  assert!(view.sources.is_empty());
  assert_eq!(view.diagnostics[0].issue, Issue::Unavailable);
  assert!(
    !view
      .markdown(&json!({}))
      .unwrap()
      .contains(&id(2).to_string())
  );
}

fn cell_read(n: usize, d: usize, cell: usize) -> Value {
  inline(
    n,
    json!({"kind":"retrieve","document":id(d),"target":{"kind":"cell","table":key(10),"key":key(cell)}}),
  )
}

fn calculation_table(input: Value) -> Value {
  json!({"type":"table","header":{"metadata":{"key":key(10)},"settings":{}},
  "body":{"rows":[{"type":"table_row","key":key(11),"cols":[
    {"type":"table_cell","key":key(12),"children":[input]},
    {"type":"function_cell","key":key(13),"formula":{"language_version":1,"source":"cell_ref(self, 0, 0).number() + 1"}},
    {"type":"function_cell","key":key(14),"formula":{"language_version":1,"source":"3 * 5"}}
  ]}]}})
}

fn total(age: &str) -> Arc<Document> {
  let mut data = dataset(age);
  data["schema_version"] = json!(13);
  data["metadata"]["exports"][0]["target"] = json!({"kind":"cell","table":"report0000A","key":"totalCell0A"});
  Arc::new(serde_json::from_value(data).unwrap())
}

#[test]
fn calculation_session_evaluates_a_local_draft_without_saving()
{
  let document = body(vec![calculation_table(
    json!({"type":"text","key":key(15),"text":"9"}),
  )]);
  let mut session = Resolver::calculation(
    id(1),
    document.0.clone(),
    Some((key(13), "5 + 6".into())),
  )
  .unwrap();
  let step =
    serde_json::to_value(session.step().unwrap()).unwrap();
  assert_eq!(
    step["evaluation"]["results"][key(13)]["text"],
    "11"
  );
}

#[test]
fn refreshed_inline_cell_is_shared_with_dependent_formulas() {
  let document =
    body(vec![line(import(3)), calculation_table(import(15))]);
  for (age, sum, result) in
    [("24", "72", "73"), ("25", "73", "74")]
  {
    let view = read(document.clone(), total(age));
    assert!(
      view.diagnostics.is_empty(),
      "{:?}",
      view.diagnostics
    );
    let hits = view.searchable_nodes();
    assert!(hits.iter().any(|n| n.key == key(13)
      && n.text == result
      && !n.is_reference));
    assert_eq!(
      hits
        .iter()
        .filter(|n| n.is_reference && n.text == sum)
        .count(),
      2
    );
    let mut session =
      Resolver::calculation(id(1), document.0.clone(), None)
        .unwrap();
    assert_eq!(session.step().unwrap().needed, [id(2)]);
    provide(&mut session, 2, total(age));
    let step =
      serde_json::to_value(session.step().unwrap()).unwrap();
    assert_eq!(
      step["evaluation"]["results"][key(13)]["text"],
      result
    );
  }
}

#[test]
fn remote_formula_reads_just_its_dependencies_and_stops_mixed_cycles()
 {
  let root =
    body(vec![calculation_table(cell_read(15, 2, 12))]);
  for (target, cycle) in [(13, true), (14, false)] {
    let other =
      body(vec![calculation_table(cell_read(15, 1, target))]);
    let view = read(root.clone(), other);
    let nodes = view.searchable_nodes();
    assert!(
      nodes.iter().any(|n| n.key == key(14) && n.text == "15")
    );
    if cycle {
      assert!(
        view
          .diagnostics
          .iter()
          .any(|d| d.node_handle == key(15)
            && d.issue == Issue::Cycle),
        "{:?}",
        view.diagnostics
      );
      assert!(
        view
          .formula_failures
          .iter()
          .any(|f| f.document == id(1)
            && f.cell == key(13)
            && f.issue == Issue::Cycle)
      );
    } else {
      assert!(
        view.diagnostics.is_empty(),
        "{:?}",
        view.diagnostics
      );
      assert!(
        nodes
          .iter()
          .any(|n| n.key == key(13) && n.text == "16")
      );
    }
  }
}

#[test]
fn a_visible_formula_requests_inputs_outside_the_selection_only_when_read()
 {
  let root = body(vec![line(cell_read(3, 2, 13))]);
  let middle =
    body(vec![calculation_table(cell_read(15, 3, 14))]);
  let mut reader = Resolver::new(id(1), "A".into(), root);
  assert_eq!(reader.needed(), [id(2)]);
  provide(&mut reader, 2, middle.clone());
  assert_eq!(reader.needed(), [id(3)]);
  provide(
    &mut reader,
    3,
    body(vec![calculation_table(cell_read(15, 4, 14))]),
  );
  assert!(reader.needed().is_empty());
  let view = reader.finish().unwrap();
  assert!(
    view
      .markdown(&json!({}))
      .unwrap()
      .contains("開始16末尾")
  );
  let independent = body(vec![line(cell_read(3, 2, 14))]);
  let view = read(independent, middle);
  assert!(
    view
      .markdown(&json!({}))
      .unwrap()
      .contains("開始15末尾")
  );
}

#[test]
fn nested_preview_uses_the_unsaved_formula_in_the_root() {
  let document =
    body(vec![calculation_table(cell_read(15, 2, 12))]);
  let other =
    body(vec![calculation_table(cell_read(15, 1, 13))]);
  let mut session = Resolver::calculation(
    id(1),
    document.0.clone(),
    Some((key(13), "7".into())),
  )
  .unwrap();
  let step =
    serde_json::to_value(session.step().unwrap()).unwrap();
  assert_eq!(
    step["evaluation"]["results"][key(13)]["text"],
    "7"
  );
  let mut session = Resolver::calculation(
    id(1),
    document.0.clone(),
    Some((key(13), "cell_ref(self, 0, 0).number()".into())),
  )
  .unwrap();
  assert_eq!(session.needed(), [id(2)]);
  provide(&mut session, 2, other);
  let step =
    serde_json::to_value(session.step().unwrap()).unwrap();
  assert_eq!(
    step["evaluation"]["results"][key(13)]["message"],
    Issue::Cycle.message()
  );
}

#[test]
fn an_inner_copy_of_a_remote_image_keeps_the_authorized_handle()
{
  let doc: Value = serde_json::from_str(include_str!(
    "../../../../tests/fixtures/functions.json"
  ))
  .unwrap();
  let mut table = calculation_table(inline(
    15,
    json!({"kind":"retrieve","document":id(2),"target":{"kind":"cell","table":"other00000A","key":"copied0000A"}}),
  ));
  table["body"]["rows"][0]["cols"][1]["formula"]["source"] =
    json!("cell_ref(self, 0, 0).inner()");
  let view = read(
    body(vec![table]),
    Arc::new(serde_json::from_value(doc).unwrap()),
  );
  let annotation =
    view.annotated(AnnotatedOptions::default()).unwrap();
  assert_eq!(annotation.images.len(), 2);
  for image in annotation.images {
    assert_eq!(
      view.image_origin(&image.node_handle),
      Some((id(2), "placeIcon0A".into()))
    );
  }
}

#[test]
fn nested_formula_dependencies_use_one_bounded_path() {
  let make = |n| {
    let mut table = calculation_table(cell_read(15, n + 1, 35));
    let cols =
      table["body"]["rows"][0]["cols"].as_array_mut().unwrap();
    cols.truncate(2);
    for i in 1..16 {
      cols.push(json!({"type":"function_cell","key":key(20+i),"formula":{"language_version":1,
        "source":format!("cell_ref(self, 0, {i}).number() + 1")}}));
    }
    body(vec![table])
  };
  let mut reader = Resolver::new(id(1), "A".into(), make(1));
  let mut supplied = 1;
  while let Some(dep) = reader.needed().first() {
    supplied += 1;
    assert_eq!(*dep, id(supplied));
    assert!(supplied <= 17);
    provide(&mut reader, supplied, make(supplied));
  }
  let view = reader.finish().unwrap();
  assert!(view.limited());
}

#[test]
fn copied_row_uses_authored_reference_keys_for_cycles() {
  // The first reference gets display key 5 in the copy. Key 5 in
  // the source is a different reference, read through the formula.
  let mut table = calculation_table(cell_read(15, 2, 13));
  let cols =
    table["body"]["rows"][0]["cols"].as_array_mut().unwrap();
  cols[1]["formula"]["source"] =
    json!("cell_ref(self, 0, 3).number() + 1");
  cols.push(json!({"type":"table_cell","key":key(16),"children":[cell_read(5, 2, 14)]}));
  let row = node(
    1,
    json!({"kind":"retrieve","document":id(2),
    "target":{"kind":"row","table":key(10),"keys":[key(11)]}}),
  );
  let mut preview = Resolver::preview(
    id(1),
    body(vec![]).0.clone(),
    serde_json::from_value(json!([row])).unwrap(),
  )
  .unwrap();
  let view = read(body(vec![row]), body(vec![table.clone()]));
  assert!(
    view.diagnostics.is_empty(),
    "{:?}",
    view.diagnostics
  );
  let md = view.markdown(&Value::Null).unwrap();
  assert_eq!(md.matches(">16<").count(), 2, "{md}");

  // Preview does not reserve the insertion key, so the copy gets 4.
  table["body"]["rows"][0]["cols"][3]["children"][0] =
    cell_read(4, 2, 14);
  assert_eq!(preview.needed(), [id(2)]);
  provide(&mut preview, 2, body(vec![table.clone()]));
  let views =
    serde_json::to_value(preview.step().unwrap().results)
      .unwrap();
  let first =
    &views[key(1)]["blocks"][0]["body"]["rows"][0]["cols"][0];
  assert_eq!(first["children"][0]["text"], "16");

  table["body"]["rows"][0]["cols"][3]["children"][0] =
    cell_read(5, 2, 12);
  let view = read(
    body(vec![retrieve(1, 2, "table", 10)]),
    body(vec![table]),
  );
  assert_eq!(view.diagnostics[0].issue, Issue::Cycle);
}

#[test]
fn incompatible_inline_import_does_not_follow_the_replacement_block()
 {
  let mut data = dataset("24");
  data["schema_version"] = json!(13);
  data["doc-root"]["children"][1] =
    calculation_table(cell_read(15, 3, 14));
  data["metadata"]["exports"][0]["target"] =
    json!({"kind":"table","key":key(10)});
  let mut session = Resolver::new(
    id(1),
    String::new(),
    body(vec![line(import(3))]),
  );
  assert_eq!(session.needed(), [id(2)]);
  provide(
    &mut session,
    2,
    Arc::new(serde_json::from_value(data).unwrap()),
  );
  assert_eq!(session.needed(), Vec::<Uuid>::new());
  let view = session.finish().unwrap();
  assert_eq!(view.diagnostics[0].issue, Issue::Incompatible);
}

#[test]
fn row_snippet_reads_only_visible_cells_and_their_dependencies()
{
  let row = node(
    1,
    json!({"kind":"snippet","document":id(2),"lines":1,
    "target":{"kind":"row","table":key(10),"keys":[key(11),key(21)]}}),
  );
  let mut table = calculation_table(
    json!({"type":"text","key":key(15),"text":"4"}),
  );
  let rows = table["body"]["rows"].as_array_mut().unwrap();
  rows[0]["cols"][1]["formula"]["source"] =
    json!("cell_ref(self, 1, 0).number() + 1");
  rows.push(json!({"type":"table_row","key":key(21),"cols":[
    {"type":"table_cell","key":key(22),"children":[cell_read(25, 3, 14)]},
    {"type":"function_cell","key":key(23),"formula":{"language_version":1,"source":"1 / 0"}},
    {"type":"table_cell","key":key(24),"children":[cell_read(26, 4, 14)]}
  ]}));
  let mut reader =
    Resolver::new(id(1), String::new(), body(vec![row]));
  assert_eq!(reader.needed(), [id(2)]);
  provide(&mut reader, 2, body(vec![table]));
  assert_eq!(reader.needed(), [id(3)]);
  provide(
    &mut reader,
    3,
    body(vec![calculation_table(cell_read(15, 5, 14))]),
  );
  let view = reader.finish().unwrap();
  assert!(
    view.diagnostics.is_empty(),
    "{:?}",
    view.diagnostics
  );
  assert!(view.formula_failures.is_empty());
  let md = view.markdown(&Value::Null).unwrap();
  assert!(md.contains(">16<") && md.contains(">15…<"), "{md}");
}

#[test]
fn snippet_does_not_report_a_ninth_column_formula_failure() {
  let mut table = calculation_table(
    json!({"type":"text","key":key(15),"text":"4"}),
  );
  let cols =
    table["body"]["rows"][0]["cols"].as_array_mut().unwrap();
  // A single merged owner and its dummy run occupy columns 3–8.
  cols[2]["colspan"] = json!(6);
  cols.push(json!({"type":"dummy","count":5}));
  cols.push(json!({"type":"function_cell","key":key(25),
    "formula":{"language_version":1,"source":"1 / 0"}}));
  let snippet = node(
    1,
    json!({"kind":"snippet","document":id(2),
    "target":{"kind":"table","key":key(10)}}),
  );
  let view = read(body(vec![snippet]), body(vec![table]));
  assert!(
    view.formula_failures.is_empty(),
    "{:?}",
    view.formula_failures
  );
  assert!(view.diagnostics.is_empty());
}

#[test]
fn snippet_treats_crlf_as_one_line_break_in_text_and_search() {
  for keep in [true, false] {
    let excerpt = |breaks: &str| {
      let source =
        body(vec![paragraph(5, &format!("甲{breaks}乙"))]);
      let snippet = node(
        1,
        json!({
          "kind":"snippet","document":id(2),"lines":3,"keep_breaks":keep
        }),
      );
      let view = read(body(vec![snippet]), source);
      let text: Vec<_> = view
        .searchable_nodes()
        .into_iter()
        .filter(|n| n.is_reference)
        .map(|n| n.text)
        .collect();
      (view.markdown(&Value::Null).unwrap(), text)
    };
    let expected = excerpt("\n");
    assert!(expected.0.contains('乙'));
    for breaks in ["\r\n", "\r", "\u{2028}", "\u{2029}"] {
      assert_eq!(excerpt(breaks), expected);
    }
  }
}

#[test]
fn snippet_formula_error_cannot_hide_unrelated_authored_text() {
  let mut table = calculation_table(
    json!({"type":"text","key":key(15),"text":"4"}),
  );
  table["body"]["rows"][0]["cols"][1]["formula"]["source"] =
    json!("1 / 0");
  // The failure is hidden at display key 6, which also happens to
  // be the original key of the text in the next paragraph.
  let source = body(vec![table, paragraph(5, "独立した段落")]);
  let snippet =
    node(1, json!({"kind":"snippet","document":id(2)}));
  let view = read(body(vec![snippet]), source);
  assert_eq!(view.formula_failures.len(), 1);
  assert_eq!(view.formula_failures[0].cell, key(13));
  let md = view.markdown(&Value::Null).unwrap();
  assert!(md.contains("独立した段落"), "{md}");
  assert!(
    view
      .searchable_nodes()
      .iter()
      .any(|n| n.is_reference && n.text == "独立した段落")
  );
}

#[test]
fn linked_formulas_keep_each_input_error_cause() {
  let mut table = calculation_table(cell_read(15, 2, 13));
  let cols =
    table["body"]["rows"][0]["cols"].as_array_mut().unwrap();
  cols[2]["formula"] = json!({"language_version":2,
    "source":r#"if_missing(lookup_row(self, 3, "x", 0).number(), -1)"#});
  cols.push(json!({"type":"table_cell","key":key(16),"children":[cell_read(17, 2, 14)]}));
  let root = body(vec![table]);
  let mut other = calculation_table(
    json!({"type":"text","key":key(15),"text":"x"}),
  );
  other["body"]["rows"][0]["cols"][2]["formula"]["source"] =
    json!("1 / 0");
  let source = body(vec![other]);
  let view = read(root.clone(), source.clone());
  let mut session =
    Resolver::calculation(id(1), root.0.clone(), None).unwrap();
  assert_eq!(session.needed(), [id(2)]);
  provide(&mut session, 2, source);
  let result =
    serde_json::to_value(session.step().unwrap()).unwrap();
  for (cell, cause) in
    [(13, "数値に変換できません"), (14, "0 で割れません")]
  {
    assert_eq!(
      result["evaluation"]["results"][key(cell)]["message"],
      cause
    );
    for site in [cell, if cell == 13 { 15 } else { 17 }] {
      assert!(view.formula_failures.iter().any(|f| f.document
        == id(2)
        && f.node_handle == key(site)
        && f.cell == key(cell)
        && f.issue == Issue::Formula
        && f.message == cause));
    }
    // Detailed evaluator errors are not injected into external prose.
    assert!(
      !view.markdown(&Value::Null).unwrap().contains(cause)
    );
  }
}
