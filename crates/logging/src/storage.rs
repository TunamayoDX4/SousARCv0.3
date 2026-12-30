//! Explicitly observed storage for the two server roles.
//!
//! `sousarc_fjall::open_observed(path, &logger).await` works
//! for both roles. Authority can also use
//! `sousarc_postgres::open_observed(url, &logger).await`.
//! Both return [Opened]. Keep the shutdown handle at the
//! service boundary and pass the store to existing callers.
//!
//! ```no_run
//! # use sousarc_logging::{storage::Opened, *};
//! # use std::time::Duration;
//! # async fn example(logger: Logger, opened: Opened) -> anyhow::Result<()> {
//! let Opened { store, shutdown, event } = opened;
//! let ctx = logger.root()?;
//! let mut ready = ctx.event(Event::ComponentReady, Level::Info)
//!     .outcome(Outcome::Success);
//! if let Some(id) = event {
//!     ready = ready.reference(Relation::RelatedTo, id);
//! }
//! let _ = ready.emit();
//! let result = ctx.clone().scope(store.get("key")).await;
//! if let Err(error) = result {
//!     if let Some(db) = error.downcast_ref::<storage::DbFailure>() {
//!         let mut failure = ctx.event(Event::JobRun, Level::Error)
//!             .outcome(db.outcome).code(db.code);
//!         if let Some(id) = db.event {
//!             failure = failure.reference(Relation::CausedBy, id);
//!         }
//!         let _ = failure.emit();
//!     }
//! }
//! // After stopping admission, jobs and audit delivery.
//! shutdown.close(Duration::from_secs(5)).await?;
//! # Ok(())
//! # }
//! ```
//!
//! Use [internal] around standalone audit reservation and
//! delivery work. For existence-sensitive reads use
//! `ctx.quiet_db().scope(...)`. Recovery restrictions also
//! apply to detached work. Commit acknowledgement loss is
//! [Outcome::Unknown] and requires reconciliation before retry.
//! A rejected submission supplies no event reference.
//!
//! A successful single checked write identifies create, update
//! or delete. Other batches use `commit_before`. A comparison
//! mismatch is `unchanged`, an expired deadline is `expired`.
//! Neither applies writes. Pool release measures the lease
//! through handoff, without claiming a physical disconnect.

use crate::{
  Code, Driver, Event, EventRef, Level, LogContext, Logger,
  Operation, Outcome, Stage,
};
use anyhow::Result;
use async_trait::async_trait;
use sousarc_store::{Batch, Record, SharedStore, Store};
use std::{
  fmt,
  future::Future,
  pin::Pin,
  sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
  },
  time::{Duration, Instant},
};
use tokio::sync::RwLock;

/// Accepted DB event and the safe classification of a failed
/// operation. The original error remains downcastable.
#[derive(Debug, Clone, Copy)]
pub struct DbFailure {
  pub event: Option<EventRef>,
  pub outcome: Outcome,
  pub code: Code,
}

impl fmt::Display for DbFailure {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.code.as_str())
  }
}

pub struct Opened {
  pub store: SharedStore,
  pub shutdown: Shutdown,
  pub event: Option<EventRef>,
}

tokio::task_local! {
  static INTERNAL: ();
  static ACTIVE: Progress;
}

/// Keep audit-only DB work at DEBUG for ordinary results.
/// Slow operations and failures remain visible. This scope
/// never emits or reserves an audit record.
pub async fn internal<F: Future>(work: F) -> F::Output {
  INTERNAL.scope((), work).await
}

/// Per-call metadata shared with the driver and its blocking
/// worker. No keys, values, statements or error objects.
#[derive(Clone, Default)]
pub struct Progress(Option<Arc<Measurement>>);

struct Measurement {
  context: Option<LogContext>,
  driver: Driver,
  event: Event,
  operation: Operation,
  start: Instant,
  internal: bool,
  state: Mutex<State>,
}

#[derive(Clone, Copy)]
struct State {
  stage: Stage,
  failure: Code,
}

