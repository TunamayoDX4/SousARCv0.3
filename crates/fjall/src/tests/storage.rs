use super::{tempdir, verify_contract};
use crate::{FjallStore, open, open_observed, open_store};
use anyhow::Result;
use sousarc_logging::{
  Category, Code, Driver, EmitFailure, Event, Level, Logger,
  LoggingSettings, Operation, Outcome, Prepared, Record,
  Service, Sink, Stage,
  storage::{DbFailure, Open, Opened, Progress, internal},
};
use sousarc_store::Batch;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::{
  collections::HashSet,
  sync::{Arc, Mutex},
  time::Duration,
};

const PRIVATE: &str = "k07-private-fjall";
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
      assert!(
        !bytes
          .windows(PRIVATE.len())
          .any(|v| v == PRIVATE.as_bytes())
      );
      assert!(Record::from_line(bytes).is_ok());
    }
    let row = item.record();
    assert_eq!(row.category, Category::Db);
    assert_eq!(row.driver, Some(Driver::Fjall));
    assert_eq!(
      item.summary().is_some(),
      row.level == Level::Error
    );
    self.0.lock().unwrap().push(row.clone());
    Ok(())
  }
}

fn capture(
  level: Level,
  slow: u64,
) -> Result<(Logger, Arc<Capture>)> {
  let mut settings =
    LoggingSettings::for_service(Service::Content);
  settings.db_level = level;
  settings.slow_db_ms = slow;
  let sink = Arc::new(Capture::default());
  let logger =
    Logger::new(Service::Content, settings, sink.clone())?;
  Ok((logger, sink))
}

fn batch() -> Batch {
  Batch {
    checks: vec![(PRIVATE.into(), None)],
    writes: vec![(
      PRIVATE.into(),
      Some(PRIVATE.as_bytes().to_vec()),
    )],
  }
}

#[tokio::test]
async fn observed_contract_and_classification() -> Result<()> {
  let dir = tempdir()?;
  let path = dir.path().join(PRIVATE);
  let (logger, capture) = capture(Level::Trace, 600_000)?;
  let Opened {
    store,
    shutdown,
    event,
  } = open_observed(&path, &logger).await?;
  assert_eq!(
    capture.0.lock().unwrap()[0].log_event_id,
    event.unwrap().id()
  );
  let err = open_observed(&path, &logger).await.err().unwrap();
  assert!(err.is::<sousarc_startup::StartupError>());
  assert!(!format!("{err:#}").contains(PRIVATE));
  let failure = err.downcast_ref::<DbFailure>().unwrap();
  assert_eq!(failure.code, Code::DbUnavailable);
  assert_eq!(
    failure.event.unwrap().id(),
    capture.0.lock().unwrap()[1].log_event_id
  );
  verify_contract(store.clone()).await?;
  capture.0.lock().unwrap().clear();
  assert!(store.get(PRIVATE).await?.is_none());
  assert!(store.scan(PRIVATE).await?.is_empty());
  assert!(store.scan_limited(PRIVATE, 1).await?.is_empty());
  assert!(
    store.scan_before(PRIVATE, None, 1).await?.is_empty()
  );
  assert!(store.commit(batch()).await?);
  assert!(!store.commit(batch()).await?);
  assert!(!store.commit_before(batch(), Some(0)).await?);
  let mut update = batch();
  update.checks[0].1 = Some(PRIVATE.as_bytes().to_vec());
  assert!(store.commit(update.clone()).await?);
  update.writes[0].1 = None;
  assert!(store.commit(update).await?);
  let too_large = Batch {
    writes: vec![(PRIVATE.repeat(6000), None)],
    ..Batch::default()
  };
  let err = store.commit(too_large).await.err().unwrap();
  let failure = err.downcast_ref::<DbFailure>().unwrap();
  assert_eq!(failure.code, Code::DbLimit);
  let close = shutdown.close(WAIT).await?.unwrap();
  {
    let rows = capture.0.lock().unwrap();
    assert_eq!(rows.len(), 11);
    for (row, op) in rows.iter().zip([
      Operation::Get,
      Operation::Scan,
      Operation::ScanLimited,
      Operation::ScanBefore,
      Operation::Create,
      Operation::CommitBefore,
      Operation::CommitBefore,
      Operation::Update,
      Operation::Delete,
      Operation::CommitBefore,
      Operation::Close,
    ]) {
      assert_eq!(row.operation, Some(op));
      assert!(row.duration_ms.is_some());
    }
    assert_eq!(rows[4].level, Level::Info);
    assert_eq!(rows[4].count, Some(1));
    assert_eq!(rows[5].stage, Some(Stage::Unchanged));
    assert_eq!(rows[6].stage, Some(Stage::Expired));
    for row in &rows[5..7] {
      assert_eq!(row.code, Some(Code::DbNotApplied));
      assert_eq!(row.outcome, Some(Outcome::Denied));
    }
    assert_eq!(
      rows[9].log_event_id,
      failure.event.unwrap().id()
    );
    assert_eq!(rows[10].log_event_id, close.id());
    assert_eq!(rows[10].event, Event::DbClose);
  }
  assert!(store.get(PRIVATE).await.is_err());
  assert!(open(&path)?.get(PRIVATE).await?.is_none());
  Ok(())
}

