//! Selections attached to formula cells and individual outputs, SSDF v15.
use super::*;
use std::collections::BTreeMap;

fn wire(children: Vec<Value>) -> Value {
  json!({"schema_version":15,"doc-root":section(0, children)})
}

fn manuscript(children: Vec<Value>) -> Arc<Document> {
  Arc::new(serde_json::from_value(wire(children)).unwrap())
}

fn output(
  n: usize,
  kind: &str,
  source: &str,
  input: Value,
) -> Value {
  json!({"key":key(n),"name":format!("値{n}"),"kind":kind,
    "formula":{"language_version":4,"source":source,"input":input}})
}

fn block(outputs: Vec<Value>) -> Value {
  json!({"type":"block_function","key":key(6),"outputs":outputs})
}

fn prose(o: Value) -> Value {
  line(
    json!({"type":"inline_function","key":key(3),"outputs":[o]}),
  )
}

fn import() -> Value {
  json!({"kind":"import","document":id(2),"export_id":id(50)})
}

fn source_output(source: &str, kind: &str) -> Arc<Document> {
  let mut doc = wire(vec![block(vec![
    json!({"key":key(7),"kind":kind,"formula":{"language_version":1,"source":source}}),
  ])]);
  doc["metadata"] = json!({"exports":[{"id":id(50),"name":"合計",
    "target":{"kind":"result","region":key(6),"output":key(7)}}]});
  Arc::new(serde_json::from_value(doc).unwrap())
}

fn using_cell() -> Value {
  let mut table = calculation_table(
    json!({"type":"text","key":key(15),"text":"5"}),
  );
  table["body"]["rows"][0]["cols"][1]["formula"] = json!({
    "language_version":4,"source":"selected().number() + 1","input":import()
  });
  table
}

