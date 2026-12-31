use sousarc_test_assertions::assert_eq_redacted as assert_eq;
mod common;
use common::{doc, request};
use sousarc_model::Kind;
use sousarc_search::{
  Analyzer, Condition::*, SearchRequest, Token, normalize, run,
  run_with_nodes, validate_request,
};

#[test]
fn table_metadata_conditions_and_results_are_scoped_to_each_table()
 {
  let mut document = doc(
    "tables",
    &[
      ("title", None, "red"),
      ("table", Some("a"), "red"),
      ("table", Some("a"), "blue"),
      ("table", Some("b"), "red"),
      ("table", Some("b"), "obsolete"),
      ("table", Some("c"), "blue"),
      ("table", Some("d"), "red"),
      ("body", Some("section"), "obsolete"),
    ],
  );
  document.snippet = "Document summary".into();
  let docs = [
    document,
    doc("without table", &[("body", None, "blue")]),
  ];
  let keys = docs
    .iter()
    .map(|doc| {
      doc.fragments.iter().map(|f| f.anchor.clone()).collect()
    })
    .collect::<Vec<_>>();
  let t = |s: &str| Term(s.into());
  let mut r = request("", "exact");
  r.fields = vec!["table".into()];
  r.condition = Some(And(vec![
    t("red"),
    t("blue"),
    Not(Box::new(t("obsolete"))),
  ]));
  let result = run_with_nodes(&r, &docs, None, &keys).unwrap();
  assert_eq!(result.response.hits.len(), 1);
  let hit = &result.response.hits[0];
  assert_eq!(hit.anchor.as_deref(), Some("a"));
  assert_eq!(hit.field, "table");
  assert_eq!(hit.snippet, "red");
  assert_eq!(hit.score, 0.25);
  assert_eq!(
    hit
      .evidence
      .iter()
      .map(|e| e.fragment)
      .collect::<Vec<_>>(),
    [1, 2]
  );
  assert_eq!(result.node_hits.len(), 1);
  assert_eq!(result.node_hits[0].node_handle, "a");
  assert_eq!(result.node_hits[0].snippet, "red");

  r.condition =
    Some(And(vec![t("red"), Not(Box::new(t("obsolete")))]));
  let result = run(&r, &docs, None).unwrap();
  assert_eq!(
    result
      .hits
      .iter()
      .map(|h| h.anchor.as_deref())
      .collect::<Vec<_>>(),
    [Some("a"), Some("d")]
  );
  r.limit = Some(1);
  assert_eq!(run(&r, &docs, None).unwrap().hits.len(), 1);
  r.limit = None;

  r.condition = Some(Not(Box::new(t("obsolete"))));
  let result = run_with_nodes(&r, &docs, None, &keys).unwrap();
  assert_eq!(
    result
      .response
      .hits
      .iter()
      .map(|h| h.anchor.as_deref())
      .collect::<Vec<_>>(),
    [Some("a"), Some("c"), Some("d")]
  );
  assert_eq!(
    result
      .node_hits
      .iter()
      .map(|h| h.node_handle.as_str())
      .collect::<Vec<_>>(),
    ["a", "c", "d"]
  );

  r.fields.push("body".into());
  r.condition = Some(And(vec![t("red"), t("obsolete")]));
  let result = run(&r, &docs, None).unwrap();
  assert_eq!(result.hits.len(), 1);
  assert_eq!(result.hits[0].anchor.as_deref(), Some("a"));
  assert_eq!(result.hits[0].snippet, "red");
  r.condition =
    Some(And(vec![t("red"), Not(Box::new(t("obsolete")))]));
  assert!(run(&r, &docs, None).unwrap().hits.is_empty());
}

