mod support;

use sousarc_lindera::DictionaryAnalyzer;
use sousarc_search::Analyzer;

#[test]
fn analyzer_can_be_shared_by_server_threads() {
  fn assert_send_sync<T: Analyzer + Send + Sync>() {}
  assert_send_sync::<DictionaryAnalyzer>();
}

#[test]
#[ignore = "requires the two ZIPs in SOUSARC_LINDERA_FIXTURES"]
fn real_dictionaries_preserve_utf8_offsets_and_morphology() {
  let fixtures = [
    (
      "ipadic",
      "46a7bc91df8649425f1628ce2943ab951eb82a39693cb1e888e750015d2eac50",
    ),
    (
      "ipadic-neologd",
      "d7475a6cd4b52c7d865e4eef6357f423c48ad3ab21fae67b00e2e069fd77291d",
    ),
  ];

  for (name, fingerprint) in fixtures {
    let (_temp, analyzer) =
      support::open_dictionary(name).unwrap();
    assert_eq!(analyzer.name, name);
    assert_eq!(analyzer.fingerprint, fingerprint);
    assert!(analyzer.dir().join("metadata.json").is_file());
    assert!(analyzer.analyze("").unwrap().is_empty());

    let text = "🦊 猫が走った。\n東京スカイツリー";
    let tokens = analyzer.analyze(text).unwrap();
    eprintln!("{name} {tokens:?}");
    assert!(
      tokens
        .windows(2)
        .all(|pair| pair[0].end <= pair[1].start)
    );
    for token in &tokens {
      assert_eq!(
        text.get(token.start..token.end),
        Some(token.surface.as_str())
      );
    }
    let verb =
      tokens.iter().find(|t| t.surface == "走っ").unwrap();
    assert_eq!((verb.start, verb.end), (11, 17));
    assert_eq!(verb.base_form.as_deref(), Some("走る"));
    assert_eq!(verb.reading.as_deref(), Some("ハシッ"));
    assert_eq!(verb.part_of_speech.as_deref(), Some("動詞"));

    let last_word: Vec<_> = tokens
      .iter()
      .filter(|t| t.start >= 24)
      .map(|t| (t.surface.as_str(), t.start, t.end))
      .collect();
    if name == "ipadic-neologd" {
      assert_eq!(last_word, [("東京スカイツリー", 24, 48)]);
    } else {
      assert_eq!(
        last_word,
        [
          ("東京", 24, 30),
          ("スカイ", 30, 39),
          ("ツリー", 39, 48)
        ]
      );
      assert_eq!(tokens[0].base_form, None);
      assert_eq!(tokens[0].reading, None);
    }
  }
}
