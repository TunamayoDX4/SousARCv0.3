use super::*;
use crate::writer::Writer;
use sousarc_store::{Store, deadline_expired};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use std::{
  collections::BTreeMap,
  sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
};
use tempfile::TempDir;

#[derive(Default)]
struct Db {
  rows: Mutex<BTreeMap<String, Vec<u8>>>,
  lose: AtomicBool,
  fail: AtomicBool,
  conflicts: AtomicUsize,
  lose_ack: AtomicBool,
  stop_ack: AtomicBool,
  stop_commit: AtomicBool,
  entered: Notify,
  resume: Notify,
  attempts: Mutex<Vec<(LogEventId, Option<u64>)>>,
}

#[async_trait::async_trait]
impl Store for Db {
  async fn get(
    &self,
    key: &str,
  ) -> anyhow::Result<Option<Vec<u8>>> {
    anyhow::ensure!(
      !self.fail.load(SeqCst),
      "synthetic_private_db_error"
    );
    Ok(self.rows.lock().unwrap().get(key).cloned())
  }

  async fn scan(
    &self,
    prefix: &str,
  ) -> anyhow::Result<Vec<sousarc_store::Record>> {
    anyhow::ensure!(
      !self.fail.load(SeqCst),
      "synthetic_private_db_error"
    );
    Ok(
      self
        .rows
        .lock()
        .unwrap()
        .iter()
        .filter(|(k, _)| k.starts_with(prefix))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect(),
    )
  }

  async fn commit_before(
    &self,
    batch: Batch,
    deadline: Option<u64>,
  ) -> anyhow::Result<bool> {
    anyhow::ensure!(
      !self.fail.load(SeqCst),
      "synthetic_private_db_error"
    );
    if self.stop_ack.load(SeqCst)
      && batch.writes.iter().any(|(k, v)| {
        k.starts_with("logging/authority/v1/pending/")
          && v.is_none()
      })
    {
      self.entered.notify_one();
      self.resume.notified().await;
    }
    if batch
      .writes
      .iter()
      .any(|(key, _)| key.starts_with("auth/"))
      && self.stop_commit.swap(false, SeqCst)
    {
      self.entered.notify_one();
      self.resume.notified().await;
    }
    let mut rows = self.rows.lock().unwrap();
    if deadline_expired(deadline)
      || batch
        .checks
        .iter()
        .any(|(k, v)| rows.get(k) != v.as_ref())
    {
      return Ok(false);
    }
    let mut business = false;
    let mut ack = false;
    let mut id = None;
    for (k, v) in &batch.writes {
      business |= k.starts_with("auth/");
      if k.starts_with("logging/authority/v1/pending/") {
        ack |= v.is_none();
        id =
          k.rsplit_once('/').and_then(|(_, s)| s.parse().ok());
      }
    }
    if business && let Some(id) = id {
      self.attempts.lock().unwrap().push((id, deadline));
      if self.conflicts.load(SeqCst) > 0 {
        self.conflicts.fetch_sub(1, SeqCst);
        return Ok(false);
      }
    }
    for (k, v) in batch.writes {
      if let Some(v) = v {
        rows.insert(k, v);
      } else {
        rows.remove(&k);
      }
    }
    anyhow::ensure!(
      !(business && self.lose.swap(false, SeqCst)),
      "synthetic_private_db_error"
    );
    anyhow::ensure!(
      !(ack && self.lose_ack.swap(false, SeqCst)),
      "synthetic_private_db_error"
    );
    Ok(true)
  }
}

#[derive(Default)]
struct Capture {
  observed: Mutex<Vec<Prepared>>,
  delivered: Mutex<Vec<Prepared>>,
  fail: AtomicBool,
}

#[async_trait::async_trait]
impl Sink for Capture {
  fn try_submit(
    &self,
    item: Prepared,
  ) -> std::result::Result<(), EmitFailure> {
    self.observed.lock().unwrap().push(item);
    Ok(())
  }

  async fn deliver(
    &self,
    item: Prepared,
  ) -> std::result::Result<(), EmitFailure> {
    self.delivered.lock().unwrap().push(item);
    if self.fail.load(SeqCst) {
      Err(EmitFailure::Io)
    } else {
      Ok(())
    }
  }
}

#[async_trait::async_trait]
impl Archive for Capture {
  fn check_lease(&self) -> Result<()> {
    Ok(())
  }
  async fn read(
    &self,
    _: DestinationId,
    _: u64,
    _: Timestamp,
    _: Timestamp,
    visit: &mut Visit<'_>,
  ) -> Result<()> {
    for item in self.delivered.lock().unwrap().iter() {
      visit(item.record().file_name(), item.full())?;
    }
    Ok(())
  }
}

struct Allow(AtomicUsize);

#[async_trait::async_trait]
impl Authorizer for Allow {
  async fn permits(&self, _: &Lookup<'_>) -> bool {
    self.0.fetch_add(1, SeqCst) < 100
  }
}

struct Fixture {
  dir: TempDir,
  db: Arc<Db>,
  capture: Arc<Capture>,
  handle: AuditHandle,
  ctx: LogContext,
}

impl Fixture {
  async fn new() -> Self {
    Self::with_limits(Limits::default()).await
  }
  async fn with_limits(limits: Limits) -> Self {
    let dir = private_temp();
    let db = Arc::new(Db::default());
    let capture = Arc::new(Capture::default());
    let logger = Logger::new(
      Service::Authority,
      LoggingSettings::for_service(Service::Authority),
      capture.clone(),
    )
    .unwrap();
    let ctx = logger.root().unwrap();
    let handle = AuditHandle::open_with(
      db.clone(),
      logger,
      Arc::new(keys::FileKeys::new(dir.path())),
      None,
      limits,
    )
    .await
    .unwrap();
    assert!(handle.destination().is_some());
    Self {
      dir,
      db,
      capture,
      handle,
      ctx,
    }
  }

  async fn long_retention(&self) -> AuditHandle {
    let mut cfg = *self.ctx.logger().settings();
    cfg.audit_days = 365;
    let logger = Logger::new(
      Service::Authority,
      cfg,
      self.capture.clone(),
    )
    .unwrap();
    AuditHandle::open(self.db.clone(), logger, self.dir.path())
      .await
      .unwrap()
  }

  async fn reopen(&self) -> AuditHandle {
    AuditHandle::open(
      self.db.clone(),
      self.ctx.logger().clone(),
      self.dir.path(),
    )
    .await
    .unwrap()
  }

  async fn commit(&self, change: Change<'_>) -> Result<Commit> {
    self
      .handle
      .commit(&self.ctx, business(), None, change)
      .await
  }

  async fn pending(&self) -> Vec<Prepared> {
    self
      .handle
      .snapshot(
        self.handle.destination().unwrap(),
        &mut Batch::default(),
      )
      .await
      .unwrap()
  }

  fn set(&self, at: Timestamp) {
    self.handle.0.clock.store(at.millis(), SeqCst);
  }

  async fn advance(&self, ms: i64) -> Timestamp {
    let at = Timestamp::from_millis(
      self.handle.now().unwrap().millis() + ms,
    )
    .unwrap();
    self.set(at);
    at
  }
}

fn business() -> Batch {
  Batch {
    checks: vec![("auth/key".into(), None)],
    writes: vec![("auth/value".into(), Some(vec![1]))],
  }
}

fn user() -> VerifiedUser {
  VerifiedUser::new(
    Uuid::parse_str("018f0000-0000-7000-8000-000000000001")
      .unwrap(),
  )
  .unwrap()
}

fn grant() -> Change<'static> {
  Change::Grant(Operation::LoginFinish, user())
}

fn revoke() -> Change<'static> {
  Change::Revoke(Operation::Logout, Some(user()))
}

