#![cfg(not(target_arch = "wasm32"))]

use serde_json::{Value, json};
use sousarc_model::external::DocumentLink;
use sousarc_ssdf::{
  Document, WriteDocument, decode_named, encode, pack,
  parse_reader_url, unpack, visit_body_link_hrefs,
};

const SOURCE: &str = "01a1cdde-1b0b-7fde-8102-7cfcf0df912f";
const COPY: &str = "01a1cdde-1b0b-7fde-8102-7cfcf0df9130";
const READER_URL: &str =
  "https://other.example/?read=author%2Fbook%2Fpage";

fn body(version: u8) -> Value {
  json!({
    "schema_version": version,
    "doc-root": {
      "type": "section", "anchor": "AAAAAAAAAAA",
      "heading": {"level": 1, "title": "Root"}, "children": []
    }
  })
}

#[test]
fn v9_write_storage_and_copy_preserve_order_labels_and_presence()
 {
  let mut source = body(9);
  let values = [
    None,
    Some(json!({})),
    Some(json!({"links": []})),
    Some(json!({"links": [
      {"href": format!("sarcdoc:{SOURCE}#AAAAAAAAAAA"), "label": "Root"},
      {"href": READER_URL},
      {"href": format!("sarcdoc:{SOURCE}")},
    ]})),
  ];
  for metadata in values {
    let links =
      metadata.as_ref().and_then(|value| value.get("links"));
    if let Some(ref metadata) = metadata {
      source["metadata"] = metadata.clone();
    }
    let bytes = rmp_serde::to_vec_named(&source).unwrap();
    let write: WriteDocument = decode_named(&bytes).unwrap();
    assert_eq!(write.has_explicit_links(), links.is_some());
    assert_eq!(serde_json::to_value(&write).unwrap(), source);
    let document = write.into_document().unwrap();
    let packed = pack(&document).unwrap();
    assert_eq!(unpack(&packed, 1024).unwrap(), document);
    assert_eq!(
      decode_named::<Document>(&encode(&document).unwrap())
        .unwrap(),
      document
    );
    assert_eq!(serde_json::to_value(document).unwrap(), source);
  }

  let mut document: Document =
    serde_json::from_value(source).unwrap();
  document
    .remap_links(
      &[(SOURCE.parse().unwrap(), COPY.parse().unwrap())]
        .into(),
    )
    .unwrap();
  assert_eq!(
    document.explicit_links(),
    [
      DocumentLink {
        href: format!("sarcdoc:{COPY}#AAAAAAAAAAA"),
        label: Some("Root".into())
      },
      DocumentLink {
        href: READER_URL.into(),
        label: None
      },
      DocumentLink {
        href: format!("sarcdoc:{COPY}"),
        label: None
      },
    ]
  );
  visit_body_link_hrefs(&document, |_, _| {
    panic!("metadata is not an inline node")
  });
}

#[test]
fn explicit_reader_links_preserve_mounts_and_decode_only_the_address()
 {
  for (origin, canonical) in [
    ("https://EXAMPLE.test:443", "https://example.test"),
    ("https://example.test:8443", "https://example.test:8443"),
  ] {
    for mount in
      ["", "/sousarcv3", "/apps/A-._~9", "/x/.well-known"]
    {
      let href = format!(
        "{origin}{mount}/?read=alice%2Fws%2Fbook%2F%E6%9C%AC"
      );
      assert_eq!(
        parse_reader_url(&href),
        Some((
          format!("{canonical}{mount}"),
          "alice/ws/book/本".into()
        ))
      );
      let mut source = body(9);
      source["metadata"] = json!({"links": [{"href": href}]});
      let write: WriteDocument =
        serde_json::from_value(source).unwrap();
      let doc = write.into_document().unwrap();
      assert_eq!(
        unpack(&pack(&doc).unwrap(), 1024)
          .unwrap()
          .explicit_links()[0]
          .href,
        href
      );
    }
  }
}

