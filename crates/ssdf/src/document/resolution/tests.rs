use super::*;
use serde_json::{Value, json};

fn example() -> Value {
  serde_json::from_str(include_str!(
    "../../../tests/fixtures/references.json"
  ))
  .unwrap()
}

fn id(index: usize) -> Uuid {
  Uuid::parse_str(&format!(
    "01900123-4567-7000-8000-{index:012}"
  ))
  .unwrap()
}

fn source(value: &Value) -> Option<Source> {
  Some(Source {
    title: value["title"].as_str()?.into(),
    body: serde_json::from_value::<Option<Document>>(
      value["body"].clone(),
    )
    .unwrap()
    .map(Arc::new),
  })
}

fn resolver(input: &Value) -> Resolver {
  Resolver::new(
    id(1),
    "第一章".into(),
    Arc::new(
      serde_json::from_value(input["body"].clone()).unwrap(),
    ),
  )
}

fn resolve(input: &Value) -> Resolved {
  let mut session = resolver(input);
  assert_eq!(session.needed(), vec![id(2), id(3)]);
  session
    .provide(id(2), source(&input["sources"][0]))
    .unwrap();
  session.provide(id(3), None).unwrap();
  session.finish().unwrap()
}

#[test]
fn same_snapshot_for_web_and_server() {
  let input = example();
  let body: super::super::Body =
    serde_json::from_value(input["body"].clone()).unwrap();
  let refs = serde_json::from_value(
    input["body"]["doc-root"]["children"].clone(),
  )
  .unwrap();
  let mut session = Resolver::preview(
    id(1),
    body.validate_draft().unwrap(),
    refs,
  )
  .unwrap();
  assert_eq!(session.step().unwrap().needed, [id(2), id(3)]);
  session
    .provide(id(2), source(&input["sources"][0]))
    .unwrap();
  assert_eq!(session.needed(), [id(3)]);
  session.provide(id(3), None).unwrap();
  let step = session.step().unwrap();
  assert!(step.needed.is_empty());
  let views = serde_json::to_value(step.results).unwrap();
  assert_eq!(
    views["Q000000001A"]["headings"]
      .as_array()
      .unwrap()
      .len(),
    1
  );
  assert_eq!(
    views["Q000000002A"]["blocks"][0]["children"][0]["children"]
      [0]["text"],
    "隊長は青葉"
  );
  assert_eq!(
    views["Q000000003A"]["blocks"][0]["children"],
    json!([])
  );
  assert_eq!(
    views["Q000000004A"]["blocks"][0]["children"][0]["type"],
    "small"
  );
  assert_eq!(views["Q000000005A"]["issue"], "unavailable");
  assert!(views["Q000000005A"].get("document").is_none());
  let resolved = resolve(&input);
  let md = resolved.markdown(&json!({})).unwrap();
  assert_eq!(md.matches("隊長は青葉").count(), 2, "{md}");
  assert_eq!(md.matches("設定資料").count(), 1, "{md}");
  assert!(md.contains("参照先を利用できません"));
  assert!(!md.contains(&id(3).to_string()));
  assert_eq!(resolved.sources.len(), 4);
  assert_eq!(resolved.diagnostics.len(), 1);
  assert_eq!(resolved.diagnostics[0].issue, Issue::Unavailable);
  let nodes = resolved.searchable_nodes();
  let hits = nodes
    .iter()
    .filter(|n| n.text.contains("青葉"))
    .collect::<Vec<_>>();
  assert_eq!(hits.len(), 2);
  assert!(
    hits
      .iter()
      .all(|n| n.anchor == "Q000000000A" && n.field == "body")
  );
  assert_eq!(hits[0].key, "Q000000002A");
  assert_eq!(hits[1].key, "Q000000004A");
  assert_eq!(
    nodes.iter().filter(|n| n.text == "第一章").count(),
    1
  );
  assert!(
    !nodes.iter().any(|n| n.text.contains("利用できません"))
  );
  assert!(
    resolved
      .annotated(AnnotatedOptions::default())
      .unwrap()
      .markdown
      .contains("隊長は青葉")
  );
}

fn key(n: usize) -> String {
  NodeKey((n as u64).to_be_bytes()).into()
}

fn node(n: usize, spec: Value) -> Value {
  json!({"type":"block_reference","key":key(n),"ref":spec})
}

