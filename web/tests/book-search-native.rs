//! ブラウザーと検索コアを照合するための専用パイプ。
//! `web/tests/book-search.browser.ts` の `nativeResults` が一時 Cargo パッケージを作る。
//! 入力は標準入力の `{"documents":[],"requests":[]}` 形式の JSON 1件。
//! 成功時は要求順の結果配列と LF を標準出力に書く。上の空入力なら `[]`。
//! 辞書を使う場合は `--features dictionary` と展開済み IPADIC の
//! `SOUSARC_TEST_IPADIC` を子に渡す。入力・辞書・検索・出力の失敗は
//! 終了値1と標準エラーの固定コードで判定する。受信側は成功時だけ配列を読む。

use serde::Deserialize;
use sousarc_search::{
  Analyzer, SearchDocument, SearchRequest, SearchResponse, run,
};
use std::{
  io::{self, Write},
  process::ExitCode,
};

#[derive(Deserialize)]
struct Fixture {
  documents: Vec<SearchDocument>,
  requests: Vec<SearchRequest>,
}

enum Failure {
  Input,
  #[cfg(feature = "dictionary")]
  Dictionary,
  Search,
  Output,
  Panic,
}

#[expect(
  clippy::disallowed_methods,
  reason = "Only fixed search test failures reach stderr"
)]
fn write_failure(failure: Failure) {
  let message: &[u8] = match failure {
    Failure::Input => b"test.search.input\n",
    #[cfg(feature = "dictionary")]
    Failure::Dictionary => b"test.search.dictionary\n",
    Failure::Search => b"test.search.run\n",
    Failure::Output => b"test.search.output\n",
    Failure::Panic => b"test.search.panic\n",
  };
  let _ = io::stderr().write_all(message);
}

// The browser test consumes this single JSON array as search data.
struct SearchResults(Vec<SearchResponse>);

#[expect(
  clippy::disallowed_methods,
  reason = "The browser parity test reads only search results from stdout"
)]
fn write_results(
  results: SearchResults,
) -> Result<(), Failure> {
  let mut bytes = serde_json::to_vec(&results.0)
    .map_err(|_| Failure::Output)?;
  bytes.push(b'\n');
  io::stdout()
    .lock()
    .write_all(&bytes)
    .map_err(|_| Failure::Output)
}

fn execute() -> Result<(), Failure> {
  let fixture: Fixture =
    serde_json::from_reader(io::stdin().lock())
      .map_err(|_| Failure::Input)?;
  #[cfg(feature = "dictionary")]
  let dictionary = std::env::var_os("SOUSARC_TEST_IPADIC")
    .map(|dir| {
      sousarc_lindera::DictionaryAnalyzer::load(
        std::path::Path::new(&dir),
      )
    })
    .transpose()
    .map_err(|_| Failure::Dictionary)?;
  #[cfg(feature = "dictionary")]
  let analyzer: Option<&dyn Analyzer> =
    dictionary.as_ref().map(|value| value as &dyn Analyzer);
  #[cfg(not(feature = "dictionary"))]
  let analyzer: Option<&dyn Analyzer> = None;
  let results: Vec<_> = fixture
    .requests
    .iter()
    .map(|request| run(request, &fixture.documents, analyzer))
    .collect::<Result<_, _>>()
    .map_err(|_| Failure::Search)?;
  write_results(SearchResults(results))
}

fn main() -> ExitCode {
  std::panic::set_hook(Box::new(|_| {
    write_failure(Failure::Panic)
  }));
  match execute() {
    Ok(()) => ExitCode::SUCCESS,
    Err(failure) => {
      write_failure(failure);
      ExitCode::FAILURE
    }
  }
}