impl Progress {
  fn start(
    logger: &Logger,
    driver: Driver,
    event: Event,
    operation: Operation,
    stage: Stage,
  ) -> Self {
    let context = match LogContext::current() {
      Some(parent)
        if Arc::ptr_eq(&parent.logger().0, &logger.0) =>
      {
        parent.child().ok()
      }
      Some(_) => None,
      None => logger.root().ok(),
    };
    Self(Some(Arc::new(Measurement {
      context,
      driver,
      event,
      operation,
      start: Instant::now(),
      internal: INTERNAL.try_with(|_| ()).is_ok(),
      state: Mutex::new(State {
        stage,
        failure: Code::DbUnavailable,
      }),
    })))
  }

  /// Capture before entering a blocking worker. Legacy opens
  /// have no active observation.
  pub fn current() -> Self {
    ACTIVE.try_with(Clone::clone).unwrap_or_default()
  }

  pub fn stage(&self, stage: Stage) {
    if let Some(m) = &self.0 {
      m.state.lock().unwrap().stage = stage;
    }
  }

  pub fn failure(&self, code: Code) {
    if let Some(m) = &self.0 {
      m.state.lock().unwrap().failure = code;
    }
  }

  /// SQLx pool hooks run in the acquisition scope. A release
  /// records the handoff only, before SQLx checks viability.
  pub fn pool(
    &self,
    operation: Operation,
    elapsed: Option<Duration>,
    failure: Option<Code>,
  ) {
    let Some(m) = &self.0 else { return };
    let Some(ctx) =
      m.context.as_ref().and_then(|c| c.child().ok())
    else {
      return;
    };
    let (stage, level) = match operation {
      Operation::Pool if !m.internal => {
        (Stage::Open, Level::Info)
      }
      Operation::Pool => (Stage::Open, Level::Debug),
      Operation::Acquire => (Stage::Acquire, Level::Debug),
      Operation::Release => (Stage::Release, Level::Debug),
      _ => return,
    };
    let mut row = ctx
      .event(
        Event::DbPool,
        if failure.is_some() {
          Level::Error
        } else {
          level
        },
      )
      .driver(Driver::Postgresql)
      .operation(operation)
      .stage(stage);
    if let Some(elapsed) = elapsed {
      row = row.duration(elapsed);
    }
    if let Some(code) = failure {
      row = row.outcome(Outcome::Failure).code(code);
    } else if operation != Operation::Release {
      row = row.outcome(Outcome::Success);
    }
    let _ = row.emit();
  }

  fn finish(
    &self,
    outcome: Outcome,
    count: Option<usize>,
  ) -> Option<EventRef> {
    let m = self.0.as_ref()?;
    let ctx = m.context.as_ref()?;
    let state = *m.state.lock().unwrap();
    let elapsed = m.start.elapsed();
    let slow =
      is_slow(elapsed, ctx.logger().settings().slow_db_ms);
    let (level, code) = match outcome {
      Outcome::Failure | Outcome::Unknown => {
        (Level::Error, Some(state.failure))
      }
      Outcome::Denied => (
        if slow { Level::Warn } else { Level::Debug },
        Some(Code::DbNotApplied),
      ),
      Outcome::Success if slow => {
        (Level::Warn, Some(Code::DbSlow))
      }
      Outcome::Success
        if m.internal
          || count == Some(0)
          || matches!(
            m.operation,
            Operation::Get
              | Operation::Scan
              | Operation::ScanLimited
              | Operation::ScanBefore
          ) =>
      {
        (Level::Debug, None)
      }
      Outcome::Success => (Level::Info, None),
    };
    let operation = match (outcome, m.operation) {
      (Outcome::Success, _) => m.operation,
      (
        _,
        Operation::Create
        | Operation::Update
        | Operation::Delete,
      ) => Operation::CommitBefore,
      _ => m.operation,
    };
    let mut row = ctx
      .event(m.event, level)
      .driver(m.driver)
      .operation(operation)
      .stage(state.stage)
      .duration(elapsed)
      .outcome(outcome);
    if let Some(code) = code {
      row = row.code(code);
    }
    if let Some(count) = count {
      row = row.count(u32::try_from(count).unwrap_or(u32::MAX));
    }
    row.emit().ok()
  }