fn retrieve(
  n: usize,
  doc: usize,
  kind: &str,
  target: usize,
) -> Value {
  node(
    n,
    json!({"kind":"retrieve","document":id(doc),"target":{"kind":kind,"key":key(target)}}),
  )
}

fn section(n: usize, children: Vec<Value>) -> Value {
  json!({"type":"section","anchor":key(n),"heading":{"level": if n==0 {1} else {2},
    "title":format!("見出し{n}")},"children":children})
}

fn paragraph(n: usize, value: &str) -> Value {
  json!({"type":"paragraph","key":key(n),"children":[{"type":"text","key":key(n+1),"text":value}]})
}

fn doc(children: Vec<Value>) -> Arc<Document> {
  Arc::new(serde_json::from_value(json!({"schema_version":11, "doc-root":section(0,children)})).unwrap())
}

fn provide(
  session: &mut Resolver,
  n: usize,
  body: Arc<Document>,
) {
  session
    .provide(
      id(n),
      Some(Source {
        title: format!("文書{n}"),
        body: Some(body),
      }),
    )
    .unwrap();
}

#[test]
fn repeated_ranges_are_independent_and_a_cycle_stops_only_that_branch()
 {
  let start = doc(vec![
    retrieve(1, 2, "section", 10),
    retrieve(2, 2, "section", 10),
    section(3, vec![paragraph(4, "戻ってきた節")]),
  ]);
  let second = doc(vec![
    section(
      10,
      vec![
        retrieve(11, 1, "section", 3),
        retrieve(12, 2, "section", 13),
        paragraph(15, "循環の後"),
      ],
    ),
    section(13, vec![retrieve(14, 2, "section", 10)]),
    retrieve(17, 3, "section", 10),
  ]);
  let mut reader =
    Resolver::new(id(1), "原稿".into(), start.clone());
  assert_eq!(reader.needed(), [id(2)]);
  provide(&mut reader, 2, second);
  assert!(reader.needed().is_empty());
  let view = reader.finish().unwrap();
  assert_eq!(
    view
      .diagnostics
      .iter()
      .map(|d| (&d.issue, d.node_handle.clone()))
      .collect::<Vec<_>>(),
    vec![(&Issue::Cycle, key(1)), (&Issue::Cycle, key(2))]
  );
  let md = view.markdown(&Value::Null).unwrap();
  assert_eq!(md.matches("戻ってきた節").count(), 3);
  assert_eq!(md.matches("循環の後").count(), 2);
  assert_eq!(md.matches("参照が循環しています").count(), 2);
  assert!(
    !view
      .searchable_nodes()
      .iter()
      .any(|n| n.text == Issue::Cycle.message())
  );
  assert_eq!(
    super::super::searchable_nodes(&start)
      .iter()
      .filter(|n| n.text == "戻ってきた節")
      .count(),
    1
  );
}

#[test]
fn a_v11_import_uses_the_v12_sources_own_private_input_table() {
  let input: Value = serde_json::from_str(include_str!(
    "../../../tests/fixtures/table-functions.json"
  ))
  .unwrap();
  // Reuse the table and cell keys in the consumer with different data.
  let mut local = input["doc-root"]["children"][0].clone();
  *local
    .pointer_mut(
      "/body/rows/1/cols/1/children/0/children/0/text",
    )
    .unwrap() = json!("97");
  let import = node(
    2,
    json!({"kind":"import", "document":id(2), "export_id":id(3)}),
  );
  let mut reader = Resolver::new(
    id(1),
    String::new(),
    doc(vec![local, import]),
  );
  assert_eq!(reader.needed(), [id(2)]);
  provide(
    &mut reader,
    2,
    Arc::new(serde_json::from_value(input).unwrap()),
  );
  let view = reader.finish().unwrap();
  assert!(view.diagnostics.is_empty());
  let md = view.markdown(&json!({})).unwrap();
  assert!(md.contains(">72<") && md.contains(">24<"), "{md}");
  assert!(!md.contains("lookup_") && !md.contains("sum("));
  assert_eq!(md.matches("Beryl</").count(), 1, "{md}");
  let nodes = view.searchable_nodes();
  for text in ["72", "24", "97", "未登録"] {
    assert!(nodes.iter().any(|n| n.text == text), "{text}");
  }
}

