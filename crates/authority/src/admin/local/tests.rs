use super::*;
use serde_json::{Value, json};
use sousarc_layout::Role;
use sousarc_logging::{
  LoggingSettings, Service,
  audit::{Change, Commit},
};
use sousarc_store::Batch;
use std::{
  fs,
  os::unix::fs::{PermissionsExt, symlink},
  time::Duration,
};

struct Fixture {
  _temp: tempfile::TempDir,
  layout: Layout,
  area: PathBuf,
  authority: PathBuf,
}

fn mode(path: &Path, bits: u32) {
  fs::set_permissions(path, fs::Permissions::from_mode(bits))
    .unwrap();
}

fn fixture_json(path: &Path, value: &Value, bits: u32) {
  if path.exists() {
    fs::remove_file(path).unwrap();
  }
  fs::write(path, serde_json::to_vec(value).unwrap()).unwrap();
  mode(path, bits);
}

impl Fixture {
  fn new() -> Self {
    let temp = tempfile::tempdir().unwrap();
    let layout = Layout::new(temp.path(), Role::Authority);
    let area = layout.data().join("log-admin");
    let authority = temp.path().join("authorizer");
    for dir in [
      layout.data(),
      layout.log(),
      area.clone(),
      area.join("used"),
      authority.clone(),
    ] {
      fs::create_dir_all(&dir).unwrap();
      mode(&dir, 0o700);
    }
    mode(&authority, 0o750);
    Self {
      _temp: temp,
      layout,
      area,
      authority,
    }
  }

  fn grant(&self, request: &Value) -> Value {
    json!({
      "version":1, "operator_uid":geteuid().as_raw(), "operator_verified":true,
      "allow_lookup":true, "allow_keys":false, "subject_verified":true,
      "consent":true, "request":request
    })
  }

  fn ledger(&self, request: &Value) -> Ledger {
    fixture_json(
      &self.area.join("request.json"),
      request,
      0o600,
    );
    let mut ledger = Ledger::read(
      workspace(&self.layout).unwrap(),
      self.authority.clone(),
    )
    .unwrap();
    // Independent directories exercise the same checks without a root fixture.
    ledger.test_owner = Some(geteuid().as_raw());
    ledger
  }

  fn authorize(&self, value: &Value) {
    fixture_json(
      &self.authority.join("grant.json"),
      value,
      0o440,
    );
  }

  fn writer(&self) -> Writer {
    Writer::open(
      Service::Authority,
      LoggingSettings::for_service(Service::Authority),
      &self.layout.log(),
      &self.layout.data(),
    )
    .unwrap()
  }
}

fn request(
  user: Uuid,
  from: Timestamp,
  to: Timestamp,
) -> Value {
  json!({
    "id":Uuid::now_v7(), "operator":Uuid::now_v7(), "expires":to.millis() / 1000 + 300,
    "action":{"type":"lookup", "subject":user, "login":"private-user", "at":to, "from":from,
      "to":to, "operations":["login.finish"],"purpose":"access_request"}
  })
}

fn account(id: Uuid) -> Batch {
  let mut batch = Batch::default();
  batch.writes.push(("auth/account/private-user".into(), Some(json!({
    "user":{"key":id,"id":"private-user","display_name":"private-display"},
    "generation":0,"credentials":[],"recovery":[],"email":null
  }).to_string().into_bytes())));
  batch
}

#[tokio::test]
async fn checks_live_account_and_independent_grant_on_every_call()
 {
  let f = Fixture::new();
  let user = Uuid::now_v7();
  let now = Timestamp::now().unwrap();
  let req = request(user, now, now);
  let ledger = f.ledger(&req);
  let grant = f.grant(&req);
  let store = sousarc_fjall::open(&f.layout.db()).unwrap();
  assert!(store.commit(account(user)).await.unwrap());
  let auth = Authority {
    ledger: &ledger,
    store: &store,
  };
  let query = ledger.request.lookup().unwrap();
  assert!(!auth.permits(&query).await);
  f.authorize(&grant);
  assert!(auth.permits(&query).await);
  assert!(
    Ledger::read(
      workspace(&f.layout).unwrap(),
      f.authority.clone()
    )
    .is_err()
  );
  for key in [
    "operator_verified",
    "allow_lookup",
    "subject_verified",
    "consent",
  ] {
    let mut revoked = grant.clone();
    revoked[key] = json!(false);
    f.authorize(&revoked);
    assert!(!auth.permits(&query).await);
  }
  for (field, value) in [
    ("id", json!(Uuid::now_v7())),
    ("operator", json!(Uuid::now_v7())),
    ("expires", json!(now.millis() / 1000 + 301)),
  ] {
    let mut changed = grant.clone();
    changed["request"][field] = value;
    f.authorize(&changed);
    assert!(!auth.permits(&query).await);
  }
  for (field, value) in [
    ("subject", json!(Uuid::now_v7())),
    ("login", json!("PRIVATE-USER")),
    ("purpose", json!("incident")),
    ("operations", json!(["logout"])),
    (
      "from",
      json!(Timestamp::from_millis(now.millis() - 1).unwrap()),
    ),
    (
      "to",
      json!(Timestamp::from_millis(now.millis() + 1).unwrap()),
    ),
  ] {
    let mut changed = grant.clone();
    changed["request"]["action"][field] = value;
    f.authorize(&changed);
    assert!(!auth.permits(&query).await);
  }
  f.authorize(&grant);
  let mut mismatched = ledger.request.lookup().unwrap();
  mismatched.approval.operator = Uuid::now_v7();
  assert!(!auth.permits(&mismatched).await);
  assert!(store.commit(account(Uuid::now_v7())).await.unwrap());
  assert!(!auth.permits(&query).await);
  assert!(publish(&ledger, &store, &[]).await.is_err());
  assert!(!f.area.join("result.json").exists());
  assert!(!f.area.join(".result").exists());
}