fn request(from: Timestamp, to: Timestamp) -> Lookup<'static> {
  Lookup {
    approval: Approval {
      operator: Uuid::from_u128(66),
      id: Uuid::now_v7(),
      expires_at: seconds(to).unwrap() + DAY * 365,
      purpose: Purpose::AccessRequest,
    },
    subject: Subject {
      identity: Identity {
        user: user(),
        login: "SyntheticLogin",
        since: from,
      },
      at: from,
      until: None,
    },
    from,
    to,
    operations: &[
      Operation::LoginFinish,
      Operation::AccountIdChange,
      Operation::AccountDelete,
    ],
  }
}

#[test]
fn uuid_vectors() {
  let upper = VerifiedUser::new(
    Uuid::parse_str("018F0000-0000-7000-8000-000000000001")
      .unwrap(),
  )
  .unwrap();
  assert!(user() == upper);
  assert!(VerifiedUser::new(Uuid::nil()).is_err());
  assert!(Uuid::parse_str("definitely-not-a-uuid").is_err());
  for (start, expected) in [
    (
      0,
      "1d9019a7c46b8b6a9a1692c0fdd96bc61c2c3642a41bcc4336b171d0923acc41",
    ),
    (
      1,
      "156da9d7c482f958b1e3673e21cb37c35bf8726543cb52edcbb841b3df8bde56",
    ),
  ] {
    let key = keys::Secret(zeroize::Zeroizing::new(
      std::array::from_fn(|i| i as u8 + start),
    ));
    assert!(key.actor(upper).unwrap().as_str() == expected);
  }
}

#[tokio::test]
async fn waiting_reservations_observe_cancellation_and_deadlines()
 {
  let f = Fixture::new().await;
  let guard = f.handle.0.ledger.lock().await;
  tokio::select! {
    biased;
    _ = f.commit(grant()) => panic!("unreserved commit"),
    _ = std::future::ready(()) => {}
  }
  let expired =
    f.handle.commit(&f.ctx, business(), Some(1), grant());
  let valid = f.commit(grant());
  tokio::pin!(expired, valid);
  tokio::select! {
    biased;
    _ = &mut expired => panic!("unexpected early completion"),
    _ = &mut valid => panic!("unexpected early commit"),
    _ = std::future::ready(()) => {}
  }
  let at = f.advance(2_000).await;
  drop(guard);
  let (first, next) = tokio::join!(expired, valid);
  assert_eq!(first, Ok(Commit::NotApplied));
  let Ok(Commit::Applied(id)) = next else {
    panic!("commit")
  };
  let pending = f.pending().await;
  assert_eq!(pending.len(), 2);
  let row =
    pending.iter().find(|r| r.event_ref() == id).unwrap();
  assert_eq!(row.record().timestamp, at);
}

#[tokio::test]
async fn business_conditions_and_unknown() {
  let f = Fixture::new().await;
  let ctx = &f.ctx;
  let mut batch = business();
  batch.checks[0].1 = Some(vec![1]);
  assert_eq!(
    f.handle.commit(ctx, batch, None, grant()).await,
    Ok(Commit::NotApplied)
  );
  assert_eq!(
    f.handle.commit(ctx, business(), Some(1), grant()).await,
    Ok(Commit::NotApplied)
  );
  assert_eq!(f.pending().await.len(), 1);
  f.db.attempts.lock().unwrap().clear();
  f.db.conflicts.store(2, SeqCst);
  let deadline =
    seconds(f.handle.now().unwrap()).unwrap() + 1000;
  let result = f
    .handle
    .commit(ctx, business(), Some(deadline), grant())
    .await
    .unwrap();
  let Commit::Applied(reference) = result else {
    panic!("commit")
  };
  let attempts = f.db.attempts.lock().unwrap().clone();
  assert_eq!(
    attempts,
    vec![(reference.id(), Some(deadline)); 3]
  );
  assert_eq!(f.pending().await.len(), 2);
  f.db.lose.store(true, SeqCst);
  assert_eq!(f.commit(grant()).await, Ok(Commit::Unknown));
  let pending = f.pending().await;
  assert_eq!(pending.len(), 3);
  let observed = f.capture.observed.lock().unwrap();
  assert_eq!(observed.len(), 1);
  let unknown = observed[0].record();
  assert_eq!(unknown.code, Some(Code::DbResultUnknown));
  assert_eq!(unknown.outcome, Some(Outcome::Unknown));
  assert!(unknown.actor_hash.is_none());
  assert!(!pending.iter().any(|item| item.event_ref().id() == unknown.log_event_id));
  assert!(observed[0].summary().is_some());
}

#[tokio::test]
async fn fail_closed_and_revoke_priority() {
  let f = Fixture::with_limits(Limits {
    normal_rows: 1,
    reserve_rows: 1,
    ..Limits::default()
  })
  .await;
  assert_eq!(f.commit(grant()).await, Err(Code::AuditBacklog));
  assert!(f.db.get("auth/value").await.unwrap().is_none());
  assert!(matches!(
    f.commit(revoke()).await,
    Ok(Commit::Applied(_))
  ));
  assert_eq!(
    f.commit(revoke()).await,
    Ok(Commit::AppliedWithGap)
  );
  assert_eq!(
    f.db
      .scan("logging/authority/v1/gap/")
      .await
      .unwrap()
      .len(),
    1
  );
  assert_eq!(f.pending().await.len(), 2);
  f.db.fail.store(true, SeqCst);
  assert_eq!(f.commit(revoke()).await, Ok(Commit::Unknown));
  assert_eq!(f.commit(grant()).await, Err(Code::DbUnavailable));
  f.db.fail.store(false, SeqCst);
  assert_eq!(
    f.handle.deliver_once().await.unwrap().delivered,
    2
  );
  f.db.conflicts.store(3, SeqCst);
  assert_eq!(
    f.commit(grant()).await,
    Err(Code::AuditUnavailable)
  );
  f.db.conflicts.store(1, SeqCst);
  assert_eq!(
    f.commit(revoke()).await,
    Ok(Commit::AppliedWithGap)
  );
}

#[tokio::test]
async fn lost_key_and_restart() {
  let f = Fixture::new().await;
  let (state, _) = f.handle.state().await.unwrap();
  let id = state.current().unwrap().id;
  let dir = f.dir.path().join("log-keys");
  let path = dir.join(format!("actor-{}", id.as_str()));
  std::fs::remove_file(&path).unwrap();
  let again = f.reopen().await;
  assert_eq!(
    again.destination().unwrap().as_str(),
    f.handle.destination().unwrap().as_str()
  );
  assert!(
    again
      .commit(&f.ctx, business(), None, grant())
      .await
      .is_err()
  );
  assert!(matches!(
    again.commit(&f.ctx, business(), None, revoke()).await,
    Ok(Commit::Applied(_))
  ));
  assert!(!path.exists());
  let rows = again
    .snapshot(
      again.destination().unwrap(),
      &mut Batch::default(),
    )
    .await
    .unwrap();
  assert!(rows.iter().all(|r| r.record().actor_hash.is_none()));
  assert_eq!(
    f.db
      .scan("logging/authority/v1/gap/")
      .await
      .unwrap()
      .len(),
    1
  );
  assert!(f.commit(grant()).await.is_err());
  std::fs::remove_file(
    dir.join(format!("mapping-{}", state.mapping.as_str())),
  )
  .unwrap();
  let degraded = f.reopen().await;
  assert!(degraded.destination().is_none());
  assert_eq!(
    degraded
      .commit(&f.ctx, business(), None, revoke())
      .await,
    Ok(Commit::AppliedWithGap)
  );
}

#[tokio::test]
async fn sync_ack_replay_and_corruption() {
  let f = Fixture::new().await;
  f.capture.fail.store(true, SeqCst);
  assert_eq!(
    f.handle.deliver_once().await.unwrap_err(),
    Code::LogIo
  );
  assert_eq!(f.pending().await.len(), 1);
  f.capture.fail.store(false, SeqCst);
  let h = f.reopen().await;
  assert_eq!(h.deliver_once().await.unwrap().delivered, 1);
  let delivered = f.capture.delivered.lock().unwrap().clone();
  assert_eq!(delivered[0].full(), delivered[1].full());
  assert_eq!(delivered[0].record().event, Event::KeyRotation);
  for _ in 0..2 {
    assert!(matches!(
      h.commit(&f.ctx, business(), None, grant())
        .await
        .unwrap(),
      Commit::Applied(_)
    ));
  }
  let (path, _) = f
    .db
    .scan(&outbox::prefix(h.destination().unwrap()))
    .await
    .unwrap()
    .remove(0);
  f.db
    .rows
    .lock()
    .unwrap()
    .insert(path, b"synthetic_private_corruption".to_vec());
  let report = h.deliver_once().await.unwrap();
  assert_eq!((report.delivered, report.isolated), (1, 1));
  assert_eq!(
    f.db
      .scan("logging/authority/v1/isolated/")
      .await
      .unwrap()
      .len(),
    1
  );
  assert_eq!(h.deliver_once().await.unwrap().delivered, 0);
}