#[test]
fn normalization_maps_expansion_composition_and_reordered_marks()
 {
  for (text, needle, expected) in [
    ("　AＢＣ　", "bc", "ＢＣ"),
    ("前㍿後", "式", "㍿"),
    ("前ｶﾞ後", "ガ", "ｶﾞ"),
    ("前E\u{301}後", "é", "E\u{301}"),
    ("前İ後", "\u{307}", "İ"),
    ("前\u{1100}\u{1161}後", "가", "\u{1100}\u{1161}"),
    ("前A\u{315}\u{300}後", "à", "A\u{315}\u{300}"),
    ("前A\u{315}\u{300}後", "\u{315}", "\u{315}"),
    ("Ｊ　ＦＯＯ Bar", "oo", "ＯＯ"),
  ] {
    assert!(normalize(text).contains(&normalize(needle)));
    let response = run(
      &request(needle, "partial"),
      &[doc("d", &[("body", None, text)])],
      None,
    )
    .unwrap();
    let e = &response.hits[0].evidence[0];
    assert_eq!(&text[e.start..e.end], expected);
  }
  assert_eq!(normalize("　Ｈi ｶﾞ  "), "hi ガ");
}

#[test]
fn preprocessed_tokens_and_unsplit_original_coexist() {
  let docs = [doc(
    "d",
    &[("body", None, "  ＡＢＣ　ＤＥ\n  ＦＧＨ  ")],
  )];
  for (mode, term, expected) in [
    ("whitespace", "de", "ＤＥ"),
    ("lines", "abc de", "ＡＢＣ　ＤＥ"),
    ("identity", "abc de\n  fgh", "ＡＢＣ　ＤＥ\n  ＦＧＨ"),
    ("whitespace", "abc de\n  fgh", "ＡＢＣ　ＤＥ\n  ＦＧＨ"),
  ] {
    let mut r = request("", "exact");
    r.condition = Some(Term(term.into()));
    r.preprocess = Some(mode.into());
    let results = run(&r, &docs, None).unwrap();
    let e = &results.hits[0].evidence[0];
    assert_eq!(
      &docs[0].fragments[0].text[e.start..e.end],
      expected
    );
  }
}

#[test]
fn document_boolean_joins_across_sections_and_reports_only_successful_branches()
 {
  let docs = [
    doc(
      "valid",
      &[("title", None, "red"), ("body", Some("b"), "blue")],
    ),
    doc(
      "excluded",
      &[
        ("title", None, "red"),
        ("body", Some("b"), "blue deprecated"),
      ],
    ),
    doc("unrelated", &[("heading", None, "blue")]),
  ];
  let t = |s: &str| Term(s.into());
  let mut r = request("", "exact");
  r.condition = Some(And(vec![
    t("red"),
    Not(Box::new(Not(Box::new(t("blue"))))),
    Not(Box::new(t("deprecated"))),
  ]));
  let response = run(&r, &docs, None).unwrap();
  assert_eq!(response.hits.len(), 1);
  assert_eq!(response.hits[0].evidence.len(), 2);
  assert_eq!(
    response.hits[0].evidence[1].anchor.as_deref(),
    Some("b")
  );
  r.condition =
    Some(Or(vec![And(vec![t("lost"), t("blue")]), t("red")]));
  let response = run(&r, &docs, None).unwrap();
  assert_eq!(response.hits.len(), 2);
  assert!(
    response
      .hits
      .iter()
      .all(|h| h.evidence.iter().all(|e| e.term == "red"))
  );
  r.condition = Some(Not(Box::new(t("red"))));
  let response = run(&r, &docs, None).unwrap();
  assert_eq!(response.hits[0].entry.key, "unrelated");
  assert_eq!(response.hits[0].score, 0.);
  assert!(response.hits[0].evidence.is_empty());
}