  fn failed(&self) -> DbFailure {
    let code =
      self.0.as_ref().unwrap().state.lock().unwrap().failure;
    let outcome = if code == Code::DbResultUnknown {
      Outcome::Unknown
    } else {
      Outcome::Failure
    };
    let event = self.finish(outcome, None);
    DbFailure {
      event,
      outcome,
      code,
    }
  }
}

fn is_slow(elapsed: Duration, threshold_ms: u64) -> bool {
  elapsed >= Duration::from_millis(threshold_ms)
}

#[cfg(test)]
#[test]
fn slow_threshold_includes_exact_boundary() {
  let threshold = Duration::from_millis(500);
  assert!(!is_slow(threshold - Duration::from_nanos(1), 500));
  assert!(is_slow(threshold, 500));
}

/// Initialization spans the entire driver open, including
/// schema verification. Only the terminal row is referenced.
pub struct Open {
  logger: Logger,
  driver: Driver,
  progress: Progress,
}

impl Open {
  pub fn new(logger: &Logger, driver: Driver) -> Self {
    Self {
      logger: logger.clone(),
      driver,
      progress: Progress::start(
        logger,
        driver,
        Event::DbOpen,
        Operation::Open,
        Stage::Config,
      ),
    }
  }

  pub fn progress(&self) -> Progress {
    self.progress.clone()
  }

  pub async fn scope<F: Future>(&self, work: F) -> F::Output {
    ACTIVE.scope(self.progress.clone(), work).await
  }

  pub fn finish<T, F, Fut>(
    self,
    result: Result<T>,
    close: F,
  ) -> Result<Opened>
  where
    T: Store + Clone + 'static,
    F: FnOnce(T) -> Fut + Send + 'static,
    Fut: Future<Output = Result<()>> + Send + 'static,
  {
    let backend =
      result.map_err(|e| e.context(self.progress.failed()))?;
    self.progress.stage(Stage::Ready);
    let event = self.progress.finish(Outcome::Success, None);
    let backend = Arc::new(RwLock::new(Some(backend)));
    let stopping = Arc::new(AtomicBool::new(false));
    let store = Arc::new(Observed {
      logger: self.logger.clone(),
      driver: self.driver,
      backend: backend.clone(),
      stopping: stopping.clone(),
    });
    let shutdown = Shutdown {
      logger: self.logger,
      driver: self.driver,
      stopping,
      close: Box::pin(async move {
        let backend = backend.write().await.take().unwrap();
        close(backend).await
      }),
    };
    Ok(Opened {
      store,
      shutdown,
      event,
    })
  }
}

pub struct Shutdown {
  logger: Logger,
  driver: Driver,
  stopping: Arc<AtomicBool>,
  close: Pin<Box<dyn Future<Output = Result<()>> + Send>>,
}

impl Shutdown {
  /// Stop admission, wait for outstanding operations and
  /// confirm the driver's shutdown within the given budget.
  pub async fn close(
    self,
    timeout: Duration,
  ) -> Result<Option<EventRef>> {
    let progress = Progress::start(
      &self.logger,
      self.driver,
      Event::DbClose,
      Operation::Close,
      Stage::Drain,
    );
    self.stopping.store(true, Ordering::Release);
    let start = Instant::now();
    let result = tokio::time::timeout(
      timeout,
      ACTIVE.scope(progress.clone(), self.close),
    )
    .await;
    match result {
      Ok(Ok(())) if start.elapsed() < timeout => {
        progress.stage(Stage::Close);
        Ok(progress.finish(Outcome::Success, None))
      }
      Ok(Err(error)) => Err(error.context(progress.failed())),
      _ => {
        progress.failure(Code::StopTimeout);
        Err(
          anyhow::anyhow!("DB shutdown timeout")
            .context(progress.failed()),
        )
      }
    }
  }
}

struct Observed<T> {
  logger: Logger,
  driver: Driver,
  backend: Arc<RwLock<Option<T>>>,
  stopping: Arc<AtomicBool>,
}

