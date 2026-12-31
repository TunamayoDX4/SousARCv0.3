//! Exit without destructors at the edges of real Fjall and PostgreSQL commits.
//! The only intercepted transactions are the synthetic account creation
//! and removal of its pending delivery. Initial key setup is complete.
use super::*;
use sousarc_log_checks::capture_command;
use sousarc_store::{SharedStore, Store};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::{
  process::Command,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
  },
};

const CHILD: &str = "SOUSARC_LOG_RESTART_FIXTURE";
const POINT: &str = "SOUSARC_LOG_RESTART_POINT";
const EXIT: i32 = 73;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Point {
  BeforeCommit,
  AfterCommit,
  BeforeAck,
  AfterAck,
}

struct Halt {
  store: SharedStore,
  point: Point,
  armed: AtomicBool,
}

#[async_trait::async_trait]
impl Store for Halt {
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
    expires_at: Option<u64>,
  ) -> anyhow::Result<bool> {
    let armed = self.armed.load(Ordering::Acquire);
    let business = armed
      && batch
        .writes
        .iter()
        .any(|(key, _)| key.starts_with("auth/"));
    let ack = armed
      && batch.writes.iter().any(|(key, data)| {
        key.starts_with(PENDING) && data.is_none()
      });
    if business && self.point == Point::BeforeCommit
      || ack && self.point == Point::BeforeAck
    {
      halt();
    }
    let committed =
      self.store.commit_before(batch, expires_at).await?;
    if committed
      && (business && self.point == Point::AfterCommit
        || ack && self.point == Point::AfterAck)
    {
      halt();
    }
    Ok(committed)
  }
}

fn halt() -> ! {
  std::process::exit(EXIT)
}

async fn child(
  root: &Path,
  point: Point,
  input: &Canaries,
  backend: Driver,
) {
  let paths = Paths::new(root, AUTH);
  let writer = paths.writer();
  let logger = writer.logger();
  let opened = open_store(&paths, &logger, backend).await;
  let stop = Arc::new(Halt {
    store: opened.store.clone(),
    point,
    armed: AtomicBool::new(false),
  });
  let audit = AuditHandle::open(
    stop.clone(),
    logger.clone(),
    &paths.data,
  )
  .await
  .unwrap();
  // Only the first start creates a key and reserves its rotation.
  assert_eq!(
    audit.deliver_once().await.unwrap().delivered,
    usize::from(point == Point::BeforeCommit)
  );
  stop.armed.store(true, Ordering::Release);
  let ctx = logger.root().unwrap();
  let change = Change::Register(
    VerifiedUser::new(uuid(input)).unwrap(),
    value(input, "login"),
  );
  assert!(matches!(
    ctx
      .clone()
      .scope(audit.commit(
        &ctx,
        business(input, "restart"),
        None,
        change
      ))
      .await,
    Ok(Commit::Applied(_))
  ));
  let _ = audit.deliver_once().await;
  panic!("child missed the requested transaction boundary")
}