#[test]
fn preserve_rich_formula_images_from_the_original_table_and_rekey_each_copy()
 {
  let functions: Arc<Document> = Arc::new(
    serde_json::from_str(include_str!(
      "../../../tests/fixtures/functions.json"
    ))
    .unwrap(),
  );
  let copy = |n| {
    node(
      n,
      json!({"kind":"retrieve", "document":id(2),
    "target":{"kind":"table","key":"other00000A"}}),
    )
  };
  let mut reader = Resolver::new(
    id(1),
    String::new(),
    doc(vec![copy(1), copy(2)]),
  );
  assert_eq!(reader.needed(), [id(2)]);
  provide(&mut reader, 2, functions.clone());
  let view = reader.finish().unwrap();
  let annotation =
    view.annotated(AnnotatedOptions::default()).unwrap();
  assert_eq!(annotation.images.len(), 2);
  assert_ne!(
    annotation.images[0].node_handle,
    annotation.images[1].node_handle
  );
  for image in &annotation.images {
    assert_eq!(
      view.image_origin(&image.node_handle),
      Some((id(2), "placeIcon0A".into()))
    );
  }
  let md = view.markdown(&json!({})).unwrap();
  assert_eq!(md.matches(">51<").count(), 2, "{md}");
  assert!(!md.contains("cell_ref("));
  assert_eq!(view.diagnostics.len(), 2);
  let nodes = view.searchable_nodes();
  assert_eq!(
    nodes.iter().filter(|n| n.text == "51").count(),
    2
  );
  assert!(
    !nodes.iter().any(|n| n.text.contains("計算できません")
      || n.text.contains("cell_ref"))
  );
  assert!(
    nodes
      .iter()
      .any(|n| n.readings.iter().any(|(_, r)| r == "ほくこう"))
  );
  assert!(
    super::super::searchable_nodes(&functions)
      .iter()
      .any(|n| n.text.contains("cell_ref"))
  );
  let root = Resolver::new(id(2), String::new(), functions)
    .finish()
    .unwrap();
  for term in ["帆船", "白"] {
    let hits = root.searchable_nodes();
    let handles: Vec<_> = hits
      .iter()
      .filter(|node| node.text == term)
      .map(|node| (node.key.as_str(), node.is_reference))
      .collect();
    assert_eq!(
      handles,
      [("placeIcon0A", false), ("copied0000A", false)]
    );
  }
  let images = root
    .annotated(AnnotatedOptions::default())
    .unwrap()
    .images;
  assert_eq!(images.len(), 2);
  assert!(
    images.iter().all(|i| root.image_origin(&i.node_handle)
      == Some((id(2), "placeIcon0A".into())))
  );
}

#[test]
fn output_search_never_requests_an_index_even_inside_imports() {
  let index =
    |n| node(n, json!({"kind":"index","document":id(3)}));
  let mut search = Resolver::for_output(
    id(1),
    "原稿".into(),
    doc(vec![index(1), retrieve(2, 2, "section", 0)]),
    Purpose::Search,
  );
  assert_eq!(search.needed(), [id(2)]);
  provide(
    &mut search,
    2,
    doc(vec![index(4), paragraph(5, "港")]),
  );
  assert!(search.needed().is_empty());
  let display = search.finish().unwrap();
  assert!(display.diagnostics.is_empty());
  assert_eq!(display.sources.len(), 1);
  assert!(
    display
      .searchable_nodes()
      .iter()
      .any(|n| n.text == "港")
  );
}

