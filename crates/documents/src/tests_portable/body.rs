use super::*;
use crate::catalog::{WorkingEntry, WorkingVersion, decode};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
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

    let mut archive = self.download(MONEY).await;
    let page = archive.entries.remove(0);
    assert_eq!(
      page.body.as_ref().unwrap().explicit_links()[0].href,
      format!("sarcdoc:{MONEY}")
    );
    page
  }

  async fn save_money(&self, revision: &str, body: &Value) {
    let data = json!({"request_id":revision,"base_revision":revision,"body":body});
    let res = post(
      &self.routes,
      &format!("/documents/{MONEY}/edit"),
      Some(&self.owner),
      &data,
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
  }

  async fn download(&self, key: &str) -> Archive {
    let ticket = self
      .send(
        "/document-downloads",
        json!({"key": key, "format":"ssdf"}),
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
    codec::read(&mut file, MAX_BYTES, MAX_BYTES).unwrap()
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
async fn mounted_reader_archive_redirects_only_selected_local_links()
 {
  let base = format!("{READER_ORIGIN}/apps/arc");
  let f = Fixture::at(&base).await;
  let address = "owner/sousarc/sprites-ideas/sprites-culture";
  let local = format!("{base}/?read={address}/sprites-money");
  let root =
    format!("{READER_ORIGIN}/?read={address}/sprites-money");
  let other = format!("{base}2/?read={address}/sprites-money");
  let outside = format!("{base}/?read={address}");
  let invalid =
    format!("{base}/x/../?read={address}/sprites-money");
  let mut body = from_mock(MONEY, &serde_json::to_vec(&json!({
    "schema_version":10,
    "doc-root":{"type":"section","heading":{"level":1,"title":"Current"},
      "children":[{"type":"paragraph","children":[
        {"type":"link","href":local,"children":[{"type":"text","text":"local"}]},
        {"type":"link","href":invalid,"children":[{"type":"text","text":"external"}]}
      ]}]}
  })).unwrap()).unwrap();
  body
    .set_explicit_links(
      [
        &local,
        &root,
        &other,
        &outside,
        &format!("sarcdoc:{MONEY}#{SECTION}"),
      ]
      .into_iter()
      .map(|href| DocumentLink {
        href: href.clone(),
        label: None,
      })
      .collect(),
    )
    .unwrap();
  let overview = |href: &str| {
    format!(
      "[local]({href}) [root]({root}) [outside]({outside})"
    )
  };
  let update = json!({
    "request_id":Uuid::now_v7(), "base_revision":"0",
    "body":body, "overview_markdown":overview(&local)
  });
  let saved = post(
    &f.routes,
    &format!("/documents/{MONEY}/edit"),
    Some(&f.owner),
    &update,
  )
  .await;
  assert_eq!(saved.status(), StatusCode::OK);
  let before = f.snapshot(MONEY).await;
  let check = |body: &Document, markdown: &str, id: &str| {
    let internal = format!("sarcdoc:{id}");
    let mut inline = Vec::new();
    sousarc_ssdf::visit_body_link_hrefs(body, |href, _| {
      inline.push(href.to_owned())
    });
    assert_eq!(inline, [internal.as_str(), invalid.as_str()]);
    assert_eq!(markdown, overview(&internal));
    let explicit: Vec<_> = body
      .explicit_links()
      .iter()
      .map(|link| &link.href)
      .collect();
    assert_eq!(
      explicit,
      [
        &internal,
        &root,
        &other,
        &outside,
        &format!("{internal}#{SECTION}")
      ]
    );
  };
  let archive = f.download(MONEY).await;
  let page = &archive.entries[0];
  check(
    page.body.as_ref().unwrap(),
    page.overview_markdown.as_deref().unwrap(),
    MONEY,
  );
  let url = f.upload(payload(archive.entries)).await;
  let keep = f.prepare(&url, Some(CULTURE), json!([])).await;
  assert_eq!(keep["items"][0]["action"], "keep");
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
  let copied = f.snapshot(key).await;
  check(
    copied.body.as_ref().unwrap(),
    copied.overview_markdown.as_deref().unwrap(),
    key,
  );
  let after = f.snapshot(MONEY).await;
  assert_eq!(after.body, before.body);
  assert_eq!(after.overview_markdown, before.overview_markdown);
  assert_eq!(after.revision, before.revision);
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
  assert!(error["error"] == "invalid_document");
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

#[tokio::test]
async fn standalone_and_subtree_archives_redirect_only_included_documents()
 {
  let export = Uuid::now_v7();
  for root in [MONEY, CULTURE] {
    let f = Fixture::new().await;
    let mut body = editor::reference_body(MONEY, export);
    let children =
      body["doc-root"]["children"].as_array_mut().unwrap();
    children.push(json!({"type":"block_reference","key":"AAAAAAAAAAQ",
      "ref":{"kind":"retrieve","document":CULTURE,"target":{"kind":"section","key":SECTION}}}));
    children.push(
      json!({"type":"block_reference","key":"AAAAAAAAAAU",
      "ref":{"kind":"snippet","document":BOOK}}),
    );
    f.save_money("0", &body).await;
    let archive = f.download(root).await;
    let find = |key: &str| {
      archive.entries.iter().find(|row| row.entry.key == key)
    };
    assert_eq!(json!(find(MONEY).unwrap().body), body);
    assert_eq!(find(CULTURE).is_some(), root == CULTURE);
    assert!(find(BOOK).is_none());
    assert!(archive.images.is_empty());

    let url = f.upload(payload(archive.entries)).await;
    let plan = f.prepare(&url, Some(MONEY), json!([])).await;
    let items = plan["items"].as_array().unwrap();
    let copied = |source: &str| {
      items
        .iter()
        .find(|row| row["source"] == source)
        .unwrap()
    };
    let key = copied(MONEY)["entry"]["key"].as_str().unwrap();
    assert_ne!(key, MONEY);
    let mut expected = editor::reference_body(key, export);
    let mut retrieve = body["doc-root"]["children"][3].clone();
    if root == CULTURE {
      let parent = &copied(CULTURE)["entry"]["key"];
      assert_ne!(parent, CULTURE);
      retrieve["ref"]["document"] = parent.clone();
    }
    let children =
      expected["doc-root"]["children"].as_array_mut().unwrap();
    children.push(retrieve);
    children.push(body["doc-root"]["children"][4].clone());
    assert_eq!(copied(MONEY)["result"]["body"], expected);
    f.publish(&url, &plan).await;
    assert_eq!(json!(f.snapshot(key).await.body), expected);
    assert_eq!(json!(f.snapshot(MONEY).await.body), body);
  }
}

#[tokio::test]
async fn older_archives_can_merge_but_cannot_replace_newer_bodies()
 {
  check_older_archive(10, 11).await;
  check_older_archive(11, 12).await;
  check_older_archive(12, 13).await;
}

async fn check_older_archive(from: u8, to: u8) {
  let f = Fixture::new().await;
  let mut original =
    editor::reference_body(MONEY, Uuid::now_v7());
  let mut old = original.clone();
  old["schema_version"] = json!(from);
  original["schema_version"] = json!(to);
  if to == 13 {
    original["doc-root"]["children"][0]["children"] = json!([{
      "type":"inline_reference","key":"AAAAAAAAAAQ",
      "ref":{"kind":"import","document":BOOK,"export_id":MONEY}
    }]);
  }
  if to == 12 {
    original["doc-root"]["children"].as_array_mut().unwrap().push(json!({
      "type":"table","header":{"metadata":{"key":"report0000A"},"settings":{}},
      "body":{"rows":[{"type":"table_row","key":"Cell000029A","cols":[
        {"type":"function_cell","key":"lookupRow0A","formula":{"language_version":2,"source":"1 + 2"}}
      ]}]}
    }));
  }
  old["metadata"]
    .as_object_mut()
    .unwrap()
    .remove("exports");
  old["doc-root"]["children"]
    .as_array_mut()
    .unwrap()
    .truncate(1);
  f.save_money("0", &old).await;
  let mut page = f.download(MONEY).await.entries.remove(0);
  f.save_money("1", &original).await;
  old["doc-root"]["heading"]["title"] = json!("旧版からの改題");
  page.body = Some(serde_json::from_value(old).unwrap());
  let url = f.upload(payload(vec![page])).await;
  f.send(
    &format!("{url}/preview"),
    json!({"workshop_key":f.workshop,"target_key":CULTURE,
      "decisions":[{"source":MONEY,"action":"replace"}]}),
    StatusCode::BAD_REQUEST,
  )
  .await;
  let plan = f.prepare(&url, Some(CULTURE), json!([])).await;
  original["doc-root"]["heading"]["title"] =
    json!("旧版からの改題");
  assert_eq!(plan["items"][0]["result"]["body"], original);
  f.publish(&url, &plan).await;
  assert_eq!(json!(f.snapshot(MONEY).await.body), original);
}

#[tokio::test]
async fn v11_archive_replace_validates_inherited_exports_before_apply()
 {
  let f = Fixture::new().await;
  let original = editor::reference_body(MONEY, Uuid::now_v7());
  f.save_money("0", &original).await;
  let page = f.download(MONEY).await.entries.remove(0);
  let upload = async |body: &Value| {
    let mut input = page.clone();
    input.body =
      Some(serde_json::from_value(body.clone()).unwrap());
    f.upload(payload(vec![input])).await
  };
  let replace = json!([{"source":MONEY,"action":"replace"}]);
  let mut body = original.clone();
  body["metadata"] = json!({"links":[]});
  let url = upload(&body).await;
  let plan =
    f.prepare(&url, Some(CULTURE), replace.clone()).await;
  assert_eq!(plan["items"][0]["incoming"]["body"], body);
  assert_eq!(
    plan["items"][0]["result"]["body"]["metadata"],
    json!({"links":[],"exports":original["metadata"]["exports"]})
  );

  body["doc-root"]["children"][0]["key"] = json!("AAAAAAAAAAQ");
  let url = upload(&body).await;
  f.send(
    &format!("{url}/preview"),
    json!({"workshop_key":f.workshop,"target_key":CULTURE,"decisions":replace}),
    StatusCode::BAD_REQUEST
  ).await;
  assert_eq!(json!(f.snapshot(MONEY).await.body), original);
  body["metadata"] = json!({"exports":[]});
  let url = upload(&body).await;
  let plan = f.prepare(&url, Some(CULTURE), replace).await;
  f.publish(&url, &plan).await;
  body["metadata"]["links"] =
    original["metadata"]["links"].clone();
  assert_eq!(json!(f.snapshot(MONEY).await.body), body);
}

#[tokio::test]
async fn archive_reissues_only_verified_ranges_from_the_bundle()
{
  for root in [CULTURE, MONEY] {
    let f = Fixture::new().await;
    let (body, source) = editor::range_bodies(CULTURE, MONEY);
    f.save_money("0", &source).await;
    let res = post(&f.routes, &format!("/documents/{CULTURE}/edit"), Some(&f.owner),
      &json!({"request_id":"consumer","base_revision":"0","body":body})).await;
    assert_eq!(res.status(), StatusCode::OK);
    // For a standalone export swap the direction so the target is outside
    // the archive, even though it exists in the recipient's catalog.
    if root == MONEY {
      let (standalone, _) =
        editor::range_bodies(MONEY, CULTURE);
      f.save_money("1", &standalone).await;
    }
    let archive = f.download(root).await;
    let url = f.upload(payload(archive.entries)).await;
    let plan = f.prepare(&url, Some(MONEY), json!([])).await;
    let copied = |source| {
      plan["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["source"] == source)
        .unwrap()["entry"]["key"]
        .as_str()
        .unwrap()
    };
    let new = copied(root);
    let peer = if root == CULTURE {
      copied(MONEY)
    } else {
      CULTURE
    };
    let (expected, _) = editor::range_bodies(new, peer);
    assert_eq!(plan["items"][0]["result"]["body"], expected);
    f.publish(&url, &plan).await;
    assert_eq!(json!(f.snapshot(new).await.body), expected);
    assert_eq!(json!(f.snapshot(CULTURE).await.body), body);
  }
}

#[tokio::test]
async fn keeping_a_local_source_does_not_revive_an_expired_range()
 {
  check_expired_range(false, "replace").await;
  check_expired_range(false, "merge").await;
}

#[tokio::test]
async fn returning_a_copy_to_its_original_uuid_does_not_revive_an_expired_range()
 {
  check_expired_range(true, "replace").await;
}

async fn check_expired_range(round_trip: bool, action: &str) {
  let f = Fixture::new().await;
  let (mut consumer, mut source) =
    editor::range_bodies(CULTURE, MONEY);
  consumer["doc-root"]["children"].as_array_mut().unwrap().push(json!({
    "type":"block_reference","key":"rowSnippetA",
    "ref":{"kind":"snippet","document":MONEY,
      "target":{"kind":"row","table":"people0000A","keys":["dataRow000A"]}}
  }));
  f.save_money("0", &source).await;
  // The same offsets still exist in the bundle, but the partial leaf changed.
  source["doc-root"]["children"][0]["children"][0]["text"] =
    json!("壱弐参");
  let mut archive = f.download(CULTURE).await;
  for entry in &mut archive.entries {
    let body = match entry.entry.key.as_str() {
      CULTURE => &consumer,
      MONEY => &source,
      _ => continue,
    };
    entry.body =
      Some(serde_json::from_value(body.clone()).unwrap());
  }
  if round_trip {
    let url = f.upload(payload(archive.entries)).await;
    let copy = f.prepare(&url, Some(MONEY), json!([])).await;
    let money = copy["items"]
      .as_array()
      .unwrap()
      .iter()
      .find(|item| item["source"] == MONEY)
      .unwrap();
    let copied = &copy["items"][0]["result"]["body"]["doc-root"]
      ["children"];
    assert_eq!(
      copied[3]["ref"]["document"],
      money["entry"]["key"]
    );
    assert_eq!(
      copied[3]["ref"]["target"],
      consumer["doc-root"]["children"][3]["ref"]["target"]
    );
    f.publish(&url, &copy).await;
    archive = f
      .download(
        copy["items"][0]["entry"]["key"].as_str().unwrap(),
      )
      .await;
  }
  let choices = archive
    .entries
    .iter()
    .map(|i| {
      let chosen = if i.lineage == parse_key(CULTURE).unwrap() {
        action
      } else {
        "keep"
      };
      json!({"source": i.entry.key, "action": chosen})
    })
    .collect::<Vec<_>>();
  let url = f.upload(payload(archive.entries)).await;
  let plan = f.prepare(&url, Some(BOOK), json!(choices)).await;
  assert_eq!(plan["items"][0]["action"], action);
  let result = &plan["items"][0]["result"]["body"];
  // Only the expired retrieval may change. A proof for the locally
  // retained text would silently bring the original selection back.
  let path = "/doc-root/children/0/children/1/ref/basis";
  assert_ne!(result.pointer(path), consumer.pointer(path));
  *consumer.pointer_mut(path).unwrap() =
    result.pointer(path).unwrap().clone();
  assert_eq!(*result, consumer);
  f.publish(&url, &plan).await;
  assert_eq!(json!(f.snapshot(CULTURE).await.body), *result);
}