async fn verify(
  root: &Path,
  point: Point,
  input: &Canaries,
  backend: Driver,
  previous: &mut Vec<Record>,
  secrets: &Secrets,
) {
  let paths = Paths::new(root, AUTH);
  let writer = paths.writer();
  let logger = writer.logger();
  let opened = open_store(&paths, &logger, backend).await;
  let applied = point != Point::BeforeCommit;
  let (key, data) =
    business(input, "restart").writes.pop().unwrap();
  let Ok(saved) = opened.store.get(&key).await else {
    panic!("business row unreadable")
  };
  assert!(saved == if applied { data } else { None });
  let audit = AuditHandle::open(
    opened.store.clone(),
    logger,
    &paths.data,
  )
  .await
  .unwrap();
  let queued = usize::from(matches!(
    point,
    Point::AfterCommit | Point::BeforeAck
  ));
  assert!(
    opened
      .store
      .scan(PENDING)
      .await
      .is_ok_and(|rows| rows.len() == queued)
  );
  assert_eq!(
    audit.deliver_once().await.unwrap().delivered,
    queued
  );
  assert_eq!(audit.deliver_once().await.unwrap().delivered, 0);
  drop(audit);
  close(opened, writer).await;
  let captured = paths.capture(secrets);
  let all = paths.records(&captured, secrets);
  let rows: Vec<_> = all
    .into_iter()
    .filter(|r| r.operation == Some(Operation::AccountCreate))
    .collect();
  assert!(rows.starts_with(previous));
  let facts = &rows[previous.len()..];
  assert_eq!(
    facts.len(),
    usize::from(applied)
      + usize::from(point == Point::BeforeAck)
  );
  assert!(facts.windows(2).all(|pair| pair[0] == pair[1]));
  let unique = |events: &[Record]| {
    events
      .iter()
      .map(|row| row.log_event_id)
      .collect::<std::collections::BTreeSet<_>>()
      .len()
  };
  let distinct = unique(&rows);
  assert_eq!(distinct, unique(previous) + usize::from(applied));
  *previous = rows;
  let mut view = reader(
    root,
    Query {
      events: vec![Event::AccountOperation],
      ..Query::default()
    },
  );
  let progress = view.scan().unwrap();
  assert_eq!(
    (progress.matches, progress.issue_count),
    (distinct, 0)
  );
  let page = view.page(0, distinct).unwrap();
  for entry in page.rows {
    let mut deliveries = previous.iter().filter(|row| {
      row.log_event_id == entry.record.log_event_id
    });
    let original = deliveries.next().unwrap();
    assert_eq!(entry.record, original.clone().without_actor());
    assert_eq!(entry.locations.len(), 1 + deliveries.count());
    assert!(entry.record.actor_hash.is_none());
    assert!(entry.record.key_id.is_none());
    assert!(!entry.incomplete);
  }
}

#[tokio::test]
async fn durable_restart() {
  restarts(
    Driver::Fjall,
    "audit_e2e::restart::durable_restart",
  )
  .await;
}

#[tokio::test]
#[ignore = "requires an isolated empty PostgreSQL test database"]
async fn postgres_durable_restart() {
  restarts(
    Driver::Postgresql,
    "audit_e2e::restart::postgres_durable_restart",
  )
  .await;
}

// Use the same DB, files, and keys across all four restarts. Each
// transaction has a distinct account so earlier failures stay visible.
async fn restarts(backend: Driver, test: &str) {
  let points = [
    Point::BeforeCommit,
    Point::AfterCommit,
    Point::BeforeAck,
    Point::AfterAck,
  ];
  let canary = |index: usize| Canaries::new(75 + index as u64);
  if let Some(root) = std::env::var_os(CHILD) {
    let index: usize =
      std::env::var(POINT).unwrap().parse().unwrap();
    child(
      Path::new(&root),
      points[index],
      &canary(index),
      backend,
    )
    .await;
    return;
  }
  let root = tempfile::tempdir().unwrap();
  let mut previous = Vec::new();
  let mut secrets = Secrets::default();
  for (index, point) in points.into_iter().enumerate() {
    let input = canary(index);
    secrets.extend(input.secrets());
    let mut cmd =
      Command::new(std::env::current_exe().unwrap());
    cmd
      .args(["--exact", test, "--include-ignored", "--quiet"])
      .env_clear()
      .env(CHILD, root.path())
      .env(POINT, index.to_string())
      .env("RUST_LOG", "trace")
      .env("RUST_BACKTRACE", "full")
      .env("RUST_LIB_BACKTRACE", "1");
    if backend == Driver::Postgresql {
      let key = "SOUSARC_TEST_POSTGRES_URL";
      let url = std::env::var(key)
        .expect("dedicated empty test database required");
      secrets.add(&url).unwrap();
      cmd.env(key, url);
    }
    let (status, captured) = capture_command(
      &mut cmd,
      Duration::from_secs(15),
      1 << 20,
    )
    .unwrap();
    captured
      .check(&["stdout", "stderr"], &secrets, &[])
      .unwrap();
    assert_eq!(status, EXIT);
    captured.exact("stderr", b"").unwrap();
    verify(
      root.path(),
      point,
      &input,
      backend,
      &mut previous,
      &secrets,
    )
    .await;
  }
}