#[test]
fn output_annotated_omits_hidden_dependencies_including_excerpts()
 {
  let frame = |n, child| {
    json!({"type":"collapse","key":key(n),
    "title":"詳細","default_close":false,"children":[child]})
  };
  let root = doc(vec![
    frame(1, retrieve(2, 3, "section", 0)),
    retrieve(3, 2, "section", 0),
    node(4, json!({"kind":"snippet","document":id(2)})),
  ]);
  let other = doc(vec![
    paragraph(10, "目印"),
    frame(12, retrieve(13, 4, "section", 0)),
  ]);
  for expand_collapses in [false, true] {
    let mut session = Resolver::for_output(
      id(1),
      "原稿".into(),
      root.clone(),
      Purpose::Annotated { expand_collapses },
    );
    if expand_collapses {
      assert_eq!(session.needed(), [id(2), id(3)]);
      session.provide(id(3), None).unwrap();
    } else {
      assert_eq!(session.needed(), [id(2)]);
    }
    provide(&mut session, 2, other.clone());
    if expand_collapses {
      assert_eq!(session.needed(), [id(4)]);
      provide(
        &mut session,
        4,
        doc(vec![paragraph(20, "折りたたみ内部")]),
      );
    }
    assert!(session.needed().is_empty());
    let resolved = session.finish().unwrap();
    assert_eq!(
      resolved.diagnostics.len(),
      usize::from(expand_collapses)
    );
    assert_eq!(
      resolved.sources.iter().any(|o| o.document == id(4)),
      expand_collapses
    );
    let view = resolved
      .annotated(AnnotatedOptions {
        expand_collapses,
        ..Default::default()
      })
      .unwrap();
    assert_eq!(view.markdown.matches("目印").count(), 2);
    assert_eq!(
      view.markdown.contains("折りたたみ内部"),
      expand_collapses
    );
    assert_eq!(view.collapses.len(), 2);
  }
}

#[test]
fn batch_supply_is_strict_and_document_limit_is_shared_across_levels()
 {
  let refs = (2..=MAX_DOCUMENTS + 2)
    .map(|n| retrieve(n, n, "section", 0))
    .collect();
  let mut session =
    Resolver::new(id(1), String::new(), doc(refs));
  assert!(session.provide(id(5), None).is_err());
  let keys = session.needed();
  assert_eq!(keys.len(), MAX_DOCUMENTS);
  assert_eq!(keys, session.needed());
  for key in keys {
    session.provide(key, None).unwrap();
  }
  assert!(session.provide(id(2), None).is_err());
  let view = session.finish().unwrap();
  assert!(view.limited());
  assert_eq!(
    view.diagnostics.last().unwrap().issue,
    Issue::Limit
  );
  assert!(view.sources.is_empty());
  assert_eq!(view.searchable_nodes().len(), 1);
}

#[test]
fn chain_ends_at_sixteen_documents_without_requesting_the_seventeenth()
 {
  let chain = |n| {
    doc(vec![
      retrieve(1, n + 1, "section", 0),
      paragraph(2, "末尾"),
    ])
  };
  let mut reader =
    Resolver::new(id(1), String::new(), chain(1));
  for n in 2..=MAX_DEPTH + 1 {
    assert_eq!(reader.needed(), [id(n)]);
    provide(&mut reader, n, chain(n));
  }
  assert!(reader.needed().is_empty());
  let view = reader.finish().unwrap();
  assert!(view.limited());
  assert_eq!(
    view
      .searchable_nodes()
      .iter()
      .filter(|n| n.text == "末尾")
      .count(),
    MAX_DEPTH + 1
  );
}

#[test]
fn a_short_path_to_the_same_section_still_loads_its_dependencies()
 {
  // Two routes to section 24. The first can reach section 25 in the
  // cached document but has no depth left to follow its last reference.
  // The second needs a network round trip before reaching the same range.
  let root = doc(vec![
    retrieve(1, 2, "section", 10),
    retrieve(2, 3, "section", 0),
  ]);
  let mut chain = (10..25)
    .map(|n| {
      section(n, vec![retrieve(n + 100, 2, "section", n + 1)])
    })
    .collect::<Vec<_>>();
  chain.push(section(25, vec![retrieve(125, 5, "section", 0)]));
  let mut reader = Resolver::new(id(1), String::new(), root);
  assert_eq!(reader.needed(), [id(2), id(3)]);
  provide(&mut reader, 2, doc(chain));
  provide(
    &mut reader,
    3,
    doc(vec![retrieve(1, 4, "section", 0)]),
  );
  assert_eq!(reader.needed(), [id(4)]);
  provide(
    &mut reader,
    4,
    doc(vec![retrieve(1, 2, "section", 24)]),
  );
  assert_eq!(reader.needed(), [id(5)]);
  provide(
    &mut reader,
    5,
    doc(vec![paragraph(1, "短い経路の末尾")]),
  );
  let view = reader.finish().unwrap();
  assert!(view.limited());
  let matches = view
    .searchable_nodes()
    .into_iter()
    .filter(|part| part.text == "短い経路の末尾")
    .collect::<Vec<_>>();
  assert_eq!(matches.len(), 1);
  assert_eq!(matches[0].key, key(2));
}

