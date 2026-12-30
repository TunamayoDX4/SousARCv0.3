use super::*;
use serde_json::{Value, json};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

fn empty() -> Content {
  Content {
    title: "小説".into(),
    short_summary: None,
    overview_markdown: None,
    body: None,
  }
}

fn doc(children: Vec<Value>) -> Content {
  Content {
    body: Some(serde_json::from_value(json!({
      "schema_version": 9,
      "doc-root": {
        "type":"section", "anchor":"AAAAAAAAAAE",
        "heading":{"level":1,"title":"序章"}, "children":children
      }
    })).unwrap()),
    ..empty()
  }
}

fn edit(
  mut content: Content,
  f: impl FnOnce(&mut Value),
) -> Content {
  let mut value = serde_json::to_value(content.body).unwrap();
  f(&mut value);
  content.body = Some(serde_json::from_value(value).unwrap());
  content
}

fn para(id: char, text: &str) -> Value {
  json!({
    "type":"paragraph","key":format!("{id}AAAAAAAAAA"),
    "children":[{"type":"text","key":format!("{id}AAAAAAAAAE"),"text":text}]
  })
}

fn paragraphs(order: &str) -> Content {
  doc(
    order
      .chars()
      .map(|id| para(id, &id.to_string()))
      .collect(),
  )
}

fn table(a: &str, b: &str) -> Value {
  json!({
    "type":"table",
    "header":{"metadata":{"key":"TAAAAAAAAAA","id":"places"},"settings":{}},
    "body":{"rows":[{"type":"table_row","key":"TAAAAAAAAAE","cols":[
      {"type":"table_cell","key":"TAAAAAAAAAI","children":[
        {"type":"text","key":"TAAAAAAAAAM","text":a}
      ]},
      {"type":"table_cell","key":"TAAAAAAAAAQ","children":[
        {"type":"text","key":"TAAAAAAAAAU","text":b}
      ]}
    ]}]}
  })
}

fn auto(
  base: &Content,
  a: &Content,
  b: &Content,
  expected: &Content,
) {
  for (l, r) in [(a, b), (b, a)] {
    let (actual, conflicts) =
      resolve(&baseline(base).unwrap(), l, r, &BTreeMap::new())
        .unwrap();
    assert!(conflicts.is_empty());
    assert_eq!(&actual, expected);
  }
}

fn manual(
  base: &Content,
  current: &Content,
  incoming: &Content,
  key: &str,
) -> Conflict {
  let base = baseline(base).unwrap();
  let (preview, mut conflicts) =
    resolve(&base, current, incoming, &BTreeMap::new())
      .unwrap();
  assert_eq!(&preview, current);
  assert_eq!(conflicts.len(), 1);
  assert_eq!(conflicts[0].key, key);
  for (side, expected) in
    [("current", current), ("incoming", incoming)]
  {
    let choices =
      BTreeMap::from([(key.to_owned(), side.to_owned())]);
    let (actual, again) =
      resolve(&base, current, incoming, &choices).unwrap();
    assert_eq!(&actual, expected);
    assert_eq!(
      serde_json::to_value(again).unwrap(),
      serde_json::to_value(&conflicts).unwrap()
    );
  }
  conflicts.pop().unwrap()
}

#[test]
fn persisted_base_only_contains_structure_and_hashes() {
  let mut original =
    doc(vec![para('b', "非公開本文"), table("秘密", "保護")]);
  original.short_summary = Some("短文".into());
  original.overview_markdown = Some("非公開概要".into());
  let saved =
    serde_json::to_string(&baseline(&original).unwrap())
      .unwrap();
  for private in [
    "小説",
    "短文",
    "非公開",
    "秘密",
    "保護",
    "序章",
    "places",
  ] {
    assert!(!saved.contains(private));
  }
  for key in ["AAAAAAAAAAE", "bAAAAAAAAAA", "TAAAAAAAAAA"] {
    assert!(saved.contains(key));
  }
  let base: Base = serde_json::from_str(&saved).unwrap();
  let (merged, conflicts) =
    resolve(&base, &original, &empty(), &BTreeMap::new())
      .unwrap();
  assert!(conflicts.is_empty());
  assert_eq!(merged, empty());
}