#[test]
fn rejects_invalid_metadata_and_reference_shapes() {
  for version in 1..=8 {
    let mut legacy = body(version);
    legacy["metadata"] = json!({"links": []});
    assert!(
      serde_json::from_value::<WriteDocument>(legacy).is_err()
    );
  }
  let target = format!("sarcdoc:{SOURCE}");
  let mut source = body(9);
  for metadata in [
    Value::Null,
    json!([[]]),
    json!({"links": null}),
    json!({"links": {"href": target}}),
    json!({"links": [[target]]}),
    json!({"links": [{"href": target, "label": 4}]}),
    json!({"links": [{"href": target, "extra": true}]}),
    json!({"links": [{}]}),
    json!({"other": []}),
  ] {
    source["metadata"] = metadata;
    assert!(
      serde_json::from_value::<WriteDocument>(source.clone())
        .is_err(),
      "{source}"
    );
    let bytes = rmp_serde::to_vec_named(&source).unwrap();
    assert!(
      decode_named::<WriteDocument>(&bytes).is_err(),
      "{source}"
    );
  }

  let mut document: Document =
    serde_json::from_value(body(9)).unwrap();
  for href in [
    format!("sarcdoc:{}", SOURCE.to_uppercase()),
    format!("sarcdoc:{SOURCE}#AAAAAAAAAAB"),
    "javascript:alert(1)".into(),
    "/?read=a%2Fb".into(),
    "http://example.test/?read=a%2Fb".into(),
    "https://example.test/".into(),
    "https://example.test/reader?read=a%2Fb".into(),
    "https://example.test//?read=a%2Fb".into(),
    "https://example.test/a//b/?read=a%2Fb".into(),
    "https://example.test/./?read=a%2Fb".into(),
    "https://example.test/a/../b/?read=a%2Fb".into(),
    "https://example.test/%2e%2e/b/?read=a%2Fb".into(),
    "https://example.test/a%2Fb/?read=a%2Fb".into(),
    "https://example.test/%61rc/?read=a%2Fb".into(),
    "https://example.test/a\\b/?read=a%2Fb".into(),
    "https://example.test/a\nb/?read=a%2Fb".into(),
    "https://example.test/.well-known/app/?read=a%2Fb".into(),
    "https://example.test/arc/?read=a%2Fb&x=1".into(),
    "https://example.test/arc/?read=a%2Fb#".into(),
    "https://example.test/arc/?read=a&read=b".into(),
    "https://example.test/arc/?read=".into(),
    "https://example.test/?read=".into(),
    "https://example.test/?read=a%2Fb&read=c%2Fd".into(),
    "https://user@example.test/?read=a%2Fb".into(),
    "https:///example.test/?read=a%2Fb".into(),
    "https://example.test/?read=a%2Fb#fragment".into(),
  ] {
    assert_eq!(parse_reader_url(&href), None, "{href}");
    source["metadata"] = json!({"links": [{"href": href}]});
    assert!(
      serde_json::from_value::<WriteDocument>(source.clone())
        .is_err(),
      "{source}"
    );
    assert!(
      document
        .set_explicit_links(vec![DocumentLink {
          href,
          label: None
        }])
        .is_err()
    );
    assert_eq!(
      serde_json::to_value(&document).unwrap(),
      body(9)
    );
  }
}

#[test]
fn fresh_and_table_documents_accept_explicit_links_without_rekeying()
 {
  let empty =
    Document::empty_with_title("New document").unwrap();
  assert!(Document::empty_with_title("   ").is_err());
  let initial = serde_json::to_value(&empty).unwrap();
  assert_eq!(
    initial["doc-root"]["heading"]["title"],
    "New document"
  );
  let source: Value = serde_json::from_str(include_str!(
    "fixtures/legacy-table-update.json"
  ))
  .unwrap();
  assert!(
    serde_json::from_value::<WriteDocument>(
      source["body"].clone()
    )
    .is_err()
  );
  let table = sousarc_ssdf::from_mock(SOURCE, &serde_json::to_vec(&json!({
    "schema_version":9,"doc-root":{"type":"section","heading":{"level":1,"title":"Tables"},"children":[
      {"type":"table","header":{"metadata":{"display_name":"Example"},"settings":{"header_position":"first_column"}},"body":{"rows":[
        {"type":"table_row","cols":[{"type":"table_cell","children":[]}]}
      ]}}
    ]}
  })).unwrap()).unwrap();
  for (mut document, version) in [(empty, 10), (table, 9)] {
    let nodes =
      sousarc_ssdf::external::nodes(&document, None).unwrap();
    document
      .set_explicit_links(vec![DocumentLink {
        href: READER_URL.into(),
        label: None,
      }])
      .unwrap();
    document.set_explicit_links(vec![]).unwrap();
    assert!(document.explicit_links().is_empty());
    let wire = encode(&document).unwrap();
    let decoded: Document = decode_named(&wire).unwrap();
    let write: WriteDocument = decode_named(&wire).unwrap();
    assert!(write.has_explicit_links());
    assert_eq!(
      sousarc_ssdf::external::nodes(&decoded, None).unwrap(),
      nodes
    );
    let cleared = serde_json::to_value(decoded).unwrap();
    assert_eq!(cleared["schema_version"], version);
    assert_eq!(cleared["metadata"]["links"], json!([]));
  }
}

#[test]
fn archive_links_resolve_only_allowlisted_reader_urls() {
  let other =
    "https://elsewhere.example/?read=author%2Fbook%2Fpage";
  let mut source = body(9);
  source["metadata"] = json!({"links":[{"href":READER_URL,"label":"参照"},{"href":other}]});
  let mut document: Document =
    serde_json::from_value(source).unwrap();
  let urls =
    [(READER_URL.to_string(), SOURCE.parse().unwrap())].into();
  document
    .remap_references(
      &Default::default(),
      &Default::default(),
      &urls,
    )
    .unwrap();
  document
    .remap_links(
      &[(SOURCE.parse().unwrap(), COPY.parse().unwrap())]
        .into(),
    )
    .unwrap();
  let links = document.explicit_links();
  assert_eq!(links[0].href, format!("sarcdoc:{COPY}"));
  assert_eq!(links[0].label.as_deref(), Some("参照"));
  assert_eq!(links[1].href, other);
}