#[test]
fn snippets_filter_original_paths_before_fetching_and_keep_sections_separate()
 {
  let opts = json!({"kind":"snippet","document":id(2),"mode":"sections","query":"見出し0 先","depth":2,
    "chars":6,"lines":3,"keep_breaks":false});
  let mut reader = Resolver::new(
    id(1),
    String::new(),
    doc(vec![node(1, opts)]),
  );
  let mut selected = section(
    10,
    vec![
      node(20, json!({"kind":"snippet","document":id(5)})),
      retrieve(21, 3, "section", 0),
      section(11, vec![retrieve(12, 4, "section", 0)]),
    ],
  );
  selected["heading"]["title"] = json!("選択先");
  assert_eq!(reader.needed(), [id(2)]);
  provide(
    &mut reader,
    2,
    doc(vec![
      selected,
      section(13, vec![retrieve(14, 6, "section", 0)]),
    ]),
  );
  assert_eq!(reader.needed(), [id(3)]);
  provide(
    &mut reader,
    3,
    doc(vec![paragraph(8, "AB\nCDEFGHI")]),
  );
  assert!(reader.needed().is_empty());
  let view = reader.finish().unwrap();
  let md = view.markdown(&Value::Null).unwrap();
  assert!(md.contains("AB CD…"), "{md}");
  assert!(md.contains("出典"));
  assert!(!md.contains("見出し11"));
  assert!(
    !view
      .searchable_nodes()
      .iter()
      .any(|n| n.text.contains("出典"))
  );
}

#[test]
fn ranges_inside_frames_use_a_navigable_origin_and_keep_site_ownership()
 {
  let target = json!({"kind":"blocks", "parent":key(20), "keys":[key(21),key(23)]});
  let mut reader = Resolver::new(
    id(1),
    String::new(),
    doc(vec![
      node(
        1,
        json!({"kind":"retrieve","document":id(2),"target":target}),
      ),
      node(
        2,
        json!({"kind":"retrieve","document":id(2),"target":{
      "kind":"blocks","parent":key(20),"keys":[key(23),key(21)]}}),
      ),
    ]),
  );
  assert_eq!(reader.needed(), [id(2)]);
  provide(
    &mut reader,
    2,
    doc(vec![section(
      10,
      vec![
        json!({"type":"quote","key":key(20),"children":[paragraph(21,"一行目"),
      paragraph(23,"二行目"),paragraph(25,"範囲外")]}),
      ],
    )]),
  );
  let view = reader.finish().unwrap();
  assert_eq!(view.sources.len(), 1);
  assert_eq!(view.sources[0].anchor, Some(key(10)));
  assert_eq!(
    view.diagnostics,
    [Diagnostic {
      node_handle: key(2),
      issue: Issue::MissingTarget
    }]
  );
  let nodes = view.searchable_nodes();
  assert_eq!(
    nodes
      .iter()
      .filter(|n| n.key == key(1) && n.anchor == key(0))
      .count(),
    2
  );
  assert!(!nodes.iter().any(|n| n.text.contains("範囲外")));
}

#[test]
fn imported_tables_keep_the_caption_without_indexing_the_local_id_as_prose()
 {
  let tables = doc(vec![
    json!({"type":"table","header":{"metadata":{"key":key(20),"id":"source_only","display_name":"支度金"},"settings":{}},
    "body":{"rows":[]}}),
  ]);
  let mut reader = Resolver::new(
    id(1),
    String::new(),
    doc(vec![retrieve(1, 2, "table", 20)]),
  );
  assert_eq!(reader.needed(), [id(2)]);
  provide(&mut reader, 2, tables.clone());
  let view = reader.finish().unwrap();
  let nodes = view.searchable_nodes();
  assert!(nodes.iter().any(|n| n.text == "支度金"
    && n.key == key(1)
    && n.field == "body"));
  assert!(!nodes.iter().any(|n| n.text == "source_only"));
  let local = Resolver::new(id(2), String::new(), tables)
    .finish()
    .unwrap();
  assert!(
    local
      .searchable_nodes()
      .iter()
      .any(|n| n.text == "source_only" && n.field == "table")
  );
}

