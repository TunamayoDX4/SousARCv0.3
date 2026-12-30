use super::*;
use crate::{
  catalog::{advance, owner_key},
  external_read_router, seed_sprites,
};
use axum::{
  body::{Body, to_bytes},
  http::Request,
};
use serde_json::{Value, json};
use sousarc_model::{
  User,
  external::{ExternalAccess, GrantTarget, TargetKind},
};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use tower::ServiceExt;
use uuid::Uuid;

const BOOK: &str = "01a1cdde-1b0b-7a36-8d65-29143df2e2f1";
const CHILD: &str = "01a1cdde-1b0b-7b0c-a925-b85f03a58d77";
const LIMIT: usize = 4 * 1024 * 1024;

fn grant() -> ExternalAccess {
  ExternalAccess {
    batch_export: false,
    images: false,
    user: User {
      key: Uuid::now_v7().to_string(),
      id: "pat-owner".into(),
      display_name: "Writer".into(),
    },
    grant_id: Uuid::now_v7().to_string(),
    session_name: Some("read-token".into()),
    target: Some(GrantTarget {
      kind: TargetKind::Book,
      key: BOOK.into(),
    }),
    read: true,
    write: false,
    expires_at: u64::MAX,
    public_origin: "https://reader.example".into(),
    public_path: String::new(),
    checks: vec![
      ("account/guard".into(), None),
      ("pat/guard".into(), None),
    ],
  }
}

async fn call(
  app: &Router,
  grant: &ExternalAccess,
  method: &str,
  path: &str,
  body: Option<Value>,
) -> (StatusCode, Value) {
  let mut req =
    Request::builder()
      .method(method)
      .uri(path)
      .header("content-type", "application/json")
      .body(body.map_or_else(Body::empty, |v| {
        Body::from(v.to_string())
      }))
      .unwrap();
  req.extensions_mut().insert(grant.clone());
  let res = app.clone().oneshot(req).await.unwrap();
  let code = res.status();
  let bytes = to_bytes(res.into_body(), LIMIT).await.unwrap();
  (
    code,
    if bytes.is_empty() {
      Value::Null
    } else {
      serde_json::from_slice(&bytes).unwrap()
    },
  )
}

async fn ok(
  app: &Router,
  grant: &ExternalAccess,
  method: &str,
  path: &str,
  body: Option<Value>,
) -> Value {
  let (code, value) =
    call(app, grant, method, path, body).await;
  let expected = if method == "POST" && path == "/sessions" {
    StatusCode::CREATED
  } else {
    StatusCode::OK
  };
  assert_eq!(code, expected);
  value
}

fn fjall() -> (tempfile::TempDir, SharedStore) {
  let temp = tempfile::tempdir().unwrap();
  let store =
    sousarc_fjall::open(&temp.path().join("db")).unwrap();
  (temp, store)
}

async fn start(app: &Router, grant: &ExternalAccess) -> String {
  let session =
    ok(app, grant, "POST", "/sessions", Some(json!({}))).await;
  assert_eq!(session["current"], Value::Null);
  assert_eq!(session["revision"], 0);
  session["session_code"].as_str().unwrap().to_owned()
}

fn authority(access: &ExternalAccess) -> AuthorityAccess {
  AuthorityAccess {
    owner: owner_key(&access.user).unwrap(),
    grant: access.clone(),
  }
}

// Move the persisted deadline without waiting for the system clock.
async fn set_expiry(
  store: &SharedStore,
  access: &ExternalAccess,
  code: &str,
  expires: u64,
) -> String {
  let key = record_key(&authority(access), code).unwrap();
  let old = store.get(&key).await.unwrap().unwrap();
  let mut session: Session = decode(&old).unwrap();
  let old_index = expiry_key(session.expires_at, &key);
  session.expires_at = expires;
  assert!(
    store
      .commit(Batch {
        checks: vec![(key.clone(), Some(old))],
        writes: vec![
          (old_index, None),
          (expiry_key(expires, &key), Some(vec![])),
          (key.clone(), Some(encode(&session).unwrap()))
        ],
      })
      .await
      .unwrap()
  );
  key
}