#[test]
fn optional_body_and_metadata_are_independent() {
  let new = paragraphs("ab");
  let renamed = Content {
    title: "改題".into(),
    short_summary: Some("説明".into()),
    ..empty()
  };
  auto(
    &empty(),
    &renamed,
    &new,
    &Content {
      body: new.body.clone(),
      ..renamed.clone()
    },
  );
  auto(
    &new,
    &empty(),
    &Content {
      body: new.body.clone(),
      ..renamed.clone()
    },
    &renamed,
  );
  manual(&new, &empty(), &paragraphs("ac"), "body");
  manual(&empty(), &new, &paragraphs("ac"), "body");
  let other = Content {
    title: "別題".into(),
    ..empty()
  };
  manual(
    &empty(),
    &Content {
      title: "改題".into(),
      ..empty()
    },
    &other,
    "title",
  );
  manual(
    &renamed,
    &Content {
      short_summary: None,
      ..renamed.clone()
    },
    &Content {
      short_summary: Some("別".into()),
      ..renamed.clone()
    },
    "short_summary",
  );
  manual(
    &empty(),
    &Content {
      overview_markdown: Some("概要".into()),
      ..empty()
    },
    &Content {
      overview_markdown: Some("別".into()),
      ..empty()
    },
    "overview_markdown",
  );
}

#[test]
fn nested_paragraphs_heading_list_and_links_merge_independently()
 {
  let make = |heading: &str,
              a: &str,
              b: &str,
              ordered: bool| {
    doc(vec![
      json!({"type":"section","anchor":"SAAAAAAAAAA","heading":{"level":2,"title":heading},"children":[
        {"type":"quote","key":"QAAAAAAAAAA","children":[
          {"type":"list","ordered":ordered,"key":"LAAAAAAAAAA","children":[
            {"type":"list_item","key":"IAAAAAAAAAA","children":[para('a',a),para('b',b)]}
          ]}
        ]}
      ]}),
    ])
  };
  let with_links = |content| {
    edit(content, |v| {
      v["metadata"] = json!({"links":[{"href":"sarcdoc:018f30bc-54d8-7354-9b64-0123456789ab"}]});
    })
  };
  let old = make("章", "海", "空", false);
  let left = make("新章", "湖", "空", false);
  let right = with_links(make("章", "海", "雲", true));
  let expected = with_links(make("新章", "湖", "雲", true));
  auto(&old, &left, &right, &expected);
  let other =
    edit(old.clone(), |v| v["metadata"] = json!({"links":[]}));
  manual(
    &old,
    &other,
    &with_links(old.clone()),
    "body.metadata",
  );
  manual(&old, &left, &doc(vec![]), "block:SAAAAAAAAAA");
}

#[test]
fn japanese_graphemes_and_same_paragraph_edits() {
  let make = |text| doc(vec![para('b', text)]);
  let c = manual(
    &make("花が咲く"),
    &make("花か\u{3099}咲く"),
    &make("花も咲く"),
    "block:bAAAAAAAAAA",
  );
  assert_eq!(
    serde_json::to_value(c.diff).unwrap(),
    json!([
      {"kind":"equal","text":"花"},
      {"kind":"delete","text":"か\u{3099}"},
      {"kind":"insert","text":"も"},
      {"kind":"equal","text":"咲く"}
    ])
  );
  let split = |a: &str, b: &str| {
    let mut p = para('b', a);
    p["children"].as_array_mut().unwrap().push(
      json!({"type":"text","key":"cAAAAAAAAAE","text":b}),
    );
    doc(vec![p])
  };
  manual(
    &split("海", "空"),
    &split("湖", "空"),
    &split("海", "雲"),
    "block:bAAAAAAAAAA",
  );
}

#[test]
fn whole_table_conflicts_even_when_cells_differ() {
  let base = doc(vec![table("海", "空")]);
  let left = doc(vec![table("川", "空")]);
  let right = doc(vec![table("海", "雲")]);
  let conflict =
    manual(&base, &left, &right, "block:TAAAAAAAAAA");
  assert!(conflict.label.contains('表'));
  auto(
    &base,
    &left,
    &doc(vec![table("海", "空"), para('a', "後")]),
    &doc(vec![table("川", "空"), para('a', "後")]),
  );
}