#[test]
fn weighted_pooling_sort_limit_and_filters() {
  let mut docs = vec![
    doc(
      "first",
      &[("body", Some("a"), "cat"), ("body", Some("b"), "cat")],
    ),
    doc("second", &[("body", Some("a"), "cat")]),
    doc("third", &[("title", None, "cat")]),
  ];
  docs[1].snippet = "Short summary".into();
  docs[2].entry.kind = Kind::Tag;
  let mut r = SearchRequest {
    query: "cat".into(),
    explain: true,
    ..Default::default()
  };
  let results = run(&r, &docs, None).unwrap().hits;
  assert_eq!(
    results
      .iter()
      .map(|h| h.entry.key.as_str())
      .collect::<Vec<_>>(),
    ["third", "first", "second"]
  );
  assert_eq!(results[0].score, 0.875);
  assert_eq!(results[1].score, results[2].score);
  assert_eq!(results[1].anchor.as_deref(), Some("a"));
  assert_eq!(results[2].snippet, "Short summary");
  assert_eq!(
    results[1].score,
    results[1]
      .evidence
      .iter()
      .map(|e| e.contribution)
      .sum::<f64>()
  );
  r.sort = Some("tree".into());
  r.limit = Some(1);
  r.explain = false;
  let response = run(&r, &docs, None).unwrap();
  assert!(!response.incomplete);
  assert_eq!(response.hits.len(), 1);
  assert_eq!(response.hits[0].entry.key, "first");
  assert!(response.hits[0].evidence.is_empty());
  r.kinds = vec![Kind::Tag];
  r.fields = vec!["body".into()];
  assert!(run(&r, &docs, None).unwrap().hits.is_empty());
}

#[test]
fn regex_distance_vector_and_snippet_refer_to_original_text() {
  let text = format!("{}　ＣＡＦÉ", "前".repeat(240));
  let docs = [doc("d", &[("body", Some("s"), &text)])];
  let r = request(r"CAF\p{L}$", "regex");
  let response = run(&r, &docs, None).unwrap();
  let h = &response.hits[0];
  let e = &h.evidence[0];
  assert_eq!(&text[e.start..e.end], "ＣＡＦÉ");
  assert!(h.snippet.contains("ＣＡＦÉ"));
  assert!(h.snippet.chars().count() <= 160);
  let docs = [doc("d", &[("title", None, "船の ＣＡＦÉ")])];
  let h = run(&request("cafe", "distance"), &docs, None)
    .unwrap()
    .hits
    .remove(0);
  assert_eq!(h.evidence[0].raw, 1.);
  assert_eq!(
    &docs[0].fragments[0].text
      [h.evidence[0].start..h.evidence[0].end],
    "ＣＡＦÉ"
  );
  let docs = [
    doc("weak", &[("title", None, "ac")]),
    doc("same", &[("title", None, "ＡＢ")]),
    doc("none", &[("title", None, "xz")]),
  ];
  let hits =
    run(&request("ab", "vector"), &docs, None).unwrap().hits;
  assert_eq!(hits.len(), 2);
  assert_eq!(hits[0].entry.key, "same");
  assert!((hits[1].score - 1. / 3.).abs() < 1e-12);
}

#[test]
fn bm25_uses_filtered_corpus_stats_length_and_token_frequency()
{
  let mut docs = vec![
    doc("short", &[("body", None, "x x")]),
    doc("long", &[("body", None, "x filler y")]),
    doc("other", &[("body", None, "filler y z")]),
  ];
  let mut r = request("x", "bm25");
  r.fields = vec!["body".into()];
  let a = run(&r, &docs, None).unwrap().hits;
  assert_eq!(a[0].entry.key, "short");
  let idf = (1_f64 + (3. - 2. + 0.5) / (2. + 0.5)).ln();
  let raw = idf * 2. * 2.2
    / (2. + 1.2 * (0.25 + 0.75 * 2. / (8. / 3.)));
  assert!((a[0].evidence[0].raw - raw).abs() < 1e-12);
  docs.push(doc("ignored", &[("heading", None, "x x x")]));
  assert_eq!(
    run(&r, &docs, None).unwrap().hits[0].score,
    a[0].score
  );
}