#[test]
fn validates_both_config_limits() {
  for input in [
    json!({"session_idle_seconds":0}),
    json!({"session_max_idle_seconds":0}),
    json!({"session_idle_seconds":2,"session_max_idle_seconds":1}),
  ] {
    assert!(
      serde_json::from_value::<BrowseSessionLimits>(input)
        .is_err()
    );
  }
  let defaults: BrowseSessionLimits =
    serde_json::from_value(json!({})).unwrap();
  assert_eq!(
    (defaults.idle.get(), defaults.max.get()),
    (86400, 604800)
  );
}

#[tokio::test]
async fn logged_browse_only_extends_after_the_checked_write() {
  use sousarc_logging::{
    Category, Operation as Logged, Outcome, Stage,
  };
  let (_dir, store) = fjall();
  let access = grant();
  seed_sprites(&store, &access.user, LIMIT).await.unwrap();
  let app = external_read_router(store, LIMIT, None);
  let (ctx, sink) = crate::observe::tests::capture();
  ctx
    .scope(async {
      let path =
        format!("/sessions/{}", start(&app, &access).await);
      let touch = format!("{path}/touch");
      assert_eq!(
        call(
          &app,
          &access,
          "PATCH",
          &touch,
          Some(json!({"base_revision":1}))
        )
        .await
        .0,
        StatusCode::CONFLICT
      );
      assert_eq!(
        call(
          &app,
          &access,
          "PATCH",
          &touch,
          Some(json!({"base_revision":0}))
        )
        .await
        .0,
        StatusCode::NO_CONTENT
      );
      let mut denied = access.clone();
      denied.read = false;
      assert_eq!(
        call(&app, &denied, "GET", "/sessions", None).await.0,
        StatusCode::FORBIDDEN
      );
    })
    .await;
  let rows = sink.rows(Logged::BrowseExtend);
  assert_eq!(rows.len(), 2);
  assert_eq!(rows[0].outcome, Some(Outcome::Denied));
  assert_eq!(rows[1].stage, Some(Stage::Commit));
  assert_eq!(rows[1].category, Category::Application);
  assert!(sink.rows(Logged::AccessCheck).iter().any(|row| {
    row.category == Category::UserSecurityOps
      && row.outcome == Some(Outcome::Denied)
  }));
}

#[tokio::test]
async fn sessions_and_reader_destinations_are_bound_to_the_mount()
 {
  let (_dir, store) = fjall();
  let mut root = grant();
  root.grant_id = "pat-grant".into();
  seed_sprites(&store, &root.user, LIMIT).await.unwrap();
  let app = external_read_router(store, LIMIT, None);
  let root_code = start(&app, &root).await;
  let access = authority(&root);
  assert_eq!(
    scope(&access).unwrap().1,
    format!(
      "browse/pat/{}/84074569e2655aaadd483c1a4560e7d47ba291d3f3895765d61016f777b0630b/",
      access.owner
    )
  );
  let mut mounted = root.clone();
  mounted.public_path = "/apps/arc".into();
  assert_eq!(
    ok(&app, &mounted, "GET", "/sessions", None).await["sessions"],
    json!([])
  );
  assert_eq!(
    call(
      &app,
      &mounted,
      "GET",
      &format!("/sessions/{root_code}"),
      None
    )
    .await
    .0,
    StatusCode::NOT_FOUND
  );
  let path =
    format!("/sessions/{}", start(&app, &mounted).await);
  let cursor = format!("{path}/cursor");
  let open = |base: &str| {
    let url = format!(
      "{base}/?read=pat-owner/sousarc/sprites-ideas/sprites-life"
    );
    Some(json!({"action":"open", "base_revision":0, "url":url}))
  };
  assert_eq!(
    call(
      &app,
      &mounted,
      "PATCH",
      &cursor,
      open(&root.public_base())
    )
    .await
    .0,
    StatusCode::BAD_REQUEST
  );
  let opened = ok(
    &app,
    &mounted,
    "PATCH",
    &cursor,
    open(&mounted.public_base()),
  )
  .await;
  assert_eq!(opened["current"]["key"], CHILD);
  mounted.public_path = "/apps/other".into();
  assert_eq!(
    call(&app, &mounted, "GET", &path, None).await.0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    ok(&app, &root, "GET", "/sessions", None).await["sessions"]
      [0]["session_code"],
    root_code
  );
}

