use super::*;
use crate::catalog::{
  EntryRow, Namespace, WorkingEntry, WorkingVersion, advance,
  encode,
};
use async_trait::async_trait;
use axum::{
  body::{Body, to_bytes},
  http::{Method, Request as HttpRequest},
  response::Response,
};
use serde_json::{Value, json};
use sousarc_model::{
  Entry, Kind, User, Workshop, external::ExternalAccess,
};
use sousarc_store::{Batch, Record, SharedStore, Store};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const SESSION: &str = "test/session";
const ACCOUNT: &str = "test/account";

// Apply a concurrent change after encoding, just before the final comparison.
struct DuringRead {
  inner: SharedStore,
  pending: Mutex<Option<Batch>>,
  bodies: Mutex<Vec<String>>,
}

#[async_trait]
impl Store for DuringRead {
  async fn get(
    &self,
    key: &str,
  ) -> anyhow::Result<Option<Vec<u8>>> {
    if key.starts_with("documents/body/")
      || key.starts_with("documents/working-body/")
    {
      self.bodies.lock().unwrap().push(key.to_owned());
    }
    self.inner.get(key).await
  }

  async fn scan(
    &self,
    prefix: &str,
  ) -> anyhow::Result<Vec<Record>> {
    self.inner.scan(prefix).await
  }

  async fn commit_before(
    &self,
    batch: Batch,
    deadline: Option<u64>,
  ) -> anyhow::Result<bool> {
    let pending = self.pending.lock().unwrap().take();
    if let Some(update) = pending {
      assert!(self.inner.commit(update).await?);
    }
    self.inner.commit_before(batch, deadline).await
  }
}

struct Fixture {
  store: Arc<DuringRead>,
  session: ExternalAccess,
  ns: Namespace,
  workshop: Uuid,
  _dir: tempfile::TempDir,
}

impl Fixture {
  async fn new() -> Self {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(DuringRead {
      inner: sousarc_fjall::open(&dir.path().join("db"))
        .unwrap(),
      pending: Mutex::default(),
      bodies: Mutex::default(),
    });
    let owner = Uuid::now_v7();
    let ns = Namespace::Owner(owner);
    let workshop = Uuid::now_v7();
    let session = ExternalAccess {
      user: User {
        key: owner.to_string(),
        id: "alice".into(),
        display_name: "Alice".into(),
      },
      grant_id: "test-browser".into(),
      session_name: None,
      target: None,
      read: true,
      write: false,
      batch_export: false,
      images: false,
      expires_at: u64::MAX,
      public_origin: "https://example.test".into(),
      public_path: String::new(),
      checks: vec![
        (SESSION.into(), Some(vec![1])),
        (ACCOUNT.into(), Some(vec![1])),
      ],
    };
    let mut batch = Batch {
      writes: session.checks.clone(),
      ..Batch::default()
    };
    batch.writes.push((
      ns.workshop(workshop),
      Some(
        encode(&Workshop {
          key: workshop.to_string(),
          id: "w".into(),
          title: "W".into(),
        })
        .unwrap(),
      ),
    ));
    assert!(store.commit(batch).await.unwrap());
    Self {
      store,
      session,
      ns,
      workshop,
      _dir: dir,
    }
  }

  fn row(&self, key: Uuid, title: &str) -> EntryRow {
    EntryRow {
      entry: Entry {
        kind: Kind::Book,
        key: key.to_string(),
        title: title.into(),
        id: None,
        workshop: Some(self.workshop.to_string()),
        parent: None,
        scope: None,
      },
      order: 0,
      short_summary: None,
      overview_markdown: None,
    }
  }

  async fn add(
    &self,
    title: &str,
    body: Option<&Value>,
  ) -> Uuid {
    let key = Uuid::now_v7();
    let mut batch = Batch::default();
    batch.writes.push((
      self.ns.entry(key),
      Some(encode(&self.row(key, title)).unwrap()),
    ));
    if let Some(value) = body {
      batch
        .writes
        .push((self.ns.body(key), Some(pack(value))));
    }
    advance(&mut batch, self.ns);
    assert!(self.store.commit(batch).await.unwrap());
    key
  }

  async fn send(&self, body: String) -> Response {
    self.send_with_limit(body, MAX_RESPONSE).await
  }