#[test]
fn rejects_expired_unprotected_or_linked_material() {
  let f = Fixture::new();
  let now = Timestamp::now().unwrap();
  let mut req = request(Uuid::now_v7(), now, now);
  req["expires"] = json!(now.millis() / 1000);
  let ledger = f.ledger(&req);
  f.authorize(&f.grant(&req));
  assert!(ledger.check().is_err());
  drop(ledger);
  let req = request(Uuid::now_v7(), now, now);
  let ledger = f.ledger(&req);
  f.authorize(&f.grant(&req));
  let path = f.authority.join("grant.json");
  mode(&path, 0o640);
  assert!(ledger.check().is_err());
  mode(&path, 0o440);
  let link = f.authority.join("copy");
  fs::hard_link(&path, &link).unwrap();
  assert!(ledger.check().is_err());
  fs::remove_file(&path).unwrap();
  symlink(&link, &path).unwrap();
  assert!(ledger.check().is_err());
  assert!(
    Ledger::open(&f.layout, &Command::AuditLookup).is_err()
  );
}

#[tokio::test]
async fn local_query_discloses_only_the_selected_fact_once() {
  let f = Fixture::new();
  let writer = f.writer();
  let ctx = writer.logger().root().unwrap();
  let store = sousarc_fjall::open(&f.layout.db()).unwrap();
  let audit = AuditHandle::open(
    store.clone(),
    writer.logger(),
    &f.layout.data(),
  )
  .await
  .unwrap();
  let user = Uuid::now_v7();
  let from = Timestamp::now().unwrap();
  for target in [Uuid::now_v7(), user] {
    let change = Change::Grant(
      Operation::LoginFinish,
      VerifiedUser::new(target).unwrap(),
    );
    assert!(matches!(
      audit.commit(&ctx, account(target), None, change).await,
      Ok(Commit::Applied(_))
    ));
  }
  let req = request(user, from, Timestamp::now().unwrap());
  let ledger = f.ledger(&req);
  f.authorize(&f.grant(&req));
  let facts = lookup(&ledger, &store, &audit, &ctx, &writer)
    .await
    .unwrap();
  assert_eq!(facts.len(), 1);
  audit
    .drain_until(
      tokio::time::Instant::now() + Duration::from_secs(5),
    )
    .await
    .unwrap();
  publish(&ledger, &store, &facts).await.unwrap();
  let path = f.area.join("result.json");
  assert_eq!(path.metadata().unwrap().mode() & 0o7777, 0o600);
  let bytes = fs::read(&path).unwrap();
  let result: Value = serde_json::from_slice(&bytes).unwrap();
  assert_eq!(result[0]["operation"], "login.finish");
  assert_eq!(result[0]["outcome"], "success");
  assert_eq!(result[0].as_object().unwrap().len(), 4);
  assert!(
    lookup(&ledger, &store, &audit, &ctx, &writer)
      .await
      .is_err()
  );
  assert!(publish(&ledger, &store, &[]).await.is_err());
  assert!(fs::read(&path).unwrap() == bytes);
  writer.shutdown(Duration::from_secs(5)).await.unwrap();
}

#[tokio::test]
async fn key_permission_is_separate_and_consumed_before_rotation()
 {
  let f = Fixture::new();
  let writer = f.writer();
  let store = sousarc_fjall::open(&f.layout.db()).unwrap();
  let audit =
    AuditHandle::open(store, writer.logger(), &f.layout.data())
      .await
      .unwrap();
  let now = Timestamp::now().unwrap();
  let mut req = request(Uuid::now_v7(), now, now);
  req["action"] = json!({"type":"rotate","reason":"manual"});
  let ledger = f.ledger(&req);
  let mut grant = f.grant(&req);
  f.authorize(&grant);
  assert!(keys(&ledger, &audit).await.is_err());
  grant["allow_keys"] = json!(true);
  f.authorize(&grant);
  keys(&ledger, &audit).await.unwrap();
  assert!(keys(&ledger, &audit).await.is_err());
  audit
    .drain_until(
      tokio::time::Instant::now() + Duration::from_secs(5),
    )
    .await
    .unwrap();
  writer.shutdown(Duration::from_secs(5)).await.unwrap();
  let log = fs::read_to_string(
    f.layout.log().join("user_security_ops.log"),
  )
  .unwrap();
  assert_eq!(log.matches("manual").count(), 1);
  assert!(!log.contains(req["operator"].as_str().unwrap()));
}
