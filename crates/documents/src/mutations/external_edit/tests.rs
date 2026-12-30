use super::*;
use crate::{
  hooks::DocumentHooks, mutations::external_write_router,
};
use axum::http::Method;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sousarc_model::external::{
  ExternalAccess, GrantTarget, TargetKind,
};
use sousarc_model::{SaveReceipt, UpdateDocument};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

struct Fixture {
  store: SharedStore,
  access: ExternalAccess,
  app: Router,
  book: Entry,
  other: Entry,
  tag: Entry,
  outside: Entry,
  doc: Value,
}

impl Fixture {
  async fn new(store: SharedStore, owner: User) -> Self {
    let ns = namespace(&owner);
    let mut batch = Batch::default();
    let workshop = add_workshop(&mut batch, &owner, "studio");
    let book = entry(Kind::Book, "Book", Some(&workshop));
    let other = entry(Kind::Book, "Other", Some(&workshop));
    let mut tag = entry(Kind::Tag, "Tag", Some(&workshop));
    tag.parent = Some(book.key.clone());
    tag.scope = Some(Scope::Book);
    let mut outside = tag.clone();
    outside.key = Uuid::now_v7().to_string();
    outside.parent = Some(other.key.clone());
    let doc = editor::sample_body("original");
    for (i, row) in
      [&book, &other, &tag, &outside].into_iter().enumerate()
    {
      add_entry(&mut batch, ns, row.clone(), i);
    }
    for row in [&book, &other] {
      put(
        &mut batch,
        ns.body(parse_key(&row.key).unwrap()),
        pack(&doc).unwrap(),
      );
    }
    put(&mut batch, "auth/grant".into(), vec![1]);
    put(&mut batch, "auth/account".into(), vec![2]);
    assert!(store.commit(batch).await.unwrap());
    let access = ExternalAccess {
      batch_export: false,
      images: false,
      session_name: None,
      user: owner,
      grant_id: "writer".into(),
      read: true,
      write: true,
      expires_at: u64::MAX,
      public_origin: "https://authority.example".into(),
      public_path: String::new(),
      target: Some(GrantTarget {
        kind: TargetKind::Book,
        key: book.key.clone(),
      }),
      checks: vec![
        ("auth/grant".into(), Some(vec![1])),
        ("auth/account".into(), Some(vec![2])),
      ],
    };
    let app = external_write_router(
      store.clone(),
      MAX_BYTES,
      MAX_BYTES,
      DocumentHooks::standard(),
    );
    Self {
      store,
      access,
      app,
      book,
      other,
      tag,
      outside,
      doc: serde_json::to_value(doc).unwrap(),
    }
  }

  fn path(&self, suffix: &str) -> String {
    format!("/documents/{}{suffix}", self.book.key)
  }

  async fn call(
    &self,
    method: Method,
    path: &str,
    access: Option<&ExternalAccess>,
    value: &Value,
  ) -> (StatusCode, Value) {
    let mut req = Request::builder()
      .method(method)
      .uri(path)
      .header(header::CONTENT_TYPE, "application/json")
      .body(Body::from(serde_json::to_vec(value).unwrap()))
      .unwrap();
    if let Some(access) = access {
      req.extensions_mut().insert(access.clone());
    }
    let response = self.app.clone().oneshot(req).await.unwrap();
    assert_eq!(
      response.headers()[header::CACHE_CONTROL],
      "no-store"
    );
    let status = response.status();
    let bytes =
      to_bytes(response.into_body(), MAX_BYTES).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
  }

  async fn post(
    &self,
    suffix: &str,
    body: &Value,
  ) -> (StatusCode, Value) {
    self
      .call(
        Method::POST,
        &self.path(suffix),
        Some(&self.access),
        body,
      )
      .await
  }

  async fn edit(&self, body: &Value) -> (StatusCode, Value) {
    self
      .call(
        Method::PATCH,
        &self.path("/nodes"),
        Some(&self.access),
        body,
      )
      .await
  }

  async fn patch(&self, body: &Value) -> (StatusCode, Value) {
    self
      .call(
        Method::PATCH,
        &self.path(""),
        Some(&self.access),
        body,
      )
      .await
  }

  async fn ids(&self, req: &str, count: usize) -> Value {
    let (status, result) = self
      .post(
        "/node-reservations",
        &json!({"request_id":req,"count":count}),
      )
      .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    result
  }

  async fn stored(&self) -> Value {
    let ns = namespace(&self.access.user);
    let bytes = self
      .store
      .get(&ns.working_body(parse_key(&self.book.key).unwrap()))
      .await
      .unwrap()
      .unwrap();
    serde_json::to_value(
      sousarc_ssdf::unpack(&bytes, MAX_BYTES).unwrap(),
    )
    .unwrap()
  }
}

#[tokio::test]
async fn logged_replay_is_distinct_from_a_committed_edit() {
  use sousarc_logging::{
    Category, Operation as Logged, Outcome, Stage,
  };
  let f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let (ctx, sink) = crate::observe::tests::capture();
  let request = json!({"request_id":"K09_PRIVATE_request","base_revision":"0","title":"K09_PRIVATE_title"});
  ctx
    .clone()
    .scope(async {
      let (a, b) =
        tokio::join!(f.patch(&request), f.patch(&request));
      assert_eq!(a.0, StatusCode::OK);
      assert_eq!(b, a);
      let mut conflict = request.clone();
      conflict["title"] = json!("K09_PRIVATE_conflict");
      assert_eq!(
        f.patch(&conflict).await.0,
        StatusCode::CONFLICT
      );
    })
    .await;
  let writes = sink.rows(Logged::DocumentWrite);
  let commits = writes
    .iter()
    .filter(|row| row.stage == Some(Stage::Commit))
    .collect::<Vec<_>>();
  assert_eq!(commits.len(), 1);
  assert_eq!(commits[0].outcome, Some(Outcome::Success));
  assert_eq!(commits[0].category, Category::Application);
  assert!(
    writes
      .iter()
      .any(|row| row.outcome == Some(Outcome::Denied)
        && row.stage == Some(Stage::Verify))
  );
  let replay = sink.rows(Logged::DocumentReplay);
  assert_eq!(replay.len(), 1);
  assert_eq!(replay[0].stage, Some(Stage::Reused));
  assert_eq!(replay[0].trace_id, ctx.trace_id());
  assert_ne!(replay[0].log_event_id, commits[0].log_event_id);
  assert_eq!(sink.rows(Logged::AccessCheck).len(), 2);
}

