//! Independent users share only the audit counters. Local reservations and
//! acknowledgments must not exhaust the business transaction retry budget.
use super::*;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::{collections::BTreeSet, sync::Arc};
use tokio::{
  sync::{Barrier, watch},
  task::JoinSet,
};
const USERS: usize = 16;

async fn grants(backend: Driver) {
  tokio::time::timeout(
    std::time::Duration::from_secs(90),
    commit_concurrently(backend),
  )
  .await
  .expect("concurrent grants stalled")
}

async fn commit_concurrently(backend: Driver) {
  let root = tempfile::tempdir().unwrap();
  let paths = Paths::new(root.path(), AUTH);
  let writer = paths.writer();
  let logger = writer.logger();
  let opened = open_store(&paths, &logger, backend).await;
  let audit = AuditHandle::open(
    opened.store.clone(),
    logger.clone(),
    &paths.data,
  )
  .await
  .unwrap();
  assert!(audit.deliver_once().await.unwrap().delivered == 1);
  let (tx, rx) = watch::channel(false);
  let worker = audit.clone();
  let delivery =
    tokio::spawn(async move { worker.run(rx).await });
  let barrier = Arc::new(Barrier::new(USERS));
  let mut jobs = JoinSet::new();
  let mut secrets = Secrets::default();
  for n in 0..USERS {
    let input = Canaries::new(1000 + n as u64);
    secrets.extend(input.secrets());
    let user = VerifiedUser::new(uuid(&input)).unwrap();
    let batch = business(&input, "concurrent");
    let ctx = logger.root().unwrap();
    let audit = audit.clone();
    let start = barrier.clone();
    jobs.spawn(async move {
      start.wait().await;
      let change = Change::Grant(Operation::LoginFinish, user);
      ctx
        .clone()
        .scope(audit.commit(&ctx, batch, None, change))
        .await
    });
  }
  let mut committed = BTreeSet::new();
  while let Some(result) = jobs.join_next().await {
    if let Ok(Commit::Applied(event)) = result.unwrap() {
      assert!(committed.insert(event.id()));
    }
  }
  tx.send(true).unwrap();
  delivery.await.unwrap();
  audit
    .drain_until(tokio::time::Instant::now() + STOP)
    .await
    .unwrap();
  assert_eq!(committed.len(), USERS);
  assert!(
    opened
      .store
      .scan(PENDING)
      .await
      .is_ok_and(|rows| rows.is_empty())
  );
  assert!(
    opened
      .store
      .scan("auth/")
      .await
      .is_ok_and(|rows| rows.len() == USERS)
  );
  drop(audit);
  close(opened, writer).await;
  let captured = paths.capture(&secrets);
  let rows = paths.records(&captured, &secrets);
  let mut actors = BTreeSet::new();
  for row in rows
    .iter()
    .filter(|row| row.operation == Some(Operation::LoginFinish))
  {
    assert!(row.outcome == Some(Outcome::Success));
    assert!(committed.remove(&row.log_event_id));
    assert!(actors.insert(row.actor_hash.unwrap()));
  }
  assert!(committed.is_empty());
  assert_eq!(actors.len(), USERS);
}

#[tokio::test]
async fn fjall_concurrent_grants() {
  grants(Driver::Fjall).await
}

#[tokio::test]
#[ignore = "requires an isolated empty PostgreSQL test database"]
async fn postgres_concurrent_grants() {
  grants(Driver::Postgresql).await
}