#[test]
fn truncation_discards_incomplete_documents_and_keeps_completed_ones()
 {
  let big = "x".repeat(65537);
  let docs = [
    doc(
      "incomplete",
      &[("title", None, "q"), ("body", None, &big)],
    ),
    doc("complete", &[("title", None, "q")]),
  ];
  let mut r = request("", "partial");
  r.condition = Some(Not(Box::new(Term("reject".into()))));
  let response = run(&r, &docs, None).unwrap();
  assert!(response.incomplete);
  assert_eq!(response.hits.len(), 1);
  assert_eq!(response.hits[0].entry.key, "complete");
}

#[test]
fn defensive_validation_runs_even_with_an_empty_corpus() {
  let mut invalid = Vec::new();
  let mut r = request("a", "regex");
  r.book = None;
  invalid.push(r);
  let mut r = request("a", "exact");
  r.fields = vec!["bogus".into()];
  invalid.push(r);
  let mut r = request("a", "exact");
  r.condition = Some(Term("x".into()));
  invalid.push(r);
  let mut r = request("a", "exact");
  r.preprocess = Some("lindera".into());
  invalid.push(r);
  let mut r = request("a", "exact");
  r.limit = Some(201);
  invalid.push(r);
  let mut r = request("a", "exact");
  r.sort = Some("bad".into());
  invalid.push(r);
  let mut r = request("a", "exact");
  r.book = Some("bad".into());
  invalid.push(r);
  invalid.push(request("(", "regex"));
  invalid.push(request("a", "unknown"));
  invalid.push(request(&"a".repeat(257), "exact"));
  invalid.push(request(&"a ".repeat(17), "exact"));
  for weight in [f64::NAN, f64::INFINITY, -1., 101., 0.] {
    let mut r = request("a", "exact");
    r.methods = Some([("exact".into(), weight)].into());
    invalid.push(r);
  }
  let mut r = request("", "exact");
  r.condition = Some(And(vec![]));
  invalid.push(r);
  let mut r = request("", "exact");
  r.condition = Some(
    (0..10).fold(Term("q".into()), |e, _| Not(Box::new(e))),
  );
  invalid.push(r);
  for r in invalid {
    assert!(
      validate_request(&r, r.book.is_none(), false).is_err()
    );
    assert!(run(&r, &[], None).is_err());
  }
  assert!(
    run(&SearchRequest::default(), &[], None)
      .unwrap()
      .hits
      .is_empty()
  );
}

struct BadAnalyzer;
impl Analyzer for BadAnalyzer {
  fn analyze(&self, _: &str) -> Result<Vec<Token>, String> {
    Ok(vec![Token {
      surface: "x".into(),
      base_form: None,
      reading: None,
      part_of_speech: None,
      start: 1,
      end: 2,
    }])
  }
}

#[test]
fn invalid_analyzer_offsets_are_rejected() {
  let mut r = request("x", "exact");
  r.preprocess = Some("lindera".into());
  assert!(
    run(
      &r,
      &[doc("d", &[("body", None, "猫")])],
      Some(&BadAnalyzer)
    )
    .is_err()
  );
}

#[test]
fn bm25_keeps_inverse_frequency_across_plain_query_leaves() {
  let docs = [
    doc(
      "common repeated",
      &[("title", None, "rare common common")],
    ),
    doc(
      "rare repeated",
      &[("title", None, "rare rare common")],
    ),
    doc("background", &[("title", None, "common background")]),
  ];
  let hits = run(&request("common rare", "bm25"), &docs, None)
    .unwrap()
    .hits;
  assert_eq!(hits.len(), 2);
  assert!(hits[0].score > hits[1].score);
  assert_eq!(hits[0].entry.key, "rare repeated");
}