impl<T: Store + Clone + 'static> Observed<T> {
  async fn run<V, F, Fut>(
    &self,
    operation: Operation,
    work: F,
  ) -> Result<V>
  where
    V: Send + 'static,
    F: FnOnce(T) -> Fut + Send + 'static,
    Fut: Future<Output = Result<(V, Option<usize>)>>
      + Send
      + 'static,
  {
    let progress = Progress::start(
      &self.logger,
      self.driver,
      Event::DbOperation,
      operation,
      Stage::Acquire,
    );
    let guard = self.backend.clone().read_owned().await;
    let Some(backend) = guard
      .as_ref()
      .filter(|_| !self.stopping.load(Ordering::Acquire))
      .cloned()
    else {
      return Err(
        anyhow::anyhow!("DB closed").context(progress.failed()),
      );
    };
    // The worker owns both the admission guard and the
    // terminal observation, even when the caller disconnects.
    let worker = progress.clone();
    tokio::spawn(ACTIVE.scope(worker.clone(), async move {
      let result = work(backend)
        .await
        .map_err(|e| e.context(worker.failed()));
      if let Ok((_, count)) = &result {
        let outcome = if count.is_none() {
          Outcome::Denied
        } else {
          Outcome::Success
        };
        worker.finish(outcome, *count);
      }
      drop(guard);
      result.map(|(value, _)| value)
    }))
    .await
    .map_err(|error| {
      progress.stage(Stage::Dispatch);
      anyhow::Error::from(error).context(progress.failed())
    })?
  }
}

fn write_operation(batch: &Batch) -> Operation {
  let [(key, write)] = batch.writes.as_slice() else {
    return Operation::CommitBefore;
  };
  match batch.checks.iter().find(|(checked, _)| checked == key)
  {
    Some((_, None)) if write.is_some() => Operation::Create,
    Some((_, Some(_))) if write.is_some() => Operation::Update,
    Some((_, Some(_))) => Operation::Delete,
    _ => Operation::CommitBefore,
  }
}

#[async_trait]
impl<T: Store + Clone + 'static> Store for Observed<T> {
  async fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
    let key = key.to_owned();
    self
      .run(Operation::Get, move |backend| async move {
        let value = backend.get(&key).await?;
        let count = usize::from(value.is_some());
        Ok((value, Some(count)))
      })
      .await
  }

  async fn scan(&self, prefix: &str) -> Result<Vec<Record>> {
    let prefix = prefix.to_owned();
    self
      .run(Operation::Scan, move |backend| async move {
        let rows = backend.scan(&prefix).await?;
        let count = rows.len();
        Ok((rows, Some(count)))
      })
      .await
  }

  async fn scan_limited(
    &self,
    prefix: &str,
    limit: usize,
  ) -> Result<Vec<Record>> {
    let prefix = prefix.to_owned();
    self
      .run(Operation::ScanLimited, move |backend| async move {
        let rows = backend.scan_limited(&prefix, limit).await?;
        let count = rows.len();
        Ok((rows, Some(count)))
      })
      .await
  }

  async fn scan_before(
    &self,
    prefix: &str,
    before: Option<&str>,
    limit: usize,
  ) -> Result<Vec<Record>> {
    let prefix = prefix.to_owned();
    let before = before.map(str::to_owned);
    self
      .run(Operation::ScanBefore, move |backend| async move {
        let rows = backend
          .scan_before(&prefix, before.as_deref(), limit)
          .await?;
        let count = rows.len();
        Ok((rows, Some(count)))
      })
      .await
  }

  async fn commit_before(
    &self,
    batch: Batch,
    expires_at: Option<u64>,
  ) -> Result<bool> {
    let operation = write_operation(&batch);
    let count = batch.writes.len();
    self
      .run(operation, move |backend| async move {
        let applied =
          backend.commit_before(batch, expires_at).await?;
        if applied && count == 0 {
          Progress::current().stage(Stage::Matched);
        }
        Ok((applied, applied.then_some(count)))
      })
      .await
  }
}
