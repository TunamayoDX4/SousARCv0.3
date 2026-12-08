//! Offline replay of actual Lindera 7.3.0 normal-mode tokens from both
//! development ZIPs. Input strings, byte offsets, POS, lemmas and readings
//! come directly from `lindera tokenize -d <dictionary> -o json`.
mod common;
use common::{doc, request};
use sousarc_search::{Analyzer, Token, normalize, run};
use std::collections::BTreeMap;

struct Recorded(BTreeMap<String, Vec<Token>>);
impl Analyzer for Recorded {
  fn analyze(&self, text: &str) -> Result<Vec<Token>, String> {
    self
      .0
      .get(text)
      .cloned()
      .ok_or_else(|| format!("missing token fixture {text}"))
  }
}

#[test]
fn labeled_precision_at_one() {
  let samples =
    ["交換所", "森の交換札", "森を走った", "走者の記録"];
  let documents: Vec<_> = samples
    .iter()
    .map(|s| doc(s, &[("title", None, s)]))
    .collect();
  let labels = [
    ("交換所", "交換所"),
    ("交換札", "森の交換札"),
    ("走る", "森を走った"),
  ];
  let dictionaries: BTreeMap<
    String,
    BTreeMap<String, Vec<Token>>,
  > = serde_json::from_str(include_str!(
    "data/lindera-7.3.0.json"
  ))
  .unwrap();
  for (name, tokens) in dictionaries {
    let analyzer = Recorded(tokens);
    let mut correct = [0; 3];
    for (query, expected) in labels {
      let mut r = request(query, "bm25");
      let legacy = samples
        .iter()
        .find(|s| normalize(s).starts_with(&normalize(query)));
      correct[0] += usize::from(legacy == Some(&expected));
      r.methods = None;
      let auto = run(&r, &documents, None).unwrap();
      correct[1] += usize::from(
        auto
          .hits
          .first()
          .is_some_and(|h| h.entry.key == expected),
      );
      r.methods = request(query, "bm25").methods;
      r.preprocess = Some("lindera".into());
      let ranked =
        run(&r, &documents, Some(&analyzer)).unwrap();
      correct[2] += usize::from(
        ranked
          .hits
          .first()
          .is_some_and(|h| h.entry.key == expected),
      );
    }
    assert_eq!(
      correct,
      [1, 2, 3],
      "{name} top-1 successes out of three labels"
    );
  }
}