#[test]
fn repeated_indexes_share_the_outline_but_pay_for_every_copy() {
  let index = |n| node(n, json!({"kind":"index"}));
  let mut source = section(31, vec![]);
  source["heading"]["title"] = json!("先".repeat(500));
  let one = doc(vec![index(1), source.clone()]);
  let all = doc(vec![index(1), index(2), index(3), source]);
  let single = Resolver::new(id(1), String::new(), one);
  let repeated = Resolver::new(id(1), String::new(), all);
  let regular = project::Render::new(&single)
    .with_budget(3000)
    .document()
    .unwrap();
  assert!(regular.diagnostics.is_empty());
  let view = project::Render::new(&repeated)
    .with_budget(3000)
    .document()
    .unwrap();
  assert_eq!(
    view.diagnostics,
    [2, 3].map(|i| Diagnostic {
      node_handle: key(i),
      issue: Issue::Limit
    })
  );
  assert_eq!(
    view.searchable_nodes().len(),
    regular.searchable_nodes().len()
  );
  let view = repeated.finish().unwrap();
  assert!(!view.limited());
  assert_eq!(
    view
      .markdown(&Value::Null)
      .unwrap()
      .matches("sarcdoc:")
      .count(),
    6
  );
}

#[test]
fn excerpt_stops_before_hidden_dependencies_and_uses_one_line_for_a_short_preview()
 {
  let snippet = |n, lines| {
    node(
      n,
      json!({"kind":"snippet", "document":id(2), "lines":lines,"small_heading":true}),
    )
  };
  let mut reader = Resolver::new(
    id(1),
    String::new(),
    doc(vec![snippet(1, 1), snippet(2, 2)]),
  );
  assert_eq!(reader.needed(), [id(2)]);
  provide(
    &mut reader,
    2,
    doc(vec![
      paragraph(3, "甲乙\n丙丁"),
      retrieve(6, 3, "section", 0),
    ]),
  );
  assert!(reader.needed().is_empty());
  let view = reader.finish().unwrap();
  assert!(!view.limited());
  let Block::Section { children, .. } = &view.display.0.root
  else {
    panic!()
  };
  // One and two lines of content, plus one attribution apiece.
  assert_eq!(children.len(), 5);
  let md = view.markdown(&Value::Null).unwrap();
  assert_eq!(md.matches("…").count(), 2, "{md}");
  assert!(
    md.contains("見出し0…") && md.contains("甲乙…"),
    "{md}"
  );
  assert_eq!(md.matches("出典").count(), 2);
  assert!(!md.contains("丙丁"));
}

#[test]
fn an_omitted_paragraph_marks_its_own_section_and_not_the_next_one()
 {
  let snippet = node(
    1,
    json!({"kind":"snippet","document":id(2),"chars":3}),
  );
  let mut reader =
    Resolver::new(id(1), String::new(), doc(vec![snippet]));
  assert_eq!(reader.needed(), [id(2)]);
  provide(
    &mut reader,
    2,
    doc(vec![
      paragraph(1, "甲乙丙"),
      paragraph(3, "省略する段落"),
      section(5, vec![paragraph(6, "末尾")]),
    ]),
  );
  let md =
    reader.finish().unwrap().markdown(&Value::Null).unwrap();
  assert!(md.contains("甲乙…") && md.contains("末尾"), "{md}");
  assert_eq!(md.matches('…').count(), 1, "{md}");
}

#[test]
fn excerpt_table_limits_preserve_a_header_and_clip_cells_and_coordinates()
 {
  let rows: Vec<_> = (0..7).map(|row| {
    let cols: Vec<_>=(0..9).map(|col| {
      let index=100+row*20+col*2;
      let label = if row == 0 && col == 0 { "港".repeat(125) } else {format!("{row}-{col}")};
      json!({"type":"table_cell","key":key(index),"children":[{"type":"text","key":key(index+1),"text":label}]})
    }).collect();
    json!({"type":"table_row","key":key(10+row),"cols": cols})
  }).collect();
  let mut reader = Resolver::new(
    id(1),
    String::new(),
    doc(vec![node(
      1,
      json!({"kind":"snippet","document":id(2),
    "target":{"kind":"table","key":key(8)},"chars":480,"lines":5}),
    )]),
  );
  assert_eq!(reader.needed(), [id(2)]);
  provide(
    &mut reader,
    2,
    doc(vec![
      json!({"type":"table","header":{"metadata":{"key":key(8)},"settings":{"header_position":"first_row"}},"body":{"rows":rows}}),
    ]),
  );
  let view = reader.finish().unwrap();
  let Block::Section { children, .. } = &view.display.0.root
  else {
    panic!()
  };
  assert_eq!(children.len(), 2);
  let Block::Table { body, .. } = &children[0] else {
    panic!()
  };
  assert_eq!(body.rows.len(), 5);
  for super::super::Row::TableRow { cols, .. } in &body.rows {
    assert_eq!(cols.len(), 8);
  }
  let md = view.markdown(&Value::Null).unwrap();
  assert_eq!(md.matches('港').count(), 119);
  assert!(
    md.contains(">4-7")
      && !md.contains(">5-0")
      && !md.contains(">0-8"),
    "{md}"
  );
}