  async fn send_with_limit(
    &self,
    body: String,
    limit: usize,
  ) -> Response {
    let app = crate::router(self.store.clone(), limit);
    let request = HttpRequest::builder()
      .method(Method::QUERY)
      .uri("/reference-sources")
      .header(header::CONTENT_TYPE, "application/json")
      .extension(self.session.user.clone())
      .extension(self.session.clone())
      .body(Body::from(body))
      .unwrap();
    let result = app.oneshot(request).await.unwrap();
    assert_eq!(
      result.headers()[header::CACHE_CONTROL],
      "no-store"
    );
    result
  }

  async fn fetch(&self, input: Value) -> Value {
    let response = self.send(input.to_string()).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
      response.headers()[header::CONTENT_TYPE],
      "application/json"
    );
    serde_json::from_slice(
      &to_bytes(response.into_body(), MAX_RESPONSE)
        .await
        .unwrap(),
    )
    .unwrap()
  }
}

fn body(schema: u8, text: &str) -> Value {
  json!({"schema_version":schema,"doc-root":{
    "type":"section","anchor":"AAAAAAAAAAE","heading":{"level":1,"title":"Heading"},
    "children":[{"type":"paragraph","key":"AAAAAAAAAAI",
      "children":[{"type":"text","key":"AAAAAAAAAAM","text":text}]}]
  }})
}

fn pack(value: &Value) -> Vec<u8> {
  sousarc_ssdf::pack(
    &serde_json::from_value(value.clone()).unwrap(),
  )
  .unwrap()
}

#[tokio::test]
async fn returns_original_keys_and_does_not_follow_refs() {
  let f = Fixture::new().await;
  let empty = f.add("empty", None).await;
  let other =
    f.add("other", Some(&body(10, "private excerpt"))).await;
  for schema in 9..=sousarc_ssdf::SCHEMA_VERSION {
    let mut source = body(schema, "原文");
    if schema >= 11 {
      source["doc-root"]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!({
          "type":"block_reference","key":"AAAAAAAAAAQ",
          "ref":{"kind":"index","document":other}
        }));
    }
    let key = f.add("visible", Some(&source)).await;
    f.store.bodies.lock().unwrap().clear();
    let result = f.fetch(json!({"keys":[key,empty]})).await;
    assert_eq!(
      *f.store.bodies.lock().unwrap(),
      [f.ns.body(key), f.ns.body(empty)]
    );
    let version =
      result["sources"][0]["version"].as_str().unwrap();
    let empty_version =
      result["sources"][1]["version"].as_str().unwrap();
    assert_ne!(version, empty_version);
    assert_eq!(
      result,
      json!({"sources":[
        {"key":key,"title":"visible","body":source,"version":version},
        {"key":empty,"title":"empty","body":null,"version":empty_version}
      ]})
    );
    f.store.bodies.lock().unwrap().clear();
    let checked = f.fetch(json!({"keys":[],"check":{
      (key.to_string()):version,(empty.to_string()):empty_version
    }})).await;
    assert_eq!(checked, json!({"sources":[]}));
    assert!(f.store.bodies.lock().unwrap().is_empty());
  }
}

#[tokio::test]
async fn deletion_and_foreign_keys_look_like_misses() {
  let f = Fixture::new().await;
  let key = f.add("hidden", Some(&body(9, "secret"))).await;
  let missing = Uuid::now_v7();
  let request = json!({"keys":[key,missing]});
  let old = f.fetch(request.clone()).await;
  let mut update = Batch::default();
  update.writes.push((f.ns.deletion(key), Some(vec![])));
  advance(&mut update, f.ns);
  *f.store.pending.lock().unwrap() = Some(update);
  f.store.bodies.lock().unwrap().clear();
  let expected =
    json!({"sources":[{"key":key},{"key":missing}]});
  assert_eq!(f.fetch(request.clone()).await, expected);
  assert_eq!(*f.store.bodies.lock().unwrap(), [f.ns.body(key)]);
  for checked in [key, missing] {
    let check = json!({"keys":[],"check":{(checked.to_string()):old["sources"][0]["version"]}});
    let response = f.send(check.to_string()).await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    assert!(
      to_bytes(response.into_body(), 0)
        .await
        .unwrap()
        .is_empty()
    );
  }
  assert_eq!(*f.store.bodies.lock().unwrap(), [f.ns.body(key)]);
  let foreign =
    f.add("private", Some(&body(10, "secret"))).await;
  let mut other = Fixture::new().await;
  other.store = f.store.clone();
  assert_eq!(
    other.fetch(json!({"keys":[foreign]})).await,
    json!({"sources":[{"key":foreign}]})
  );
  assert_eq!(*f.store.bodies.lock().unwrap(), [f.ns.body(key)]);
}