#[tokio::test]
async fn navigation_uses_current_catalog_and_heading_anchors() {
  let (_dir, store) = fjall();
  let access = grant();
  seed_sprites(&store, &access.user, LIMIT).await.unwrap();
  let app = external_read_router(store.clone(), LIMIT, None);
  let path =
    format!("/sessions/{}", start(&app, &access).await);
  let cursor = format!("{path}/cursor");
  let book = Uuid::parse_str(BOOK).unwrap();
  let ns = Namespace::Owner(owner_key(&access.user).unwrap());
  let bytes = store.get(&ns.body(book)).await.unwrap().unwrap();
  let doc = sousarc_ssdf::unpack(&bytes, LIMIT).unwrap();
  let root =
    &sousarc_ssdf::external::nodes(&doc, None).unwrap()[0];
  let anchor = root["node_handle"].as_str().unwrap();
  let heading =
    sousarc_ssdf::external::heading_id(book, anchor).unwrap();
  let url = format!("sarcdoc:{BOOK}#{anchor}");
  let patch = |rev: u64, action: &str| {
    Some(json!({"action":action,"base_revision":rev}))
  };
  assert_eq!(
    call(&app, &access, "PATCH", &cursor, patch(0, "parent"))
      .await
      .0,
    StatusCode::CONFLICT
  );
  let opened = ok(
    &app,
    &access,
    "PATCH",
    &cursor,
    Some(json!({"action":"open","base_revision":0,"url":url})),
  )
  .await;
  assert_eq!(
    opened["current"]["heading_id"],
    heading.to_string()
  );
  assert_eq!(opened["current"]["node_handle"], anchor);
  assert_eq!(opened["current"]["kind"], "book");
  assert!(
    opened["current"]["snippet"]["text"]
      .as_str()
      .is_some_and(|s| !s.is_empty())
  );
  assert!(opened["current"].get("handle").is_none());

  let first = ok(
    &app,
    &access,
    "PATCH",
    &cursor,
    patch(1, "first_child"),
  )
  .await;
  assert_eq!(first["current"]["key"], CHILD);
  assert!(first["current"].get("heading_id").is_none());
  let back =
    ok(&app, &access, "PATCH", &cursor, patch(2, "back")).await;
  assert_eq!(back["current"], opened["current"]);
  assert_eq!(back["can_forward"], true);
  let forward =
    ok(&app, &access, "PATCH", &cursor, patch(3, "forward"))
      .await;
  assert_eq!(forward["current"], first["current"]);
  let parent =
    ok(&app, &access, "PATCH", &cursor, patch(4, "parent"))
      .await;
  assert_eq!(parent["current"]["key"], BOOK);
  assert!(parent["current"].get("heading_id").is_none());
  assert_eq!(parent["can_forward"], false);
  assert_eq!(call(&app,&access,"PATCH",&cursor,Some(json!({"action":"open","base_revision":5,"key":BOOK,"heading_id":Uuid::new_v4()}))).await.0,StatusCode::NOT_FOUND);
  let reader = "https://reader.example/?read=pat-owner/sousarc/sprites-ideas/sprites-life";
  let page = ok(
    &app,
    &access,
    "PATCH",
    &cursor,
    Some(
      json!({"action":"open","base_revision":5,"url":reader}),
    ),
  )
  .await;
  assert_eq!(page["current"]["key"], CHILD);

  // Deletion makes the old cursor and every copy in history unavailable.
  let mut batch = Batch::default();
  batch.writes.push((
    ns.deletion(Uuid::parse_str(CHILD).unwrap()),
    Some(vec![1]),
  ));
  advance(&mut batch, ns);
  store.commit(batch).await.unwrap();
  let status = ok(&app, &access, "GET", &path, None).await;
  assert_eq!(status["current"], Value::Null);
  let list = ok(&app, &access, "GET", "/sessions", None).await;
  assert_eq!(list["sessions"][0]["current"], Value::Null);
  assert_eq!(
    call(
      &app,
      &access,
      "GET",
      &format!("{path}/position"),
      None
    )
    .await
    .0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    call(
      &app,
      &access,
      "PATCH",
      &format!("{path}/touch"),
      Some(json!({"base_revision":6}))
    )
    .await
    .0,
    StatusCode::NOT_FOUND
  );
  let recovered = ok(
    &app,
    &access,
    "PATCH",
    &cursor,
    Some(json!({"action":"open","key":BOOK,"base_revision":6})),
  )
  .await;
  assert_eq!(recovered["current"]["key"], BOOK);
  let back =
    ok(&app, &access, "PATCH", &cursor, patch(7, "back")).await;
  assert_eq!(back["current"]["key"], BOOK);
}

