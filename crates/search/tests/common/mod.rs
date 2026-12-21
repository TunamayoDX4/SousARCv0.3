use sousarc_model::{Entry, Kind};
use sousarc_search::{Fragment, SearchDocument, SearchRequest};

pub fn doc(
  id: &str,
  fields: &[(&str, Option<&str>, &str)],
) -> SearchDocument {
  SearchDocument {
    entry: Entry {
      key: id.into(),
      title: id.into(),
      id: None,
      kind: Kind::Page,
      parent: None,
      workshop: None,
      scope: None,
    },
    fragments: fields
      .iter()
      .map(|&(field, anchor, text)| Fragment {
        reading_of: None,
        reference_key: None,
        field: field.into(),
        anchor: anchor.map(str::to_owned),
        text: text.into(),
      })
      .collect(),
    snippet: String::new(),
    tags: Vec::new(),
    links: Vec::new(),
  }
}

pub fn request(query: &str, method: &str) -> SearchRequest {
  SearchRequest {
    query: query.into(),
    book: Some("00000000-0000-4000-8000-000000000001".into()),
    explain: true,
    methods: Some([(method.into(), 1.)].into()),
    ..Default::default()
  }
}
