use super::*;
use crate::catalog::{Group, OrderRecord};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::io::{Cursor, Read};
use zip::ZipArchive;

const EXPORT: &str = "/document-exports";
const CHECK: &str = "/document-exports/check";

fn enabled(f: &Fixture) -> ExternalAccess {
  let mut grant = f.grant(TargetKind::Book);
  grant.batch_export = true;
  grant
}

fn browser(f: &Fixture) -> (Router, ExternalAccess) {
  let mut access = enabled(f);
  access.target = None;
  let app = crate::router(f.store.clone(), MAX_BYTES)
    .layer(axum::Extension(f.owner.clone()));
  (app, access)
}

async fn export(
  app: &Router,
  grant: &ExternalAccess,
  input: Value,
) -> Response {
  request(app, Some(grant), EXPORT, Some(input)).await
}

async fn check(
  app: &Router,
  grant: &ExternalAccess,
  result: &Value,
) -> StatusCode {
  request(
    app,
    Some(grant),
    CHECK,
    Some(json!({"stamp":result["stamp"]})),
  )
  .await
  .status()
}

async fn commit(f: &Fixture, mut changes: Batch) {
  advance(&mut changes, f.ns());
  assert!(f.store.commit(changes).await.unwrap());
}

async fn assert_resolution_requires_strings(f: &Fixture) {
  let (web, session) = browser(f);
  for (app, grant) in [(f.app(), enabled(f)), (web, session)] {
    for resolution in [
      json!({"source":null}),
      json!({"resolved":null}),
      json!(["source"]),
      Value::Null,
      json!(true),
      json!(0),
      json!("other"),
    ] {
      assert_eq!(
        export(
          &app,
          &grant,
          json!({"root":f.page.key,"resolution":resolution})
        )
        .await
        .status(),
        StatusCode::BAD_REQUEST
      );
    }
    for resolution in ["source", "resolved"] {
      assert_eq!(
        export(
          &app,
          &grant,
          json!({"root":f.page.key,"resolution":resolution})
        )
        .await
        .status(),
        StatusCode::OK
      );
    }
  }
}

#[tokio::test]
async fn tree_and_explicit_order_are_distinct_and_grants_cover_every_root()
 {
  let f = Fixture::new().await;
  assert_resolution_requires_strings(&f).await;
  let app = f.app();
  let grant = enabled(&f);
  let gate = BodyGate::new(&f);
  let gated =
    external_read_router(gate.clone(), MAX_BYTES, None);
  for mut bad in [f.grant(TargetKind::Book), enabled(&f)] {
    bad.read = !bad.batch_export;
    assert_eq!(
      export(&app, &bad, json!({"root":f.book.key}))
        .await
        .status(),
      StatusCode::FORBIDDEN
    );
  }
  for invalid in [
    json!({}),
    json!([f.book.key, null, "resolved", false]),
    json!({"keys":null,"root":f.book.key}),
    json!({"root":null,"keys":[f.page.key]}),
    json!({"keys":[]}),
    json!({"keys":[f.book.key,f.book.key]}),
    json!({"root":f.book.key,"keys":[f.page.key]}),
    json!({"root":f.book_tag.key}),
    json!({"root":f.book.key,"extra":true}),
  ] {
    assert_eq!(
      export(&app, &grant, invalid).await.status(),
      StatusCode::BAD_REQUEST
    );
  }
  assert_eq!(
    export(
      &app,
      &grant,
      json!({"keys":vec![f.page.key.clone();257]})
    )
    .await
    .status(),
    StatusCode::PAYLOAD_TOO_LARGE
  );
  assert_eq!(
    export(
      &gated,
      &grant,
      json!({"keys":[f.page.key,f.peer.key]})
    )
    .await
    .status(),
    StatusCode::NOT_FOUND
  );
  assert_eq!(gate.reads.load(Ordering::SeqCst), 0);

  let sibling = entry(
    Kind::Page,
    "another",
    None,
    Some(&f.workshop),
    Some(&f.book.key),
  );
  let mut changes = Batch::default();
  put_entry(&mut changes, f.ns(), &sibling);
  OrderRecord::replace(
    &mut changes,
    f.ns(),
    Group::pages(
      canonical_key(&f.workshop).unwrap(),
      id(&f.book),
    ),
    vec![id(&f.parent), id(&sibling)],
  )
  .unwrap();
  let doc: Document = serde_json::from_str(include_str!(
    "../../../../ssdf/tests/fixtures/body-functions.json"
  ))
  .unwrap();
  changes.writes.extend([
    (
      f.ns().working_entry(id(&f.page)),
      Some(
        encode(&WorkingEntry {
          row: entry_row(&f.page),
          version: WorkingVersion {
            revision: 8,
            has_working_body: true,
          },
        })
        .unwrap(),
      ),
    ),
    (
      f.ns().working_body(id(&f.page)),
      Some(sousarc_ssdf::pack(&doc).unwrap()),
    ),
  ]);
  commit(&f, changes).await;
  for (input, expected) in [
    (
      json!({"root":f.book.key}),
      json!([
        f.book.key,
        f.parent.key,
        f.page.key,
        sibling.key
      ]),
    ),
    (
      json!({"root":f.parent.key}),
      json!([f.parent.key, f.page.key]),
    ),
    (
      json!({"keys":[f.book_tag.key,f.page.key,f.book.key]}),
      json!([f.book_tag.key, f.page.key, f.book.key]),
    ),
  ] {
    let result: Value =
      read_json(export(&app, &grant, input).await).await;
    assert_eq!(result["resolution"], "resolved");
    let docs = result["documents"].as_array().unwrap();
    assert_eq!(
      json!(docs.iter().map(|d| &d["key"]).collect::<Vec<_>>()),
      expected
    );
    let page =
      docs.iter().find(|d| d["key"] == f.page.key).unwrap();
    assert_eq!(page["revision"], "8");
    assert_eq!(page["title"], f.page.title);
    assert!(
      page["markdown"]
        .as_str()
        .unwrap()
        .contains("合計は72です。")
    );
    assert_eq!(page["diagnostics"], json!([]));
    assert!(page.get("source").is_none());
  }
}