async fn expiry_and_concurrency(store: SharedStore) {
  let app = external_read_router(store.clone(), LIMIT, None);
  let access = grant();
  seed_sprites(&store, &access.user, LIMIT).await.unwrap();
  let code = start(&app, &access).await;
  let path = format!("/sessions/{code}");
  let touch = format!("{path}/touch");
  let cursor = format!("{path}/cursor");
  let short = now() + 30;
  let primary = set_expiry(&store, &access, &code, short).await;
  let list = ok(&app, &access, "GET", "/sessions", None).await;
  assert_eq!(list["sessions"][0]["expires_at"], short);
  assert_eq!(
    ok(&app, &access, "GET", &format!("{path}/position"), None)
      .await["expires_at"],
    short
  );
  assert_eq!(
    call(
      &app,
      &access,
      "PATCH",
      &touch,
      Some(json!({"base_revision":1}))
    )
    .await
    .0,
    StatusCode::CONFLICT
  );
  assert_eq!(
    call(
      &app,
      &access,
      "PATCH",
      &touch,
      Some(json!({"base_revision":0}))
    )
    .await
    .0,
    StatusCode::NO_CONTENT
  );
  let renewed =
    ok(&app, &access, "GET", &format!("{path}/position"), None)
      .await;
  assert!(renewed["expires_at"].as_u64().unwrap() > short);
  assert_eq!(renewed["revision"], 0);
  assert!(
    store
      .get(&expiry_key(short, &primary))
      .await
      .unwrap()
      .is_none()
  );

  let open =
    Some(json!({"action":"open","key":BOOK,"base_revision":0}));
  let (a, b) = tokio::join!(
    call(&app, &access, "PATCH", &cursor, open.clone()),
    call(&app, &access, "PATCH", &cursor, open)
  );
  assert!([a.0, b.0].contains(&StatusCode::OK));
  assert!([a.0, b.0].contains(&StatusCode::CONFLICT));
  assert_eq!(
    call(
      &app,
      &access,
      "PATCH",
      &touch,
      Some(json!({"base_revision":0}))
    )
    .await
    .0,
    StatusCode::CONFLICT
  );

  let mut other = access.clone();
  other.grant_id = "other-pat-same-name".into();
  assert_eq!(
    call(&app, &other, "GET", &path, None).await.0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    ok(&app, &other, "GET", "/sessions", None).await["sessions"],
    json!([])
  );
  other = access.clone();
  other.user.key = Uuid::now_v7().to_string();
  assert_eq!(
    call(&app, &other, "DELETE", &path, None).await.0,
    StatusCode::NOT_FOUND
  );
  other = access.clone();
  other.session_name = None;
  assert_eq!(
    call(&app, &other, "GET", &path, None).await.0,
    StatusCode::FORBIDDEN
  );

  // A revoked credential cannot apply a cursor update while the session lives.
  let mut revoked = access.clone();
  revoked.checks[1].1 = Some(vec![9]);
  assert_eq!(
    call(
      &app,
      &revoked,
      "PATCH",
      &touch,
      Some(json!({"base_revision":1}))
    )
    .await
    .0,
    StatusCode::UNAUTHORIZED
  );

  let expired = now() - 1;
  set_expiry(&store, &access, &code, expired).await;
  assert_eq!(
    call(&app, &access, "GET", &path, None).await.0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    call(
      &app,
      &access,
      "PATCH",
      &touch,
      Some(json!({"base_revision":1}))
    )
    .await
    .0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    ok(&app, &access, "GET", "/sessions", None).await["sessions"],
    json!([])
  );
  let cleanup = start_browse_session_cleanup(store.clone())
    .await
    .unwrap();
  cleanup.abort();
  assert!(store.get(&primary).await.unwrap().is_none());
  assert!(
    store
      .get(&expiry_key(expired, &primary))
      .await
      .unwrap()
      .is_none()
  );
}

#[tokio::test]
async fn fjall_expiry_and_concurrency() {
  let (_dir, store) = fjall();
  expiry_and_concurrency(store).await;
}