#[tokio::test]
async fn rotation_expiry_and_clock() {
  let f = Fixture::new().await;
  let (state, _) = f.handle.state().await.unwrap();
  let old = state.current().unwrap();
  let at =
    Timestamp::from_millis(old.expires as i64 * 1000 - 1)
      .unwrap();
  f.set(at);
  assert!(matches!(
    f.commit(grant()).await,
    Ok(Commit::Applied(_))
  ));
  let (_, deadline) = f.db.attempts.lock().unwrap()[0];
  assert_eq!(deadline, Some(old.expires));
  f.advance(1).await;
  assert!(matches!(
    f.commit(grant()).await,
    Ok(Commit::Applied(_))
  ));
  let (rotated, _) = f.handle.state().await.unwrap();
  assert_eq!(rotated.generations.len(), 2);
  assert_ne!(rotated.current().unwrap().id, old.id);
  f.set(at);
  assert!(f.commit(grant()).await.is_err());
  f.advance(1).await;
  assert_eq!(
    f.handle.deliver_once().await.unwrap().delivered,
    4
  );
  f.advance(1).await;
  assert!(f.handle.rotate(Reason::Manual).await.is_ok());
  f.advance(1).await;
  assert!(f.handle.rotate(Reason::Emergency).await.is_ok());
  let (state, _) = f.handle.state().await.unwrap();
  assert!(state.generations[2].revoked);
}

#[tokio::test]
async fn lookup_permissions_and_delivery_race() {
  let f = Fixture::new().await;
  let (state, _) = f.handle.state().await.unwrap();
  let from = state.current().unwrap().start;
  let to = f.advance(1).await;
  assert!(matches!(
    f.commit(grant()).await,
    Ok(Commit::Applied(_))
  ));
  let query = request(from, to);
  let auth = Allow(AtomicUsize::new(0));
  struct Race<'a>(&'a Fixture);
  #[async_trait::async_trait]
  impl Archive for Race<'_> {
    fn check_lease(&self) -> Result<()> {
      Ok(())
    }
    async fn read(
      &self,
      site: DestinationId,
      owner: u64,
      from: Timestamp,
      to: Timestamp,
      visit: &mut Visit<'_>,
    ) -> Result<()> {
      self.0.handle.deliver_once().await?;
      self.0.capture.read(site, owner, from, to, visit).await
    }
  }
  let mut pages = Vec::new();
  let result = f
    .handle
    .lookup(&f.ctx, &query, &auth, &Race(&f), |rows| {
      pages.extend_from_slice(rows);
      Ok(())
    })
    .await;
  assert_eq!(result, Ok(LookupResult::Found));
  assert_eq!(pages.len(), 1);
  assert!(
    pages[0].key_id.is_none()
      && pages[0].actor_hash.is_none()
      && pages[0].refs.is_none()
  );
  let rows = f.capture.delivered.lock().unwrap().clone();
  assert!(
    rows
      .iter()
      .any(|r| r.record().event == Event::AuditLookup
        && r.record().stage == Some(Stage::Start))
  );
  let stop = f.pending().await.remove(0);
  assert_eq!(stop.record().stage, Some(Stage::Stop));
  assert_eq!(stop.record().count, Some(1));
  assert_eq!(stop.record().level, Level::Info);
  assert!(stop.summary().is_none());
  assert!(stop.record().actor_hash.is_none());
  assert_eq!(
    f.handle
      .lookup(&f.ctx, &query, &auth, &Race(&f), |_| panic!(
        "replay"
      ))
      .await,
    Err(Code::AuditLookupDenied)
  );
  let denied = Allow(AtomicUsize::new(97));
  assert_eq!(
    f.handle
      .lookup(
        &f.ctx,
        &request(from, to),
        &denied,
        &Race(&f),
        |_| panic!("revoked")
      )
      .await,
    Err(Code::AuditLookupDenied)
  );
}

#[tokio::test]
async fn encrypted_rename_deletion_and_retention() {
  let f = Fixture::new().await;
  let (state, _) = f.handle.state().await.unwrap();
  let from = state.current().unwrap().start;
  let identity = Identity {
    user: user(),
    since: from,
    login: "SyntheticLogin",
  };
  f.set(from);
  assert!(matches!(
    f.commit(grant()).await,
    Ok(Commit::Applied(_))
  ));
  let changed = f.advance(5).await;
  assert!(matches!(
    f.commit(Change::Rename(identity, "NewLogin")).await,
    Ok(Commit::Applied(_))
  ));
  let deleted = f.advance(30 * 86_400_000 - 5).await;
  let new = Identity {
    user: user(),
    login: "NewLogin",
    since: changed,
  };
  assert!(matches!(
    f.commit(Change::Delete(new)).await,
    Ok(Commit::Applied(_))
  ));
  assert_eq!(
    f.handle.deliver_once().await.unwrap().delivered,
    5
  );
  let protected = f
    .db
    .scan("logging/authority/v1/mapping/")
    .await
    .unwrap();
  assert_eq!(protected.len(), 2);
  for (path, bytes) in protected {
    assert!(!path.contains("Login"));
    assert!(!bytes.windows(5).any(|w| w == b"Login"));
    assert!(
      !bytes.windows(16).any(|w| w == user().0.as_bytes())
    );
  }
  f.advance(180 * 86_400_000 - 1).await;
  let mut query = request(from, deleted);
  query.subject.until = Some(changed);
  let (state, _) = f.handle.state().await.unwrap();
  assert!(
    f.handle
      .validate_identity(&state, &query)
      .await
      .unwrap()
      .is_some()
  );
  let auth = Allow(AtomicUsize::new(0));
  let mut count = 0;
  let result = f
    .handle
    .lookup(&f.ctx, &query, &auth, &*f.capture, |rows| {
      count += rows.len();
      Ok(())
    })
    .await;
  assert_eq!(result, Ok(LookupResult::Found));
  assert_eq!(count, 3);
  f.advance(1).await;
  query.approval.id = Uuid::now_v7();
  assert_eq!(
    f.handle
      .lookup(&f.ctx, &query, &auth, &*f.capture, |_| panic!(
        "expired"
      ))
      .await,
    Ok(LookupResult::Outside)
  );
  f.advance(1).await;
  f.handle.maintain().await.unwrap();
  assert!(
    f.db
      .scan("logging/authority/v1/mapping/")
      .await
      .unwrap()
      .is_empty()
  );
}

#[tokio::test]
async fn concurrent_reservation_does_not_replay_a_synced_row() {
  let f = Fixture::new().await;
  f.db.stop_ack.store(true, SeqCst);
  let (result, ()) =
    tokio::join!(f.handle.deliver_once(), async {
      f.db.entered.notified().await;
      f.db.stop_ack.store(false, SeqCst);
      // Rotation reserves independently of local business operations.
      // Change the shared ledger after the receipt read its old value.
      f.handle.rotate(Reason::Manual).await.unwrap();
      f.db.resume.notify_one();
    });
  assert_eq!(result.unwrap().delivered, 1);
  let pending = f.pending().await;
  assert_eq!(pending.len(), 1);
  assert_eq!(
    f.handle.deliver_once().await.unwrap().delivered,
    1
  );
  assert!(f.pending().await.is_empty());
  let delivered = f.capture.delivered.lock().unwrap();
  assert_eq!(delivered.len(), 2);
  assert_ne!(
    delivered[0].event_ref().id(),
    delivered[1].event_ref().id()
  );
  assert_eq!(
    delivered[1].event_ref().id(),
    pending[0].event_ref().id()
  );
}