#[test]
fn excerpt_reserves_room_for_the_linked_source_in_the_unicode_budget()
 {
  let mut reader = Resolver::new(
    id(1),
    String::new(),
    doc(vec![node(
      1,
      json!({"kind":"snippet","document":id(2),"chars":480}),
    )]),
  );
  assert_eq!(reader.needed(), [id(2)]);
  let paragraphs = (1..=5)
    .map(|n| {
      section(n, vec![paragraph(n * 10, &"海".repeat(500))])
    })
    .collect();
  provide(&mut reader, 2, doc(paragraphs));
  let view = reader.finish().unwrap();
  let Block::Section { children, .. } = &view.display.0.root
  else {
    panic!()
  };
  let content = children
    .iter()
    .map(|block| {
      let Block::Paragraph { children, .. } = block else {
        panic!()
      };
      super::super::plain_text::inline_text(children)
    })
    .collect::<String>();
  assert_eq!(content.chars().count(), 1200);
  assert!(content.ends_with("…出典　文書2"));
}

fn preview(refs: Vec<Value>) -> Resolver {
  Resolver::preview(
    id(1),
    doc(refs.clone()).0.clone(),
    serde_json::from_value(json!(refs)).unwrap(),
  )
  .unwrap()
}

#[test]
fn a_headings_snippet_can_read_an_active_root_but_recursion_cannot()
 {
  let refs = vec![retrieve(1, 2, "section", 0)];
  let mut session = preview(refs);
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
    doc(vec![
      node(
        1,
        json!({"kind":"snippet","document":id(2),"mode":"headings"}),
      ),
      retrieve(2, 2, "section", 0),
    ]),
  );
  let web = session.step().unwrap();
  let blocks = &web.results[&key(1)].blocks;
  let result = session.finish().unwrap();
  let text = serde_json::to_string(blocks).unwrap();
  assert!(text.contains("出典　文書2"), "{text}");
  assert_eq!(text.matches(Issue::Cycle.message()).count(), 1);
  assert_eq!(
    result.diagnostics,
    [Diagnostic {
      node_handle: key(1),
      issue: Issue::Cycle
    }]
  );
  assert_eq!(result.sources.len(), 3);
  assert!(
    result.markdown(&Value::Null).unwrap().contains("出典")
  );
}

#[test]
fn preview_and_native_start_at_depth_one_and_include_depth_48()
{
  let wrap = |n, child| json!({"type":"quote","key":key(n),"children":[child]});
  for last_depth in [48, 49] {
    let mut session =
      preview(vec![retrieve(1, 2, "section", 0)]);
    for n in 2..=13 {
      assert_eq!(session.needed(), [id(n)]);
      let next = wrap(2, retrieve(1, n + 1, "section", 0));
      let child = if n == 13 && last_depth == 48 {
        next
      } else {
        wrap(3, next)
      };
      provide(&mut session, n, doc(vec![child]));
    }
    assert_eq!(session.needed(), [id(14)]);
    provide(
      &mut session,
      14,
      doc(vec![paragraph(4, "深さの境界")]),
    );
    let web = session.step().unwrap();
    let text =
      serde_json::to_string(&web.results[&key(1)].blocks)
        .unwrap();
    let result = session.finish().unwrap();
    assert_eq!(result.limited(), last_depth > 48);
    assert_eq!(
      text.contains(Issue::Limit.message()),
      result.limited()
    );
    assert_eq!(text.contains("深さの境界"), last_depth == 48);
  }
}

