use anyhow::Result;
use sousarc_logging::{
  Category, Code, Driver, EmitFailure, Event, Level, Logger,
  LoggingSettings, Operation, Outcome, Prepared, Record,
  Service, Sink, Stage,
  storage::{DbFailure, Opened, internal},
};
use sousarc_postgres::open_observed;
use sousarc_store::{Batch, verify_contract};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use sqlx::PgPool;
use std::{
  sync::{Arc, Mutex},
  time::Duration,
};

const PRIVATE: &str = "k07-private-postgres";
const WAIT: Duration = Duration::from_secs(5);

#[derive(Default)]
struct Capture(Mutex<Vec<Record>>);

impl Sink for Capture {
  fn try_submit(
    &self,
    item: Prepared,
  ) -> Result<(), EmitFailure> {
    for bytes in [Some(item.full()), item.summary()]
      .into_iter()
      .flatten()
    {
      for marker in [
        PRIVATE,
        "sousarc_store_records",
        "SELECT",
        "postgres://",
      ] {
        assert!(
          !bytes
            .windows(marker.len())
            .any(|v| v == marker.as_bytes())
        );
      }
      assert!(Record::from_line(bytes).is_ok());
    }
    let row = item.record();
    assert_eq!(row.category, Category::Db);
    assert_eq!(row.driver, Some(Driver::Postgresql));
    self.0.lock().unwrap().push(row.clone());
    Ok(())
  }
}

fn capture(level: Level) -> Result<(Logger, Arc<Capture>)> {
  let mut settings =
    LoggingSettings::for_service(Service::Authority);
  settings.db_level = level;
  settings.slow_db_ms = 600_000;
  let sink = Arc::new(Capture::default());
  let logger =
    Logger::new(Service::Authority, settings, sink.clone())?;
  Ok((logger, sink))
}

#[tokio::test]
async fn invalid_connection_is_classified_without_the_url()
-> Result<()> {
  let (logger, capture) = capture(Level::Trace)?;
  let url = "postgres://example.test/sousarc?sslmode=k07-private-postgres";
  let error = open_observed(url, &logger).await.err().unwrap();
  assert!(error.is::<sousarc_startup::StartupError>());
  assert!(!format!("{error:#}").contains(PRIVATE));
  let failure = error.downcast_ref::<DbFailure>().unwrap();
  assert_eq!(failure.code, Code::ConfigInvalid);
  let rows = capture.0.lock().unwrap();
  assert_eq!(rows.len(), 1);
  assert_eq!(rows[0].log_event_id, failure.event.unwrap().id());
  assert_eq!(rows[0].stage, Some(Stage::Config));
  Ok(())
}

fn batch(key: &str) -> Batch {
  Batch {
    checks: vec![(key.into(), None)],
    writes: vec![(
      key.into(),
      Some(PRIVATE.as_bytes().to_vec()),
    )],
  }
}

// Run in the disposable database already checked by
// postgres_store_contract. Only this connection is terminated.
pub async fn verify(url: &str, pool: &PgPool) -> Result<()> {
  let (logger, capture) = capture(Level::Trace)?;
  let Opened {
    store,
    shutdown,
    event,
  } = open_observed(url, &logger).await?;
  {
    let mut rows = capture.0.lock().unwrap();
    assert_eq!(
      rows.iter().filter(|r| r.event == Event::DbOpen).count(),
      1
    );
    assert_eq!(
      rows.last().unwrap().log_event_id,
      event.unwrap().id()
    );
    assert_eq!(rows[0].event, Event::DbPool);
    assert_eq!(rows[0].stage, Some(Stage::Open));
    rows.clear();
  }
  verify_contract(store.clone()).await?;
  capture.0.lock().unwrap().clear();
  let ctx = logger.root()?;
  let trace = ctx.trace_id();
  let span = ctx.span_id();
  ctx
    .scope(async {
      assert!(store.commit(batch(PRIVATE)).await?);
      assert!(!store.commit(batch(PRIVATE)).await?);
      assert!(
        !store.commit_before(batch(PRIVATE), Some(0)).await?
      );
      assert!(store.get(PRIVATE).await?.is_some());
      Ok::<_, anyhow::Error>(())
    })
    .await?;
  {
    let mut rows = capture.0.lock().unwrap();
    assert_eq!(rows.len(), 12);
    for [acquire, release, operation] in rows.as_chunks::<3>().0
    {
      assert_eq!(acquire.operation, Some(Operation::Acquire));
      assert_eq!(release.operation, Some(Operation::Release));
      assert_eq!(release.outcome, None);
      assert_eq!(operation.event, Event::DbOperation);
      assert_eq!(operation.parent_span_id, Some(span));
      assert_eq!(operation.trace_id, trace);
      assert_eq!(
        acquire.parent_span_id,
        Some(operation.span_id)
      );
      assert_eq!(
        release.parent_span_id,
        Some(operation.span_id)
      );
    }
    assert_eq!(rows[5].stage, Some(Stage::Unchanged));
    assert_eq!(rows[8].stage, Some(Stage::Expired));
    assert_eq!(rows[8].code, Some(Code::DbNotApplied));
    rows.clear();
  }
  logger
    .root()?
    .quiet_db()
    .scope(store.get(PRIVATE))
    .await?;
  logger
    .root()?
    .restrict()
    .scope(store.get(PRIVATE))
    .await?;
  assert!(capture.0.lock().unwrap().is_empty());
  let err =
    store.commit(batch("rejected")).await.err().unwrap();
  assert!(err.is::<sqlx::Error>());
  let failure = err.downcast_ref::<DbFailure>().unwrap();
  assert_eq!(failure.outcome, Outcome::Failure);
  assert_eq!(
    failure.event.unwrap().id(),
    capture.0.lock().unwrap().last().unwrap().log_event_id
  );
  shutdown.close(WAIT).await?;
  verify_disconnection(url, pool).await?;
  Ok(())
}