#[test]
fn snapshots_recompute_cell_and_body_without_intermediate_cells()
 {
  let doc = manuscript(vec![
    prose(output(
      5,
      "number",
      "selected().number() + 1",
      import(),
    )),
    using_cell(),
    block(vec![output(
      7,
      "number",
      "selected().number() + selected().number()",
      import(),
    )]),
  ]);
  let mut sites = vec![];
  doc.visit_references(|a, k, s| {
    assert_eq!(a, key(0));
    assert_eq!(serde_json::to_value(s).unwrap(), import());
    sites.push(k);
  });
  assert_eq!(sites, [key(5), key(13), key(7)]);
  let stored = sousarc_roundtrip(&doc);
  assert_eq!(
    serde_json::to_value(&stored).unwrap(),
    serde_json::to_value(doc.as_ref()).unwrap()
  );
  for (expr, kind, next, double) in [
    ("72", "number", "73", "144"),
    ("73", "number", "74", "146"),
    (r#""73""#, "text", "74", "146"),
  ] {
    let other = source_output(expr, kind);
    let view = read(doc.clone(), other.clone());
    assert!(view.diagnostics.is_empty());
    assert!(
      view
        .markdown(&json!({}))
        .unwrap()
        .contains(&format!("開始{next}末尾"))
    );
    let nodes = view.searchable_nodes();
    for (n, text) in [(3, next), (13, next), (6, double)] {
      assert!(
        nodes
          .iter()
          .any(|node| node.key == key(n) && node.text == text),
        "{n} {text}"
      );
    }
    let mut calc = Resolver::calculation(
      id(1),
      stored.0.clone(),
      Some((key(13), "selected().number() + 1".into())),
    )
    .unwrap();
    assert_eq!(calc.step().unwrap().needed, [id(2)]);
    provide(&mut calc, 2, other);
    let result =
      serde_json::to_value(calc.step().unwrap().evaluation)
        .unwrap();
    assert_eq!(result["languageVersion"], 4);
    assert_eq!(result["results"][key(13)]["text"], next);
  }
  let view = read(doc.clone(), body(vec![]));
  assert_eq!(view.diagnostics.len(), 3);
  assert!(
    view
      .diagnostics
      .iter()
      .all(|d| d.issue == Issue::MissingExport)
  );
  let mut denied =
    Resolver::new(id(1), String::new(), doc.clone());
  assert_eq!(denied.needed(), [id(2)]);
  denied.provide(id(2), None).unwrap();
  let view = denied.finish().unwrap();
  assert_eq!(view.diagnostics.len(), 3);
  assert!(
    view
      .diagnostics
      .iter()
      .all(|d| d.issue == Issue::Unavailable)
  );
  assert!(!view.markdown(&json!({})).unwrap().contains("74"));
  assert!(
    view.searchable_nodes().iter().any(|n| n.text == "15")
  );
  assert_eq!(
    serde_json::to_value(&stored).unwrap(),
    serde_json::to_value(doc.as_ref()).unwrap()
  );
}

#[test]
fn invalid_selections_and_wrong_placements_are_rejected_before_io()
 {
  let section = retrieve(21, 2, "section", 20)["ref"].clone();
  let cell = cell_read(15, 2, 12)["ref"].clone();
  let mut missing =
    output(5, "text", "selected().text()", import());
  missing["formula"]
    .as_object_mut()
    .unwrap()
    .remove("input");
  for o in [
    missing,
    output(5, "text", "selected().text()", Value::Null),
    output(
      5,
      "text",
      "selected().text()",
      json!({"kind":"index"}),
    ),
    output(5, "text", "selected().text()", section.clone()),
    output(5, "blocks", "selected().blocks()", cell),
    output(5, "number", "1", import()),
    output(
      5,
      "text",
      "selected().text()",
      json!({"kind":"retrieve","document":id(2),"target":{"kind":"result","region":key(20),"output":key(21)}}),
    ),
  ] {
    assert!(
      serde_json::from_value::<Document>(wire(vec![block(
        vec![o.clone()]
      )]))
      .is_err(),
      "{o}"
    );
  }
  let blocks =
    output(5, "blocks", "selected().blocks()", section);
  assert!(
    serde_json::from_value::<Document>(wire(vec![prose(
      blocks.clone()
    )]))
    .is_err()
  );
  let mut table = using_cell();
  table["body"]["rows"][0]["cols"][1]["formula"] =
    blocks["formula"].clone();
  assert!(
    serde_json::from_value::<Document>(wire(vec![table]))
      .is_err()
  );
  let mut v14 = wire(vec![using_cell()]);
  v14["schema_version"] = json!(14);
  assert!(serde_json::from_value::<Document>(v14).is_err());
  let mut v3 = wire(vec![block(vec![blocks])]);
  v3["doc-root"]["children"][0]["outputs"][0]["formula"]["language_version"] =
    json!(3);
  assert!(serde_json::from_value::<Document>(v3).is_err());
}

#[test]
fn ranges_keep_basis_only_for_verified_copies() {
  let original = body(vec![paragraph(5, "北の港")]);
  let target = json!({"kind":"range","parent":key(5),"start":{"key":key(6),"offset":1},"end":{"key":key(6),"offset":3}});
  let basis = original
    .range_basis(
      id(2),
      &serde_json::from_value(target.clone()).unwrap(),
    )
    .unwrap();
  let doc = manuscript(vec![prose(output(
    5,
    "inline",
    "selected().inner()",
    json!({"kind":"retrieve","document":id(2),"target":target,"basis":basis}),
  ))]);
  assert!(
    read(doc.clone(), original.clone())
      .markdown(&json!({}))
      .unwrap()
      .contains("開始の港末尾")
  );
  let other = body(vec![paragraph(5, "南の森")]);
  assert_eq!(
    read(doc.clone(), other.clone()).diagnostics[0].issue,
    Issue::Reselect
  );
  let copies = BTreeMap::from([(id(2), id(3))]);
  for (source, valid) in [(&original, true), (&other, false)] {
    let mut copy = doc.as_ref().clone();
    let mut ranges = copy.copied_ranges(&copies);
    ranges.verify(id(2), id(3), source);
    copy
      .remap_with_ranges(
        &copies,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &ranges,
      )
      .unwrap();
    let mut session =
      Resolver::new(id(4), String::new(), Arc::new(copy));
    assert_eq!(session.needed(), [id(3)]);
    provide(&mut session, 3, original.clone());
    let view = session.finish().unwrap();
    assert_eq!(view.diagnostics.is_empty(), valid);
  }
}

#[test]
fn blocks_and_cells_follow_nested_reads_and_keep_image_ownership()
 {
  let table = json!({"kind":"retrieve","document":id(2),"target":{"kind":"table","key":"people0000A"}});
  let cell = json!({"kind":"retrieve","document":id(2),"target":{"kind":"cell","table":"other00000A","key":"copied0000A"}});
  let source: Arc<Document> = Arc::new(
    serde_json::from_str(include_str!(
      "../../../../../tests/fixtures/functions.json"
    ))
    .unwrap(),
  );
  let root = manuscript(vec![
    prose(output(5, "inline", "selected().inner()", cell)),
    block(vec![output(
      7,
      "blocks",
      "selected().blocks()",
      table,
    )]),
  ]);
  let broken = manuscript(vec![block(vec![output(
    7,
    "blocks",
    "selected().blocks()",
    json!({"kind":"retrieve","document":id(2),"target":{"kind":"table","key":"other00000A"}}),
  )])]);
  let failed = read(broken, source.clone());
  assert_eq!(failed.diagnostics[0].issue, Issue::Formula);
  assert!(
    failed
      .annotated(AnnotatedOptions::default())
      .unwrap()
      .images
      .is_empty()
  );
  let view = read(root, source);
  assert!(
    view.diagnostics.is_empty(),
    "{:?}",
    view.diagnostics
  );
  let images = view
    .annotated(AnnotatedOptions::default())
    .unwrap()
    .images;
  assert!(images.len() >= 2);
  for image in images {
    assert_eq!(
      view.image_origin(&image.node_handle),
      Some((id(2), "placeIcon0A".into()))
    );
  }
  let root = manuscript(vec![block(vec![output(
    7,
    "blocks",
    "selected().blocks()",
    retrieve(21, 2, "section", 20)["ref"].clone(),
  )])]);
  let other = body(vec![section(
    20,
    vec![retrieve(22, 3, "section", 30)],
  )]);
  let mut session = Resolver::new(id(1), String::new(), root);
  assert_eq!(session.needed(), [id(2)]);
  provide(&mut session, 2, other);
  assert_eq!(session.needed(), [id(3)]);
  provide(
    &mut session,
    3,
    body(vec![section(30, vec![paragraph(31, "朝焼け")])]),
  );
  let view = session.finish().unwrap();
  assert!(
    view
      .searchable_nodes()
      .iter()
      .any(|n| n.text == "朝焼け"
        && n.key == key(6)
        && n.anchor == key(0))
  );
}

#[test]
fn self_referential_blocks_and_direct_cells_report_cycles() {
  let mut cell = using_cell();
  cell["body"]["rows"][0]["cols"][1]["formula"]["input"] =
    cell_read(15, 1, 13)["ref"].clone();
  let doc = manuscript(vec![
    cell,
    block(vec![output(
      7,
      "blocks",
      "selected().blocks()",
      retrieve(21, 1, "section", 0)["ref"].clone(),
    )]),
  ]);
  let view = Resolver::new(id(1), String::new(), doc)
    .finish()
    .unwrap();
  assert_eq!(view.diagnostics.len(), 2);
  assert!(
    view.diagnostics.iter().all(|d| d.issue == Issue::Cycle),
    "{:?}",
    view.diagnostics
  );
}

#[test]
fn selected_blocks_charge_each_document_hop_once() {
  let next = |n| {
    manuscript(vec![block(vec![output(
      7,
      "blocks",
      "selected().blocks()",
      json!({"kind":"retrieve","document":id(n+1),
      "target":{"kind":"blocks","parent":key(0),"keys":[key(6)]}}),
    )])])
  };
  for more in [false, true] {
    let mut session =
      Resolver::new(id(1), String::new(), next(1));
    for n in 2..=MAX_DEPTH + 1 {
      assert_eq!(session.needed(), [id(n)]);
      let source = if !more && n == MAX_DEPTH + 1 {
        manuscript(vec![paragraph(6, "終点")])
      } else {
        next(n)
      };
      provide(&mut session, n, source);
    }
    assert!(session.needed().is_empty());
    let view = session.finish().unwrap();
    assert_eq!(view.limited(), more, "{:?}", view.diagnostics);
    assert_eq!(
      view.markdown(&json!({})).unwrap().contains("終点"),
      !more
    );
  }
}

#[test]
fn selected_sections_keep_snippet_attribution_out_of_search() {
  let root = manuscript(vec![block(vec![
    output(
      7,
      "blocks",
      "selected().blocks()",
      retrieve(21, 2, "section", 0)["ref"].clone(),
    ),
    json!({"key":key(8),"name":"再掲","kind":"blocks",
      "formula":{"language_version":3,
        "source":format!(r#"result("{}", "{}", "blocks")"#,key(6),key(7))}}),
  ])]);
  let mut session = Resolver::new(id(1), String::new(), root);
  assert_eq!(session.needed(), [id(2)]);
  provide(
    &mut session,
    2,
    body(vec![node(
      20,
      json!({"kind":"snippet","document":id(3)}),
    )]),
  );
  assert_eq!(session.needed(), [id(3)]);
  provide(&mut session, 3, body(vec![paragraph(4, "朝焼け")]));
  let view = session.finish().unwrap();
  assert!(view.diagnostics.is_empty());
  assert_eq!(
    view
      .markdown(&Value::Null)
      .unwrap()
      .matches("出典")
      .count(),
    2
  );
  let hits = view.searchable_nodes();
  assert_eq!(
    hits
      .iter()
      .filter(|n| n.text == "朝焼け" && n.key == key(6))
      .count(),
    2
  );
  assert!(!hits.iter().any(|n| n.text.contains("出典")));
}

#[test]
fn selected_blocks_share_the_structural_limit_with_references()
{
  let wrap = |n, child| json!({"type":"quote","key":key(n),"children":[child]});
  for depth in [48, 49] {
    let mut session = Resolver::new(
      id(1),
      String::new(),
      manuscript(vec![retrieve(1, 2, "section", 0)]),
    );
    for n in 2..=13 {
      assert_eq!(session.needed(), [id(n)]);
      let next = if n == 8 {
        block(vec![output(
          7,
          "blocks",
          "selected().blocks()",
          retrieve(1, n + 1, "section", 0)["ref"].clone(),
        )])
      } else {
        retrieve(1, n + 1, "section", 0)
      };
      let mut child = wrap(2, next);
      if n != 13 || depth == 49 {
        child = wrap(3, child);
      }
      provide(&mut session, n, manuscript(vec![child]));
    }
    if !session.needed().is_empty() {
      provide(
        &mut session,
        14,
        doc(vec![paragraph(4, "深さの境界")]),
      );
    }
    let view = session.finish().unwrap();
    assert_eq!(view.limited(), depth > 48);
    assert_eq!(
      view
        .markdown(&Value::Null)
        .unwrap()
        .contains("深さの境界"),
      depth == 48
    );
  }
}

#[test]
fn selected_cell_chains_stop_at_the_limit_during_scans() {
  for regex in [false, true] {
    let make = |n| {
      let mut table = using_cell();
      let cols = table["body"]["rows"][0]["cols"]
        .as_array_mut()
        .unwrap();
      cols.truncate(2);
      cols[1]["formula"]["input"] =
        cell_read(15, n + 1, 35)["ref"].clone();
      // Read forward even in the root so no shorter suffix is cached.
      for i in 1..16 {
        let next = 17 - i;
        let source = if regex {
          format!(
            r#"lookup_row(self, {next}, "[0-9]", {next}, "regex").number() + 1"#
          )
        } else {
          format!("sum(column(self, {next})) + 1")
        };
        cols.push(json!({"type":"function_cell","key":key(20+i),"formula":{"language_version":4,"source":source}}));
      }
      cols[1..].reverse();
      manuscript(vec![table])
    };
    let mut reader = Resolver::new(id(1), "A".into(), make(1));
    for n in 2..=MAX_DEPTH + 1 {
      assert_eq!(reader.needed(), [id(n)]);
      provide(&mut reader, n, make(n));
    }
    let view = reader.finish().unwrap();
    assert!(view.limited());
  }
}

#[test]
fn a_broken_selected_table_preserves_sibling_lookups_and_lazy_inputs()
 {
  let fallback = format!(
    r#"if_missing(lookup_row(table("{}"), 0, selected().text(), 0, "regex").number(), selected().number() + 1)"#,
    key(10)
  );
  let hit = format!(
    r#"if_missing(lookup_row(table("{}"), 0, "^5$", 0, "regex").number(), selected().number())"#,
    key(10)
  );
  let root = manuscript(vec![
    calculation_table(
      json!({"type":"text","key":key(15),"text":"5"}),
    ),
    block(vec![
      output(
        7,
        "blocks",
        "selected().blocks()",
        retrieve(21, 2, "table", 10)["ref"].clone(),
      ),
      output(
        8,
        "number",
        &fallback,
        cell_read(15, 2, 14)["ref"].clone(),
      ),
      output(
        9,
        "number",
        &hit,
        cell_read(15, 4, 14)["ref"].clone(),
      ),
    ]),
  ]);
  let other =
    body(vec![calculation_table(cell_read(15, 3, 14))]);
  let mut reader =
    Resolver::new(id(1), String::new(), root.clone());
  let mut trial = Resolver::calculation(
    id(1),
    root.0.clone(),
    Some((key(8), fallback)),
  )
  .unwrap();
  for session in [&mut reader, &mut trial] {
    assert_eq!(session.needed(), [id(2)]);
    provide(session, 2, other.clone());
    assert_eq!(session.needed(), [id(3)]);
    session.provide(id(3), None).unwrap();
    assert!(session.needed().is_empty());
  }
  let view = reader.finish().unwrap();
  assert_eq!(
    view.diagnostics,
    [Diagnostic {
      node_handle: key(7),
      issue: Issue::Unavailable
    }]
  );
  let hits = view.searchable_nodes();
  for value in ["16", "5"] {
    assert!(
      hits.iter().any(|n| n.key == key(6) && n.text == value)
    );
  }
  let evaluation =
    serde_json::to_value(trial.step().unwrap().evaluation)
      .unwrap();
  assert_eq!(evaluation["results"][key(8)]["text"], "16");
}

mod causes;