#[test]
fn independent_insertions_and_deletions() {
  for (old, a, b, want) in [
    ("abc", "axbc", "abcy", "axbcy"),
    ("abc", "ac", "ab", "a"),
    ("abc", "ac", "axbc", "axc"),
    ("abc", "ac", "ac", "ac"),
    ("abc", "abxc", "abxc", "abxc"),
    ("abc", "bac", "abcd", "bacd"),
    ("abc", "abc", "bxac", "bxac"),
  ] {
    auto(
      &paragraphs(old),
      &paragraphs(a),
      &paragraphs(b),
      &paragraphs(want),
    );
  }
  manual(
    &paragraphs("a"),
    &doc(vec![]),
    &doc(vec![para('a', "改訂")]),
    "block:aAAAAAAAAAA",
  );
  manual(
    &paragraphs("ab"),
    &paragraphs("ba"),
    &paragraphs("b"),
    "block:aAAAAAAAAAA",
  );
  manual(
    &doc(vec![]),
    &paragraphs("a"),
    &doc(vec![para('a', "別")]),
    "block:aAAAAAAAAAA",
  );
}

#[test]
fn separate_order_and_content_choices() {
  let old = paragraphs("abc");
  let left =
    doc(vec![para('b', "左"), para('a', "a"), para('c', "c")]);
  let right = doc(vec![
    para('a', "変更"),
    para('c', "c"),
    para('b', "右"),
  ]);
  let base = baseline(&old).unwrap();
  let (preview, conflicts) =
    resolve(&base, &left, &right, &BTreeMap::new()).unwrap();
  assert_eq!(
    preview,
    doc(vec![
      para('b', "左"),
      para('a', "変更"),
      para('c', "c")
    ])
  );
  assert_eq!(conflicts.len(), 2);
  let choices = BTreeMap::from([
    ("order:AAAAAAAAAAE".to_owned(), "incoming".to_owned()),
    ("block:bAAAAAAAAAA".to_owned(), "current".to_owned()),
  ]);
  let (selected, again) =
    resolve(&base, &left, &right, &choices).unwrap();
  assert_eq!(
    selected,
    doc(vec![
      para('a', "変更"),
      para('c', "c"),
      para('b', "左")
    ])
  );
  assert_eq!(
    serde_json::to_value(conflicts).unwrap(),
    serde_json::to_value(again).unwrap()
  );
  auto(
    &old,
    &paragraphs("bac"),
    &doc(vec![para('a', "改"), para('b', "b"), para('c', "c")]),
    &doc(vec![para('b', "b"), para('a', "改"), para('c', "c")]),
  );
}

#[test]
fn concurrent_inserts_in_the_same_gap_keep_both() {
  let base = baseline(&paragraphs("ab")).unwrap();
  for (side, want) in
    [("current", "axyb"), ("incoming", "ayxb")]
  {
    let choices = BTreeMap::from([(
      "order:AAAAAAAAAAE".into(),
      side.into(),
    )]);
    let (result, conflicts) = resolve(
      &base,
      &paragraphs("axb"),
      &paragraphs("ayb"),
      &choices,
    )
    .unwrap();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(result, paragraphs(want));
  }
}

#[test]
fn moving_between_parents_cannot_duplicate_or_lose_a_block() {
  let make = |target: char, text: &str, tail: &str| {
    let mut nodes: Vec<_> = "xyz".chars().map(|id| {
      let parts = if id == target { vec![para('b',text)] } else { vec![] };
      json!({"type":"quote","key":format!("{id}AAAAAAAAAA"),"children":parts})
    }).collect();
    nodes.push(para('c', tail));
    doc(nodes)
  };
  let old = make('x', "前", "末");
  let moved = make('y', "前", "末");
  auto(
    &old,
    &moved,
    &make('x', "前", "終"),
    &make('y', "前", "終"),
  );
  manual(&old, &moved, &make('z', "前", "末"), "body.root");
  manual(&old, &moved, &make('x', "後", "末"), "body.root");
}

#[test]
fn reject_duplicate_inline_keys_and_bad_choices() {
  let old = paragraphs("ab");
  let change = |index: usize| {
    edit(old.clone(), |v| {
      v["doc-root"]["children"][index]["children"][0]["key"] =
        json!("ZAAAAAAAAAA");
    })
  };
  let base = baseline(&old).unwrap();
  let error =
    resolve(&base, &change(0), &change(1), &BTreeMap::new())
      .unwrap_err();
  assert!(
    format!("{error:#}").contains("duplicate SSDF node key")
  );
  let invalid =
    BTreeMap::from([("title".into(), "both".into())]);
  assert!(resolve(&base, &old, &old, &invalid).is_err());
}