async fn import(f: &Fixture, target: &Entry) -> Document {
  let fixture: Value = serde_json::from_str(include_str!(
    "../../../../ssdf/tests/fixtures/references.json"
  ))
  .unwrap();
  let mut root = fixture["body"].clone();
  let mut node = root["doc-root"]["children"][1].clone();
  node["ref"]["document"] = json!(target.key);
  root["doc-root"]["children"] = json!([node]);
  let doc: Document = serde_json::from_value(root).unwrap();
  let dependency: Document = serde_json::from_value(
    fixture["sources"][0]["body"].clone(),
  )
  .unwrap();
  let mut changes = Batch::default();
  for (entry, body) in [(&f.book, &doc), (target, &dependency)]
  {
    changes.writes.push((
      f.ns().body(id(entry)),
      Some(sousarc_ssdf::pack(body).unwrap()),
    ));
  }
  commit(f, changes).await;
  doc
}

#[tokio::test]
async fn scoped_dependencies_and_source_do_not_leak_outside_the_grant()
 {
  let f = Fixture::new().await;
  let doc = import(&f, &f.peer).await;
  let mut gate = BodyGate::new(&f);
  Arc::get_mut(&mut gate).unwrap().body_key =
    f.ns().body(id(&f.peer));
  gate.armed.store(false, Ordering::SeqCst);
  let app = external_read_router(gate.clone(), MAX_BYTES, None);
  let grant = enabled(&f);
  let keys = json!([f.book.key]);
  let result: Value =
    read_json(export(&app, &grant, json!({"keys":keys})).await)
      .await;
  let first = &result["documents"][0];
  assert_eq!(
    first["diagnostics"],
    json!([{"node_handle":"Q000000002A","issue":"unavailable"}])
  );
  assert!(!result.to_string().contains("青葉"));
  let strict =
    export(&app, &grant, json!({"keys":keys,"strict":true}))
      .await;
  assert_eq!(strict.status(), StatusCode::UNPROCESSABLE_ENTITY);
  let error: Value = serde_json::from_slice(
    &to_bytes(strict.into_body(), MAX_BYTES).await.unwrap(),
  )
  .unwrap();
  assert!(
    error
      == json!({"error":"unresolved","diagnostics":[{"key":f.book.key,"node_handle":"Q000000002A","issue":"unavailable"}]})
  );
  let mut wider = f.grant(TargetKind::Workshop);
  wider.batch_export = true;
  let result: Value = read_json(export(&app,&wider,json!({"keys":[f.book.key,f.parent.key],"resolution":"source","strict":true})).await).await;
  assert_eq!(result["resolution"], "source");
  assert_eq!(result["documents"][0]["source"], json!(doc));
  assert_eq!(result["documents"][0]["diagnostics"], json!([]));
  assert_eq!(
    result["documents"][1].get("source"),
    Some(&Value::Null)
  );
  assert_eq!(gate.reads.load(Ordering::SeqCst), 0);

  let result: Value =
    read_json(export(&app, &wider, json!({"keys":keys})).await)
      .await;
  assert_eq!(result["documents"].as_array().unwrap().len(), 1);
  assert!(
    result["documents"][0]["markdown"]
      .as_str()
      .unwrap()
      .contains("隊長は青葉")
  );
  assert_eq!(gate.reads.load(Ordering::SeqCst), 1);
  assert_shared_input_limit(&f, &app, &wider).await;
}