#[tokio::test]
async fn stopped_after_sync_and_lost_ack() {
  let f = Fixture::new().await;
  f.db.stop_ack.store(true, SeqCst);
  tokio::select! {
    _ = f.handle.deliver_once() => panic!("delivery finished early"),
    _ = f.db.entered.notified() => {}
  }
  f.db.stop_ack.store(false, SeqCst);
  assert_eq!(f.pending().await.len(), 1);
  f.db.lose_ack.store(true, SeqCst);
  assert_eq!(
    f.handle.deliver_once().await.unwrap_err(),
    Code::DbResultUnknown
  );
  assert_eq!(
    f.handle.deliver_once().await.unwrap().delivered,
    0
  );
  let delivered = f.capture.delivered.lock().unwrap();
  assert_eq!(delivered.len(), 2);
  assert_eq!(delivered[0].full(), delivered[1].full());
}

#[tokio::test]
async fn key_permissions_and_emergency_stop() {
  use std::os::unix::fs::PermissionsExt;
  let f = Fixture::new().await;
  let dir = f.dir.path().join("log-keys");
  let path = dir.join("orphan");
  std::fs::set_permissions(
    &dir,
    std::fs::Permissions::from_mode(0o755),
  )
  .unwrap();
  assert_eq!(
    f.commit(grant()).await,
    Err(Code::AuditKeyFailed)
  );
  assert!(f.handle.rotate(Reason::Emergency).await.is_err());
  std::fs::set_permissions(
    &dir,
    std::fs::Permissions::from_mode(0o700),
  )
  .unwrap();
  assert!(f.commit(grant()).await.is_err());
  assert!(matches!(
    f.commit(revoke()).await,
    Ok(Commit::Applied(_))
  ));
  let (state, _) = f.handle.state().await.unwrap();
  assert!(state.current().unwrap().revoked);
  let id = state.current().unwrap().id;
  let active = dir.join(format!("actor-{}", id.as_str()));
  std::fs::hard_link(&active, &path).unwrap();
  assert!(f.handle.key(KeySlot::Actor(id)).await.is_err());
  std::fs::remove_file(&path).unwrap();
  std::fs::remove_file(&active).unwrap();
  std::os::unix::fs::symlink("missing", &active).unwrap();
  assert!(f.handle.key(KeySlot::Actor(id)).await.is_err());
}

#[tokio::test]
async fn expired_backlog_prevents_grants() {
  let f = Fixture::new().await;
  let (state, _) = f.handle.state().await.unwrap();
  let start = state.current().unwrap().start;
  f.set(
    Timestamp::from_millis(start.millis() + 211 * 86_400_000)
      .unwrap(),
  );
  assert!(f.commit(grant()).await.is_err());
  assert_eq!(
    f.commit(revoke()).await,
    Ok(Commit::AppliedWithGap)
  );
  let report = f.handle.deliver_once().await.unwrap();
  assert_eq!(report.expired, 1);
  assert!(f.capture.delivered.lock().unwrap().is_empty());
  assert_eq!(
    f.db
      .scan("logging/authority/v1/expired/")
      .await
      .unwrap()
      .len(),
    1
  );
  assert!(f.handle.check_gaps(start, start).await.is_err());
  assert!(matches!(
    f.commit(grant()).await,
    Ok(Commit::Applied(_))
  ));
}

#[tokio::test]
async fn live_assignment_allows_only_a_proven_subset() {
  let f = Fixture::new().await;
  let (state, _) = f.handle.state().await.unwrap();
  let before = state.current().unwrap().start;
  f.set(before);
  let mut query = request(before, before);
  assert_eq!(
    f.handle.validate_identity(&state, &query).await,
    Ok(None)
  );
  let registered = f.advance(1).await;
  assert!(matches!(
    f.commit(Change::Register(user(), "SyntheticLogin"))
      .await,
    Ok(Commit::Applied(_))
  ));
  let proof = f.advance(1).await;
  let (state, _) = f.handle.state().await.unwrap();
  let denied = Err(Code::AuditLookupDenied);
  assert_eq!(
    f.handle.validate_identity(&state, &query).await,
    denied
  );
  query.subject.at = proof;
  assert_eq!(
    f.handle.validate_identity(&state, &query).await,
    denied
  );
  let mut query = request(proof, proof);
  assert_eq!(
    f.handle.validate_identity(&state, &query).await,
    Ok(None)
  );
  query.from = registered;
  assert_eq!(
    f.handle.validate_identity(&state, &query).await,
    denied
  );
  query.subject.identity.since = registered;
  assert_eq!(
    f.handle.validate_identity(&state, &query).await,
    Ok(None)
  );
  query.subject.identity.login = "AnotherLogin";
  assert_eq!(
    f.handle.validate_identity(&state, &query).await,
    denied
  );
  query.subject.identity.login = "SyntheticLogin";
  query.subject.at =
    Timestamp::from_millis(proof.millis() + 1).unwrap();
  assert_eq!(
    f.handle.validate_identity(&state, &query).await,
    denied
  );
  query.subject.at = proof;
  query.subject.identity.user =
    VerifiedUser::new(Uuid::from_u128(42)).unwrap();
  assert_eq!(
    f.handle.validate_identity(&state, &query).await,
    denied
  );
}

#[tokio::test]
async fn reused_login_conflict_and_tampering() {
  let f = Fixture::new().await;
  let (state, _) = f.handle.state().await.unwrap();
  let from = state.current().unwrap().start;
  let old = Identity {
    user: user(),
    login: "SyntheticLogin",
    since: from,
  };
  f.set(from);
  let deleted = f.advance(1).await;
  assert!(matches!(
    f.commit(Change::Delete(old)).await,
    Ok(Commit::Applied(_))
  ));
  let new = VerifiedUser::new(Uuid::from_u128(42)).unwrap();
  let registered = f.advance(1).await;
  assert!(matches!(
    f.commit(Change::Register(new, old.login)).await,
    Ok(Commit::Applied(_))
  ));
  let (state, _) = f.handle.state().await.unwrap();
  let mut query = request(from, deleted);
  query.subject.until = Some(deleted);
  query.subject.identity.user = new;
  assert_eq!(
    f.handle.validate_identity(&state, &query).await,
    Err(Code::AuditLookupDenied)
  );
  query.subject.identity.user = user();
  query.subject.at = registered;
  assert_eq!(
    f.handle.validate_identity(&state, &query).await,
    Err(Code::AuditLookupDenied)
  );
  query.subject.at = from;
  query.subject.identity.login = "syntheticlogin";
  assert_eq!(
    f.handle.validate_identity(&state, &query).await,
    Err(Code::AuditExpired)
  );
  query.subject.identity.login = old.login;
  let (path, mut raw) = f
    .db
    .scan("logging/authority/v1/mapping/")
    .await
    .unwrap()
    .remove(0);
  raw[17] ^= 1;
  f.db.rows.lock().unwrap().insert(path, raw);
  assert_eq!(
    f.handle.validate_identity(&state, &query).await,
    Err(Code::AuditIntegrity)
  );
}

fn lookup_error(items: &[Prepared], code: Code) {
  let mut stops = items.iter().filter(|item| {
    let row = item.record();
    row.event == Event::AuditLookup
      && row.stage == Some(Stage::Stop)
      && row.code == Some(code)
  });
  let item = stops.next().unwrap();
  assert!(stops.next().is_none());
  let row = item.record();
  assert_eq!(row.level, Level::Error);
  assert_eq!(row.outcome, Some(Outcome::Failure));
  assert!(row.actor_hash.is_none() && row.key_id.is_none());
  let summary =
    Record::from_line(item.summary().unwrap()).unwrap();
  assert_eq!(row.log_event_id, summary.log_event_id);
  assert_eq!(summary.code, Some(code));
  assert!(
    summary.actor_hash.is_none() && summary.key_id.is_none()
  );
  assert!(summary.refs.is_none() && summary.count.is_none());
}