#[test]
fn anchored_regex_can_match_a_preprocessed_token_and_empty_boundaries()
 {
  let docs = [doc("d", &[("body", None, "前　ＡＢＣ　後")])];
  for (pattern, expected) in [(r"^abc$", "ＡＢＣ"), (r"$", "")]
  {
    let hits = run(&request(pattern, "regex"), &docs, None)
      .unwrap()
      .hits;
    let e = &hits[0].evidence[0];
    assert_eq!(
      &docs[0].fragments[0].text[e.start..e.end],
      expected
    );
  }
}

#[test]
fn an_expensive_scan_preserves_only_whole_documents() {
  let docs: Vec<_> = (0..4097)
    .map(|i| doc(&i.to_string(), &[("body", None, "q")]))
    .collect();
  let mut r = request("q", "exact");
  r.limit = Some(1);
  let response = run(&r, &docs, None).unwrap();
  assert!(response.incomplete);
  assert_eq!(response.hits[0].entry.key, "0");
}

mod proximity {
  use super::*;
  use serde_json::{Value, from_value, json, to_value};
  use sousarc_search::{
    Proximity, RelationWeights, SearchContext,
  };
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  fn key(n: u128) -> String {
    uuid::Uuid::from_u128(n).to_string()
  }

  fn context(anchor: u128, active: &[u128]) -> SearchContext {
    SearchContext {
      anchor_page: Some(key(anchor)),
      active_documents: active
        .iter()
        .copied()
        .map(key)
        .collect(),
      ..Default::default()
    }
  }