async fn verify_disconnection(
  url: &str,
  pool: &PgPool,
) -> Result<()> {
  let (logger, capture) = capture(Level::Info)?;
  let opened = open_observed(url, &logger).await?;
  let store = opened.store;
  capture.0.lock().unwrap().clear();
  internal(async {
    for i in 0..32 {
      assert!(
        store
          .commit(batch(&format!("reservation/{i}")))
          .await?
      );
      store.scan_limited("reservation/", 1).await?;
    }
    Ok::<_, anyhow::Error>(())
  })
  .await?;
  assert!(capture.0.lock().unwrap().is_empty());
  let mut blocker = pool.begin().await?;
  sqlx::query("LOCK TABLE sousarc_store_records IN SHARE MODE")
    .execute(&mut *blocker)
    .await?;
  {
    let request = store.commit(batch("disconnected"));
    tokio::pin!(request);
    tokio::select! {
      biased;
      _ = &mut request => panic!("writer returned while locked"),
      _ = tokio::time::sleep(Duration::from_millis(20)) => {}
    }
  }
  blocker.rollback().await?;
  opened.shutdown.close(WAIT).await?;
  {
    let rows = capture.0.lock().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].event, Event::DbOperation);
    assert_eq!(rows[0].outcome, Some(Outcome::Success));
    assert_eq!(rows[1].event, Event::DbClose);
  }
  let opened = open_observed(url, &logger).await?;
  assert!(opened.store.get("disconnected").await?.is_some());
  sqlx::query(
    "CREATE FUNCTION k07_disconnect() RETURNS trigger LANGUAGE plpgsql AS $$
       BEGIN PERFORM pg_terminate_backend(pg_backend_pid()); RETURN NEW; END $$"
  ).execute(pool).await?;
  sqlx::query(
    "CREATE CONSTRAINT TRIGGER k07_disconnect AFTER INSERT ON sousarc_store_records
      DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION k07_disconnect()"
  ).execute(pool).await?;
  capture.0.lock().unwrap().clear();
  let err = opened
    .store
    .commit(batch("unknown"))
    .await
    .err()
    .unwrap();
  let failure = err.downcast_ref::<DbFailure>().unwrap();
  assert_eq!(failure.outcome, Outcome::Unknown);
  assert_eq!(failure.code, Code::DbResultUnknown);
  {
    let rows = capture.0.lock().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(
      rows[0].log_event_id,
      failure.event.unwrap().id()
    );
    assert_eq!(rows[0].stage, Some(Stage::Commit));
    assert_eq!(rows[0].outcome, Some(Outcome::Unknown));
  }
  sqlx::query(
    "DROP TRIGGER k07_disconnect ON sousarc_store_records",
  )
  .execute(pool)
  .await?;
  sqlx::query("DROP FUNCTION k07_disconnect()")
    .execute(pool)
    .await?;
  assert!(opened.store.get("unknown").await?.is_none());
  opened.shutdown.close(WAIT).await?;
  Ok(())
}