#[tokio::test]
async fn lookup_start_distinguishes_database_errors_from_denials()
 {
  let f = Fixture::new().await;
  let from = f
    .handle
    .state()
    .await
    .unwrap()
    .0
    .current()
    .unwrap()
    .start;
  let query = request(from, f.advance(1).await);
  let check = |n| Allow(AtomicUsize::new(n));
  f.db.fail.store(true, SeqCst);
  for (n, code) in
    [(100, Code::AuditLookupDenied), (0, Code::DbUnavailable)]
  {
    assert_eq!(
      f.handle
        .lookup(
          &f.ctx,
          &query,
          &check(n),
          &*f.capture,
          |_| panic!("unavailable")
        )
        .await,
      Err(code)
    );
  }
  let observed = f.capture.observed.lock().unwrap();
  assert_eq!(observed.len(), 2);
  assert_eq!(observed[0].record().level, Level::Warn);
  assert_eq!(
    observed[0].record().outcome,
    Some(Outcome::Denied)
  );
  assert!(observed[0].summary().is_none());
  lookup_error(&observed, Code::DbUnavailable);
}

#[tokio::test]
async fn page_recheck_and_missing_destination() {
  let f = Fixture::new().await;
  let (state, _) = f.handle.state().await.unwrap();
  let from = state.current().unwrap().start;
  for _ in 0..101 {
    assert!(matches!(
      f.commit(grant()).await,
      Ok(Commit::Applied(_))
    ));
  }
  let to = f.advance(1).await;
  let mut pages = Vec::new();
  let auth = Allow(AtomicUsize::new(0));
  let result = f
    .handle
    .lookup(
      &f.ctx,
      &request(from, to),
      &auth,
      &*f.capture,
      |page| {
        pages.push(page.len());
        auth.0.store(100, SeqCst);
        Ok(())
      },
    )
    .await;
  assert_eq!(result, Err(Code::AuditLookupDenied));
  assert_eq!(pages, vec![100]);
  {
    let observed = f.capture.observed.lock().unwrap();
    assert_eq!(observed.len(), 1);
    let row = observed[0].record();
    assert_eq!(row.event, Event::SecurityOperation);
    assert_eq!(row.operation, Some(Operation::AccessCheck));
    assert_eq!(row.stage, Some(Stage::Release));
    assert_eq!(row.level, Level::Warn);
    assert_eq!(row.outcome, Some(Outcome::Denied));
    assert_eq!(row.code, Some(Code::AuditLookupDenied));
    assert!(observed[0].summary().is_none());
  }
  let auth = Allow(AtomicUsize::new(0));
  struct Missing;
  #[async_trait::async_trait]
  impl Archive for Missing {
    fn check_lease(&self) -> Result<()> {
      Ok(())
    }
    async fn read(
      &self,
      _: DestinationId,
      _: u64,
      _: Timestamp,
      _: Timestamp,
      _: &mut Visit<'_>,
    ) -> Result<()> {
      Err(Code::LogIo)
    }
  }
  assert_eq!(
    f.handle
      .lookup(
        &f.ctx,
        &request(from, to),
        &auth,
        &Missing,
        |_| panic!("missing")
      )
      .await,
    Ok(LookupResult::Incomplete)
  );
  lookup_error(&f.pending().await, Code::LogIo);
}

#[tokio::test]
async fn shared_key_store_and_delivery_owner() {
  let f = Fixture::new().await;
  let site = DestinationId::generate().unwrap();
  let other = AuditHandle::open_with(
    f.db.clone(),
    f.ctx.logger().clone(),
    Arc::new(keys::FileKeys::new(f.dir.path())),
    Some(site),
    Limits::default(),
  )
  .await
  .unwrap();
  let (state, _) = other.state().await.unwrap();
  assert_eq!(state.sites.len(), 2);
  assert_eq!(state.generations.len(), 1);
  let from = state.current().unwrap().start;
  assert!(matches!(
    other.commit(&f.ctx, business(), None, grant()).await,
    Ok(Commit::Applied(_))
  ));
  let query = request(from, other.now().unwrap());
  let auth = Allow(AtomicUsize::new(0));
  assert_eq!(
    f.handle
      .lookup(&f.ctx, &query, &auth, &*f.capture, |rows| {
        assert_eq!(rows.len(), 1);
        Ok(())
      })
      .await,
    Ok(LookupResult::Found)
  );
  assert_eq!(other.deliver_once().await.unwrap().delivered, 1);
  assert_eq!(
    f.handle.deliver_once().await.unwrap().delivered,
    3
  );
}

#[tokio::test]
async fn one_shot_archives_compare_all_sites_before_disclosure()
{
  struct Sites {
    rows: HashMap<DestinationId, Prepared>,
    visited: Mutex<Vec<DestinationId>>,
  }

  #[async_trait::async_trait]
  impl Archive for Sites {
    fn check_lease(&self) -> Result<()> {
      Ok(())
    }

    async fn read(
      &self,
      site: DestinationId,
      _: u64,
      _: Timestamp,
      _: Timestamp,
      visit: &mut Visit<'_>,
    ) -> Result<()> {
      let mut visited = self.visited.lock().unwrap();
      if visited.contains(&site) {
        return Err(Code::AuditUnavailable);
      }
      visited.push(site);
      let item =
        self.rows.get(&site).ok_or(Code::AuditUnavailable)?;
      visit(item.record().file_name(), item.full())
    }
  }

  let f = Fixture::new().await;
  let first = f.handle.destination().unwrap();
  let second = DestinationId::generate().unwrap();
  let _other = AuditHandle::open_with(
    f.db.clone(),
    f.ctx.logger().clone(),
    Arc::new(keys::FileKeys::new(f.dir.path())),
    Some(second),
    Limits::default(),
  )
  .await
  .unwrap();
  let Ok(Commit::Applied(id)) = f.commit(grant()).await else {
    panic!("reservation failed");
  };
  f.handle.deliver_once().await.unwrap();
  let original = f
    .capture
    .delivered
    .lock()
    .unwrap()
    .iter()
    .find(|item| item.event_ref() == id)
    .unwrap()
    .clone();
  let at = original.record().timestamp;
  let mut different = original.record().clone();
  let other = VerifiedUser::new(Uuid::from_u128(42)).unwrap();
  let key = f
    .handle
    .key(KeySlot::Actor(different.key_id.unwrap()))
    .await
    .unwrap();
  different.actor_hash = Some(key.actor(other).unwrap());
  let auth = Allow(AtomicUsize::new(0));
  for copy in [
    original.clone(),
    Prepared::from_record(different).unwrap(),
  ] {
    let archive = Sites {
      rows: HashMap::from([
        (first, original.clone()),
        (second, copy.clone()),
      ]),
      visited: Mutex::new(Vec::new()),
    };
    let mut count = 0;
    let result = f
      .handle
      .lookup(
        &f.ctx,
        &request(at, at),
        &auth,
        &archive,
        |page| {
          count += page.len();
          Ok(())
        },
      )
      .await;
    assert_eq!(archive.visited.lock().unwrap().len(), 2);
    if copy.record() == original.record() {
      assert_eq!(result, Ok(LookupResult::Found));
      assert_eq!(count, 1);
    } else {
      assert_eq!(result, Ok(LookupResult::Incomplete));
      assert_eq!(count, 0);
    }
  }
}

#[tokio::test]
async fn rotate_between_reserving_and_committing() {
  let f = Fixture::new().await;
  f.db.stop_commit.store(true, SeqCst);
  let mut business = business();
  business.writes[0].1 = Some(vec![42]);
  let request = f.handle.commit(
    &f.ctx,
    business,
    None,
    Change::Grant(Operation::OauthConsent, user()),
  );
  tokio::pin!(request);
  tokio::select! {
    _ = f.db.entered.notified() => {}
    _ = &mut request => panic!("unexpected early commit"),
  }
  assert!(f.db.get("auth/value").await.unwrap().is_none());
  let current = f.handle.rotate(Reason::Manual).await.unwrap();
  f.db.resume.notify_one();
  let Commit::Applied(id) = request.await.unwrap() else {
    panic!("commit")
  };
  let rows = f.pending().await;
  let row = rows
    .iter()
    .find(|r| r.event_ref() == id)
    .unwrap()
    .record();
  assert_eq!(row.key_id, Some(current));
  assert_eq!(
    f.db.get("auth/value").await.unwrap(),
    Some(vec![42])
  );
  assert_eq!(rows.len(), 3);
}