  fn check(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-13);
  }

  #[test]
  fn scores_all_matches_before_limit_using_filtered_intermediates()
   {
    let mut docs = [
      doc(&key(1), &[("title", None, "cat")]), // earlier weak link
      doc(&key(2), &[("title", None, "cat")]), // stronger two parents
      doc(&key(3), &[("body", None, "cat")]),
      doc(&key(4), &[("body", None, "anchor")]),
    ];
    docs[2].entry.parent = Some(key(2));
    docs[2].entry.kind = Kind::Tag;
    docs[3].entry.parent = Some(key(3));
    docs[3].links = vec![key(1), key(2), key(1)];
    let mut r = request("cat", "exact");
    r.limit = Some(1);
    r.kinds = vec![Kind::Page];
    r.fields = vec!["title".into()];
    let base = run(&r, &docs, None).unwrap().hits.remove(0);
    assert_eq!(base.entry.key, key(1));
    r.context = Some(context(4, &[4, 4]));
    let h = run(&r, &docs, None).unwrap().hits.remove(0);
    assert_eq!(h.entry.key, key(2));
    let p = h.proximity.unwrap();
    assert_eq!(p.anchor_distance, Some(2));
    assert_eq!(p.active_distance, Some(2));
    check(p.anchor_strength, 0.64);
    check(p.active_strength, 0.64);
    check(p.bonus, base.score * 0.20 * 0.64);
    check(h.score, base.score + p.bonus);

    r.sort = Some("tree".into());
    let h = run(&r, &docs, None).unwrap().hits.remove(0);
    assert_eq!(h.entry.key, key(1));
    check(h.proximity.unwrap().anchor_strength, 0.08);
    r.explain = false;
    let plain = run(&r, &docs, None).unwrap().hits.remove(0);
    assert_eq!(h.score, plain.score);
    assert!(
      to_value(plain).unwrap().get("proximity").is_none()
    );

    r.query = "absent".into();
    assert!(run(&r, &docs, None).unwrap().hits.is_empty());
  }

  #[test]
  fn directional_weights_and_undirected_relations_use_the_best_source_once()
   {
    let mut docs: Vec<_> = (1..=5)
      .map(|n| doc(&key(n), &[("title", None, "q")]))
      .collect();
    docs[1].entry.parent = Some(key(1));
    docs[1].tags = vec![key(3), key(3)];
    docs[2].entry.kind = Kind::Tag;
    docs[3].links = vec![key(3), key(3), key(4)];
    let mut r = request("q", "exact");
    r.sort = Some("tree".into());
    r.context = Some(context(1, &[4, 2, 4]));
    let hits = run(&r, &docs, None).unwrap().hits;
    let evidence: Vec<_> =
      hits.iter().map(|h| h.proximity.unwrap()).collect();
    check(evidence[1].anchor_strength, 0.4);
    check(evidence[2].anchor_strength, 0.4 * 0.24);
    check(evidence[3].anchor_strength, 0.4 * 0.24 * 0.08);
    assert_eq!(evidence[0].anchor_distance, Some(0));
    check(evidence[0].active_strength, 0.8);
    check(evidence[2].active_strength, 0.24);
    assert_eq!(evidence[1].active_distance, Some(0));
    check(
      evidence[1].bonus,
      hits[1].evidence[0].contribution * 0.10,
    );
    assert_eq!(evidence[4], Proximity::default());

    let mut active_only = context(1, &[2, 2, 4]);
    active_only.anchor_page = None;
    r.context = Some(active_only);
    let hits = run(&r, &docs, None).unwrap().hits;
    let p = hits[0].proximity.unwrap();
    assert_eq!(p.anchor_distance, None);
    assert_eq!(p.active_distance, Some(1));
    check(p.active_strength, 0.8);
    check(p.bonus, hits[0].evidence[0].contribution * 0.08);

    // The reverse tag edge is enabled. The next upward edge is disabled.
    let mut c = context(3, &[]);
    c.weights = RelationWeights {
      parent: 0,
      child: 10,
      tag: 7,
      link: 9,
    };
    r.context = Some(c);
    let hits = run(&r, &docs, None).unwrap().hits;
    assert_eq!(
      hits[0].proximity.unwrap().anchor_distance,
      None
    );
    check(hits[1].proximity.unwrap().anchor_strength, 0.56);
    check(hits[3].proximity.unwrap().anchor_strength, 0.72);
    let mut c = context(1, &[]);
    c.weights = RelationWeights {
      parent: 0,
      child: 0,
      tag: 0,
      link: 0,
    };
    r.context = Some(c);
    let hits = run(&r, &docs, None).unwrap().hits;
    assert_eq!(
      hits[0].proximity.unwrap().anchor_distance,
      Some(0)
    );
    assert!(
      hits[1..]
        .iter()
        .all(|h| h.proximity == Some(Proximity::default()))
    );
  }

  #[test]
  fn only_documents_in_the_projection_can_be_sources_or_intermediates()
   {
    let mut docs = [
      doc(&key(1), &[("title", None, "q")]),
      doc(&key(2), &[("title", None, "q")]),
    ];
    for d in &mut docs {
      d.entry.parent = Some(key(97));
      d.entry.workshop = Some(key(96));
      d.tags = vec![key(98)];
      d.links = vec![key(99)];
    }
    let mut r = request("q", "exact");
    r.context = Some(context(1, &[96, 97, 98, 99]));
    let hits = run(&r, &docs, None).unwrap().hits;
    assert_eq!(
      hits[0].proximity.unwrap().active_distance,
      None
    );
    assert_eq!(
      hits[1].proximity.unwrap(),
      Proximity::default()
    );
    r.context = Some(context(99, &[97, 98]));
    let invisible = run(&r, &docs, None).unwrap().hits;
    r.context = None;
    let baseline = run(&r, &docs, None).unwrap().hits;
    assert_eq!(
      to_value(invisible).unwrap(),
      to_value(baseline).unwrap()
    );
  }

  #[test]
  fn wire_defaults_preserve_old_snapshots_and_bound_user_inputs()
   {
    let mut snapshot = to_value(doc(&key(1), &[])).unwrap();
    let object = snapshot.as_object_mut().unwrap();
    object.remove("links");
    object.remove("tags");
    let restored: sousarc_search::SearchDocument =
      from_value(snapshot).unwrap();
    assert!(
      restored.links.is_empty() && restored.tags.is_empty()
    );
    let legacy_hit: sousarc_search::SearchHit = from_value(json!({
      "entry": restored.entry, "field": "title", "anchor": null,
      "snippet": "", "score": 1
    })).unwrap();
    assert!(legacy_hit.proximity.is_none());
    assert_eq!(
      to_value(Proximity::default()).unwrap(),
      json!({
        "anchor_distance": null, "active_distance": null,
        "anchor_strength": 0.0, "active_strength": 0.0, "bonus": 0.0
      })
    );
    let no_context: SearchRequest =
      from_value(json!({})).unwrap();
    assert!(no_context.context.is_none());
    let request = |context: Value| {
      from_value::<SearchRequest>(json!({"context":context}))
    };
    let p = request(json!({"weights":{"link":0}}))
      .unwrap()
      .context
      .unwrap()
      .weights;
    assert_eq!(
      [p.parent, p.child, p.tag, p.link],
      [10, 5, 3, 0]
    );
    for invalid in [
      json!({"unknown":true}),
      json!({"weights":{"other":2}}),
      json!({"weights":{"link":2.5}}),
      json!({"weights":{"tag":-1}}),
      json!({"weights":{"parent":256}}),
      json!({"active_documents":null}),
    ] {
      assert!(request(invalid).is_err());
    }
    for invalid in [
      json!({"anchor_page":"bogus"}),
      json!({"active_documents":[""]}),
      json!({"weights":{"child":11}}),
      json!({"weights":{"link":255}}),
    ] {
      let r = request(invalid).unwrap();
      assert!(validate_request(&r, true, false).is_err());
      assert!(run(&r, &[], None).is_err());
    }
  }
}