#[tokio::test]
async fn rechecks_working_and_global_changes() {
  let f = Fixture::new().await;
  let key = f.add("old", Some(&body(9, "old"))).await;
  let empty = f.add("unused", None).await;
  let fetch = json!({"keys":[key]});
  let original = f.fetch(fetch.clone()).await;
  let check = |result: &Value| {
    json!({"keys":[empty],"check":{
      (key.to_string()):result["sources"][0]["version"]
    }})
    .to_string()
  };
  let working = WorkingEntry {
    row: f.row(key, "new"),
    version: WorkingVersion {
      revision: 1,
      has_working_body: true,
    },
  };
  let new_body = body(10, "new");
  let mut update = Batch::default();
  update.writes.extend([
    (f.ns.working_entry(key), Some(encode(&working).unwrap())),
    (f.ns.working_body(key), Some(pack(&new_body))),
  ]);
  advance(&mut update, f.ns);
  *f.store.pending.lock().unwrap() = Some(update);
  assert_eq!(
    f.send(check(&original)).await.status(),
    StatusCode::CONFLICT
  );
  let new = f.fetch(fetch).await;
  assert_eq!(new["sources"][0]["title"], "new");
  assert_eq!(new["sources"][0]["body"], new_body);
  assert_ne!(
    new["sources"][0]["version"],
    original["sources"][0]["version"]
  );
  let mut update = Batch::default();
  advance(&mut update, Namespace::Global);
  assert!(f.store.commit(update).await.unwrap());
  assert_eq!(
    f.send(check(&new)).await.status(),
    StatusCode::CONFLICT
  );
}

#[tokio::test]
async fn revocation_discards_the_encoded_response() {
  for guard in [SESSION, ACCOUNT] {
    let f = Fixture::new().await;
    let key = f.add("secret", Some(&body(10, "secret"))).await;
    let mut update = Batch::default();
    update.writes.push((guard.into(), None));
    *f.store.pending.lock().unwrap() = Some(update);
    let response =
      f.send(json!({"keys":[key]}).to_string()).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(
      to_bytes(response.into_body(), 0)
        .await
        .unwrap()
        .is_empty()
    );
    assert_eq!(
      *f.store.bodies.lock().unwrap(),
      [f.ns.body(key)]
    );
  }
}

#[tokio::test]
async fn strict_input_and_one_limit_for_both_lists() {
  let f = Fixture::new().await;
  let key = f.add("checked", None).await;
  let source = f.fetch(json!({"keys":[key]})).await;
  let check =
    json!({(key.to_string()):source["sources"][0]["version"]});
  let keys: Vec<_> =
    (0..MAX_KEYS).map(|_| Uuid::now_v7()).collect();
  let result =
    f.fetch(json!({"keys":&keys[1..],"check":check})).await;
  assert_eq!(
    result["sources"].as_array().unwrap().len(),
    MAX_KEYS - 1
  );

  for invalid in [
    json!([[]]).to_string(),
    json!({"check":check}).to_string(),
    json!({"keys":[],"extra":true}).to_string(),
    json!({"keys":[key],"bytes":MAX_RESPONSE + 1}).to_string(),
    json!({"keys":[key],"bytes":-1}).to_string(),
    json!({"keys":[key],"bytes":null}).to_string(),
    json!({"keys":[],"check":null}).to_string(),
    json!({"keys":[],"check":[]}).to_string(),
    json!({"keys":[key,key]}).to_string(),
    json!({"keys":[key],"check":check}).to_string(),
    json!({"keys":keys,"check":check}).to_string(),
    json!({"keys":[key.simple().to_string()]}).to_string(),
    json!({"keys":["01900123-4567-7000-8000-00000000000A"]})
      .to_string(),
    json!({"keys":["01900123-4567-4000-8000-000000000001"]})
      .to_string(),
    json!({"keys":["01900123-4567-7000-c000-000000000001"]})
      .to_string(),
    json!({"keys":[],"check":{"broken":"v"}}).to_string(),
    json!({"keys":[],"check":{(key.to_string()):null}})
      .to_string(),
    r#"{"keys":[],"keys":[]}"#.into(),
    format!(
      r#"{{"keys":[],"check":{{"{key}":"v","{key}":"v"}}}}"#
    ),
  ] {
    assert_eq!(
      f.send(invalid.clone()).await.status(),
      StatusCode::BAD_REQUEST
    );
  }
  assert_eq!(
    f.send(" ".repeat(MAX_REQUEST + 1)).await.status(),
    StatusCode::PAYLOAD_TOO_LARGE
  );
}

