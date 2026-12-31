use super::*;
use serde_json::{Value, json};
use sousarc_layout::Role;
use sousarc_logging::{
  Event, Level, LoggingSettings, Outcome, Service, Stage,
  audit::{Change, Commit},
};
use sousarc_store::{Batch, Store};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::{
  fs,
  os::unix::fs::{PermissionsExt, symlink},
  sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
  },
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

  fn records(&self, file: &str) -> Vec<Record> {
    fs::read(self.layout.log().join(file))
      .unwrap()
      .split_inclusive(|b| *b == b'\n')
      .map(|line| {
        let row = Record::from_line(line).unwrap();
        row.check_source(Service::Authority, file).unwrap();
        row
      })
      .collect()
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

fn assert_private(row: &Record, req: &Value) {
  assert!(row.actor_hash.is_none() && row.key_id.is_none());
  let line = String::from_utf8(row.to_line().unwrap()).unwrap();
  for secret in [
    "private-user",
    "private-display",
    "synthetic_private_db_error",
    req["id"].as_str().unwrap(),
    req["operator"].as_str().unwrap(),
    req["action"]["subject"].as_str().unwrap(),
  ] {
    assert!(!line.contains(secret));
  }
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
  assert_eq!(auth.check_permission(&query).await, Err(DENIED));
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
async fn lookup_before_open_extracts_only_the_storage_failure()
{
  let f = Fixture::new();
  let writer = f.writer();
  let ctx = writer.logger().root().unwrap();
  for code in [DENIED, Code::LogIo] {
    denied(&ctx, &Command::AuditLookup, code).await;
  }
  writer.shutdown(Duration::from_secs(5)).await.unwrap();
  let full = f.records("user_security_ops.log");
  assert_eq!(full.len(), 2);
  assert_eq!(full[0].level, Level::Warn);
  assert_eq!(full[0].outcome, Some(Outcome::Denied));
  assert_eq!(full[1].level, Level::Error);
  assert_eq!(full[1].event, Event::AuditLookup);
  assert_eq!(full[1].stage, Some(Stage::Stop));
  assert_eq!(full[1].code, Some(Code::LogIo));
  assert_eq!(full[1].outcome, Some(Outcome::Failure));
  let errors = f.records("error.log");
  assert_eq!(errors.len(), 1);
  assert!(full[1].summary().as_ref() == errors.first());
  for row in full.iter().chain(&errors) {
    assert!(row.actor_hash.is_none() && row.key_id.is_none());
  }
}

struct FailSecondRead {
  store: SharedStore,
  reads: AtomicUsize,
}

#[async_trait::async_trait]
impl Store for FailSecondRead {
  async fn get(
    &self,
    key: &str,
  ) -> anyhow::Result<Option<Vec<u8>>> {
    if key == "auth/account/private-user"
      && self.reads.fetch_add(1, Ordering::SeqCst) == 1
    {
      anyhow::bail!("synthetic_private_db_error");
    }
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
    expires_at: Option<u64>,
  ) -> anyhow::Result<bool> {
    self.store.commit_before(batch, expires_at).await
  }
}

#[tokio::test]
async fn second_subject_read_failure_is_extracted_without_disclosure()
 {
  let f = Fixture::new();
  let writer = f.writer();
  let ctx = writer.logger().root().unwrap();
  let user = Uuid::now_v7();
  let db = sousarc_fjall::open(&f.layout.db()).unwrap();
  assert!(db.commit(account(user)).await.unwrap());
  let fault = Arc::new(FailSecondRead {
    store: db,
    reads: AtomicUsize::new(0),
  });
  let store: SharedStore = fault.clone();
  let now = Timestamp::now().unwrap();
  let req = request(user, now, now);
  let ledger = f.ledger(&req);
  f.authorize(&f.grant(&req));
  ledger.verify_subject(&store).await.unwrap();
  let audit = AuditHandle::open(
    store.clone(),
    writer.logger(),
    &f.layout.data(),
  )
  .await
  .unwrap();
  assert_eq!(
    lookup(&ledger, &store, &audit, &ctx, &writer).await,
    Err(Code::AuditUnavailable)
  );
  assert_eq!(fault.reads.load(Ordering::SeqCst), 2);
  assert!(!f.area.join("result.json").exists());
  assert!(!f.area.join(".result").exists());
  writer.shutdown(Duration::from_secs(5)).await.unwrap();
  let full = f.records("user_security_ops.log");
  let mut lookups =
    full.iter().filter(|r| r.event == Event::AuditLookup);
  let failure = lookups.next().unwrap();
  assert!(lookups.next().is_none());
  assert_eq!(failure.stage, Some(Stage::Stop));
  assert_eq!(failure.level, Level::Error);
  assert_eq!(failure.outcome, Some(Outcome::Failure));
  assert_eq!(failure.code, Some(Code::AuditUnavailable));
  let errors = f.records("error.log");
  assert_eq!(errors.len(), 1);
  assert_eq!(failure.log_event_id, errors[0].log_event_id);
  assert!(failure.summary().as_ref() == errors.first());
  for row in [failure, &errors[0]] {
    assert_private(row, &req);
  }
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
  lookup(&ledger, &store, &audit, &ctx, &writer)
    .await
    .unwrap();
  let path = f.area.join("result.json");
  assert_eq!(path.metadata().unwrap().mode() & 0o7777, 0o600);
  let bytes = fs::read(&path).unwrap();
  let result: Value = serde_json::from_slice(&bytes).unwrap();
  assert_eq!(result.as_array().unwrap().len(), 1);
  assert_eq!(result[0]["operation"], "login.finish");
  assert_eq!(result[0]["outcome"], "success");
  assert_eq!(result[0].as_object().unwrap().len(), 4);
  assert_eq!(
    lookup(&ledger, &store, &audit, &ctx, &writer).await,
    Err(DENIED)
  );
  drop(ledger);
  let mut other = req;
  other["id"] = json!(Uuid::now_v7());
  other["action"]["operations"] = json!(["logout"]);
  let ledger = f.ledger(&other);
  f.authorize(&f.grant(&other));
  assert_eq!(
    lookup(&ledger, &store, &audit, &ctx, &writer).await,
    Err(Code::LogIo)
  );
  assert!(fs::read(&path).unwrap() == bytes);
  assert!(!f.area.join(".result").exists());
  drop(ledger);
  let staging = f.area.join(".result");
  fs::write(&staging, b"existing").unwrap();
  let mut staged = other.clone();
  staged["id"] = json!(Uuid::now_v7());
  let ledger = f.ledger(&staged);
  f.authorize(&f.grant(&staged));
  assert_eq!(
    lookup(&ledger, &store, &audit, &ctx, &writer).await,
    Err(DENIED)
  );
  assert!(fs::read(staging).unwrap() == b"existing");
  assert!(fs::read(&path).unwrap() == bytes);
  writer.shutdown(Duration::from_secs(5)).await.unwrap();
  let full = f.records("user_security_ops.log");
  let failures: Vec<_> =
    full.iter().filter(|row| row.code.is_some()).collect();
  assert_eq!(failures.len(), 3);
  let denied = failures[0];
  assert_eq!(denied.event, Event::AuditLookup);
  assert_eq!(denied.stage, Some(Stage::Stop));
  assert_eq!(denied.level, Level::Warn);
  assert_eq!(denied.outcome, Some(Outcome::Denied));
  assert_eq!(denied.code, Some(DENIED));
  let collision = failures[1];
  assert_eq!(collision.event, Event::SecurityOperation);
  assert_eq!(collision.operation, Some(Operation::AccessCheck));
  assert_eq!(collision.stage, Some(Stage::Release));
  assert_eq!(collision.level, Level::Error);
  assert_eq!(collision.outcome, Some(Outcome::Failure));
  assert_eq!(collision.code, Some(Code::LogIo));
  assert_private(collision, &other);
  let blocked = failures[2];
  assert_eq!(blocked.event, Event::SecurityOperation);
  assert_eq!(blocked.operation, Some(Operation::AccessCheck));
  assert_eq!(blocked.stage, Some(Stage::Release));
  assert_eq!(blocked.level, Level::Warn);
  assert_eq!(blocked.outcome, Some(Outcome::Denied));
  assert_eq!(blocked.code, Some(DENIED));
  assert_private(blocked, &staged);
  let errors = f.records("error.log");
  assert_eq!(errors.len(), 1);
  assert!(collision.summary().as_ref() == errors.first());
}

#[tokio::test]
async fn revoke_or_change_after_scan_prevents_publication() {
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
  let action = Change::Grant(
    Operation::LoginFinish,
    VerifiedUser::new(user).unwrap(),
  );
  assert!(matches!(
    audit.commit(&ctx, account(user), None, action).await,
    Ok(Commit::Applied(_))
  ));
  for change in 0..3 {
    let req = request(user, from, Timestamp::now().unwrap());
    let ledger = f.ledger(&req);
    let mut grant = f.grant(&req);
    f.authorize(&grant);
    let auth = Authority {
      ledger: &ledger,
      store: &store,
    };
    let query = ledger.request.lookup().unwrap();
    let mut facts = Vec::new();
    let proof = audit
      .lookup_for_release(
        &ctx,
        &query,
        &auth,
        &writer,
        |page| {
          for row in page {
            facts.push(fact(row)?);
          }
          Ok(())
        },
      )
      .await
      .unwrap();
    assert_eq!(facts.len(), 1);
    match change {
      0 => {
        grant["consent"] = json!(false);
        f.authorize(&grant);
      }
      1 => {
        audit.rotate(Reason::Manual).await.unwrap();
      }
      _ => assert!(
        store.commit(account(Uuid::now_v7())).await.unwrap()
      ),
    }
    assert!(publish(&ledger, proof, &facts).await.is_err());
    assert!(!f.area.join("result.json").exists());
    assert!(!f.area.join(".result").exists());
  }
  writer.shutdown(Duration::from_secs(5)).await.unwrap();
}

async fn important_at(
  f: &Fixture,
  audit: &AuditHandle,
  op: Operation,
) -> Timestamp {
  audit
    .drain_until(
      tokio::time::Instant::now() + Duration::from_secs(5),
    )
    .await
    .unwrap();
  fs::read(f.layout.log().join("user_important_ops.log"))
    .unwrap()
    .split_inclusive(|b| *b == b'\n')
    .map(|line| Record::from_line(line).unwrap())
    .find(|r| r.operation == Some(op))
    .unwrap()
    .timestamp
}

#[tokio::test]
async fn closed_assignment_requires_explicit_approval_and_original_owner()
 {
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
  let old = Uuid::now_v7();
  let new = Uuid::now_v7();
  let registration = |id| {
    Change::Register(
      VerifiedUser::new(id).unwrap(),
      "private-user",
    )
  };
  assert!(matches!(
    audit
      .commit(&ctx, account(old), None, registration(old))
      .await,
    Ok(Commit::Applied(_))
  ));
  let since =
    important_at(&f, &audit, Operation::AccountCreate).await;
  tokio::time::sleep(Duration::from_millis(3)).await;
  let delete = Change::Delete(Identity {
    login: "private-user",
    user: VerifiedUser::new(old).unwrap(),
    since,
  });
  let mut batch = Batch::default();
  batch
    .writes
    .push(("auth/account/private-user".into(), None));
  assert!(matches!(
    audit.commit(&ctx, batch, None, delete).await,
    Ok(Commit::Applied(_))
  ));
  let until =
    important_at(&f, &audit, Operation::AccountDelete).await;
  assert!(matches!(
    audit
      .commit(&ctx, account(new), None, registration(new))
      .await,
    Ok(Commit::Applied(_))
  ));
  let mut req = request(old, since, until);
  req["action"]["operations"] =
    json!(["account.create", "account.delete"]);
  req["action"]["at"] = json!(since);
  req["action"]["assignment"] =
    json!({"since":since, "until":until});
  let ledger = f.ledger(&req);
  f.authorize(&f.grant(&req));
  assert!(ledger.check().is_err());
  drop(ledger);
  for (field, value) in [
    ("subject", json!(new)),
    ("at", json!(until)),
    (
      "assignment",
      json!({"since":Timestamp::from_millis(since.millis()-1).unwrap(),"until":until}),
    ),
  ] {
    let mut wrong = req.clone();
    wrong["id"] = json!(Uuid::now_v7());
    wrong["action"][field] = value;
    let ledger = f.ledger(&wrong);
    let mut grant = f.grant(&wrong);
    grant["allow_history"] = json!(true);
    f.authorize(&grant);
    assert!(
      lookup(&ledger, &store, &audit, &ctx, &writer)
        .await
        .is_err()
    );
    assert!(!f.area.join("result.json").exists());
  }
  let ledger = f.ledger(&req);
  let mut grant = f.grant(&req);
  grant["allow_history"] = json!(true);
  f.authorize(&grant);
  lookup(&ledger, &store, &audit, &ctx, &writer)
    .await
    .unwrap();
  let bytes = fs::read(f.area.join("result.json")).unwrap();
  let facts: Value = serde_json::from_slice(&bytes).unwrap();
  assert_eq!(facts.as_array().unwrap().len(), 2);
  for (i, (ts, op)) in
    [(since, "account.create"), (until, "account.delete")]
      .into_iter()
      .enumerate()
  {
    assert!(facts[i]["timestamp"] == json!(ts));
    assert!(facts[i]["operation"] == op);
    assert_eq!(facts[i].as_object().unwrap().len(), 4);
  }
  writer.shutdown(Duration::from_secs(5)).await.unwrap();
}

#[tokio::test]
async fn key_permission_is_separate_and_consumed_before_rotation()
 {
  let f = Fixture::new();
  let writer = f.writer();
  let ctx = writer.logger().root().unwrap();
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
  assert_eq!(keys(&ledger, &audit, &ctx).await, Err(DENIED));
  let marker =
    f.area.join("used").join(ledger.request.id.to_string());
  assert!(!marker.exists());
  grant["allow_keys"] = json!(true);
  f.authorize(&grant);
  keys(&ledger, &audit, &ctx).await.unwrap();
  assert!(marker.exists());
  assert_eq!(keys(&ledger, &audit, &ctx).await, Err(DENIED));
  assert!(marker.exists());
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
  assert!(!log.contains(req["id"].as_str().unwrap()));
  let full = f.records("user_security_ops.log");
  let denied: Vec<_> = full
    .iter()
    .filter(|r| r.operation == Some(Operation::AccessCheck))
    .collect();
  assert_eq!(denied.len(), 2);
  for row in denied {
    assert_eq!(row.event, Event::SecurityOperation);
    assert_eq!(row.stage, Some(Stage::Verify));
    assert_eq!(row.level, Level::Warn);
    assert_eq!(row.outcome, Some(Outcome::Denied));
    assert_eq!(row.code, Some(DENIED));
    assert!(row.actor_hash.is_none() && row.key_id.is_none());
    assert!(row.summary().is_none());
  }
}
