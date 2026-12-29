use super::*;
use crate::Cli;
use clap::Parser;

const SECRET: &str = "synthetic-token-for-redaction-test";
const DOCUMENT_KEY: &str =
  "018f6f44-0000-7000-8000-000000000001";
const OTHER_KEY: &str = "018f6f44-0000-7000-8000-000000000002";
const PARAGRAPH: &str = "AAAAAAAAAAE";

fn entry() -> Value {
  json!({
    "key": DOCUMENT_KEY, "kind": "page", "title": "Fixture"
  })
}

fn metadata() -> Value {
  json!({
    "entry": entry(), "breadcrumbs": [], "tags": [], "revision": "1"
  })
}

fn body() -> Value {
  json!({
    "schema_version": 9,
    "doc-root": {
      "type": "section",
      "anchor": ROOT,
      "heading": { "level": 1, "title": "Fixture" },
      "children": [{
        "type": "paragraph",
        "key": PARAGRAPH,
        "children": [{
          "type": "text", "key": "AAAAAAAAAAI", "text": INSERTED_TEXT
        }]
      }]
    }
  })
}

#[test]
fn credentials_are_accepted_only_as_sensitive_headers() {
  let pasted = format!("{SECRET}\r\n");
  let token = read_token(pasted.as_bytes()).unwrap();
  let header = bearer(&token).unwrap();
  assert_eq!(header, format!("Bearer {SECRET}").as_str());
  assert!(header.is_sensitive());
  assert!(!format!("{header:?}").contains(SECRET));

  let invalid = format!("{SECRET}\nInjected: header");
  let error = bearer(&invalid).unwrap_err();
  assert!(!format!("{error:#}").contains(SECRET));
  assert!(read_token(&[0xff][..]).is_err());
  assert!(
    read_token("a".repeat(MAX_TOKEN_BYTES + 1).as_bytes())
      .is_err()
  );
}

#[test]
fn accepts_parent_handles_beginning_with_a_hyphen() {
  assert!(
    Cli::try_parse_from([
      "xtask",
      "verify-external-api",
      "--origin",
      "https://localhost",
      "--parent-handle",
      "-AAAAAAAAAA",
    ])
    .is_ok()
  );
}

#[test]
fn cli_and_remote_errors_omit_untrusted_values() {
  let token_argument = format!("--token={SECRET}");
  let parsed = Cli::try_parse_from([
    "xtask",
    "verify-external-api",
    "--origin",
    "https://localhost",
    &token_argument,
  ]);
  let rendered =
    safe_argument_error(parsed.err().unwrap()).to_string();
  assert!(!rendered.contains(SECRET));

  let malicious = json!({ "entry": { "kind": SECRET } });
  let invalid = json_response::<Metadata>(
    &serde_json::to_vec(&malicious).unwrap(),
  );
  assert!(
    !format!("{:#}", invalid.err().unwrap()).contains(SECRET)
  );
  let invalid_ssdf =
    ssdf_response(SECRET.as_bytes()).unwrap_err();
  assert!(!format!("{invalid_ssdf:#}").contains(SECRET));

  for (status, creates, expected) in [
    (StatusCode::OK, false, true),
    (StatusCode::CREATED, true, true),
    (StatusCode::CREATED, false, false),
    (StatusCode::NO_CONTENT, false, false),
    (StatusCode::TEMPORARY_REDIRECT, true, false),
    (StatusCode::UNAUTHORIZED, false, false),
  ] {
    assert_eq!(check_status(status, creates).is_ok(), expected);
  }
}

#[test]
fn public_url_and_origin_are_exclusive_and_only_public_url_accepts_a_mount()
 {
  let parse = |args: &[&str]| {
    Cli::try_parse_from(
      ["xtask", "verify-external-api"]
        .into_iter()
        .chain(args.iter().copied()),
    )
  };
  assert!(parse(&[]).is_err());
  assert!(
    parse(&[
      "--origin",
      "https://example.test",
      "--public-url",
      "https://example.test/apps/arc"
    ])
    .is_err()
  );
  let endpoint = |args: &[&str]| {
    let crate::Task::VerifyExternalApi(options) =
      parse(args).unwrap().task
    else {
      unreachable!()
    };
    options.endpoint.api_base()
  };
  for (raw, expected) in [
    (
      "https://example.test:443",
      "https://example.test/api/v1/external/",
    ),
    (
      "https://example.test/sousarcv3",
      "https://example.test/sousarcv3/api/v1/external/",
    ),
    (
      "https://localhost:8443/apps/arc/",
      "https://localhost:8443/apps/arc/api/v1/external/",
    ),
  ] {
    assert_eq!(
      endpoint(&["--public-url", raw]).unwrap().as_str(),
      expected
    );
  }
  assert!(
    endpoint(&["--origin", "https://localhost/arc"]).is_err()
  );
  let unsafe_url =
    format!("https://localhost/{SECRET}/../other");
  let error =
    endpoint(&["--public-url", &unsafe_url]).unwrap_err();
  assert!(!format!("{error:#}").contains(SECRET));
}

#[test]
fn endpoints_accept_only_an_https_origin_and_safe_path_segments()
 {
  let base = public_base("https://localhost:8443/").unwrap();
  assert_eq!(
    base.as_str(),
    "https://localhost:8443/api/v1/external/"
  );
  assert!(public_base("https://[::1]:8443").is_ok());
  for invalid in [
    "http://localhost",
    "https://localhost/internal",
    "https://localhost/x/..",
    "https://localhost/?read=one",
    "https://localhost/#fragment",
    "https://localhost\\outside",
    "https://user:secret@localhost",
    "https://@localhost",
    "https:///localhost",
  ] {
    assert!(public_base(invalid).is_err(), "{invalid}");
  }
  for invalid in
    ["", "..", "%2f", "a/b", "a?b", "https://attacker.test"]
  {
    assert!(!safe_segment(invalid), "{invalid}");
  }
}

