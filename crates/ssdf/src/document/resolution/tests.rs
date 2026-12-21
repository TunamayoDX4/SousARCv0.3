use super::*;
use serde_json::{Value, json};

fn example() -> Value {
  serde_json::from_str(include_str!(
    "../../../tests/fixtures/references.json"
  ))
  .unwrap()
}

fn id(index: usize) -> Uuid {
  Uuid::parse_str(&format!(
    "01900123-4567-7000-8000-{index:012}"
  ))
  .unwrap()
}

fn source(value: &Value) -> Option<Source> {
  Some(Source {
    title: value["title"].as_str()?.into(),
    body: serde_json::from_value::<Option<Document>>(
      value["body"].clone(),
    )
    .unwrap()
    .map(Arc::new),
  })
}

fn resolver(input: &Value) -> Resolver {
  Resolver::new(
    id(1),
    "第一章".into(),
    Arc::new(
      serde_json::from_value(input["body"].clone()).unwrap(),
    ),
  )
}

fn resolve(input: &Value) -> Resolved {
  let mut session = resolver(input);
  assert_eq!(session.needed(), vec![id(2), id(3)]);
  session
    .provide(id(2), source(&input["sources"][0]))
    .unwrap();
  session.provide(id(3), None).unwrap();
  session.finish().unwrap()
}

#[test]
fn same_snapshot_for_web_and_server() {
  let input = example();
  let body: super::super::Body =
    serde_json::from_value(input["body"].clone()).unwrap();
  let refs = serde_json::from_value(
    input["body"]["doc-root"]["children"].clone(),
  )
  .unwrap();
  let mut session = Resolver::preview(
    id(1),
    body.validate_draft().unwrap(),
    refs,
  )
  .unwrap();
  assert_eq!(session.step().unwrap().needed, [id(2), id(3)]);
  session
    .provide(id(2), source(&input["sources"][0]))
    .unwrap();
  assert_eq!(session.needed(), [id(3)]);
  session.provide(id(3), None).unwrap();
  let step = session.step().unwrap();
  assert!(step.needed.is_empty());
  let views = serde_json::to_value(step.results).unwrap();
  assert_eq!(
    views["Q000000001A"]["headings"]
      .as_array()
      .unwrap()
      .len(),
    1
  );
  assert_eq!(
    views["Q000000002A"]["blocks"][0]["children"][0]["children"]
      [0]["text"],
    "隊長は青葉"
  );
  assert_eq!(
    views["Q000000003A"]["blocks"][0]["children"],
    json!([])
  );
  assert_eq!(
    views["Q000000004A"]["blocks"][0]["children"][0]["type"],
    "small"
  );
  assert_eq!(views["Q000000005A"]["issue"], "unavailable");
  assert!(views["Q000000005A"].get("document").is_none());
  let resolved = resolve(&input);
  let md = resolved.markdown(&json!({})).unwrap();
  assert_eq!(md.matches("隊長は青葉").count(), 2, "{md}");
  assert_eq!(md.matches("設定資料").count(), 1, "{md}");
  assert!(md.contains("参照先を利用できません"));
  assert!(!md.contains(&id(3).to_string()));
  assert_eq!(resolved.sources.len(), 4);
  assert_eq!(resolved.diagnostics.len(), 1);
  assert_eq!(resolved.diagnostics[0].issue, Issue::Unavailable);
  let nodes = resolved.searchable_nodes();
  let hits = nodes
    .iter()
    .filter(|n| n.text.contains("青葉"))
    .collect::<Vec<_>>();
  assert_eq!(hits.len(), 2);
  assert!(
    hits
      .iter()
      .all(|n| n.anchor == "Q000000000A" && n.field == "body")
  );
  assert_eq!(hits[0].key, "Q000000002A");
  assert_eq!(hits[1].key, "Q000000004A");
  assert_eq!(
    nodes.iter().filter(|n| n.text == "第一章").count(),
    1
  );
  assert!(
    !nodes.iter().any(|n| n.text.contains("利用できません"))
  );
  assert!(
    resolved
      .annotated(AnnotatedOptions::default())
      .unwrap()
      .markdown
      .contains("隊長は青葉")
  );
}