#[tokio::test]
async fn audit_work_stays_quiet_but_failures_are_visible()
-> Result<()> {
  let dir = tempdir()?;
  let (logger, capture) = capture(Level::Info, 600_000)?;
  let opened = open_observed(dir.path(), &logger).await?;
  let store = opened.store;
  internal(async {
    for _ in 0..32 {
      assert!(store.commit(batch()).await?);
      assert_eq!(
        store.scan_limited(PRIVATE, 1).await?.len(),
        1
      );
      let remove = Batch {
        checks: vec![(
          PRIVATE.into(),
          Some(PRIVATE.as_bytes().to_vec()),
        )],
        writes: vec![(PRIVATE.into(), None)],
      };
      assert!(store.commit(remove).await?);
    }
    assert!(
      store
        .commit(Batch {
          writes: vec![(PRIVATE.repeat(6000), None)],
          ..Batch::default()
        })
        .await
        .is_err()
    );
    Ok::<_, anyhow::Error>(())
  })
  .await?;
  assert!(
    store
      .commit(Batch {
        checks: vec![(PRIVATE.into(), None)],
        writes: vec![],
      })
      .await?
  );
  assert!(store.commit(batch()).await?);
  opened.shutdown.close(WAIT).await?;
  let rows = capture.0.lock().unwrap();
  assert_eq!(rows.len(), 4);
  assert_eq!(rows[1].code, Some(Code::DbLimit));
  assert_eq!(rows[2].operation, Some(Operation::Create));
  Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn parallel_children_and_sensitive_scope() -> Result<()> {
  let dir = tempdir()?;
  let (logger, capture) = capture(Level::Trace, 600_000)?;
  let opened = open_observed(dir.path(), &logger).await?;
  let store = opened.store;
  let mut tasks = tokio::task::JoinSet::new();
  let mut parents = HashSet::new();
  for _ in 0..512 {
    let ctx = logger.root()?;
    parents.insert((ctx.trace_id(), ctx.span_id()));
    let store = store.clone();
    tasks.spawn(
      ctx.scope(async move { store.get(PRIVATE).await }),
    );
  }
  while let Some(result) = tasks.join_next().await {
    assert!(result??.is_none());
  }
  logger
    .root()?
    .quiet_db()
    .scope(store.get(PRIVATE))
    .await?;
  logger
    .root()?
    .restrict()
    .scope(store.commit(batch()))
    .await?;
  opened.shutdown.close(WAIT).await?;
  let rows = capture.0.lock().unwrap();
  assert_eq!(rows.len(), 514);
  let mut spans = HashSet::new();
  for row in &rows[1..513] {
    assert!(
      parents
        .remove(&(row.trace_id, row.parent_span_id.unwrap()))
    );
    assert!(spans.insert(row.span_id));
    assert_eq!(row.operation, Some(Operation::Get));
  }
  Ok(())
}

#[tokio::test]
async fn disconnected_writer_finishes_before_close()
-> Result<()> {
  let dir = tempdir()?;
  let (logger, capture) = capture(Level::Info, 1)?;
  let backend = open_store(dir.path(), &Progress::default())?;
  let db = backend.db.clone();
  let held = db.write_tx();
  let opened = Open::new(&logger, Driver::Fjall).finish(
    Ok(backend),
    |store: FjallStore| async move {
      store.db.persist(fjall::PersistMode::SyncAll)?;
      Ok(())
    },
  )?;
  let ctx = logger.root()?;
  let trace = ctx.trace_id();
  {
    let request = ctx.scope(opened.store.commit(batch()));
    tokio::pin!(request);
    tokio::select! {
      biased;
      _ = &mut request => panic!("writer returned while locked"),
      _ = tokio::time::sleep(Duration::from_millis(20)) => {}
    }
  }
  drop(held);
  drop(db);
  opened.shutdown.close(WAIT).await?;
  assert!(open(dir.path())?.get(PRIVATE).await?.is_some());
  let rows = capture.0.lock().unwrap();
  assert_eq!(rows.len(), 3);
  assert_eq!(rows[1].trace_id, trace);
  assert_eq!(rows[1].code, Some(Code::DbSlow));
  assert_eq!(rows[1].level, Level::Warn);
  assert_eq!(rows[1].outcome, Some(Outcome::Success));
  assert_eq!(rows[2].event, Event::DbClose);
  Ok(())
}

#[tokio::test]
async fn timeout_cannot_confirm_closure() -> Result<()> {
  let dir = tempdir()?;
  let (logger, capture) = capture(Level::Info, 600_000)?;
  let opened = open_observed(dir.path(), &logger).await?;
  let error = opened
    .shutdown
    .close(Duration::ZERO)
    .await
    .err()
    .unwrap();
  assert!(
    error.downcast_ref::<DbFailure>().unwrap().code
      == Code::StopTimeout
  );
  assert!(opened.store.get(PRIVATE).await.is_err());
  let rows = capture.0.lock().unwrap();
  assert_eq!(rows[1].event, Event::DbClose);
  assert_eq!(rows[1].outcome, Some(Outcome::Failure));
  assert_eq!(rows[1].code, Some(Code::StopTimeout));
  assert_eq!(
    rows
      .iter()
      .filter(|r| r.event == Event::DbClose)
      .count(),
    1
  );
  Ok(())
}

#[tokio::test]
async fn rejecting_sink_does_not_change_results_or_mint_references()
-> Result<()> {
  struct Reject;
  impl Sink for Reject {
    fn try_submit(
      &self,
      _: Prepared,
    ) -> Result<(), EmitFailure> {
      Err(EmitFailure::Full)
    }
  }
  let dir = tempdir()?;
  let logger = Logger::new(
    Service::Authority,
    LoggingSettings::for_service(Service::Authority),
    Arc::new(Reject),
  )?;
  let opened = open_observed(dir.path(), &logger).await?;
  assert!(opened.event.is_none());
  assert!(opened.store.commit(batch()).await?);
  let error =
    open_observed(dir.path(), &logger).await.err().unwrap();
  assert!(
    error
      .downcast_ref::<DbFailure>()
      .unwrap()
      .event
      .is_none()
  );
  assert!(opened.shutdown.close(WAIT).await?.is_none());
  assert!(open(dir.path())?.get(PRIVATE).await?.is_some());
  Ok(())
}
