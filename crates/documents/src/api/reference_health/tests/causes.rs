use super::*;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

fn manuscript(children: Vec<Value>) -> Value {
  let mut doc = body(children);
  doc["schema_version"] = json!(15);
  doc
}

fn region(outputs: Vec<Value>) -> Value {
  json!({"type":"block_function","key":"Q000000006A","outputs":outputs})
}

fn output(
  n: usize,
  source: &str,
  input: Option<Value>,
) -> Value {
  let mut formula =
    json!({"language_version":4,"source":source});
  if let Some(input) = input {
    formula["input"] = input;
  }
  json!({"key":format!("Q{n:09}A"),"name":format!("値{n}"),"kind":"number","formula":formula})
}

fn exported(source: &str, next: Option<Uuid>) -> Value {
  let mut doc = manuscript(vec![region(vec![output(
    7,
    source,
    next.map(import),
  )])]);
  doc["metadata"] = json!({"exports":[{"id":EXPORT,"name":"値",
    "target":{"kind":"result","region":"Q000000006A","output":"Q000000007A"}}]});
  doc
}

fn ordinary(source: Uuid) -> Value {
  json!({"type":"paragraph","key":"Q000000001A","children":[
    {"type":"inline_reference","key":"Q000000002A","ref":import(source)}]})
}

fn root(section: Uuid, formula: bool) -> Value {
  let spec = json!({"kind":"retrieve","document":section,"target":{"kind":"section","key":"Q000000000A"}});
  let insertion = if formula {
    let mut value =
      output(7, "selected().blocks()", Some(spec));
    value["kind"] = json!("blocks");
    region(vec![value])
  } else {
    block(2, spec)
  };
  manuscript(vec![
    insertion,
    json!({"type":"paragraph","key":"Q000000003A","children":[
    {"type":"text","key":"Q000000004A","text":"独立"}]}),
  ])
}

#[tokio::test]
async fn shared_source_changes_after_repair_and_stops_at_last_readable_formula()
 {
  let f = Fixture::new().await;
  let source =
    f.add("原式", Some(&exported("1 / 0", None))).await;
  let book = f
    .add(
      "利用側",
      Some(&manuscript(vec![
        ordinary(source),
        region(vec![output(
          7,
          "selected().number() + 1",
          Some(import(source)),
        )]),
      ])),
    )
    .await;
  let query = json!({"book":book});
  let page = f.fetch(query.clone()).await;
  assert_eq!(page["total"], 2);
  assert_eq!(page["unchecked"], 0);
  for (i, kind) in ["import", "formula"].iter().enumerate() {
    let item = &page["items"][i];
    assert_eq!(item["kind"], *kind);
    assert_eq!(item["source"]["document"], source.to_string());
    assert_eq!(item["source"]["cell"], "Q000000007A");
    assert_eq!(item["message"], "0 で割れません");
  }
  let hidden = Uuid::now_v7();
  f.save(
    source,
    "入力式",
    exported("selected().number()", Some(hidden)),
    1,
  )
  .await;
  let denied = f.fetch(query.clone()).await;
  assert_eq!(denied["total"], 2);
  assert_eq!(denied["unchecked"], 1);
  assert!(!denied.to_string().contains(&hidden.to_string()));
  for item in denied["items"].as_array().unwrap() {
    assert_eq!(
      item["source"],
      json!({"document":source,"title":"入力式","revision":"1","anchor":"Q000000000A","cell":"Q000000007A"})
    );
    assert_eq!(item["category"], "unchecked");
  }
  f.save(source, "修復", exported("72", None), 2).await;
  assert_eq!(f.fetch(query).await["total"], 0);
}

#[tokio::test]
async fn one_site_keeps_distinct_formulas_and_broken_references()
 {
  let f = Fixture::new().await;
  let empty =
    f.add("輸出なし", Some(&manuscript(vec![]))).await;
  let section = f
    .add(
      "節",
      Some(&manuscript(vec![
        ordinary(empty),
        region(vec![
          output(7, "selected().number()", Some(import(empty))),
          output(8, "1 / 0", None),
          output(9, "2 / 0", None),
        ]),
      ])),
    )
    .await;
  for formula in [false, true] {
    let book =
      f.add("利用側", Some(&root(section, formula))).await;
    let page = f.fetch(json!({"book":book})).await;
    assert_eq!(page["unchecked"], 0);
    assert_eq!(page["total"], 4);
    let items = &page["items"];
    assert_eq!(items[0]["category"], "broken");
    assert!(items[0].get("source").is_none());
    for n in 7usize..=9 {
      let item = &items[n - 6];
      assert_eq!(item["category"], "formula");
      assert_eq!(
        item["source"]["document"],
        section.to_string()
      );
      assert_eq!(item["source"]["cell"], format!("Q{n:09}A"));
    }
  }
}

async fn hits(
  f: &Fixture,
  book: Uuid,
  resolution: &str,
) -> usize {
  let query = json!({"book":book,"query":"独立","fields":["body"],"resolution":resolution});
  let response = crate::router(f.store.clone(), MAX_RESPONSE)
    .oneshot(
      HttpRequest::builder()
        .method(Method::QUERY)
        .uri("/search")
        .header(header::CONTENT_TYPE, "application/json")
        .extension(f.session.user.clone())
        .extension(f.session.clone())
        .body(Body::from(query.to_string()))
        .unwrap(),
    )
    .await
    .unwrap();
  assert_eq!(response.status(), StatusCode::OK);
  let result: Value = serde_json::from_slice(
    &to_bytes(response.into_body(), MAX_RESPONSE)
      .await
      .unwrap(),
  )
  .unwrap();
  result["hits"].as_array().unwrap().len()
}

#[tokio::test]
async fn health_and_search_share_the_limit_in_both_orders() {
  let f = Fixture::new().await;
  let mut next =
    f.add("終点", Some(&exported("72", None))).await;
  // Two edges lead from the root through the selected section to
  // the chain. Each new exported result adds one more edge.
  for depth in 3..=17 {
    next = f
      .add(
        "加算",
        Some(&exported("selected().number() + 1", Some(next))),
      )
      .await;
    if depth < 16 {
      continue;
    }
    for reverse in [false, true] {
      let mut children = vec![
        region(vec![output(7, "1 / 0", None)]),
        ordinary(next),
      ];
      if reverse {
        children.reverse();
      }
      let section =
        f.add("節", Some(&manuscript(children))).await;
      for formula in [false, true] {
        let book =
          f.add("利用側", Some(&root(section, formula))).await;
        let page = f.fetch(json!({"book":book})).await;
        let limit = depth == 17;
        let source = hits(&f, book, "source").await;
        let resolved = hits(&f, book, "resolved").await;
        assert_eq!(
          (
            page["unchecked"].as_u64().unwrap(),
            source,
            resolved
          ),
          (u64::from(limit), 1, usize::from(!limit))
        );
        assert_eq!(page["total"], 1 + usize::from(limit));
      }
    }
  }
}