#[test]
fn keyed_indexes_and_excerpts_pay_once_and_leave_room_for_a_small_sibling()
 {
  for kind in ["index", "snippet"] {
    let large =
      |n| node(n, json!({"kind": kind, "document":id(2)}));
    let mut session = preview(vec![
      large(1),
      large(2),
      large(3),
      retrieve(4, 2, "heading", 0),
    ]);
    assert_eq!(session.needed(), [id(2)]);
    provide(
      &mut session,
      2,
      doc(vec![
        section(10, vec![paragraph(11, "組版の抜粋")]),
        section(20, vec![paragraph(21, "小さな兄弟")]),
      ]),
    );
    let full = session.step().unwrap().results;
    let bytes =
      |n| serde_json::to_vec(&full[&key(n)]).unwrap().len();
    assert!(bytes(1) > bytes(4));
    let budget = bytes(1) + bytes(2) + bytes(4);
    let views = project::Render::new(&session)
      .with_budget(budget)
      .previews()
      .unwrap();
    for n in [1, 2, 4] {
      assert_eq!(views[&key(n)].issue, None, "{kind} {n}");
    }
    assert_eq!(
      views[&key(3)].issue,
      Some(Issue::Limit),
      "{kind}"
    );
    let tight = project::Render::new(&session)
      .with_budget(bytes(1) - 1)
      .previews()
      .unwrap();
    assert_eq!(
      tight[&key(1)].issue,
      Some(Issue::Limit),
      "{kind}"
    );
    assert_eq!(tight[&key(4)].issue, None, "{kind}");
  }
}

#[test]
fn nested_index_uses_blocks_without_preview_headings_or_duplicate_charges()
 {
  let mut reader = preview(vec![
    node(1, json!({"kind":"index", "document":id(2)})),
    retrieve(2, 2, "section", 0),
  ]);
  assert_eq!(reader.needed(), [id(2)]);
  provide(
    &mut reader,
    2,
    doc(vec![
      node(1, json!({"kind":"index"})),
      section(2, vec![paragraph(3, "後続")]),
    ]),
  );
  let full = reader.step().unwrap().results;
  let budget = full
    .values()
    .map(|view| serde_json::to_vec(view).unwrap().len())
    .sum();
  let tight = project::Render::new(&reader)
    .with_budget(budget)
    .previews()
    .unwrap();
  assert_eq!(
    tight[&key(1)].headings.as_ref().unwrap().len(),
    2
  );
  let nested = &tight[&key(2)];
  assert!(nested.headings.is_none());
  let Block::Section { children, .. } = &nested.blocks[0]
  else {
    panic!()
  };
  assert!(matches!(children[0], Block::List { .. }));
  assert_eq!(children.len(), 2);
}

#[test]
fn native_generated_blocks_fit_exactly_after_rekeying_and_clipping()
 {
  for spec in [
    json!({"kind":"index","document":id(2)}),
    json!({"kind":"snippet","document":id(2),"chars":3}),
  ] {
    let mut reader = Resolver::new(
      id(1),
      String::new(),
      doc(vec![node(1, spec)]),
    );
    assert_eq!(reader.needed(), [id(2)]);
    provide(
      &mut reader,
      2,
      doc(vec![retrieve(1, 3, "section", 0)]),
    );
    if !reader.needed().is_empty() {
      provide(
        &mut reader,
        3,
        doc(vec![paragraph(1, &"海".repeat(3000))]),
      );
    }
    let full =
      project::Render::new(&reader).document().unwrap();
    let Block::Section { children, .. } = &full.display.0.root
    else {
      panic!()
    };
    let bytes = serde_json::to_vec(children).unwrap().len()
      + full
        .sources
        .iter()
        .map(|origin| serde_json::to_vec(origin).unwrap().len())
        .sum::<usize>();
    let exact = project::Render::new(&reader)
      .with_budget(bytes)
      .document()
      .unwrap();
    assert_eq!(exact.diagnostics, []);
    assert_eq!(exact.display, full.display);
    let short = project::Render::new(&reader)
      .with_budget(bytes - 1)
      .document()
      .unwrap();
    assert!(short.limited());
    assert!(short.sources.is_empty());
  }
}

mod excerpts;
mod partial;