#[test]
fn search_checks_handles_and_accepts_independent_node_rankings()
{
  let mut wire = json!({
    "hits": [{ "entry": entry(), "document_handle": "doc-one" }],
    "node_hits": [{
      "document_key": OTHER_KEY, "document_handle": "doc-two", "node_handle": PARAGRAPH
    }],
    "incomplete": false,
  });
  let result: SearchResponse =
    serde_json::from_value(wire.clone()).unwrap();
  let target = result.target().unwrap();
  assert_eq!(target.key, OTHER_KEY);
  assert_eq!(target.node, Some(PARAGRAPH));

  wire["node_hits"][0]["document_key"] = json!(DOCUMENT_KEY);
  let result: SearchResponse =
    serde_json::from_value(wire.clone()).unwrap();
  assert!(result.target().is_err());

  wire["node_hits"] = json!([]);
  let result: SearchResponse =
    serde_json::from_value(wire.clone()).unwrap();
  assert_eq!(result.target().unwrap().key, DOCUMENT_KEY);

  wire["hits"] = json!([]);
  let result: SearchResponse =
    serde_json::from_value(wire).unwrap();
  assert!(result.target().is_err());
}

#[test]
fn checks_named_ssdf_and_compares_exports_to_the_document() {
  let fixture = body();
  let document: Document =
    serde_json::from_value(fixture.clone()).unwrap();
  let mut bytes = sousarc_ssdf::encode(&document).unwrap();
  assert_eq!(ssdf_response(&bytes).unwrap(), document);
  bytes.push(0xc0);
  assert!(ssdf_response(&bytes).is_err());

  let header = serde_json::from_value(metadata()).unwrap();
  let mut export =
    json!({ "metadata": metadata(), "body": fixture });
  assert!(
    check_export(
      "json",
      &serde_json::to_vec(&export).unwrap(),
      &header,
      &document
    )
    .is_ok()
  );
  export["metadata"]["revision"] = json!("2");
  assert!(
    check_export(
      "json",
      &serde_json::to_vec(&export).unwrap(),
      &header,
      &document
    )
    .is_err()
  );
  assert!(
    check_export("markdown", b"  ", &header, &document)
      .is_err()
  );
  assert!(
    check_export("html", b"plain text", &header, &document)
      .is_err()
  );
  assert!(
    check_export(
      "html",
      b"<h1>Fixture</h1>",
      &header,
      &document
    )
    .is_ok()
  );
}

#[test]
fn checks_annotated_revision_and_content_without_echoing_it() {
  let document: Document =
    serde_json::from_value(body()).unwrap();
  let mut view = serde_json::to_value(
    annotated(
      Some(&document),
      Selection::Document,
      AnnotatedOptions::default(),
    )
    .unwrap()
    .unwrap(),
  )
  .unwrap();
  view["handle"] = json!(PARAGRAPH);
  view["revision"] = json!("1");
  let check = |view: &Value| {
    check_annotated(
      &serde_json::to_vec(view).unwrap(),
      PARAGRAPH,
      "1",
      &document,
    )
  };
  check(&view).unwrap();
  for field in [
    "handle",
    "revision",
    "markdown",
    "styles",
    "images",
    "collapses",
  ] {
    let mut invalid = view.clone();
    invalid[field] = json!(SECRET);
    assert!(
      !check(&invalid)
        .unwrap_err()
        .to_string()
        .contains(SECRET)
    );
  }
}

#[test]
fn matches_the_selected_subtree_and_requires_one_persisted_insert()
 {
  let mut fixture = body();
  let root = &fixture["doc-root"];
  assert_eq!(
    find_node(root, PARAGRAPH),
    Some(&root["children"][0])
  );
  assert!(find_node(root, "missing").is_none());
  assert!(check_inserted_node(&fixture, PARAGRAPH).is_ok());

  let duplicate = fixture["doc-root"]["children"][0].clone();
  fixture["doc-root"]["children"]
    .as_array_mut()
    .unwrap()
    .push(duplicate);
  assert!(check_inserted_node(&fixture, PARAGRAPH).is_err());
}

#[test]
fn matches_table_and_descendants_through_rows_and_cols() {
  let table = json!({
    "type":"table","header":{"metadata":{"key":"AAAAAAAAAAM"},"settings":{}},
    "body":{"rows":[{"type":"table_row","key":"AAAAAAAAAAQ","cols":[
      {"type":"table_cell","key":"AAAAAAAAAAU","colspan":2,"children":[
        {"type":"strong","key":"AAAAAAAAAAY","children":[{"type":"text","key":"AAAAAAAAAAc","text":"Cell"}]}
      ]},
      {"type":"dummy","count":1}
    ]}]}
  });
  let row = &table["body"]["rows"][0];
  let cell = &row["cols"][0];
  let strong = &cell["children"][0];
  for (key, expected) in [
    ("AAAAAAAAAAM", &table),
    ("AAAAAAAAAAQ", row),
    ("AAAAAAAAAAU", cell),
    ("AAAAAAAAAAY", strong),
    ("AAAAAAAAAAc", &strong["children"][0]),
  ] {
    assert_eq!(find_node(&table, key), Some(expected));
  }
  assert!(find_node(&table, "").is_none());
  assert!(find_node(&table, "dummy").is_none());
}