#[tokio::test]
async fn authority_boundary_and_redaction() {
  let f = Fixture::new().await;
  let content = Logger::new(
    Service::Content,
    LoggingSettings::for_service(Service::Content),
    f.capture.clone(),
  )
  .unwrap();
  assert!(
    AuditHandle::open(f.db.clone(), content, f.dir.path())
      .await
      .is_err()
  );
  assert!(
    f.commit(Change::Revoke(Operation::PatIssue, None))
      .await
      .is_err()
  );
  assert!(
    f.commit(Change::Grant(Operation::AccessCheck, user()))
      .await
      .is_err()
  );
  assert!(
    f.commit(Change::Revoke(
      Operation::OauthReuse,
      Some(user())
    ))
    .await
    .is_err()
  );
  let ctx = f.ctx.clone().restrict();
  assert!(
    f.handle
      .commit(&ctx, business(), None, grant())
      .await
      .is_err()
  );
  let mut batch = business();
  batch.writes[0].0 = STATE.into();
  assert!(
    f.handle
      .commit(&f.ctx, batch, None, grant())
      .await
      .is_err()
  );
  assert!(matches!(
    f.commit(Change::Token(Operation::OauthRefresh)).await,
    Ok(Commit::Applied(_))
  ));
  assert!(matches!(
    f.commit(Change::Revoke(Operation::OauthReuse, None))
      .await,
    Ok(Commit::Applied(_))
  ));
  let rows = f.pending().await;
  assert_eq!(rows.len(), 3);
  for r in rows {
    assert!(r.record().actor_hash.is_none());
    assert!(
      !r.full().windows(16).any(|w| w == user().0.as_bytes())
    );
    assert!(
      !r.full().windows(14).any(|w| w == b"SyntheticLogin")
    );
  }
}

#[tokio::test]
async fn rate_and_byte_limits() {
  let f = Fixture::new().await;
  let from = f
    .handle
    .state()
    .await
    .unwrap()
    .0
    .current()
    .unwrap()
    .start;
  let auth = Allow(AtomicUsize::new(0));
  for _ in 0..5 {
    let result = f
      .handle
      .lookup(
        &f.ctx,
        &request(from, from),
        &auth,
        &*f.capture,
        |_| panic!("empty"),
      )
      .await;
    assert_eq!(result, Ok(LookupResult::Empty));
  }
  assert_eq!(
    f.handle
      .lookup(
        &f.ctx,
        &request(from, from),
        &auth,
        &*f.capture,
        |_| panic!("rate")
      )
      .await,
    Err(Code::RateLimited)
  );
  let f = Fixture::new().await;
  let size = f
    .db
    .scan(&outbox::prefix(f.handle.destination().unwrap()))
    .await
    .unwrap()[0]
    .1
    .len();
  let f = Fixture::with_limits(Limits {
    normal_bytes: size as u64,
    reserve_bytes: 1,
    ..Limits::default()
  })
  .await;
  assert_eq!(f.commit(grant()).await, Err(Code::AuditBacklog));
  assert_eq!(
    f.commit(revoke()).await,
    Ok(Commit::AppliedWithGap)
  );
}

#[tokio::test]
async fn replaced_key_directory_or_ancestor_is_never_followed()
{
  use std::os::unix::fs::{PermissionsExt, symlink};
  let f = Fixture::new().await;
  let data = f.dir.path();
  let path = data.join("log-keys");
  let pin = data.join("moved");
  std::fs::rename(&path, &pin).unwrap();
  std::fs::create_dir(&path).unwrap();
  std::fs::set_permissions(
    &path,
    std::fs::Permissions::from_mode(0o700),
  )
  .unwrap();
  assert_eq!(
    f.commit(grant()).await,
    Err(Code::AuditKeyFailed)
  );
  assert!(f.handle.rotate(Reason::Scheduled).await.is_err());
  assert!(std::fs::read_dir(&path).unwrap().next().is_none());
  std::fs::remove_dir(&path).unwrap();
  std::fs::rename(&pin, &path).unwrap();
  let tmp = tempfile::tempdir().unwrap();
  let alias = tmp.path().join("alias");
  symlink(data.parent().unwrap(), &alias).unwrap();
  let keys =
    keys::FileKeys::new(&alias.join(data.file_name().unwrap()));
  assert!(keys.lock().await.is_err());
}

fn private_temp() -> TempDir {
  use std::os::unix::fs::PermissionsExt;
  let dir = tempfile::tempdir().unwrap();
  std::fs::set_permissions(
    dir.path(),
    std::fs::Permissions::from_mode(0o700),
  )
  .unwrap();
  dir
}

fn open_writer(log: &TempDir, data: &TempDir) -> Writer {
  Writer::open(
    Service::Authority,
    LoggingSettings::for_service(Service::Authority),
    log.path(),
    data.path(),
  )
  .unwrap()
}

async fn local_audit(
  log: &TempDir,
  data: &TempDir,
) -> (Writer, AuditHandle) {
  let writer = open_writer(log, data);
  let audit = AuditHandle::open(
    Arc::new(Db::default()),
    writer.logger(),
    data.path(),
  )
  .await
  .unwrap();
  (writer, audit)
}

#[tokio::test]
async fn local_archive_merges_both_sources_and_requires_its_writer()
 {
  let log = private_temp();
  let data = private_temp();
  let (writer, audit) = local_audit(&log, &data).await;
  let ctx = writer.logger().root().unwrap();
  let from =
    audit.state().await.unwrap().0.current().unwrap().start;
  assert!(matches!(
    audit.commit(&ctx, business(), None, grant()).await,
    Ok(Commit::Applied(_))
  ));
  audit.deliver_once().await.unwrap();
  assert!(
    audit
      .snapshot(
        audit.destination().unwrap(),
        &mut Batch::default()
      )
      .await
      .unwrap()
      .is_empty()
  );
  assert!(matches!(
    audit.commit(&ctx, business(), None, grant()).await,
    Ok(Commit::Applied(_))
  ));
  let query = request(from, audit.now().unwrap());
  let auth = Allow(AtomicUsize::new(0));
  let wrong_log = private_temp();
  let wrong_data = private_temp();
  let other = open_writer(&wrong_log, &wrong_data);
  assert_eq!(
    audit
      .lookup_local(&ctx, &query, &auth, &other, |_| panic!(
        "wrong writer"
      ))
      .await,
    Err(Code::AuditUnavailable)
  );
  other
    .shutdown(std::time::Duration::from_secs(5))
    .await
    .unwrap();
  let mut pages = Vec::new();
  let result = audit
    .lookup_local(&ctx, &query, &auth, &writer, |rows| {
      pages.extend_from_slice(rows);
      Ok(())
    })
    .await;
  assert_eq!(result, Ok(LookupResult::Found));
  assert_eq!(pages.len(), 2);
  assert!(pages[0].log_event_id != pages[1].log_event_id);
  assert!(pages.iter().all(|r| r.key_id.is_none()
    && r.actor_hash.is_none()
    && r.refs.is_none()));
  audit.deliver_once().await.unwrap();
  // A modified last segment invalidates the entire disclosure.
  let path = log.path().join("user_security_ops.log");
  let f = std::fs::OpenOptions::new()
    .append(true)
    .open(path)
    .unwrap();
  std::io::Write::write_all(&mut &f, b"{}").unwrap();
  let query = request(from, audit.now().unwrap());
  assert_eq!(
    audit
      .lookup_local(&ctx, &query, &auth, &writer, |_| panic!(
        "incomplete"
      ))
      .await,
    Ok(LookupResult::Incomplete)
  );
  let _ =
    writer.shutdown(std::time::Duration::from_secs(5)).await;
}