async fn assert_shared_input_limit(
  f: &Fixture,
  app: &Router,
  grant: &ExternalAccess,
) {
  // 64 consumers times (one root plus 31 shared unavailable inputs)
  // exactly fills the visit allowance, even though the inputs repeat.
  let children = (1..=31).map(|n| json!({
    "type":"block_reference", "key":format!("Q{n:09}A"),
    "ref":{"kind":"import", "document":Uuid::now_v7(), "export_id":Uuid::now_v7()}
  })).collect::<Vec<_>>();
  let body: Document = serde_json::from_value(json!({
    "schema_version":11,
    "doc-root":{"type":"section","anchor":"Q000000000A","heading":{"level":1,"title":"root"},"children":children}
  })).unwrap();
  let bytes = sousarc_ssdf::pack(&body).unwrap();
  let mut changes = Batch::default();
  let mut keys = Vec::new();
  for i in 0..64 {
    let page = entry(
      Kind::Page,
      &format!("input{i}"),
      None,
      Some(&f.workshop),
      Some(&f.book.key),
    );
    put_entry(&mut changes, f.ns(), &page);
    changes
      .writes
      .push((f.ns().body(id(&page)), Some(bytes.clone())));
    keys.push(page.key);
  }
  commit(f, changes).await;
  assert_eq!(
    export(app, grant, json!({"keys":keys})).await.status(),
    StatusCode::OK
  );
  keys.push(f.parent.key.clone());
  let response = export(app, grant, json!({"keys":keys})).await;
  assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
  assert_eq!(
    to_bytes(response.into_body(), 128)
      .await
      .unwrap()
      .as_ref(),
    br#"{"error":"payload_too_large"}"#
  );
}

