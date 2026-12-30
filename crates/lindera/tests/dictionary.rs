mod support;

use sousarc_lindera::DictionaryAnalyzer;
use sousarc_search::Analyzer;
use support::Dictionary;

#[test]
fn analyzer_can_be_shared_by_server_threads() {
  fn assert_send_sync<T: Analyzer + Send + Sync>() {}
  assert_send_sync::<DictionaryAnalyzer>();
}

#[test]
#[ignore = "requires the two ZIPs in SOUSARC_LINDERA_FIXTURES"]
fn real_dictionaries_preserve_utf8_offsets_and_morphology() {
  support::protect_panics();
  for kind in Dictionary::ALL {
    let Ok((_temp, analyzer, _)) =
      support::open_dictionary(kind)
    else {
      panic!(
        "dictionary fixture load or identity check failed"
      );
    };
    assert!(analyzer.dir().join("metadata.json").is_file());
    assert!(
      analyzer
        .analyze("")
        .is_ok_and(|tokens| tokens.is_empty())
    );

    let text = "🦊 猫が走った。\n東京スカイツリー";
    let Ok(tokens) = analyzer.analyze(text) else {
      panic!("dictionary analysis failed");
    };
    assert!(
      tokens
        .windows(2)
        .all(|pair| pair[0].end <= pair[1].start)
    );
    for token in &tokens {
      assert!(
        text.get(token.start..token.end)
          == Some(token.surface.as_str()),
        "invalid token span"
      );
    }
    let verb =
      tokens.iter().find(|t| t.surface == "走っ").unwrap();
    assert_eq!((verb.start, verb.end), (11, 17));
    assert!(verb.base_form.as_deref() == Some("走る"));
    assert!(verb.reading.as_deref() == Some("ハシッ"));
    assert!(verb.part_of_speech.as_deref() == Some("動詞"));

    let last_word: Vec<_> = tokens
      .iter()
      .filter(|t| t.start >= 24)
      .map(|t| (t.surface.as_str(), t.start, t.end))
      .collect();
    if kind == Dictionary::IpadicNeologd {
      assert!(last_word == [("東京スカイツリー", 24, 48)]);
    } else {
      assert!(
        last_word
          == [
            ("東京", 24, 30),
            ("スカイ", 30, 39),
            ("ツリー", 39, 48)
          ]
      );
      assert!(tokens[0].base_form.is_none());
      assert!(tokens[0].reading.is_none());
    }
  }
}
