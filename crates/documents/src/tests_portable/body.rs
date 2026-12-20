use super::*;
use crate::catalog::{WorkingEntry, WorkingVersion, decode};
use std::io::Write;

fn legacy(text: &str) -> Document {
  let mut body =
    serde_json::to_value(sample_body(text)).unwrap();
  body["schema_version"] = json!(9);
  serde_json::from_value(body).unwrap()
}

impl Fixture {
  async fn snapshot(
    &self,
    key: &str,
  ) -> EditSnapshot<Document> {
    msgpack(
      get(
        &self.routes,
        &format!("/documents/{key}/edit"),
        Some(&self.owner),
      )
      .await,
    )
    .await
  }

  // Install a pre-v10 page, then issue a real merge base through the download route.
  async fn legacy_page(&self, working: bool) -> Item {
    let ns = namespace(&self.owner);
    let key = parse_key(MONEY).unwrap();
    let mut body = legacy("旧本文");
    body.set_explicit_links(vec![DocumentLink {
      href: format!("{READER_ORIGIN}/?read=owner/sousarc/sprites-ideas/sprites-culture/sprites-money"),
      label: None,
    }]).unwrap();
    let mut batch = Batch::default();
    if working {
      let row =
        self.store.get(&ns.entry(key)).await.unwrap().unwrap();
      let entry = WorkingEntry {
        row: decode(&row).unwrap(),
        version: WorkingVersion {
          revision: 1,
          has_working_body: true,
        },
      };
      put(
        &mut batch,
        ns.working_entry(key),
        encode(&entry).unwrap(),
      );
      put(
        &mut batch,
        ns.working_body(key),
        pack(&body).unwrap(),
      );
    } else {
      put(&mut batch, ns.body(key), pack(&body).unwrap());
    }
    assert!(self.store.commit(batch).await.unwrap());
    reindex(&self.store, &self.owner, MAX_BYTES)
      .await
      .unwrap();

    let ticket = self
      .send(
        "/document-downloads",
        json!({"key": MONEY, "format":"ssdf"}),
        StatusCode::OK,
      )
      .await;
    let path = format!(
      "/document-downloads/{}",
      ticket["id"].as_str().unwrap()
    );
    let res = get(&self.routes, &path, Some(&self.owner)).await;
    let bytes =
      to_bytes(res.into_body(), MAX_BYTES).await.unwrap();
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(&bytes).unwrap();
    let mut archive =
      codec::read(&mut file, MAX_BYTES, MAX_BYTES).unwrap();
    let page = archive.entries.remove(0);
    assert_eq!(
      page.body.as_ref().unwrap().explicit_links()[0].href,
      format!("sarcdoc:{MONEY}")
    );
    page
  }

  async fn publish(&self, url: &str, plan: &Value) -> Value {
    self
      .send(
        &format!("{url}/apply"),
        apply(plan),
        StatusCode::OK,
      )
      .await
  }
}

#[tokio::test]
async fn legacy_replace_cannot_erase_a_formula_but_merge_and_copy_are_allowed()
 {
  let f = Fixture::new().await;
  let page = f.legacy_page(false).await;
  let formula = from_mock(MONEY, &serde_json::to_vec(&json!({
    "schema_version":10, "doc-root":{"type":"section","heading":{"level":1,"title":"関数"},
      "children":[{"type":"table","header":{"metadata":{},"settings":{}},
        "body":{"rows":[{"type":"table_row","cols":[{"type":"function_cell",
          "formula":{"language_version":1,"source":" 1 + 2 "}}]}]}}]}
  })).unwrap()).unwrap();
  let update = json!({"request_id":Uuid::now_v7(),"base_revision":"0","body":formula});
  let res = post(
    &f.routes,
    &format!("/documents/{MONEY}/edit"),
    Some(&f.owner),
    &update,
  )
  .await;
  assert_eq!(res.status(), StatusCode::OK);
  let saved = f.snapshot(MONEY).await;
  let url = f.upload(payload(vec![page])).await;
  let plan = f.prepare(&url, Some(CULTURE), json!([])).await;
  let row = &plan["items"][0];
  assert_eq!(row["action"], "merge");
  assert_eq!(row["current"]["body"]["schema_version"], 10);
  assert_eq!(row["incoming"]["body"]["schema_version"], 9);
  assert_eq!(
    row["result"]["body"]["doc-root"],
    serde_json::to_value(formula).unwrap()["doc-root"]
  );
  let error = f
    .send(
      &format!("{url}/preview"),
      json!({
        "workshop_key":f.workshop, "target_key":CULTURE,
        "decisions":[{"source":MONEY,"action":"replace"}]
      }),
      StatusCode::BAD_REQUEST,
    )
    .await;
  assert_eq!(error["error"], "invalid_document");
  f.send(
    &format!("{url}/apply"),
    apply(&plan),
    StatusCode::CONFLICT,
  )
  .await;

  let copy = f
    .prepare(
      &url,
      Some(CULTURE),
      json!([{"source":MONEY,"action":"copy"}]),
    )
    .await;
  let done = f.publish(&url, &copy).await;
  let key = done["entry"]["key"].as_str().unwrap();
  assert_ne!(key, MONEY);
  assert_eq!(
    f.snapshot(key).await.body.unwrap().schema_version(),
    10
  );
  let after = f.snapshot(MONEY).await;
  assert_eq!(after.revision, saved.revision);
  assert_eq!(after.body, saved.body);
}