#[test]
fn diff_limits_never_truncate_the_chosen_content() {
  let make = |c: &str| doc(vec![para('a', &c.repeat(4000))]);
  let conflict = manual(
    &paragraphs("a"),
    &make("あ"),
    &make("い"),
    "block:aAAAAAAAAAA",
  );
  assert!(conflict.diff.is_empty());
  let mut budget = 4;
  assert!(!diff::changes("猫", "犬", &mut budget).is_empty());
  assert!(diff::changes("猫", "犬", &mut budget).is_empty());
}

#[test]
fn order_choice_never_reorders_conflict_list_or_diff_budget() {
  let base = baseline(&paragraphs("abc")).unwrap();
  let side = |order: &str, s: &str| {
    doc(
      order
        .chars()
        .map(|id| para(id, &s.repeat(1000)))
        .collect(),
    )
  };
  let left = side("bca", "山");
  let right = side("acb", "林");
  let preview = |choice: &str| {
    let choices = BTreeMap::from([(
      "order:AAAAAAAAAAE".into(),
      choice.into(),
    )]);
    let (_, conflicts) =
      resolve(&base, &left, &right, &choices).unwrap();
    assert_eq!(conflicts.len(), 4);
    serde_json::to_value(conflicts).unwrap()
  };
  assert_eq!(preview("current"), preview("incoming"));
}

#[test]
fn move_and_source_reorder_need_one_coherent_choice() {
  let layout = |source: &str, dest: &str| {
    let children = |keys: &str| {
      keys
        .chars()
        .map(|id| para(id, &id.to_string()))
        .collect::<Vec<_>>()
    };
    doc(vec![
      json!({"type":"quote","key":"xAAAAAAAAAA","children":children(source)}),
      json!({"type":"quote","key":"yAAAAAAAAAA","children":children(dest)}),
    ])
  };
  let old = layout("ab", "");
  let moved = layout("a", "b");
  manual(&old, &layout("ba", ""), &moved, "body.root");
  let without_target = edit(old.clone(), |value| {
    value["doc-root"]["children"]
      .as_array_mut()
      .unwrap()
      .pop();
  });
  manual(&old, &without_target, &moved, "body.root");
}

#[test]
fn changed_root_and_block_grammar_use_complete_subtrees() {
  let old = paragraphs("ab");
  let replace_root = edit(old.clone(), |v| {
    v["doc-root"]["anchor"] = json!("XAAAAAAAAAA")
  });
  auto(&old, &old, &replace_root, &replace_root);
  manual(&old, &replace_root, &paragraphs("ba"), "body.root");
  let converted = doc(vec![
    json!({"type":"quote","key":"aAAAAAAAAAA","children":[para('c',"引用")]}),
    para('b', "b"),
  ]);
  auto(&old, &old, &converted, &converted);
  manual(
    &old,
    &converted,
    &doc(vec![para('a', "変更"), para('b', "b")]),
    "block:aAAAAAAAAAA",
  );
}

#[test]
fn formula_edits_merge_with_v9_text_and_keep_conflicting_sources_visible()
 {
  let base = doc(vec![table("12", "24")]);
  let formula = |source: &str| {
    edit(base.clone(), |value| {
      value["schema_version"] = json!(10);
      value["doc-root"]["children"][0]["body"]["rows"][0]["cols"]
        [1] = json!({
        "type":"function_cell","key":"TAAAAAAAAAQ",
        "formula":{"language_version":1,"source":source}
      });
    })
  };
  let left = formula("cell_offset(0, -1).number() * 2");
  let right = formula("cell_offset(0, -1).number() * 3");
  let with_text = |c: Content| {
    edit(c, |value| {
      value["doc-root"]["children"]
        .as_array_mut()
        .unwrap()
        .push(para('a', "追記"));
    })
  };
  auto(
    &base,
    &left,
    &with_text(base.clone()),
    &with_text(left.clone()),
  );
  let conflict =
    manual(&base, &left, &right, "block:TAAAAAAAAAA");
  let diff = serde_json::to_string(&conflict.diff).unwrap();
  assert!(diff.contains('2') && diff.contains('3'));
  assert!(!diff.contains("language_version"));
}