#[tokio::test]
async fn local_lookup_rejects_excluded_copies_of_a_match() {
  enum Conflict {
    Earlier,
    OtherActor,
    OtherFile,
    Reservation,
  }
  for conflict in [
    Conflict::Earlier,
    Conflict::OtherActor,
    Conflict::OtherFile,
    Conflict::Reservation,
  ] {
    let log = private_temp();
    let data = private_temp();
    let (writer, audit) = local_audit(&log, &data).await;
    let logger = writer.logger();
    let ctx = logger.root().unwrap();
    let other = VerifiedUser::new(Uuid::from_u128(42)).unwrap();
    let subject = if matches!(conflict, Conflict::Reservation) {
      other
    } else {
      user()
    };
    let change = Change::Grant(Operation::LoginFinish, subject);
    let Ok(Commit::Applied(id)) =
      audit.commit(&ctx, business(), None, change).await
    else {
      panic!("reservation failed");
    };
    let pending = audit
      .snapshot(
        audit.destination().unwrap(),
        &mut Batch::default(),
      )
      .await
      .unwrap();
    let row = pending
      .iter()
      .find(|item| item.event_ref() == id)
      .unwrap()
      .record();
    let at = row.timestamp;
    let mut copy = row.clone();
    let key = audit
      .key(KeySlot::Actor(row.key_id.unwrap()))
      .await
      .unwrap();
    match conflict {
      Conflict::Earlier => {
        copy.timestamp =
          Timestamp::from_millis(at.millis() - 1).unwrap();
      }
      Conflict::OtherActor => {
        copy.actor_hash = Some(key.actor(other).unwrap());
      }
      Conflict::OtherFile => {
        copy.category = Category::UserImportantOps;
        copy.event = Event::AccountOperation;
        copy.operation = Some(Operation::AccountProfile);
      }
      Conflict::Reservation => {
        copy.actor_hash = Some(key.actor(user()).unwrap());
      }
    }
    logger
      .deliver(Prepared::from_record(copy).unwrap())
      .await
      .unwrap();
    if !matches!(conflict, Conflict::Reservation) {
      // Remove the pending match. The first file copy may
      // have been excluded before this ID was selected.
      audit.deliver_once().await.unwrap();
    }
    let auth = Allow(AtomicUsize::new(0));
    let result = audit
      .lookup_local(
        &ctx,
        &request(at, at),
        &auth,
        &writer,
        |_| panic!("conflicting copy disclosed"),
      )
      .await;
    assert_eq!(result, Ok(LookupResult::Incomplete));
    writer
      .shutdown(std::time::Duration::from_secs(5))
      .await
      .unwrap();
  }
}

async fn large_originals(
  writer: &Writer,
  audit: &AuditHandle,
) -> (Timestamp, [LogEventId; 2], VerifiedUser) {
  let logger = writer.logger();
  let ctx = logger.root().unwrap();
  let state = audit.state().await.unwrap().0;
  let generation = state.current().unwrap();
  let key =
    audit.key(KeySlot::Actor(generation.id)).await.unwrap();
  let at = generation.start;
  let mut row = ctx
    .event(Event::SecurityOperation, Level::Info)
    .operation(Operation::LoginFinish)
    .outcome(Outcome::Success)
    .build()
    .unwrap();
  row.timestamp = at;
  row.key_id = Some(generation.id);
  row.actor_hash = Some(key.actor(user()).unwrap());
  row.log_event_id =
    "10000000000000000000000000000000".parse().unwrap();
  let first = Prepared::from_record(row.clone()).unwrap();
  logger.deliver(first.clone()).await.unwrap();
  let other = VerifiedUser::new(Uuid::from_u128(42)).unwrap();
  row.actor_hash = Some(key.actor(other).unwrap());
  let mut bytes = 0;
  for n in 1..=200_001 {
    row.log_event_id = format!("{n:032x}").parse().unwrap();
    let item = Prepared::from_record(row.clone()).unwrap();
    bytes += item.full().len();
    logger.deliver(item).await.unwrap();
  }
  assert!(bytes > 64 << 20);
  logger.deliver(first.clone()).await.unwrap();
  row.actor_hash = first.record().actor_hash;
  row.log_event_id =
    "ffffffffffffffffffffffffffffffff".parse().unwrap();
  let last = Prepared::from_record(row).unwrap();
  logger.deliver(last.clone()).await.unwrap();
  (
    at,
    [first.event_ref().id(), last.event_ref().id()],
    other,
  )
}

#[tokio::test]
#[ignore = "writes over 64 MiB of synthetic audit originals"]
async fn large_local_lookup() {
  let log = private_temp();
  let data = private_temp();
  let (writer, audit) = local_audit(&log, &data).await;
  let ctx = writer.logger().root().unwrap();
  let (at, expected, _) =
    large_originals(&writer, &audit).await;
  let query = request(at, at);
  let auth = Allow(AtomicUsize::new(0));
  let mut ids = Vec::new();
  let result = audit
    .lookup_local(&ctx, &query, &auth, &writer, |page| {
      for row in page {
        assert!(
          row.actor_hash.is_none() && row.key_id.is_none()
        );
        ids.push(row.log_event_id);
      }
      Ok(())
    })
    .await;
  assert_eq!(result, Ok(LookupResult::Found));
  assert_eq!(ids, expected);
  writer
    .shutdown(std::time::Duration::from_secs(5))
    .await
    .unwrap();
}

#[tokio::test]
#[ignore = "writes over 64 MiB of synthetic audit originals"]
async fn large_local_lookup_rejects_excess_candidates() {
  let log = private_temp();
  let data = private_temp();
  let (writer, audit) = local_audit(&log, &data).await;
  let ctx = writer.logger().root().unwrap();
  let (at, _, other) = large_originals(&writer, &audit).await;
  let mut query = request(at, at);
  query.subject.identity.user = other;
  let auth = Allow(AtomicUsize::new(0));
  let result = audit
    .lookup_local(&ctx, &query, &auth, &writer, |_| {
      panic!("partial disclosure")
    })
    .await;
  assert_eq!(result, Ok(LookupResult::Incomplete));
  let pending = audit
    .snapshot(
      audit.destination().unwrap(),
      &mut Batch::default(),
    )
    .await
    .unwrap();
  assert!(pending.iter().any(|item| {
    let row = item.record();
    row.event == Event::AuditLookup
      && row.stage == Some(Stage::Stop)
      && row.code == Some(Code::AuditBacklog)
  }));
  writer
    .shutdown(std::time::Duration::from_secs(5))
    .await
    .unwrap();
}

#[tokio::test]
async fn disclosure_rechecks_the_archive_hold_after_the_result_commit()
 {
  let f = Fixture::new().await;
  let from = f
    .handle
    .state()
    .await
    .unwrap()
    .0
    .current()
    .unwrap()
    .start;
  assert!(matches!(
    f.commit(grant()).await,
    Ok(Commit::Applied(_))
  ));
  let query = request(from, f.handle.now().unwrap());
  let auth = Allow(AtomicUsize::new(0));
  struct Expiring(AtomicUsize);
  #[async_trait::async_trait]
  impl Archive for Expiring {
    async fn read(
      &self,
      _: DestinationId,
      _: u64,
      _: Timestamp,
      _: Timestamp,
      _: &mut Visit<'_>,
    ) -> Result<()> {
      Ok(())
    }
    fn check_lease(&self) -> Result<()> {
      if self.0.fetch_add(1, SeqCst) == 0 {
        Ok(())
      } else {
        Err(Code::AuditUnavailable)
      }
    }
  }
  let archive = Expiring(AtomicUsize::new(0));
  let reply = f
    .handle
    .lookup(&f.ctx, &query, &auth, &archive, |_| {
      panic!("expired")
    })
    .await;
  assert_eq!(reply, Err(Code::AuditUnavailable));
  assert_eq!(archive.0.load(SeqCst), 2);
  let observed = f.capture.observed.lock().unwrap();
  assert_eq!(observed.len(), 1);
  let row = observed[0].record();
  assert_eq!(row.event, Event::SecurityOperation);
  assert_eq!(row.operation, Some(Operation::AccessCheck));
  assert_eq!(row.stage, Some(Stage::Release));
  assert_eq!(row.level, Level::Error);
  assert_eq!(row.outcome, Some(Outcome::Failure));
  assert_eq!(row.code, Some(Code::AuditUnavailable));
  let summary =
    Record::from_line(observed[0].summary().unwrap()).unwrap();
  assert_eq!(row.log_event_id, summary.log_event_id);
}