#[tokio::test]
async fn metadata_changes_preserve_both_body_slots_and_authored_links()
 {
  for working in [false, true] {
    let f = Fixture::new().await;
    let ns = namespace(&f.owner);
    let key = parse_key(MONEY).unwrap();
    let mut page = f.legacy_page(working).await;
    let baseline = f.store.get(&ns.body(key)).await.unwrap();
    let active =
      f.store.get(&ns.working_body(key)).await.unwrap();
    let links = format!("{}!out/{key}/explicit/", ns.index());
    let postings = f.store.scan(&links).await.unwrap();
    assert!(!postings.is_empty());
    let before = f.snapshot(MONEY).await;
    page.body = page.body.map(Document::into_current);
    page.entry.title = "改題".into();
    page.overview_markdown = Some("新しい概要".into());
    let url = f.upload(payload(vec![page])).await;
    let plan = f.prepare(&url, Some(CULTURE), json!([])).await;
    let row = &plan["items"][0];
    assert_eq!(row["current"]["body"]["schema_version"], 9);
    assert_eq!(row["incoming"]["body"]["schema_version"], 10);
    f.publish(&url, &plan).await;
    let after = f.snapshot(MONEY).await;
    assert_eq!(after.entry.title, "改題");
    assert_eq!(
      after.overview_markdown.as_deref(),
      Some("新しい概要")
    );
    assert_eq!(after.body, before.body);
    assert_eq!(
      f.store.get(&ns.body(key)).await.unwrap(),
      baseline
    );
    assert_eq!(
      f.store.get(&ns.working_body(key)).await.unwrap(),
      active
    );
    assert_eq!(f.store.scan(&links).await.unwrap(), postings);
  }
}

#[tokio::test]
async fn version_only_difference_keeps_existing_body_but_adds_as_v10()
 {
  let f = Fixture::new().await;
  let mut page = f.legacy_page(false).await;
  let url = f.upload(payload(vec![page.clone()])).await;
  let add = f.prepare(&url, Some(BOOK), json!([])).await;
  assert_eq!(add["items"][0]["action"], "add");
  let done = f.publish(&url, &add).await;
  let key = done["entry"]["key"].as_str().unwrap();
  assert_eq!(
    f.snapshot(key).await.body.unwrap().schema_version(),
    10
  );

  page.body = page.body.map(Document::into_current);
  let url = f.upload(payload(vec![page])).await;
  let keep = f.prepare(&url, Some(CULTURE), json!([])).await;
  assert_eq!(keep["items"][0]["action"], "keep");
  let replace = f
    .prepare(
      &url,
      Some(CULTURE),
      json!([{"source": MONEY, "action": "replace"}]),
    )
    .await;
  assert_eq!(f.publish(&url, &replace).await["count"], 0);
  let after = f.snapshot(MONEY).await;
  assert_eq!(after.revision, "0");
  assert_eq!(after.body.unwrap().schema_version(), 9);
}

#[tokio::test]
async fn tag_only_merge_keeps_v9_and_content_changes_promote_or_remove_it()
 {
  let f = Fixture::new().await;
  let mut page = f.legacy_page(false).await;
  let mut tag = item(entry(Kind::Tag, "追加タグ", None));
  tag.entry.scope = Some(Scope::Book);
  page.tags.push(tag.lineage);
  let url = f.upload(payload(vec![page.clone(), tag])).await;
  let plan = f.prepare(&url, Some(CULTURE), json!([])).await;
  assert_eq!(plan["items"][0]["action"], "merge");
  f.publish(&url, &plan).await;
  assert_eq!(
    header(&f.routes, &f.owner, MONEY).await.tags[0].title,
    "追加タグ"
  );
  assert_eq!(
    f.snapshot(MONEY).await.body.unwrap().schema_version(),
    9
  );

  page.tags.clear();
  for body in [Some(legacy("本文変更")), None] {
    page.body = body.clone();
    page.bases = vec![Uuid::now_v7()];
    let url = f.upload(payload(vec![page.clone()])).await;
    let plan = f
      .prepare(
        &url,
        Some(CULTURE),
        json!([{"source":MONEY,"action":"replace"}]),
      )
      .await;
    f.publish(&url, &plan).await;
    assert_eq!(
      f.snapshot(MONEY).await.body,
      body.map(Document::into_current)
    );
  }
}