#[tokio::test]
async fn concurrent_edit_and_reservation_replays_keep_keys_and_one_event()
 {
  let f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let (left, right) =
    tokio::join!(f.ids("ids", 3), f.ids("ids", 3));
  assert_eq!(left, right);
  let now = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap()
    .as_secs();
  assert!(
    (now + 890..=now + 900)
      .contains(&left["expires_at"].as_u64().unwrap())
  );
  let ids = &left["temp_ids"];
  let root = &f.doc["doc-root"];
  let original = &root["children"][0];
  let req = json!({"request_id":"edit","base_revision":"0","operations":[
    {"op":"insert","target":original["key"],"position":"after","node":{
      "type":"section","anchor":ids[0],"heading":{"level":2,"title":"child"},"children":[]}},
    {"op":"insert","target":ids[0],"position":"first_child","node":{
      "type":"paragraph","key":ids[1],"children":[{"type":"link","href":format!("sarcdoc:{}#{}",f.book.key,ids[2].as_str().unwrap()),"children":[]}]}},
    {"op":"insert","target":ids[1],"position":"last_child","node":{"type":"text","key":ids[2],"text":"inserted"}},
    {"op":"replace","target":ids[2],"node":{"type":"code","text":"replacement"}},
    {"op":"insert","target":ids[1],"position":"before","node":{"type":"quote","children":[]}}
  ]});
  let (a, b) = tokio::join!(f.edit(&req), f.edit(&req));
  assert_eq!(a.0, StatusCode::OK, "{:?}", a.1);
  assert_eq!(a, b);
  assert_eq!(a.1["revision"], "1");
  let keys = &a.1["node_keys"];
  assert_eq!(keys.as_object().unwrap().len(), 3);
  let key = |i: usize| &keys[ids[i].as_str().unwrap()];
  let stored = f.stored().await;
  let children = &stored["doc-root"]["children"];
  assert_eq!(stored["schema_version"], 10);
  assert_eq!(stored["doc-root"]["anchor"], root["anchor"]);
  assert_eq!(&children[0], original);
  assert_eq!(children[1]["anchor"], *key(0));
  let paragraph = &children[1]["children"][1];
  assert_eq!(paragraph["key"], *key(1));
  assert_eq!(paragraph["children"][1]["key"], *key(2));
  assert_eq!(paragraph["children"][1]["text"], "replacement");
  assert_eq!(
    paragraph["children"][0]["href"],
    format!(
      "sarcdoc:{}#{}",
      f.book.key,
      key(2).as_str().unwrap()
    )
  );
  assert!(!stored.to_string().contains("tmp:"));
  assert_eq!(
    f.store
      .scan("documents/hooks/queued/")
      .await
      .unwrap()
      .len(),
    1
  );

  // Expire the original reservation in persistent storage. Replaying the
  // committed edit still returns the map; a new edit cannot reuse its IDs.
  let reservation = namespace(&f.access.user)
    .receipt(&format!("{:x}", Sha256::digest(b"ids")));
  let mut record: Value = rmp_serde::from_slice(
    &f.store.get(&reservation).await.unwrap().unwrap(),
  )
  .unwrap();
  record["reservation"]["ids"]["expires_at"] = json!(0);
  let mut update = Batch::default();
  put(&mut update, reservation, encode(&record).unwrap());
  assert!(f.store.commit(update).await.unwrap());
  assert_eq!(f.edit(&req).await, a);
  let mut conflict = req.clone();
  conflict["operations"][3]["node"]["text"] = json!("changed");
  assert_eq!(f.edit(&conflict).await.0, StatusCode::CONFLICT);
  let mut reused = req;
  reused["request_id"] = json!("another");
  reused["base_revision"] = json!("1");
  assert_eq!(f.edit(&reused).await.0, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn rule_edits_keep_v10_keys_and_links() {
  let f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let paragraph = &f.doc["doc-root"]["children"][0];
  let temp = &f.ids("reserve-rule", 1).await["temp_ids"][0];
  let insert = json!({"request_id":"insert-rule","base_revision":"0","operations":[{
    "op":"insert","position":"after","target":paragraph["key"],
    "node":{"type":"quote","children":[{"type":"horizontal_rule","key":temp}]}
  }]});
  let (status, receipt) = f.edit(&insert).await;
  assert_eq!(status, StatusCode::OK);
  let key = &receipt["node_keys"][temp.as_str().unwrap()];
  assert_eq!(key.as_str().unwrap().len(), 11);
  let stored = f.stored().await;
  assert_eq!(stored["schema_version"], 10);
  assert_eq!(
    stored["doc-root"]["children"][1]["children"][0],
    json!({"type":"horizontal_rule","key":key})
  );

  for target in [key, &paragraph["key"]] {
    let invalid = json!({"request_id":"invalid","base_revision":"1","operations":[{
      "op":"insert","position":"last_child","target":target,"node":{"type":"horizontal_rule"}
    }]});
    assert_eq!(
      f.edit(&invalid).await.0,
      StatusCode::BAD_REQUEST
    );
  }
  let links = json!([{"href":format!("sarcdoc:{}",f.tag.key)}]);
  let patch = json!({"request_id":"links","base_revision":"1","links":links});
  assert_eq!(f.patch(&patch).await.0, StatusCode::OK);
  let linked = f.stored().await;
  assert_eq!(linked["schema_version"], 10);
  assert_eq!(linked["doc-root"], stored["doc-root"]);

  let replace = json!({"request_id":"replace-rule","base_revision":"2","operations":[{
    "op":"replace","target":key,"node":{"type":"paragraph","children":[]}
  }]});
  assert_eq!(f.edit(&replace).await.0, StatusCode::OK);
  let replaced = f.stored().await;
  assert_eq!(replaced["schema_version"], 10);
  assert_eq!(replaced["metadata"]["links"], links);
  assert_eq!(
    replaced["doc-root"]["children"][1]["children"][0]["key"],
    *key
  );

  let legacy = json!({"request_id":"legacy","base_revision":"3","body":f.doc});
  assert_eq!(f.patch(&legacy).await.0, StatusCode::OK);
  let saved = f.stored().await;
  assert_eq!(saved["schema_version"], 10);
  assert_eq!(saved["metadata"]["links"], links);
  assert_eq!(saved["doc-root"], f.doc["doc-root"]);
}

#[tokio::test]
async fn format_edits_keep_v10_after_removal() {
  let f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let paragraph = &f.doc["doc-root"]["children"][0]["key"];
  let ids = f.ids("formats", 3).await;
  let [ruby, collapse, heading] =
    ids["temp_ids"].as_array().unwrap().as_slice()
  else {
    panic!("expected three reservations");
  };
  let insert = json!({"request_id":"add-ruby","base_revision":"0","operations":[
    {"op":"insert","position":"last_child","target":paragraph,
     "node":{"type":"ruby","key":ruby,"reading":"つきかげ","children":[
       {"type":"text","text":"月影"}
     ]}},
    {"op":"insert","position":"last_child","target":ruby,
     "node":{"type":"text_color","color":"#3366cc","children":[
       {"type":"text","text":"夜"}
     ]}}
  ]});
  let (status, receipt) = f.edit(&insert).await;
  assert_eq!(status, StatusCode::OK, "{receipt}");
  let ruby_key = &receipt["node_keys"][ruby.as_str().unwrap()];
  let stored = f.stored().await;
  assert_eq!(stored["schema_version"], 10);
  assert_eq!(
    stored["doc-root"]["children"][0]["children"]
      .as_array()
      .unwrap()
      .last()
      .unwrap()["key"],
    *ruby_key
  );

  let frames = json!({"request_id":"add-frame","base_revision":"1","operations":[
    {"op":"insert","position":"after","target":paragraph,
     "node":{"type":"collapse","key":collapse,"default_close":true,"children":[]}},
    {"op":"insert","position":"last_child","target":collapse,
     "node":{"type":"box","kind":"warning","children":[
       {"type":"section","anchor":heading,"heading":{"level":2,"title":"見出し"},"children":[]},
       {"type":"paragraph","children":[{"type":"background_color","color":"#fff0aa","children":[
         {"type":"link","href":format!("sarcdoc:{}#{}",f.book.key,heading.as_str().unwrap()),"children":[
           {"type":"text","text":"見出しへのリンク"}
         ]}
       ]}]}
     ]}}
  ]});
  let (status, receipt) = f.edit(&frames).await;
  assert_eq!(status, StatusCode::OK, "{receipt}");
  let collapse_key =
    &receipt["node_keys"][collapse.as_str().unwrap()];
  let heading_key = receipt["node_keys"]
    [heading.as_str().unwrap()]
  .as_str()
  .unwrap();
  let stored = f.stored().await;
  let frame = &stored["doc-root"]["children"][1];
  assert_eq!(frame["key"], *collapse_key);
  assert_eq!(
    frame["children"][0]["children"][1]["children"][0]["children"]
      [0]["href"],
    format!("sarcdoc:{}#{heading_key}", f.book.key)
  );

  for (target, child) in [
    (
      collapse_key,
      json!({"type":"text","text":"invalid block child"}),
    ),
    (
      ruby_key,
      json!({"type":"ruby","reading":"nested","children":[{"type":"text","text":"base"}]}),
    ),
  ] {
    let invalid = json!({"request_id":"invalid-v7","base_revision":"2","operations":[
      {"op":"insert","position":"last_child","target":target,"node":child}
    ]});
    assert_eq!(
      f.edit(&invalid).await.0,
      StatusCode::BAD_REQUEST
    );
  }
  assert_eq!(f.stored().await, stored);

  let remove = json!({"request_id":"remove-v7","base_revision":"2","operations":[
    {"op":"replace","target":ruby_key,"node":{"type":"text","text":"月影"}},
    {"op":"replace","target":collapse_key,"node":{"type":"paragraph","children":[]}}
  ]});
  assert_eq!(f.edit(&remove).await.0, StatusCode::OK);
  assert_eq!(f.stored().await["schema_version"], 10);

  let legacy = json!({"request_id":"legacy-v7","base_revision":"3","body":f.doc});
  assert_eq!(f.patch(&legacy).await.0, StatusCode::OK);
  assert_eq!(f.stored().await["schema_version"], 10);
}

#[tokio::test]
async fn malformed_edits_leave_body_reservations_index_and_hooks_untouched()
 {
  let f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let id = &f.ids("one", 1).await["temp_ids"][0];
  let root = &f.doc["doc-root"];
  let p = &root["children"][0];
  let target = &root["anchor"];
  let baseline = f.store.scan("documents/").await.unwrap();
  for node in [
    json!({"type":"text","text":"invalid block"}),
    json!({"type":"paragraph","key":p["key"],"children":[]}),
    json!({"type":"paragraph","children":[{"type":"text","key":p["children"][0]["key"],"text":"stolen"}]}),
    json!({"type":"table","anchor":id,"header_position":"first_row","children":[{"type":"table_row","children":[{"type":"table_cell","rowspan":2,"children":[]}]}]}),
    json!({"type":"table","children":[]}),
    json!({"type":"quote","children":[{"type":"paragraph","children":[{"type":"text","text":"bad","key":id},{"type":"text","text":"duplicate","key":id}]}]}),
  ] {
    let req = json!({"request_id":"same","base_revision":"0","operations":[{"op":"insert","target":target,"position":"last_child","node":node}]});
    assert_eq!(
      f.edit(&req).await.0,
      StatusCode::BAD_REQUEST,
      "{node}"
    );
    assert_eq!(
      f.store.scan("documents/").await.unwrap(),
      baseline
    );
  }
  let req = json!({"request_id":"same","base_revision":"0","operations":[{"op":"replace","target":p["key"],
    "node":{"type":"paragraph","children":[p["children"][0],{"type":"text","key":id,"text":"works"}]}}]});
  let mut wrong = f.access.clone();
  wrong.grant_id = "second".into();
  assert_eq!(
    f.call(
      Method::PATCH,
      &f.path("/nodes"),
      Some(&wrong),
      &req
    )
    .await
    .0,
    StatusCode::BAD_REQUEST
  );
  wrong = f.access.clone();
  wrong.target = Some(GrantTarget {
    kind: TargetKind::Book,
    key: f.other.key.clone(),
  });
  assert_eq!(
    f.call(
      Method::PATCH,
      &format!("/documents/{}/nodes", f.other.key),
      Some(&wrong),
      &req
    )
    .await
    .0,
    StatusCode::BAD_REQUEST
  );
  assert_eq!(
    f.store.scan("documents/").await.unwrap(),
    baseline
  );
  assert_eq!(f.edit(&req).await.0, StatusCode::OK);
  let stored = f.stored().await;
  assert_eq!(
    stored["doc-root"]["children"][0]["key"],
    p["key"]
  );
  assert_eq!(
    stored["doc-root"]["children"][0]["children"][0],
    p["children"][0]
  );
}

#[tokio::test]
async fn create_and_patch_honor_parent_tag_and_replay_scope() {
  let f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let req = json!({"request_id":"create","parent_key":f.book.key,"id":"page","title":"page","body":f.doc});
  let mut wrong = f.access.clone();
  wrong.target = Some(GrantTarget {
    kind: TargetKind::Book,
    key: f.other.key.clone(),
  });
  assert_eq!(
    f.call(Method::POST, "/pages", Some(&wrong), &req)
      .await
      .0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    f.call(Method::POST, "/pages", None, &req).await.0,
    StatusCode::UNAUTHORIZED
  );
  let mut reader = f.access.clone();
  reader.write = false;
  assert_eq!(
    f.call(Method::POST, "/pages", Some(&reader), &req)
      .await
      .0,
    StatusCode::FORBIDDEN
  );
  let created = f
    .call(Method::POST, "/pages", Some(&f.access), &req)
    .await;
  assert_eq!(created.0, StatusCode::OK, "{:?}", created.1);
  assert_eq!(
    f.call(Method::POST, "/pages", Some(&f.access), &req)
      .await,
    created
  );
  let mut patch = json!({"request_id":"patch","base_revision":"1","tag_changes":{&f.tag.key:true,&f.outside.key:false}});
  let path = format!(
    "/documents/{}",
    created.1["entry"]["key"].as_str().unwrap()
  );
  assert_eq!(
    f.call(Method::PATCH, &path, Some(&f.access), &patch)
      .await
      .0,
    StatusCode::NOT_FOUND
  );
  patch["tag_changes"]
    .as_object_mut()
    .unwrap()
    .remove(&f.outside.key);
  let patched = f
    .call(Method::PATCH, &path, Some(&f.access), &patch)
    .await;
  assert_eq!(patched.0, StatusCode::OK);
  assert_eq!(patched.1["revision"], "2");
  assert!(
    f.store
      .commit(Batch {
        writes: vec![("auth/account".into(), None)],
        ..Batch::default()
      })
      .await
      .unwrap()
  );
  assert_eq!(
    f.call(Method::PATCH, &path, Some(&f.access), &patch)
      .await
      .0,
    StatusCode::UNAUTHORIZED
  );
  assert_eq!(
    f.call(Method::POST, "/pages", Some(&f.access), &req)
      .await
      .0,
    StatusCode::UNAUTHORIZED
  );
}

#[tokio::test]
async fn link_patch_replays_and_survives_body_and_node_edits() {
  let mut f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  f.access.read = false;
  reindex(&f.store, &f.access.user, MAX_BYTES)
    .await
    .unwrap();
  let links = json!([{"href":format!("sarcdoc:{}", f.tag.key),"label":"Tag"}]);
  let patch = json!({"request_id":"links","base_revision":"0","links":links});
  let (left, right) =
    tokio::join!(f.patch(&patch), f.patch(&patch));
  assert_eq!(left.0, StatusCode::OK, "{:?}", left.1);
  assert_eq!(left, right);
  assert_eq!(left.1["revision"], "1");
  let stored = f.stored().await;
  assert_eq!(stored["schema_version"], 10);
  assert_eq!(stored["metadata"]["links"], links);
  assert_eq!(stored["doc-root"], f.doc["doc-root"]);

  let legacy =
    serde_json::to_value(editor::sample_body("older editor"))
      .unwrap();
  let browser = editor::writer_app(&f.store, MAX_BYTES);
  let path = f.path("/edit");
  let user = Some(&f.access.user);
  let change = json!({"request_id":"legacy","base_revision":"1","body":legacy});
  let saved: SaveReceipt =
    msgpack(editor::post(&browser, &path, user, &change).await)
      .await;
  assert_eq!(saved.revision, "2");
  let stored = f.stored().await;
  assert_eq!(stored["doc-root"], legacy["doc-root"]);
  assert_eq!(stored["metadata"]["links"], links);

  let note = json!({"request_id":"summary","base_revision":"2","short_summary":"Updated"});
  assert_eq!(f.patch(&note).await.0, StatusCode::OK);
  assert_eq!(f.stored().await, stored);
  let prefix = namespace(&f.access.user).index();
  let indexed = f.store.scan(&prefix).await.unwrap();
  reindex(&f.store, &f.access.user, MAX_BYTES)
    .await
    .unwrap();
  assert_eq!(f.store.scan(&prefix).await.unwrap(), indexed);
  let node_edit = json!({"request_id":"edit-node","base_revision":"3","operations":[{
    "op":"replace","target":legacy["doc-root"]["children"][0]["children"][0]["key"],
    "node":{"type":"text","text":"after node edit"}
  }]});
  assert_eq!(f.edit(&node_edit).await.0, StatusCode::OK);
  let stored = f.stored().await;
  assert_eq!(stored["schema_version"], 10);
  assert_eq!(stored["metadata"]["links"], links);
  assert_eq!(
    stored["doc-root"]["children"][0]["children"][0]["text"],
    "after node edit"
  );

  let clear = json!({"request_id":"remove","base_revision":"4","links":[]});
  let saved: SaveReceipt =
    msgpack(editor::post(&browser, &path, user, &clear).await)
      .await;
  assert_eq!(saved.revision, "5");
  let cleared = f.stored().await;
  assert!(
    serde_json::from_value::<Document>(cleared.clone())
      .unwrap()
      .explicit_links()
      .is_empty()
  );
  assert_eq!(cleared["doc-root"], stored["doc-root"]);
  assert_eq!(f.patch(&patch).await, left);
  let before = f.store.scan("").await.unwrap();
  let mut reused = patch.clone();
  reused["links"] = json!([]);
  assert_eq!(f.patch(&reused).await.0, StatusCode::CONFLICT);
  reused["request_id"] = json!("stale-revision");
  assert_eq!(f.patch(&reused).await.0, StatusCode::CONFLICT);
  assert_eq!(f.store.scan("").await.unwrap(), before);
}

#[tokio::test]
async fn full_body_and_envelope_accept_one_source_of_links() {
  let f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let mut explicit = f.doc.clone();
  let links =
    json!([{"href":format!("sarcdoc:{}",f.book.key)}]);
  explicit["schema_version"] = json!(10);
  explicit["metadata"] = json!({"links": links});
  let patch = json!({"request_id":"body-links","base_revision":"0","body":explicit});
  assert_eq!(f.patch(&patch).await.0, StatusCode::OK);
  assert_eq!(f.stored().await["metadata"]["links"], links);

  let mut dual = json!({"request_id":"two-sources","base_revision":"1","body":explicit,"links":[]});
  dual["body"]["metadata"]["links"] = json!([]);
  let before = f.store.scan("").await.unwrap();
  assert_eq!(f.patch(&dual).await.0, StatusCode::BAD_REQUEST);
  let browser = editor::writer_app(&f.store, MAX_BYTES);
  assert_eq!(
    editor::post(
      &browser,
      &f.path("/edit"),
      Some(&f.access.user),
      &dual
    )
    .await
    .status(),
    StatusCode::BAD_REQUEST
  );
  for malformed in [
    Value::Null,
    json!([[format!("sarcdoc:{}", f.tag.key)]]),
    json!([{"href":"http://bad.example/"}]),
  ] {
    let patch = json!({"request_id":"invalid-links","base_revision":"1","links":malformed,"title":"Must not commit"});
    assert_eq!(
      f.patch(&patch).await.0,
      StatusCode::BAD_REQUEST
    );
  }
  assert_eq!(f.store.scan("").await.unwrap(), before);

  let update = json!({"request_id":"replace-links","base_revision":"1","links":[],"body":f.doc});
  assert_eq!(f.patch(&update).await.0, StatusCode::OK);
  assert!(
    serde_json::from_value::<Document>(f.stored().await)
      .unwrap()
      .explicit_links()
      .is_empty()
  );
  let body = json!({"request_id":"editor-links","base_revision":"2","body":explicit});
  let saved: SaveReceipt = msgpack(
    editor::post(
      &browser,
      &f.path("/edit"),
      Some(&f.access.user),
      &body,
    )
    .await,
  )
  .await;
  assert_eq!(saved.revision, "3");
  assert_eq!(f.stored().await["metadata"]["links"], links);
  explicit["metadata"]["links"] = json!([]);
  let clear = json!({"request_id":"clear-body-links","base_revision":"3","body":explicit});
  assert_eq!(f.patch(&clear).await.0, StatusCode::OK);
  assert!(
    serde_json::from_value::<Document>(f.stored().await)
      .unwrap()
      .explicit_links()
      .is_empty()
  );
}

#[tokio::test]
async fn links_must_fit_in_the_final_encoded_body() {
  let mut f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let document: Document =
    serde_json::from_value(f.doc.clone()).unwrap();
  let limit = sousarc_ssdf::encode(&document).unwrap().len();
  f.app = external_write_router(
    f.store.clone(),
    limit,
    MAX_BYTES,
    DocumentHooks::standard(),
  );
  let links =
    json!([{"href":format!("sarcdoc:{}", f.tag.key)}]);
  let request = json!({"request_id":"link-size","base_revision":"0","links":links});
  let before = f.store.scan("").await.unwrap();
  assert_eq!(
    f.patch(&request).await.0,
    StatusCode::PAYLOAD_TOO_LARGE
  );
  assert_eq!(f.store.scan("").await.unwrap(), before);
}

#[tokio::test]
async fn registering_links_creates_a_body_for_a_bodyless_document()
 {
  let f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let tag = &f.tag;
  let links =
    json!([{"href":format!("sarcdoc:{}",f.book.key)}]);
  let patch = json!({"request_id":"register","base_revision":"0","title":"New tag title","links":links});
  let (status, receipt) = f
    .call(
      Method::PATCH,
      &format!("/documents/{}", tag.key),
      Some(&f.access),
      &patch,
    )
    .await;
  assert_eq!(status, StatusCode::OK, "{receipt}");
  assert_eq!(receipt["revision"], "1");
  let browser = editor::writer_app(&f.store, MAX_BYTES);
  let saved: Value = msgpack(
    get(
      &browser,
      &format!("/documents/{}/edit", tag.key),
      Some(&f.access.user),
    )
    .await,
  )
  .await;
  assert_eq!(saved["body"]["schema_version"], 10);
  assert_eq!(saved["body"]["metadata"]["links"], links);
  assert_eq!(
    saved["body"]["doc-root"]["heading"]["title"],
    "New tag title"
  );
}

#[tokio::test]
async fn page_create_and_title_patch_replay_long_receipts() {
  let f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let title = "\0文\"".repeat(13_000);
  assert!(
    serde_json::to_vec(&title).unwrap().len() > 128 * 1024
  );
  let create = json!({"request_id":"long-create","parent_key":f.book.key,"title":title,"body":f.doc});
  let created = f
    .call(Method::POST, "/pages", Some(&f.access), &create)
    .await;
  assert_eq!(created.0, StatusCode::OK);
  assert_eq!(created.1["entry"]["title"], title);
  assert_eq!(created.1["revision"], "1");
  let path = format!(
    "/documents/{}",
    created.1["entry"]["key"].as_str().unwrap()
  );
  let new_title = format!("Revised {title}");
  let patch = json!({"request_id":"long-title-patch","base_revision":"1","title":new_title});
  let patched = f
    .call(Method::PATCH, &path, Some(&f.access), &patch)
    .await;
  assert_eq!(patched.0, StatusCode::OK);
  assert_eq!(patched.1["entry"]["title"], new_title);
  assert_eq!(patched.1["revision"], "2");
  assert_eq!(
    f.call(Method::PATCH, &path, Some(&f.access), &patch)
      .await,
    patched
  );
  assert_eq!(
    f.call(Method::POST, "/pages", Some(&f.access), &create)
      .await,
    created
  );
}

#[tokio::test]
async fn legacy_title_receipts_are_bounded_before_commit_and_on_replay()
 {
  let mut f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let title = format!("Legacy {}", "\0".repeat(24_000));
  let browser = editor::writer_app(&f.store, MAX_BYTES);
  let browser_patch = UpdateDocument::<Document> {
    request_id: "browser-title".into(),
    base_revision: "0".into(),
    title: Some(title.clone()),
    body: None,
    short_summary: None,
    overview_markdown: None,
    links: None,
    tag_changes: BTreeMap::new(),
  };
  let browser_receipt: SaveReceipt = msgpack(
    editor::post(
      &browser,
      &f.path("/edit"),
      Some(&f.access.user),
      &browser_patch,
    )
    .await,
  )
  .await;
  assert_eq!(browser_receipt.entry.title, title);
  assert!(browser_receipt.entry.workshop.is_some());

  f.app = external_write_router(
    f.store.clone(),
    MAX_BYTES,
    32 * 1024,
    DocumentHooks::standard(),
  );
  let path = f.path("");
  let old_patch = json!({"request_id":"retain-legacy-title","base_revision":"1","short_summary":"First summary"});
  let old = f
    .call(Method::PATCH, &path, Some(&f.access), &old_patch)
    .await;
  assert_eq!(old.0, StatusCode::OK);
  assert_eq!(old.1["entry"]["title"], title);
  assert!(
    serde_json::to_vec(&old.1).unwrap().len() > 128 * 1024
  );
  assert_eq!(old.1["revision"], "2");
  assert_eq!(
    f.call(Method::PATCH, &path, Some(&f.access), &old_patch)
      .await,
    old
  );

  f.app = external_write_router(
    f.store.clone(),
    MAX_BYTES,
    1024,
    DocumentHooks::standard(),
  );
  let before = f.store.scan("").await.unwrap();
  let oversized = (
    StatusCode::PAYLOAD_TOO_LARGE,
    json!({"error":"payload_too_large"}),
  );
  assert_eq!(
    f.call(Method::PATCH, &path, Some(&f.access), &old_patch)
      .await,
    oversized
  );
  let mut patch = json!({"request_id":"retryable-title","base_revision":"2","short_summary":"Second summary"});
  assert_eq!(
    f.call(Method::PATCH, &path, Some(&f.access), &patch)
      .await,
    oversized
  );
  assert_eq!(f.store.scan("").await.unwrap(), before);

  let reserved = f.ids("legacy-title-reservation", 1).await;
  let temp = reserved["temp_ids"][0].as_str().unwrap();
  let edit = json!({"request_id":"legacy-title-node-edit","base_revision":"2","operations":[
    {"op":"insert","target":f.doc["doc-root"]["anchor"],"position":"last_child",
      "node":{"type":"paragraph","key":temp,"children":[]}}
  ]});
  let edited = f.edit(&edit).await;
  assert_eq!(edited.0, StatusCode::OK);
  assert_eq!(edited.1["revision"], "3");
  assert!(edited.1["node_keys"][temp].is_string());
  assert!(edited.1.get("entry").is_none());
  assert_eq!(f.edit(&edit).await, edited);

  patch["base_revision"] = json!("3");
  patch["title"] = json!("Shortened title");
  let retried = f
    .call(Method::PATCH, &path, Some(&f.access), &patch)
    .await;
  assert_eq!(retried.0, StatusCode::OK);
  assert_eq!(retried.1["revision"], "4");
}

#[tokio::test]
async fn queued_write_checks_revocation_at_commit() {
  let owner = user("writer");
  let receipt = namespace(&owner)
    .receipt(&format!("{:x}", Sha256::digest(b"guarded")));
  let gated = CommitGate::new(receipt);
  let f = Fixture::new(gated.clone(), owner).await;
  let id =
    f.ids("guard-reservation", 1).await["temp_ids"][0].clone();
  let req = json!({"request_id":"guarded","base_revision":"0","operations":[{"op":"insert","target":f.doc["doc-root"]["anchor"],
    "position":"last_child","node":{"type":"paragraph","key":id,"children":[]}}]});
  let baseline = f.store.scan("documents/").await.unwrap();
  let status =
    tokio::time::timeout(Duration::from_secs(5), async {
      tokio::join!(f.edit(&req), async {
        gated.reached.notified().await;
        assert!(
          gated
            .store
            .commit(Batch {
              writes: vec![("auth/grant".into(), None)],
              ..Batch::default()
            })
            .await
            .unwrap()
        );
        gated.resume.notify_one();
      })
      .0
      .0
    })
    .await
    .unwrap();
  assert_eq!(status, StatusCode::UNAUTHORIZED);
  assert_eq!(
    f.store.scan("documents/").await.unwrap(),
    baseline
  );
  assert!(
    gated
      .store
      .commit(Batch {
        writes: vec![("auth/grant".into(), Some(vec![1]))],
        ..Batch::default()
      })
      .await
      .unwrap()
  );
  assert_eq!(f.edit(&req).await.0, StatusCode::OK);
}

#[tokio::test]
async fn queued_edit_rejects_reservation_expiry_even_with_a_live_grant()
 {
  let owner = user("writer");
  let ns = namespace(&owner);
  let gate = CommitGate::new(
    ns.receipt(&format!("{:x}", Sha256::digest(b"late"))),
  );
  let f = Fixture::new(gate.clone(), owner).await;
  for count in [0, 257] {
    let result = f
      .post(
        "/node-reservations",
        &json!({"request_id":"reserve","count":count}),
      )
      .await;
    assert_eq!(result.0, StatusCode::BAD_REQUEST);
  }
  let temp = f.ids("reserve", 1).await["temp_ids"][0].clone();
  let reservation =
    ns.receipt(&format!("{:x}", Sha256::digest(b"reserve")));
  let mut record: Value = rmp_serde::from_slice(
    &f.store.get(&reservation).await.unwrap().unwrap(),
  )
  .unwrap();
  let expires = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap()
    .as_secs()
    + 2;
  record["reservation"]["ids"]["expires_at"] = json!(expires);
  let mut update = Batch::default();
  put(&mut update, reservation, encode(&record).unwrap());
  assert!(f.store.commit(update).await.unwrap());
  let baseline = f.store.scan("documents/").await.unwrap();
  let req = json!({"request_id":"late","base_revision":"0","operations":[{"op":"insert",
    "target":f.doc["doc-root"]["anchor"], "position":"last_child","node":{"type":"paragraph","key":temp,"children":[]}}]});
  let status =
    tokio::time::timeout(Duration::from_secs(6), async {
      tokio::join!(f.edit(&req), async {
        gate.reached.notified().await;
        let wait = (UNIX_EPOCH + Duration::from_secs(expires))
          .duration_since(SystemTime::now())
          .unwrap_or_default();
        tokio::time::sleep(wait).await;
        gate.resume.notify_one();
      })
      .0
      .0
    })
    .await
    .unwrap();
  assert_eq!(status, StatusCode::BAD_REQUEST);
  assert_eq!(
    f.store.scan("documents/").await.unwrap(),
    baseline
  );
}

#[tokio::test]
async fn invalid_intermediate_subtree_cannot_be_masked_by_a_later_operation()
 {
  let f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let p = &f.doc["doc-root"]["children"][0];
  let base = f.store.scan("documents/").await.unwrap();
  let req = json!({"request_id":"batch","base_revision":"0","operations":[
    {"op":"replace","target":p["key"],"node":{"type":"text","text":"wrong block"}},
    {"op":"replace","target":p["key"],"node":{"type":"paragraph","children":[]}}
  ]});
  assert_eq!(f.edit(&req).await.0, StatusCode::BAD_REQUEST);
  assert_eq!(f.store.scan("documents/").await.unwrap(), base);
}

#[tokio::test]
async fn only_browser_can_introduce_owned_images_and_deleted_refs_survive()
 {
  for inline in [true, false] {
    let f =
      Fixture::new(Arc::new(Memory::default()), user("writer"))
        .await;
    let key = Uuid::now_v7();
    let owner = &f.access.user;
    let mut document = f.doc.clone();
    document["schema_version"] = json!(10);
    let node_key =
      document["doc-root"]["children"][0]["key"].clone();
    let image_type =
      if inline { "inline_image" } else { "image" };
    let image = json!({
      "type":image_type,"key":"AAAAAAAAAAM","image_key":key,
      "viewer_enabled":true,"alt":"月影","element_description":"観察記録"
    });
    document["doc-root"]["children"][0] = if inline {
      json!({
        "type":"table","header":{"metadata":{"key":node_key},"settings":{}},
        "body":{"rows":[{"type":"table_row","key":"AAAAAAAAAAE","cols":[
          {"type":"table_cell","key":"AAAAAAAAAAI","children":[image]}
        ]}]}
      })
    } else {
      image
    };
    let image_path = if inline {
      "/doc-root/children/0/body/rows/0/cols/0/children/0"
    } else {
      "/doc-root/children/0"
    };
    let app = editor::writer_app(&f.store, MAX_BYTES);
    let path = f.path("/edit");
    let request = UpdateDocument {
      links: None,
      tag_changes: Default::default(),
      short_summary: None,
      overview_markdown: None,
      request_id: "insert-image".into(),
      base_revision: "0".into(),
      title: None,
      body: Some(
        serde_json::from_value::<Document>(document.clone())
          .unwrap(),
      ),
    };
    let record =
      |owner: &User| format!("images/{}/item/{key}", owner.key);
    let mut batch = Batch::default();
    put(&mut batch, record(&user("stranger")), vec![1]);
    assert!(f.store.commit(batch).await.unwrap());
    assert_eq!(
      editor::post(&app, &path, Some(owner), &request)
        .await
        .status(),
      StatusCode::NOT_FOUND
    );
    let mut batch = Batch::default();
    put(&mut batch, record(owner), vec![1]);
    assert!(f.store.commit(batch).await.unwrap());
    let external = json!({"request_id":"external-image","base_revision":"0","body":document});
    assert_eq!(
      f.patch(&external).await.0,
      StatusCode::FORBIDDEN
    );
    assert_eq!(
      editor::post(&app, &path, Some(owner), &request)
        .await
        .status(),
      StatusCode::OK
    );
    let mut batch = Batch::default();
    batch.writes.push((record(owner), None));
    assert!(f.store.commit(batch).await.unwrap());
    document.pointer_mut(image_path).unwrap()["alt"] =
      json!("保存される代替テキスト");
    let keep = json!({"request_id":"preserve","base_revision":"1","body":document});
    assert_eq!(f.patch(&keep).await.0, StatusCode::OK);
    assert_eq!(f.stored().await, document);
    let edit = json!({"request_id":"edit-image","base_revision":"2","operations":[
      {"op":"replace","target":"AAAAAAAAAAM","node":{
        "type":image_type,"image_key":key,"viewer_enabled":false,"alt":"変更","element_description":"観察記録"
      }}
    ]});
    assert_eq!(f.edit(&edit).await.0, StatusCode::OK);
    let edited = f.stored().await;
    let image = edited.pointer(image_path).unwrap();
    assert_eq!(image["image_key"], key.to_string());
    assert_eq!(image["key"], "AAAAAAAAAAM");
    assert_eq!(image["alt"], "変更");
    assert_eq!(image["viewer_enabled"], false);
  }
}

#[tokio::test]
async fn table_edits_follow_rows_cols_and_cell_inlines_and_keep_keys()
 {
  let f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let ids = f.ids("table-ids", 6).await;
  let [table, row, cell, strong, text, second_row] =
    ids["temp_ids"].as_array().unwrap().as_slice()
  else {
    panic!("expected six reserved IDs");
  };
  let request = json!({"request_id":"table-edit","base_revision":"0","operations":[
    {"op":"insert","target":f.doc["doc-root"]["anchor"],"position":"last_child","node":{
      "type":"table","header":{"metadata":{"key":table,"id":"moon"},"settings":{}},
      "body":{"rows":[{"type":"table_row","key":row,"cols":[
        {"type":"table_cell","key":cell,"colspan":2,"rowspan":2,"children":[
          {"type":"strong","key":strong,"children":[
            {"type":"text","key":text,"text":"old"}
          ]}
        ]},
        {"type":"dummy","count":1}
      ]}]}
    }},
    {"op":"insert","target":row,"position":"after","node":{
      "type":"table_row","key":second_row,"cols":[{"type":"dummy","count":2}]
    }},
    {"op":"replace","target":text,"node":{"type":"text","text":"月影"}},
    {"op":"insert","target":strong,"position":"after","node":{
      "type":"link","href":format!("sarcdoc:{}#{}",f.book.key,table.as_str().unwrap()),"children":[]
    }},
    {"op":"insert","target":cell,"position":"before","node":{"type":"table_cell","children":[]}},
    {"op":"insert","target":second_row,"position":"first_child","node":{"type":"table_cell","children":[]}},
    {"op":"insert","target":table,"position":"last_child","node":{"type":"table_row","cols":[
      {"type":"table_cell","colspan":3,"children":[]},
      {"type":"dummy","count":2}
    ]}}
  ]});
  let (status, receipt) = f.edit(&request).await;
  assert_eq!(status, StatusCode::OK, "{receipt}");
  assert_eq!(f.edit(&request).await, (status, receipt.clone()));
  let keys = &receipt["node_keys"];
  assert_eq!(keys.as_object().unwrap().len(), 6);
  let key = |temp: &Value| &keys[temp.as_str().unwrap()];
  let stored = f.stored().await;
  assert_eq!(stored["schema_version"], 10);
  let table_node = &stored["doc-root"]["children"][1];
  let rows = &table_node["body"]["rows"];
  assert_eq!(
    table_node["header"]["metadata"]["key"],
    *key(table)
  );
  assert_eq!(rows[0]["key"], *key(row));
  assert_eq!(rows[0]["cols"][1]["key"], *key(cell));
  let inlines = &rows[0]["cols"][1]["children"];
  assert_eq!(inlines[0]["key"], *key(strong));
  assert_eq!(inlines[0]["children"][0]["key"], *key(text));
  assert_eq!(inlines[0]["children"][0]["text"], "月影");
  assert_eq!(
    inlines[1]["href"],
    format!(
      "sarcdoc:{}#{}",
      f.book.key,
      key(table).as_str().unwrap()
    )
  );
  assert_eq!(
    rows[0]["cols"][2],
    json!({"type":"dummy","count":1})
  );
  assert_eq!(
    rows[1]["cols"][1],
    json!({"type":"dummy","count":2})
  );
  assert_eq!(rows.as_array().unwrap().len(), 3);
  assert_eq!(rows[2]["cols"][0]["colspan"], 3);
  assert_eq!(
    rows[2]["cols"][1],
    json!({"type":"dummy","count":2})
  );
  assert!(!stored.to_string().contains("tmp:"));

  let replace = json!({"request_id":"replace-table","base_revision":"1","operations":[{
    "op":"replace","target":key(table),"node":{
      "type":"table","header":{"metadata":{"id":"new_moon"},"settings":{}},
      "body":{"rows":rows}
    }
  }]});
  assert_eq!(f.edit(&replace).await.0, StatusCode::OK);
  let replaced = f.stored().await;
  let table_node = &replaced["doc-root"]["children"][1];
  assert_eq!(
    table_node["header"]["metadata"]["key"],
    *key(table)
  );
  assert_eq!(table_node["body"]["rows"], *rows);
}

#[tokio::test]
async fn malformed_tables_and_unsupported_bodies_are_rejected_atomically()
 {
  let f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let temp = f.ids("table-id", 1).await["temp_ids"][0].clone();
  let table = json!({
    "type":"table","header":{"metadata":{"key":temp},"settings":{}},
    "body":{"rows":[{"type":"table_row","cols":[
      {"type":"table_cell","colspan":2,"children":[]},
      {"type":"dummy","count":1}
    ]}]}
  });
  let baseline = f.store.scan("").await.unwrap();
  let target = &f.doc["doc-root"]["anchor"];
  let mut invalid = Vec::new();
  let mut malformed = table.clone();
  malformed["body"]["rows"][0]["cols"][1]["key"] =
    json!("tmp:dummy");
  invalid.push(malformed);
  let mut malformed = table.clone();
  malformed["body"]["rows"][0]["cols"][1]["count"] = json!(2);
  invalid.push(malformed);
  let mut malformed = table.clone();
  malformed["body"]["rows"][0]["cols"][0]["children"] =
    json!([{"type":"paragraph","children":[]}]);
  invalid.push(malformed);
  let mut malformed = table.clone();
  malformed["body"]["rows"][0]["cols"][0]["children"] = json!([{"type":"image","image_key":"019b2a41-72c4-7000-8000-123456789abc","viewer_enabled":true,"alt":"","element_description":""}]);
  invalid.push(malformed);
  let mut malformed = table.clone();
  malformed["body"]["rows"][0]["cols"][0]["children"] = json!([{"type":"strong","children":[{"type":"inline_image","image_key":"019b2a41-72c4-7000-8000-123456789abc","viewer_enabled":true,"alt":"","element_description":""}]}]);
  invalid.push(malformed);
  let mut malformed = table.clone();
  malformed["header"]["settings"]["header_position"] =
    json!("none");
  invalid.push(malformed);
  let mut malformed = table.clone();
  malformed["body"]["rows"][0]["key"] = temp.clone();
  invalid.push(malformed);
  for node in invalid {
    let request = json!({"request_id":"table-edit","base_revision":"0","operations":[
      {"op":"insert","target":target,"position":"last_child","node":node}
    ]});
    assert_eq!(
      f.edit(&request).await.0,
      StatusCode::BAD_REQUEST,
      "{node}"
    );
    assert_eq!(f.store.scan("").await.unwrap(), baseline);
  }
  for version in 1..=8 {
    let mut body = f.doc.clone();
    body["schema_version"] = json!(version);
    let patch = json!({"request_id":"old-body","base_revision":"0","body":body});
    assert_eq!(
      f.patch(&patch).await.0,
      StatusCode::BAD_REQUEST
    );
    let create = json!({"request_id":"old-create","parent_key":f.book.key,"title":"Old","body":body});
    assert_eq!(
      f.call(Method::POST, "/pages", Some(&f.access), &create)
        .await
        .0,
      StatusCode::BAD_REQUEST
    );
  }
  let valid = json!({"request_id":"table-edit","base_revision":"0","operations":[
    {"op":"insert","target":target,"position":"last_child","node":table}
  ]});
  assert_eq!(f.edit(&valid).await.0, StatusCode::OK);
  let before = f.store.scan("").await.unwrap();
  let stored = f.stored().await;
  let row =
    &stored["doc-root"]["children"][1]["body"]["rows"][0];
  let cell = &row["cols"][0];
  for (target, node) in [
    (
      &row["key"],
      json!({"type":"table_cell","children":[{"type":"inline_image","image_key":"019b2a41-72c4-7000-8000-123456789abc","viewer_enabled":true,"alt":"","element_description":""}]}),
    ),
    (
      &cell["key"],
      json!({"type":"inline_image","image_key":"019b2a41-72c4-7000-8000-123456789abc","viewer_enabled":true,"alt":"","element_description":""}),
    ),
    (
      &stored["doc-root"]["children"][0]["key"],
      json!({"type":"inline_image","image_key":"019b2a41-72c4-7000-8000-123456789abc","viewer_enabled":true,"alt":"","element_description":""}),
    ),
    (
      &stored["doc-root"]["anchor"],
      json!({"type":"image","image_key":"019b2a41-72c4-7000-8000-123456789abc","viewer_enabled":true,"alt":"","element_description":""}),
    ),
  ] {
    let request = json!({"request_id":"new-table-image","base_revision":"1","operations":[
      {"op":"insert","target":target,"position":"last_child","node":node}
    ]});
    assert_eq!(f.edit(&request).await.0, StatusCode::FORBIDDEN);
    assert_eq!(f.store.scan("").await.unwrap(), before);
  }
}

#[tokio::test]
async fn replacing_function_cells_retains_identity_and_rejects_malformed_batches()
 {
  let f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let target = &f.doc["doc-root"]["anchor"];
  let table = json!({
    "type":"table","header":{"metadata":{},"settings":{}},
    "body":{"rows":[{"type":"table_row","cols":[{"type":"table_cell","children":[]}]}]}
  });
  let insert = json!({"request_id":"add-table","base_revision":"0","operations":[
    {"op":"insert","target":target,"position":"last_child","node":table}
  ]});
  assert_eq!(f.edit(&insert).await.0, StatusCode::OK);
  let path = "/doc-root/children/1/body/rows/0/cols/0";
  let key =
    f.stored().await.pointer(path).unwrap()["key"].clone();
  let formula = json!({"type":"function_cell","formula":{"language_version":1,"source":" 1 + 2 "}});
  let replace = |node: Value, rev: &str| {
    json!({"request_id":format!("cell-{rev}"),"base_revision":rev,"operations":[
      {"op":"replace","target":key,"node":node}
    ]})
  };
  let operation = replace(formula.clone(), "1");
  assert_eq!(f.edit(&operation).await.0, StatusCode::OK);
  let doc = f.stored().await;
  assert_eq!(doc["schema_version"], 10);
  let mut expected = formula.clone();
  expected["key"] = key.clone();
  assert_eq!(doc.pointer(path), Some(&expected));
  let before = f.store.scan("").await.unwrap();
  let mut invalid = formula.clone();
  invalid["formula"]["source"] = json!("unknown()");
  let mut cached = formula.clone();
  cached["result"] = json!(3);
  for bad in [invalid, cached] {
    assert_eq!(
      f.edit(&replace(bad, "2")).await.0,
      StatusCode::BAD_REQUEST
    );
  }
  let append = json!({"request_id":"add-child","base_revision":"2","operations":[
    {"op":"insert","target":key,"position":"last_child","node":{"type":"text","text":"x"}}
  ]});
  assert_eq!(f.edit(&append).await.0, StatusCode::BAD_REQUEST);
  assert_eq!(f.store.scan("").await.unwrap(), before);
  let clear =
    replace(json!({"type":"table_cell","children":[]}), "2");
  assert_eq!(f.edit(&clear).await.0, StatusCode::OK);
  assert_eq!(
    f.stored().await.pointer(path).unwrap(),
    &json!({"type":"table_cell","key":key,"children":[]})
  );
}

#[tokio::test]
async fn node_edits_promote_on_first_reference_and_keep_v11_after_removal()
 {
  let f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let old = json!({"request_id":"old","base_revision":"0","body":f.doc});
  let receipt = f.patch(&old).await;
  assert_eq!(receipt.0, StatusCode::OK);
  let anchor = &f.doc["doc-root"]["anchor"];
  let reference =
    json!({"kind":"snippet","document":f.other.key});
  let insert = json!({"request_id":"insert","base_revision":"1","operations":[{
    "op":"insert","target":anchor,"position":"last_child",
    "node":{"type":"quote","children":[{"type":"block_reference","ref":reference}]}
  }]});
  let edited = f.edit(&insert).await;
  assert_eq!(edited.0, StatusCode::OK, "{edited:?}");
  let stored = f.stored().await;
  let node = &stored["doc-root"]["children"][1]["children"][0];
  assert_eq!(stored["schema_version"], 11);
  assert_eq!(node["ref"], reference);
  assert_eq!(f.patch(&old).await, receipt);
  assert_eq!(f.edit(&insert).await, edited);
  let downgrade = json!({"request_id":"downgrade","base_revision":"2","body":f.doc});
  assert_eq!(
    f.patch(&downgrade).await.0,
    StatusCode::BAD_REQUEST
  );
  assert_eq!(f.stored().await, stored);

  let replace = json!({"request_id":"replace","base_revision":"2","operations":[{
    "op":"replace","target":node["key"],"node":{"type":"paragraph","children":[]}
  }]});
  assert_eq!(f.edit(&replace).await.0, StatusCode::OK);
  let replaced = f.stored().await;
  assert_eq!(replaced["schema_version"], 11);
  assert_eq!(
    replaced["doc-root"]["children"][1]["children"][0]["key"],
    node["key"]
  );
}

#[tokio::test]
async fn external_link_patch_keeps_exports_and_invalid_subtree_is_atomic()
 {
  let f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let mut body =
    editor::reference_body(&f.other.key, Uuid::now_v7());
  let save = json!({"request_id":"save","base_revision":"0","body":body});
  assert_eq!(f.patch(&save).await.0, StatusCode::OK);
  let clear = json!({"request_id":"clear","base_revision":"1","links":[]});
  assert_eq!(f.patch(&clear).await.0, StatusCode::OK);
  body["metadata"]["links"] = json!([]);
  assert_eq!(f.stored().await, body);
  let mut root = body["doc-root"].clone();
  root["children"] = json!([]);
  let replace = json!({"request_id":"bad","base_revision":"2","operations":[{
    "op":"replace","target":root["anchor"],"node":root
  }]});
  assert_eq!(f.edit(&replace).await.0, StatusCode::BAD_REQUEST);
  assert_eq!(f.stored().await, body);
  let links = json!([{"href":format!("sarcdoc:{}",f.tag.key)}]);
  let mut omitted = body.clone();
  omitted.as_object_mut().unwrap().remove("metadata");
  let patch = json!({"request_id":"both","base_revision":"2","links":links,"body":omitted});
  assert_eq!(f.patch(&patch).await.0, StatusCode::OK);
  body["metadata"]["links"] = links;
  assert_eq!(f.stored().await, body);
}

#[tokio::test]
async fn named_outputs_receive_keys_and_rename_without_rewriting_consumers()
 {
  let f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let ids = f.ids("reserve-result", 2).await;
  let ids = &ids["temp_ids"];
  let paragraph = &f.doc["doc-root"]["children"][0]["key"];
  let insert = json!({"request_id":"insert-expression","base_revision":"0","operations":[{
    "op":"insert","target":paragraph,"position":"last_child","node":{
      "type":"inline_function","key":ids[0],"name":"統計","outputs":[{
        "key":ids[1],"name":"合計","kind":"number","formula":{"language_version":1,"source":"24 + 18 + 30"}
      }]
    }
  }]});
  let (status, receipt) = f.edit(&insert).await;
  assert_eq!(status, StatusCode::OK, "{receipt}");
  assert_eq!(f.edit(&insert).await.1, receipt);
  let key = |i: usize| {
    receipt["node_keys"][ids[i].as_str().unwrap()]
      .as_str()
      .unwrap()
  };
  assert_ne!(key(0), key(1));
  let stored = f.stored().await;
  assert_eq!(stored["schema_version"], 14);
  let mut owner = stored["doc-root"]["children"][0]["children"]
    .as_array()
    .unwrap()
    .last()
    .unwrap()
    .clone();
  assert_eq!(owner["key"], key(0));
  assert_eq!(owner["outputs"][0]["key"], key(1));
  let source = format!(
    r#"result("{}", "{}", "number") + 1"#,
    key(0),
    key(1)
  );
  owner["outputs"][0]["name"] = json!("総和");
  let update = json!({"request_id":"rename-reuse","base_revision":"1","operations":[
    {"op":"replace","target":key(0),"node":owner},
    {"op":"insert","target":paragraph,"position":"after","node":{
      "type":"block_function","outputs":[{"kind":"number","formula":{"language_version":3,"source":source}}]
    }}
  ]});
  let (status, receipt) = f.edit(&update).await;
  assert_eq!(status, StatusCode::OK, "{receipt}");
  let current = f.stored().await;
  let nodes = &current["doc-root"]["children"];
  assert_eq!(
    nodes[0]["children"].as_array().unwrap().last().unwrap(),
    &owner
  );
  let inserted = &nodes[1]["outputs"][0];
  assert_eq!(inserted["formula"]["source"], source);
  let document: sousarc_ssdf::Document =
    serde_json::from_value(current.clone()).unwrap();
  let values =
    serde_json::to_value(document.evaluate_functions())
      .unwrap();
  assert_eq!(
    values[inserted["key"].as_str().unwrap()]["text"],
    "73"
  );

  let mut duplicate = nodes[1].clone();
  duplicate["outputs"][0]["key"] = json!(key(1));
  let invalid = json!({"request_id":"steal-output","base_revision":"2","operations":[
    {"op":"replace","target":nodes[1]["key"],"node":duplicate}
  ]});
  assert_eq!(f.edit(&invalid).await.0, StatusCode::BAD_REQUEST);
  assert_eq!(f.stored().await, current);
}

#[tokio::test]
async fn completed_tree_promotes_nested_formulas_and_preserves_v12_on_removal()
 {
  let f =
    Fixture::new(Arc::new(Memory::default()), user("writer"))
      .await;
  let target = &f.doc["doc-root"]["children"][0]["key"];
  let formula = |language| {
    json!({
      "type":"function_cell","formula":{"language_version":language,"source":" 1 + 2 "}
    })
  };
  let nested = json!({"type":"quote","children":[
    {"type":"block_reference","ref":{"kind":"index"}},
    {"type":"table","header":{"metadata":{},"settings":{}},
     "body":{"rows":[{"type":"table_row","cols":[formula(1),formula(2)]}]}}
  ]});
  let replace = |node: &Value| json!({"op":"replace","target":target,"node":node});
  let paragraph = json!({"type":"paragraph","children":[]});
  let batch = json!({"request_id":"batch","base_revision":"0",
    "operations":[replace(&nested),replace(&paragraph)]});
  assert_eq!(f.edit(&batch).await.0, StatusCode::OK);
  assert_eq!(f.stored().await["schema_version"], 10);

  let insert = json!({"request_id":"table","base_revision":"1","operations":[replace(&nested)]});
  let saved = f.edit(&insert).await;
  assert_eq!(saved.0, StatusCode::OK);
  let stored = f.stored().await;
  assert_eq!(stored["schema_version"], 12);
  let cols = &stored["doc-root"]["children"][0]["children"][1]
    ["body"]["rows"][0]["cols"];
  assert_eq!(cols[0]["formula"], formula(1)["formula"]);
  assert_eq!(cols[1]["formula"], formula(2)["formula"]);
  assert_eq!(f.edit(&insert).await, saved);

  let invalid = json!({"request_id":"bad","base_revision":"2","operations":[
    {"op":"replace","target":cols[1]["key"],"node":formula(5)}
  ]});
  assert_eq!(f.edit(&invalid).await.0, StatusCode::BAD_REQUEST);
  assert_eq!(f.stored().await, stored);
  let clear = json!({"request_id":"clear","base_revision":"2","operations":[replace(&paragraph)]});
  assert_eq!(f.edit(&clear).await.0, StatusCode::OK);
  let cleared = f.stored().await;
  assert_eq!(cleared["schema_version"], 12);
  for version in [9, 10, 11, 16] {
    let mut body = cleared.clone();
    body["schema_version"] = json!(version);
    let patch = json!({"request_id":"older","base_revision":"3","body":body});
    assert_eq!(
      f.patch(&patch).await.0,
      StatusCode::BAD_REQUEST
    );
  }
  assert_eq!(f.stored().await, cleared);
}

#[tokio::test]
async fn partial_reference_edits_promote_only_the_completed_tree()
 {
  let row = json!({"kind":"row","table":"AAAAAAAAAAE","keys":["AAAAAAAAAAI"]});
  let rect = json!({"kind":"rect","table":"AAAAAAAAAAE","height":1,"width":1,
    "owners":[{"key":"AAAAAAAAAAM","row":0,"col":0,"rowspan":1,"colspan":1}]});
  for node in [
    json!({"type":"block_reference","ref":{"kind":"retrieve","document":MONEY,"target":row}}),
    json!({"type":"block_reference","ref":{"kind":"snippet","document":MONEY,"target":row}}),
    json!({"type":"block_reference","ref":{"kind":"retrieve","document":MONEY,"target":rect}}),
    json!({"type":"paragraph","children":[{"type":"inline_reference","ref":{
      "kind":"retrieve","document":MONEY,"basis":"a".repeat(64),"target":{
        "kind":"range","parent":"AAAAAAAAAAE","start":{"key":"AAAAAAAAAAI","offset":0},
        "end":{"key":"AAAAAAAAAAI","offset":1}
      }
    }}]}),
    json!({"type":"table","header":{"metadata":{},"settings":{}},
    "body":{"rows":[{"type":"table_row","cols":[
      {"type":"table_cell","children":[{"type":"inline_reference","ref":{
        "kind":"import","document":MONEY,"export_id":BOOK
      }}]}
    ]}]}}),
  ] {
    let f =
      Fixture::new(Arc::new(Memory::default()), user("writer"))
        .await;
    let target = &f.doc["doc-root"]["children"][0]["key"];
    let replace = |node: &Value| json!({"op":"replace","target":target,"node":node});
    let empty = json!({"type":"paragraph","children":[]});
    let batch = json!({"request_id":"batch","base_revision":"0","operations":[replace(&node),replace(&empty)]});
    assert_eq!(f.edit(&batch).await.0, StatusCode::OK);
    assert_eq!(f.stored().await["schema_version"], 10);
    let save = json!({"request_id":"new","base_revision":"1","operations":[replace(&node)]});
    let result = f.edit(&save).await;
    assert_eq!(result.0, StatusCode::OK, "{node}");
    assert_eq!(f.edit(&save).await, result);
    assert_eq!(f.stored().await["schema_version"], 13);
    let clear = json!({"request_id":"clear","base_revision":"2","operations":[replace(&empty)]});
    assert_eq!(f.edit(&clear).await.0, StatusCode::OK);
    let mut body = f.stored().await;
    assert_eq!(body["schema_version"], 13);
    body["schema_version"] = json!(12);
    let downgrade = json!({"request_id":"downgrade","base_revision":"3","body":body});
    assert_eq!(
      f.patch(&downgrade).await.0,
      StatusCode::BAD_REQUEST
    );
  }
}

#[tokio::test]
async fn partial_edits_promote_direct_formula_inputs_to_v15() {
  let formula = json!({"language_version":4,"source":"selected().number() + 1",
    "input":{"kind":"import","document":MONEY,"export_id":BOOK}});
  for node in [
    json!({"type":"block_function","outputs":[{"kind":"number","formula":formula}]}),
    json!({"type":"table","header":{"metadata":{},"settings":{}},"body":{"rows":[
      {"type":"table_row","cols":[{"type":"function_cell","formula":formula}]}
    ]}}),
  ] {
    let f =
      Fixture::new(Arc::new(Memory::default()), user("writer"))
        .await;
    let target = &f.doc["doc-root"]["children"][0]["key"];
    let edit = json!({"request_id":"input","base_revision":"0","operations":[
      {"op":"replace","target":target,"node":node}
    ]});
    let result = f.edit(&edit).await;
    assert_eq!(result.0, StatusCode::OK, "{result:?}");
    let stored = f.stored().await;
    assert_eq!(stored["schema_version"], 15);
    let saved = &stored["doc-root"]["children"][0];
    let output = if saved["type"] == "table" {
      &saved["body"]["rows"][0]["cols"][0]
    } else {
      &saved["outputs"][0]
    };
    assert_eq!(output["formula"], formula);
  }
}