#[tokio::test]
async fn changed_retention_checks_every_period_and_cannot_revive_expired_history()
 {
  let f = Fixture::new().await;
  let long = f.long_retention().await;
  let ctx = long.0.logger.root().unwrap();
  assert!(matches!(
    long.commit(&ctx, business(), None, grant()).await,
    Ok(Commit::Applied(_))
  ));
  let old = long
    .snapshot(
      long.destination().unwrap(),
      &mut Batch::default(),
    )
    .await
    .unwrap()
    .into_iter()
    .find(|r| {
      r.record().operation == Some(Operation::LoginFinish)
    })
    .unwrap()
    .record()
    .timestamp;
  // Restart on a distinct millisecond with the default 210 days,
  // before delivering the existing long-lived reservation.
  tokio::time::sleep(std::time::Duration::from_millis(2)).await;
  let short = f.reopen().await;
  let start = short.state().await.unwrap().0.stamp;
  assert!(start > old);
  short.deliver_once().await.unwrap();
  assert!(f.capture.delivered.lock().unwrap().iter().any(
    |r| r.record().operation == Some(Operation::LoginFinish)
      && r.audit_deadline().is_some_and(
        |end| end.millis() >= old.millis() + 365 * 86_400_000
      )
  ));
  assert!(matches!(
    short.commit(&f.ctx, business(), None, grant()).await,
    Ok(Commit::Applied(_))
  ));
  short.deliver_once().await.unwrap();
  let new = f
    .capture
    .delivered
    .lock()
    .unwrap()
    .iter()
    .find(|r| {
      r.record().timestamp >= start
        && r.record().operation == Some(Operation::LoginFinish)
    })
    .unwrap()
    .record()
    .timestamp;
  // The short-lived original has been pruned from the archive.
  f.capture
    .delivered
    .lock()
    .unwrap()
    .retain(|r| r.record().timestamp < start);
  let later =
    Timestamp::from_millis(new.millis() + 220 * 86_400_000)
      .unwrap();
  short.0.clock.store(later.millis(), SeqCst);
  let auth = Allow(AtomicUsize::new(0));
  let mut count = 0;
  assert_eq!(
    short
      .lookup(
        &f.ctx,
        &request(old, old),
        &auth,
        &*f.capture,
        |rows| {
          count += rows.len();
          Ok(())
        }
      )
      .await,
    Ok(LookupResult::Found)
  );
  assert_eq!(count, 1);
  for from in [new, old] {
    assert_eq!(
      short
        .lookup(
          &f.ctx,
          &request(from, new),
          &auth,
          &*f.capture,
          |_| panic!("expired")
        )
        .await,
      Ok(LookupResult::Outside)
    );
  }
  let (mut state, _) = short.state().await.unwrap();
  let boundary =
    Timestamp::from_millis(later.millis() - 210 * 86_400_000)
      .unwrap();
  let live =
    Timestamp::from_millis(boundary.millis() + 1).unwrap();
  state.change_retention(later, 365 * DAY).unwrap();
  let state: keys::State =
    decode(&encode(&state).unwrap()).unwrap();
  state.validate().unwrap();
  assert_eq!(
    state.check_coverage(old, new, later),
    Err(Code::AuditExpired)
  );
  assert_eq!(
    state.check_coverage(boundary, later, later),
    Err(Code::AuditExpired)
  );
  let tomorrow =
    Timestamp::from_millis(later.millis() + 86_400_000)
      .unwrap();
  assert!(state.check_coverage(live, later, tomorrow).is_ok());
}

#[tokio::test]
async fn retention_change_fences_an_unsynchronized_issuer() {
  let f = Fixture::new().await;
  let first = f.long_retention().await;
  let ctx = first.0.logger.root().unwrap();
  let site = DestinationId::generate().unwrap();
  let open = |logger: Logger| {
    AuditHandle::open_with(
      f.db.clone(),
      logger,
      Arc::new(keys::FileKeys::new(f.dir.path())),
      Some(site),
      Limits::default(),
    )
  };
  let second = open(first.0.logger.clone()).await.unwrap();
  assert!(matches!(
    first.commit(&ctx, business(), None, grant()).await,
    Ok(Commit::Applied(_))
  ));
  let before = first
    .snapshot(
      first.destination().unwrap(),
      &mut Batch::default(),
    )
    .await
    .unwrap();
  let old = before
    .iter()
    .find(|r| {
      r.record().operation == Some(Operation::LoginFinish)
    })
    .unwrap()
    .record()
    .timestamp;
  drop(second);
  let second = open(f.ctx.logger().clone()).await.unwrap();
  assert!(second.state().await.is_ok());
  assert!(matches!(
    first.commit(&ctx, business(), None, grant()).await,
    Err(Code::AuditUnavailable)
  ));
  assert_eq!(
    first.deliver_once().await.unwrap_err(),
    Code::AuditUnavailable
  );
  let synced = f.reopen().await;
  let state = synced.state().await.unwrap().0;
  assert_eq!(state.retention_at(old), 365 * DAY);
  assert_eq!(state.retention_at(state.stamp), 210 * DAY);
  assert_eq!(
    synced.deliver_once().await.unwrap().delivered,
    before.len()
  );
  assert!(matches!(
    synced.commit(&f.ctx, business(), None, grant()).await,
    Ok(Commit::Applied(_))
  ));
  let extended = open(first.0.logger.clone()).await.unwrap();
  let next = extended.state().await.unwrap().0;
  assert_eq!(next.retention_at(old), 365 * DAY);
  assert_eq!(next.retention_at(state.stamp), 210 * DAY);
  assert_eq!(next.retention_at(next.stamp), 365 * DAY);
  assert!(matches!(
    synced.state().await,
    Err(Code::AuditUnavailable)
  ));
}

#[tokio::test]
async fn retention_change_keeps_old_gaps_and_expires_new_reservations()
 {
  let f = Fixture::new().await;
  let long = f.long_retention().await;
  let ctx = long.0.logger.root().unwrap();
  long.deliver_once().await.unwrap();
  assert!(matches!(
    long.commit(&ctx, business(), None, grant()).await,
    Ok(Commit::Applied(_))
  ));
  let site = long.destination().unwrap();
  let old = long
    .snapshot(site, &mut Batch::default())
    .await
    .unwrap()[0]
    .record()
    .timestamp;
  let (path, _) = f
    .db
    .scan(&outbox::prefix(site))
    .await
    .unwrap()
    .remove(0);
  let short = f.reopen().await;
  // Keep the two events on different UTC days so expiry of the new
  // reservation cannot accidentally mask the missing old record.
  short
    .0
    .clock
    .store(old.millis() + 2 * 86_400_000, SeqCst);
  assert!(matches!(
    short.commit(&f.ctx, business(), None, grant()).await,
    Ok(Commit::Applied(_))
  ));
  f.db
    .rows
    .lock()
    .unwrap()
    .insert(path, b"corrupt".to_vec());
  short
    .0
    .clock
    .store(old.millis() + 220 * 86_400_000, SeqCst);
  let report = short.deliver_once().await.unwrap();
  assert_eq!(
    (report.expired, report.isolated, report.delivered),
    (1, 1, 0)
  );
  assert_eq!(
    short
      .lookup(
        &f.ctx,
        &request(old, old),
        &Allow(AtomicUsize::new(0)),
        &*f.capture,
        |_| panic!("incomplete")
      )
      .await,
    Ok(LookupResult::Incomplete)
  );
}