#[tokio::test]
#[ignore = "requires a dedicated SOUSARC_TEST_POSTGRES_URL schema"]
async fn postgres_expiry_and_concurrency() {
  let url = std::env::var("SOUSARC_TEST_POSTGRES_URL").unwrap();
  expiry_and_concurrency(
    sousarc_postgres::open(&url).await.unwrap(),
  )
  .await;
}

#[tokio::test]
async fn a_session_survives_restart_and_close_removes_both_rows()
 {
  let (dir, store) = fjall();
  let mut access = grant();
  access.expires_at = now() + 90;
  let app = external_read_router(store.clone(), LIMIT, None);
  for idle in [0, 604801] {
    assert_eq!(
      call(
        &app,
        &access,
        "POST",
        "/sessions",
        Some(json!({"idle_seconds":idle}))
      )
      .await
      .0,
      StatusCode::BAD_REQUEST
    );
  }
  let code = start(&app, &access).await;
  assert!(code.starts_with("read-token:"));
  assert!(!code.contains('='));
  drop(app);
  drop(store);
  let store =
    sousarc_fjall::open(&dir.path().join("db")).unwrap();
  let app = external_read_router(store.clone(), LIMIT, None);
  let path = format!("/sessions/{code}");
  assert_eq!(
    ok(&app, &access, "GET", &path, None).await["expires_at"],
    access.expires_at
  );
  assert_eq!(
    call(&app, &access, "DELETE", &path, None).await.0,
    StatusCode::NO_CONTENT
  );
  assert_eq!(
    call(&app, &access, "GET", &path, None).await.0,
    StatusCode::NOT_FOUND
  );
  assert!(store.scan("browse/").await.unwrap().is_empty());
}

#[tokio::test]
async fn quota_bounds_the_complete_list_and_expired_slots_can_be_reused()
 {
  let (_dir, store) = fjall();
  let app = external_read_router(store.clone(), LIMIT, None);
  let access = grant();
  let mut first = None;
  for _ in 0..SLOTS {
    first.get_or_insert(start(&app, &access).await);
  }
  assert_eq!(ok(&app,&access,"GET","/sessions",None).await["sessions"].as_array().unwrap().len(),usize::from(SLOTS));
  assert_eq!(
    call(&app, &access, "POST", "/sessions", Some(json!({})))
      .await
      .0,
    StatusCode::TOO_MANY_REQUESTS
  );
  let first = first.unwrap();
  set_expiry(&store, &access, &first, 0).await;
  let replacement = start(&app, &access).await;
  assert_ne!(first, replacement);
  assert_eq!(
    call(
      &app,
      &access,
      "DELETE",
      &format!("/sessions/{first}"),
      None
    )
    .await
    .0,
    StatusCode::NOT_FOUND
  );
  assert_eq!(storage::cleanup(&store, now()).await.unwrap(), 0);
  assert_eq!(
    store.scan("browse/").await.unwrap().len(),
    usize::from(SLOTS) * 2
  );
}

struct HeldCommit {
  store: SharedStore,
  armed: std::sync::atomic::AtomicBool,
  reached: tokio::sync::Notify,
  release: tokio::sync::Notify,
}

#[async_trait::async_trait]
impl sousarc_store::Store for HeldCommit {
  async fn get(
    &self,
    key: &str,
  ) -> anyhow::Result<Option<Vec<u8>>> {
    self.store.get(key).await
  }
  async fn scan(
    &self,
    prefix: &str,
  ) -> anyhow::Result<Vec<sousarc_store::Record>> {
    self.store.scan(prefix).await
  }
  async fn commit_before(
    &self,
    batch: Batch,
    expires: Option<u64>,
  ) -> anyhow::Result<bool> {
    if batch
      .checks
      .iter()
      .any(|(k, _)| k.starts_with("browse/pat/"))
      && self
        .armed
        .swap(false, std::sync::atomic::Ordering::SeqCst)
    {
      self.reached.notify_one();
      self.release.notified().await;
    }
    self.store.commit_before(batch, expires).await
  }
}

