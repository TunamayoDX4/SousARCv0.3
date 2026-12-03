mod common;
use common::{doc, request};
use sousarc_model::Kind;
use sousarc_search::{
  Analyzer, Condition::*, SearchRequest, Token, normalize, run,
  validate_request,
};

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
    assert_eq!(&text[e.start..e.end], expected, "{text}");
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
      validate_request(&r, r.book.is_none(), false).is_err(),
      "{r:?}"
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