#[tokio::test]
async fn response_cap_counts_escaped_json_across_documents() {
  let f = Fixture::new().await;
  let large = body(10, &"\"".repeat(MAX_RESPONSE / 4));
  let first = f.add("first", Some(&large)).await;
  let second = f.add("second", Some(&large)).await;
  let res = f.send(json!({"keys":[first]}).to_string()).await;
  assert_eq!(res.status(), StatusCode::OK);
  assert!(
    to_bytes(res.into_body(), MAX_RESPONSE)
      .await
      .unwrap()
      .len()
      > MAX_RESPONSE / 2
  );
  let res =
    f.send(json!({"keys":[first,second]}).to_string()).await;
  assert_eq!(res.status(), StatusCode::PAYLOAD_TOO_LARGE);
  assert!(
    to_bytes(res.into_body(), 0).await.unwrap().is_empty()
  );
  // With an explicit budget the same batch keeps its first document
  // and a smaller sibling after the oversized item.
  let last = f.add("小", Some(&body(10, "ok"))).await;
  let result = f
    .fetch(json!({
      "keys":[first,second,last], "bytes":MAX_RESPONSE
    }))
    .await;
  assert_eq!(result["sources"][0]["body"], large);
  assert_eq!(
    result["sources"][1],
    json!({"key":second,"limited":true})
  );
  assert_eq!(result["sources"][2]["body"], body(10, "ok"));
}

#[tokio::test]
async fn budget_charges_only_visible_titles_and_bodies() {
  let f = Fixture::new().await;
  let title = "題名\"";
  let example = body(11, &"\"".repeat(120));
  let big = f.add(title, Some(&example)).await;
  let small = f.add("小", None).await;
  let absent = Uuid::now_v7();
  let size = serde_json::to_vec(title).unwrap().len()
    + serde_json::to_vec(&example).unwrap().len();
  let last = serde_json::to_vec("小").unwrap().len();
  for (bytes, first_ok, second_ok) in [
    (size + last, true, true),
    (size + last - 1, true, false),
    (size - 1, false, true),
    (last, false, true),
    (0, false, false),
  ] {
    f.store.bodies.lock().unwrap().clear();
    let reply = f
      .fetch(json!({
        "keys":[big, absent, small], "bytes":bytes
      }))
      .await;
    let rows = &reply["sources"];
    assert_eq!(rows[1], json!({"key":absent}));
    if first_ok {
      assert_eq!(rows[0]["body"], example);
      assert_eq!(rows[0]["title"], title);
    } else {
      assert_eq!(rows[0], json!({"key":big,"limited":true}));
    }
    if second_ok {
      assert!(rows[2]["body"].is_null());
      assert_eq!(rows[2]["title"], "小");
      assert!(rows[2]["version"].is_string());
    } else {
      assert_eq!(rows[2], json!({"key":small,"limited":true}));
    }
    if bytes == 0 {
      assert!(f.store.bodies.lock().unwrap().is_empty());
    }
  }
}

#[tokio::test]
async fn expired_and_write_only_credentials_are_rejected() {
  let mut f = Fixture::new().await;
  let key = f.add("secret", Some(&body(9, "secret"))).await;
  let request = json!({"keys":[key]}).to_string();
  f.session.expires_at = 0;
  assert_eq!(
    f.send(request.clone()).await.status(),
    StatusCode::UNAUTHORIZED
  );
  f.session.expires_at = u64::MAX;
  f.session.read = false;
  f.session.write = true;
  assert_eq!(
    f.send(request).await.status(),
    StatusCode::FORBIDDEN
  );
  assert!(f.store.bodies.lock().unwrap().is_empty());
}

#[tokio::test]
async fn checks_skip_bodies_and_bind_to_the_session() {
  let mut f = Fixture::new().await;
  let key = f
    .add("visible", Some(&body(10, &"a".repeat(4096))))
    .await;
  let input = json!({"keys":[key]});
  assert_eq!(
    f.send_with_limit(input.to_string(), 1024)
      .await
      .status(),
    StatusCode::PAYLOAD_TOO_LARGE
  );
  let original = f.fetch(input).await;
  f.session.grant_id = "new-login".into();
  f.store.bodies.lock().unwrap().clear();
  let check = json!({"keys":[],"check":{(key.to_string()):original["sources"][0]["version"]}});
  assert_eq!(
    f.send(check.to_string()).await.status(),
    StatusCode::CONFLICT
  );
  assert!(f.store.bodies.lock().unwrap().is_empty());
}