#[tokio::test]
async fn queued_renewals_recheck_catalog_close_and_original_deadline()
 {
  use std::{
    sync::{Arc, atomic::Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
  };
  let (_dir, store) = fjall();
  let access = grant();
  seed_sprites(&store, &access.user, LIMIT).await.unwrap();
  let app = external_read_router(store.clone(), LIMIT, None);
  let held = Arc::new(HeldCommit {
    store: store.clone(),
    armed: false.into(),
    reached: Default::default(),
    release: Default::default(),
  });
  let delayed = external_read_router(held.clone(), LIMIT, None);
  let code = start(&app, &access).await;
  let path = format!("/sessions/{code}");
  ok(
    &app,
    &access,
    "PATCH",
    &format!("{path}/cursor"),
    Some(json!({"action":"open","base_revision":0,"key":BOOK})),
  )
  .await;

  let queue = |path: String, revision: u64| {
    held.armed.store(true, Ordering::SeqCst);
    let app = delayed.clone();
    let grant = access.clone();
    tokio::spawn(async move {
      call(
        &app,
        &grant,
        "PATCH",
        &path,
        Some(json!({"base_revision":revision})),
      )
      .await
      .0
    })
  };
  let queued = queue(format!("{path}/touch"), 1);
  held.reached.notified().await;
  let ns = Namespace::Owner(owner_key(&access.user).unwrap());
  let mut batch = Batch::default();
  batch.writes.push((
    ns.deletion(Uuid::parse_str(BOOK).unwrap()),
    Some(vec![1]),
  ));
  advance(&mut batch, ns);
  assert!(store.commit(batch).await.unwrap());
  held.release.notify_one();
  assert_eq!(queued.await.unwrap(), StatusCode::NOT_FOUND);

  let code = start(&app, &access).await;
  let path = format!("/sessions/{code}");
  let queued = queue(format!("{path}/touch"), 0);
  held.reached.notified().await;
  assert_eq!(
    call(&app, &access, "DELETE", &path, None).await.0,
    StatusCode::NO_CONTENT
  );
  held.release.notify_one();
  assert_eq!(queued.await.unwrap(), StatusCode::NOT_FOUND);

  let code = start(&app, &access).await;
  let expiry = now() + 2;
  let key = set_expiry(&store, &access, &code, expiry).await;
  let queued = queue(format!("/sessions/{code}/touch"), 0);
  held.reached.notified().await;
  let deadline = UNIX_EPOCH + Duration::from_secs(expiry);
  tokio::time::sleep(
    deadline
      .duration_since(SystemTime::now())
      .unwrap_or_default(),
  )
  .await;
  held.release.notify_one();
  assert_eq!(queued.await.unwrap(), StatusCode::NOT_FOUND);
  let session: Session =
    decode(&store.get(&key).await.unwrap().unwrap()).unwrap();
  assert_eq!(session.expires_at, expiry);
}

#[tokio::test]
async fn ordered_cleanup_is_bounded_and_preserves_renewed_slots()
 {
  let (_dir, store) = fjall();
  let session = Session {
    code: "unused".into(),
    revision: 0,
    idle_seconds: 60,
    expires_at: 10,
    current: None,
    back: vec![],
    forward: vec![],
  };
  let bytes = encode(&session).unwrap();
  let mut batch = Batch::default();
  for i in 0..65 {
    let key = format!("browse/pat/test/{i:02}");
    batch.writes.push((key.clone(), Some(bytes.clone())));
    batch.writes.push((expiry_key(10, &key), Some(vec![])));
  }
  // A stale index pointing at a later expiration must not delete the new occupant.
  let active = "browse/pat/live/00";
  let session = Session {
    expires_at: 20,
    ..session
  };
  batch
    .writes
    .push((active.into(), Some(encode(&session).unwrap())));
  batch.writes.push((expiry_key(9, active), Some(vec![])));
  batch
    .writes
    .push((expiry_key(20, active), Some(vec![])));
  assert!(store.commit(batch).await.unwrap());
  assert_eq!(storage::cleanup(&store, 15).await.unwrap(), 64);
  assert_eq!(storage::cleanup(&store, 15).await.unwrap(), 2);
  assert_eq!(storage::cleanup(&store, 15).await.unwrap(), 0);
  assert_eq!(store.scan("browse/").await.unwrap().len(), 2);
  assert!(store.get(active).await.unwrap().is_some());
  assert!(
    store
      .get(&expiry_key(20, active))
      .await
      .unwrap()
      .is_some()
  );
}