#[tokio::test]
async fn zip_has_safe_unique_paths_ordered_manifest_and_optional_raw_bodies()
 {
  let f = Fixture::new().await;
  let (app, mut session) = browser(&f);
  let keys = json!([f.page.key, f.book.key]);
  session.batch_export = false;
  assert_eq!(
    export(&app, &session, json!({"keys":keys}))
      .await
      .status(),
    StatusCode::FORBIDDEN
  );
  session.batch_export = true;
  let mut changes = Batch::default();
  for mut item in [f.page.clone(), f.book.clone()] {
    item.title = "../CON:\\?*\u{202e}日本語".into();
    put_entry(&mut changes, f.ns(), &item);
  }
  commit(&f, changes).await;
  for source in [true, false] {
    let resolution = if source { "source" } else { "resolved" };
    let response = export(
      &app,
      &session,
      json!({"keys":keys,"resolution":resolution}),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
      response.headers()[header::CONTENT_TYPE],
      "application/zip"
    );
    assert_eq!(
      response.headers()["x-sousarc-diagnostics"],
      "0"
    );
    let bytes =
      to_bytes(response.into_body(), MAX_BYTES).await.unwrap();
    let mut archive =
      ZipArchive::new(Cursor::new(bytes)).unwrap();
    assert_eq!(archive.len(), if source { 5 } else { 3 });
    for path in archive.file_names() {
      assert!(
        !path.contains(['/', '\\', ':', '*', '?', '\u{202e}'])
      );
      assert!(!path.contains(".."));
    }
    let manifest: Value = serde_json::from_reader(
      archive.by_name("manifest.json").unwrap(),
    )
    .unwrap();
    assert_eq!(manifest["resolution"], resolution);
    assert!(manifest.get("stamp").is_none());
    for (i, d) in manifest["documents"]
      .as_array()
      .unwrap()
      .iter()
      .enumerate()
    {
      assert_eq!(d["key"], keys[i]);
      assert_eq!(d["revision"], "0");
      assert_eq!(d["diagnostics"], json!([]));
      let path = d["markdown"].as_str().unwrap();
      assert!(path.starts_with(&format!("{:03}-", i + 1)));
      assert!(path.ends_with("日本語.md"));
      let mut text = String::new();
      archive
        .by_name(path)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
      assert_eq!(text.contains("first body"), i == 0);
      if source {
        let raw: Value = serde_json::from_reader(
          archive
            .by_name(d["source"].as_str().unwrap())
            .unwrap(),
        )
        .unwrap();
        assert_eq!(raw.is_null(), i == 1);
        if i == 0 {
          assert!(raw.get("doc-root").is_some());
        }
      } else {
        assert!(d.get("source").is_none());
      }
    }
  }
  let absent =
    entry(Kind::Book, "missing", None, Some(&f.workshop), None);
  import(&f, &absent).await;
  let response =
    export(&app, &session, json!({"keys":keys})).await;
  assert_eq!(response.headers()["x-sousarc-diagnostics"], "1");
}

#[tokio::test]
async fn changes_discard_generated_bytes_and_invalidate_stamps()
{
  let f = Fixture::new().await;
  let grant = enabled(&f);
  let app = f.app();
  let input = json!({"root":f.page.key});
  let result: Value =
    read_json(export(&app, &grant, input.clone()).await).await;
  assert_eq!(result["stamp"].as_str().unwrap().len(), 64);
  assert_eq!(
    check(&app, &grant, &result).await,
    StatusCode::NO_CONTENT
  );
  let mut other = grant.clone();
  other.grant_id.push('2');
  assert_eq!(
    check(&app, &other, &result).await,
    StatusCode::CONFLICT
  );
  let mut changes = Batch::default();
  advance(&mut changes, Namespace::Global);
  assert!(f.store.commit(changes).await.unwrap());
  assert_eq!(
    check(&app, &grant, &result).await,
    StatusCode::CONFLICT
  );

  // A cancelled client must free its slot even if the store never replies.
  let stalled = BodyGate::new(&f);
  let gated =
    external_read_router(stalled.clone(), MAX_BYTES, None);
  tokio::select! {
    _ = stalled.wait_for_read() => (),
    _ = export(&gated, &grant, input.clone()) => panic!("expected a pending read"),
  }

  for expected in
    [StatusCode::CONFLICT, StatusCode::UNAUTHORIZED]
  {
    let result: Value =
      read_json(export(&app, &grant, input.clone()).await)
        .await;
    let gate = BodyGate::new(&f);
    let gated =
      external_read_router(gate.clone(), MAX_BYTES, None);
    let pending = export(&gated, &grant, input.clone());
    let change = async {
      gate.wait_for_read().await;
      let (web, session) = browser(&f);
      assert_eq!(
        export(&web, &session, input.clone()).await.status(),
        StatusCode::TOO_MANY_REQUESTS
      );
      let mut changes = Batch::default();
      if expected == StatusCode::CONFLICT {
        advance(&mut changes, f.ns());
      } else {
        changes.writes.push((GRANT_RECORD.into(), None));
      }
      assert!(f.store.commit(changes).await.unwrap());
      gate.release.notify_one();
    };
    let (response, ()) = tokio::join!(pending, change);
    assert_eq!(response.status(), expected);
    assert_eq!(gate.reads.load(Ordering::SeqCst), 1);
    assert_eq!(check(&app, &grant, &result).await, expected);
  }
  assert_eq!(
    export(&app, &grant, input).await.status(),
    StatusCode::UNAUTHORIZED
  );
}
