use serde::Deserialize;
use sousarc_search::{
  Analyzer, SearchDocument, SearchRequest, run,
};
use std::io;

#[derive(Deserialize)]
struct Fixture {
  documents: Vec<SearchDocument>,
  requests: Vec<SearchRequest>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let fixture: Fixture =
    serde_json::from_reader(io::stdin().lock())?;
  #[cfg(feature = "dictionary")]
  let dictionary = std::env::var_os("SOUSARC_TEST_IPADIC")
    .map(|dir| {
      sousarc_lindera::DictionaryAnalyzer::load(
        std::path::Path::new(&dir),
      )
    })
    .transpose()?;
  #[cfg(feature = "dictionary")]
  let analyzer: Option<&dyn Analyzer> =
    dictionary.as_ref().map(|value| value as &dyn Analyzer);
  #[cfg(not(feature = "dictionary"))]
  let analyzer: Option<&dyn Analyzer> = None;
  let results: Vec<_> = fixture
    .requests
    .iter()
    .map(|request| run(request, &fixture.documents, analyzer))
    .collect::<Result<_, _>>()?;
  println!("{}", serde_json::to_string(&results)?);
  Ok(())
}