#[test]
fn raw_preserves_case_width_whitespace_and_source_offsets() {
  let source = "  Ａb猫 ";
  let docs = [doc("one", &[("body", None, source)])];
  for (method, term, expected) in [
    ("exact", source, Some(source)),
    ("exact", "Ａb猫", None),
    ("partial", "Ａb", Some("Ａb")),
    ("partial", "ab", None),
    ("regex", "ＡB", None),
    ("regex", "(?i)ＡB", Some("Ａb")),
  ] {
    let mut r = request("", method);
    r.preprocess = Some("raw".into());
    r.condition = Some(Term(term.into()));
    let result = run(&r, &docs, None).unwrap();
    let matched = result.hits.first().map(|hit| {
      let reason = &hit.evidence[0];
      &source[reason.start..reason.end]
    });
    assert_eq!(matched, expected);
  }
}

#[test]
fn node_ranking_uses_successful_branches_and_dedupes_matching_fragments()
 {
  let documents = [doc(
    "first",
    &[
      ("title", None, "red"),
      ("body", Some("section"), "red"),
      ("body", Some("section"), "blue"),
      ("body", Some("section"), "red"),
      ("body", Some("section"), "red"),
      ("body", Some("section"), "blue"),
      ("body", Some("section"), "ignored"),
    ],
  )];
  let keys = [vec![
    None,
    Some("paragraph".into()),
    Some("code".into()),
    Some("code".into()),
    Some("code".into()),
    Some("last".into()),
    Some("failed-branch".into()),
  ]];
  let t = |s: &str| Term(s.into());
  let mut r = request("", "exact");
  r.condition = Some(Or(vec![
    And(vec![t("red"), t("blue"), t("red")]),
    And(vec![t("ignored"), t("missing")]),
  ]));

  let legacy = run(&r, &documents, None).unwrap();
  let extended =
    sousarc_search::run_with_nodes(&r, &documents, None, &keys)
      .unwrap();
  assert_eq!(
    serde_json::to_value(extended.response).unwrap(),
    serde_json::to_value(legacy).unwrap(),
  );
  let hits = &extended.node_hits;
  assert_eq!(
    hits
      .iter()
      .map(|hit| hit.node_handle.as_str())
      .collect::<Vec<_>>(),
    ["code", "paragraph", "last"],
  );
  // Four positive leaves in the expression, only two in a successful branch.
  assert_eq!(hits[0].score, 0.125);
  assert_eq!(hits[1].score, 0.0625);
  assert_eq!(hits[2].score, 0.0625);
  assert_eq!(hits[0].snippet, "blue");

  r.limit = Some(1);
  r.sort = Some("tree".into());
  let tree =
    sousarc_search::run_with_nodes(&r, &documents, None, &keys)
      .unwrap();
  assert_eq!(tree.node_hits.len(), 1);
  assert_eq!(tree.node_hits[0].node_handle, "paragraph");

  r.condition = Some(Not(Box::new(t("missing"))));
  let negative =
    sousarc_search::run_with_nodes(&r, &documents, None, &keys)
      .unwrap();
  assert_eq!(negative.response.hits.len(), 1);
  assert!(negative.node_hits.is_empty());
}