const EXPORT_A: &str = "01900123-4567-7000-8000-000000000001";
const EXPORT_B: &str = "01900123-4567-7000-8000-000000000002";

fn exported() -> Content {
  edit(paragraphs("ab"), |v| {
    v["schema_version"] = json!(11);
    v["metadata"] = json!({"exports":[
      {"id":EXPORT_A,"name":"甲","target":{"kind":"heading","key":"AAAAAAAAAAE"}},
      {"id":EXPORT_B,"name":"乙","target":{"kind":"blocks","parent":"AAAAAAAAAAE","keys":["bAAAAAAAAAA"]}}
    ]});
  })
}

#[test]
fn export_changes_merge_by_id_independently_of_links() {
  let base = exported();
  let left = |v: &mut Value| {
    v["metadata"]["links"] =
      json!([{"href":format!("sarcdoc:{EXPORT_A}")}]);
    v["metadata"]["exports"][0]["name"] = json!("改名");
  };
  let right = |v: &mut Value| {
    v["metadata"]["exports"][1]["target"]["keys"] =
      json!(["aAAAAAAAAAA", "bAAAAAAAAAA"]);
  };
  auto(
    &base,
    &edit(base.clone(), left),
    &edit(base.clone(), right),
    &edit(base.clone(), |v| {
      left(v);
      right(v);
    }),
  );
  let saved =
    serde_json::to_string(&baseline(&base).unwrap()).unwrap();
  assert!(!saved.contains('甲'));
  let old =
    serde_json::to_value(baseline(&paragraphs("ab")).unwrap())
      .unwrap();
  assert!(old["body"].get("exports").is_none());
  let _: Base = serde_json::from_value(old).unwrap();
}

#[test]
fn v12_table_changes_survive_export_conflicts() {
  let base = exported();
  let local = edit(base.clone(), |v| {
    v["schema_version"] = json!(12);
    let mut report = table("12", "24");
    report["body"]["rows"][0]["cols"][1] = json!({
      "type":"function_cell","key":"TAAAAAAAAAQ",
      "formula":{"language_version":2,"source":" 1 + 2 "}
    });
    v["doc-root"]["children"]
      .as_array_mut()
      .unwrap()
      .push(report);
    v["metadata"]["exports"][0]["name"] = json!("手元");
  });
  let rename = |v: &mut Value| {
    v["metadata"]["exports"][0]["name"] = json!("転送")
  };
  let incoming = edit(base.clone(), rename);
  let key = format!("export:{EXPORT_A}");
  let choices =
    BTreeMap::from([(key.clone(), "incoming".to_owned())]);
  let (merged, conflicts) = resolve(
    &baseline(&base).unwrap(),
    &local,
    &incoming,
    &choices,
  )
  .unwrap();
  assert_eq!(conflicts.len(), 1);
  assert_eq!(conflicts[0].key, key);
  assert_eq!(merged, edit(local, rename));
}

#[test]
fn replacing_an_export_by_name_cannot_redirect_an_import() {
  let base = edit(exported(), |v| {
    v["doc-root"]["children"].as_array_mut().unwrap().push(json!({
      "type":"block_reference","key":"RAAAAAAAAAA",
      "ref":{"kind":"import","document":EXPORT_B,"export_id":EXPORT_A}
    }));
  });
  let incoming = edit(base.clone(), |v| {
    v["metadata"]["exports"][0]["id"] =
      json!("01900123-4567-7000-8000-000000000003");
  });
  auto(&base, &base, &incoming, &incoming);
  let change = |name: &str| {
    edit(base.clone(), |v| {
      v["metadata"]["exports"][0]["name"] = json!(name)
    })
  };
  let conflict = manual(
    &base,
    &change("空"),
    &change("海"),
    &format!("export:{EXPORT_A}"),
  );
  assert!(!conflict.diff.is_empty());
  let reference = |id: &str| {
    edit(base.clone(), |v| {
      v["doc-root"]["children"][2]["ref"]["export_id"] =
        json!(id)
    })
  };
  let conflict = manual(
    &base,
    &reference(EXPORT_B),
    &reference("01900123-4567-7000-8000-000000000003"),
    "block:RAAAAAAAAAA",
  );
  assert!(!conflict.diff.is_empty());
}