#[test]
fn node_limit_applies_independently_and_ties_keep_document_then_fragment_order()
 {
  let documents = [
    doc("first", &[("title", None, "hit")]),
    doc(
      "second",
      &[
        ("body", Some("legacy"), "hit"),
        ("body", Some("legacy"), "hit"),
      ],
    ),
    doc("third", &[("body", Some("legacy"), "hit")]),
  ];
  let keys = [
    vec![None],
    vec![Some("b".into()), Some("a".into())],
    vec![Some("z".into())],
  ];
  let mut r = request("hit", "exact");
  r.limit = Some(2);
  let hits =
    sousarc_search::run_with_nodes(&r, &documents, None, &keys)
      .unwrap();
  assert_eq!(hits.response.hits[0].entry.key, "first");
  assert_eq!(hits.node_hits.len(), 2);
  assert_eq!(hits.node_hits[0].document_key, "second");
  assert_eq!(hits.node_hits[0].node_handle, "b");
  assert_eq!(hits.node_hits[1].node_handle, "a");
  r.limit = Some(1);
  let hits =
    sousarc_search::run_with_nodes(&r, &documents, None, &keys)
      .unwrap();
  assert_eq!(hits.response.hits[0].entry.key, "first");
  assert_eq!(hits.node_hits[0].document_key, "second");
}

#[test]
fn ruby_matches_keep_base_excerpt_and_node_identity() {
  let prefix = "序".repeat(180);
  let text = format!("{prefix}月影が差す");
  let mut page = doc(
    "page",
    &[
      ("body", Some("section"), &text),
      ("body", Some("section"), "つきかげ"),
    ],
  );
  page.fragments[1].reading_of = Some((0, prefix.len()));
  let keys = [vec![Some("line".into()), Some("line".into())]];
  for query in ["月影", "つきかげ"] {
    let found = sousarc_search::run_with_nodes(
      &request(query, "partial"),
      std::slice::from_ref(&page),
      None,
      &keys,
    )
    .unwrap();
    assert_eq!(found.response.hits.len(), 1);
    assert_eq!(found.node_hits.len(), 1);
    assert!(found.node_hits[0].snippet.contains("月影が差す"));
    assert_eq!(
      found.response.hits[0].snippet,
      found.node_hits[0].snippet
    );
    assert_eq!(found.node_hits[0].node_handle, "line");
  }
}

#[test]
fn resolution_defaults_to_source_and_requires_a_string() {
  use serde_json::{from_value, json, to_value};
  use sousarc_search::Resolution;
  let source: SearchRequest = from_value(json!({})).unwrap();
  assert_eq!(source.resolution, Resolution::Source);
  for mode in ["source", "resolved"] {
    let request: SearchRequest =
      from_value(json!({"resolution":mode})).unwrap();
    assert_eq!(to_value(request).unwrap()["resolution"], mode);
  }
  for invalid in
    [json!(null), json!("expanded"), json!({"resolved":null})]
  {
    assert!(
      from_value::<SearchRequest>(
        json!({"resolution":invalid})
      )
      .is_err()
    );
  }
}