#[test]
fn merging_a_new_export_with_deleted_target_fails_validation() {
  let base = paragraphs("ab");
  let current = paragraphs("a");
  let result = resolve(
    &baseline(&base).unwrap(),
    &current,
    &exported(),
    &BTreeMap::new(),
  );
  assert!(result.is_err());
}

#[test]
fn v13_conflicts_distinguish_inline_imports_without_resolving_them()
 {
  let base = edit(exported(), |v| {
    v["schema_version"] = json!(13);
    v["metadata"]["exports"][0]["target"] = json!({
      "kind":"range","parent":"aAAAAAAAAAA",
      "start":{"key":"aAAAAAAAAAE","offset":0},
      "end":{"key":"aAAAAAAAAAE","offset":1}
    });
    v["doc-root"]["children"][1]["children"] = json!([{
      "type":"inline_reference","key":"bAAAAAAAAAE",
      "ref":{"kind":"import","document":EXPORT_B,"export_id":EXPORT_A}
    }]);
  });
  let change = |id| {
    edit(base.clone(), |v| {
      v["doc-root"]["children"][1]["children"][0]["ref"]["export_id"] =
        json!(id);
    })
  };
  let conflict = manual(
    &base,
    &change(EXPORT_B),
    &change("01900123-4567-7000-8000-000000000003"),
    "block:bAAAAAAAAAA",
  );
  assert!(!conflict.diff.is_empty());
}

#[test]
fn merge_named_results_as_source_and_keep_export_identity() {
  let base = edit(empty(), |v| {
    *v = serde_json::from_str(include_str!(
      "../../../ssdf/tests/fixtures/body-functions.json"
    ))
    .unwrap();
    v["metadata"] = json!({"exports":[{
      "id": EXPORT_A, "name": "人物",
      "target":{"kind":"result","region":"region0001A","output":"output0002A"}
    }]});
  });
  let reorder = |v: &mut Value| {
    let items = v["doc-root"]["children"][1]["outputs"]
      .as_array_mut()
      .unwrap();
    items.reverse();
    items[0]["name"] = json!("一覧");
  };
  let local = edit(base.clone(), reorder);
  let incoming = edit(base.clone(), |v| {
    v["doc-root"]["children"][0]["children"][1]["name"] =
      json!("統計");
    v["metadata"]["exports"][0]["name"] = json!("登場人物");
  });
  let (merged, conflicts) = resolve(
    &baseline(&base).unwrap(),
    &local,
    &incoming,
    &BTreeMap::new(),
  )
  .unwrap();
  assert!(conflicts.is_empty());
  assert_eq!(merged, edit(incoming, reorder));
  let other = edit(base.clone(), |v| {
    v["doc-root"]["children"][1]["outputs"][1]["formula"]["source"] =
      json!("list_of(column(table(\"people0000A\"), \"年齢\"))");
  });
  let conflict =
    manual(&base, &local, &other, "block:region0001A");
  assert!(!conflict.diff.is_empty());
  let summary = json!(conflict.diff).to_string();
  assert!(
    summary.contains("list_of") && summary.contains("一覧")
  );
  assert!(!summary.contains("Beryl"));
}

#[test]
fn changing_only_a_formula_input_shows_both_choices() {
  let base = edit(empty(), |v| {
    *v = serde_json::from_str(include_str!(
      "../../../ssdf/tests/fixtures/direct-inputs.json"
    ))
    .unwrap();
  });
  for (key, pointer, left, right) in [
    (
      "line000000A",
      "/0/children/1/outputs/0/formula/input/export_id",
      EXPORT_A,
      EXPORT_B,
    ),
    (
      "scores0000A",
      "/1/body/rows/0/cols/0/formula/input/target/key",
      "Cell000013A",
      "Cell000014A",
    ),
    (
      "region0001A",
      "/2/outputs/0/formula/input/target/key",
      "people0001A",
      "people0002A",
    ),
  ] {
    let change = |id: &str| {
      edit(base.clone(), |v| {
        *v["doc-root"]["children"]
          .pointer_mut(pointer)
          .unwrap() = json!(id);
      })
    };
    let conflict = manual(
      &base,
      &change(left),
      &change(right),
      &format!("block:{key}"),
    );
    for (exclude, id) in [("insert", left), ("delete", right)] {
      let side: String = conflict
        .diff
        .iter()
        .filter(|part| part.kind != exclude)
        .map(|part| part.text.as_str())
        .collect();
      assert!(side.contains(id));
    }
  }
}
