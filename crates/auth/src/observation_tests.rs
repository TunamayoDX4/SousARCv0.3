use crate::{Auth, AuthConfig};
use sousarc_logging::{
  EmitFailure, Level, Logger, LoggingSettings, Operation,
  Outcome, Prepared, Record, Service, Sink, audit::AuditHandle,
};
use sousarc_store::{Batch, SharedStore, Store};
use std::sync::{
  Arc, Mutex,
  atomic::{AtomicBool, Ordering},
};
use tempfile::TempDir;

#[derive(Default)]
struct Capture(Mutex<Vec<Prepared>>);

#[async_trait::async_trait]
impl Sink for Capture {
  fn try_submit(
    &self,
    item: Prepared,
  ) -> Result<(), EmitFailure> {
    self.0.lock().unwrap().push(item);
    Ok(())
  }

  async fn deliver(
    &self,
    item: Prepared,
  ) -> Result<(), EmitFailure> {
    self.try_submit(item)
  }
}

pub(crate) struct AuditFixture {
  data: TempDir,
  capture: Arc<Capture>,
  pub logger: Logger,
  pub handle: AuditHandle,
  pub auth: Auth,
}

impl AuditFixture {
  pub async fn new(
    store: SharedStore,
    config: AuthConfig,
  ) -> Self {
    use std::os::unix::fs::PermissionsExt;
    let data = tempfile::tempdir().unwrap();
    std::fs::set_permissions(
      data.path(),
      std::fs::Permissions::from_mode(0o700),
    )
    .unwrap();
    let capture = Arc::new(Capture::default());
    let mut settings =
      LoggingSettings::for_service(Service::Authority);
    settings.level = Level::Trace;
    let logger = Logger::new(
      Service::Authority,
      settings,
      capture.clone(),
    )
    .unwrap();
    let handle = AuditHandle::open(
      store.clone(),
      logger.clone(),
      data.path(),
    )
    .await
    .unwrap();
    assert!(handle.destination().is_some());
    let auth = Auth::from_prepared_authority_observed(
      store,
      config.prepare().unwrap().with_batch_export(true),
      "synthetic-issuer",
      logger.clone(),
      handle.clone(),
    )
    .await
    .unwrap();
    Self {
      data,
      capture,
      logger,
      handle,
      auth,
    }
  }

  pub async fn rows(&self) -> Vec<Record> {
    while self.handle.deliver_once().await.unwrap().more {}
    self
      .capture
      .0
      .lock()
      .unwrap()
      .iter()
      .map(|item| {
        let row = Record::from_line(item.full()).unwrap();
        assert!(
          row.actor_hash.is_some() == row.key_id.is_some()
        );
        if row.outcome != Some(Outcome::Success) {
          assert!(row.actor_hash.is_none());
        }
        if let Some(summary) = item.summary() {
          let summary = Record::from_line(summary).unwrap();
          assert!(
            summary.actor_hash.is_none()
              && summary.key_id.is_none()
          );
        }
        row
      })
      .collect()
  }

  pub fn check_private(&self, values: &[&str]) {
    let data = self.capture.0.lock().unwrap();
    assert!(!data.is_empty());
    for item in data.iter() {
      for bytes in [Some(item.full()), item.summary()]
        .into_iter()
        .flatten()
      {
        let line = std::str::from_utf8(bytes).unwrap();
        for value in values {
          assert!(
            !line.contains(value),
            "private value in captured output"
          );
        }
      }
    }
  }

  pub fn lose_keys(&self) {
    std::fs::rename(
      self.data.path().join("log-keys"),
      self.data.path().join("missing"),
    )
    .unwrap();
  }
}

// Only mixed business batches can lose an acknowledgement or
// pause. The independent key and queue housekeeping stays live.
#[derive(Default)]
pub(crate) struct FaultStore {
  store: crate::tests::MemoryStore,
  pub conflict: AtomicBool,
  pub lose: AtomicBool,
  pub pause: AtomicBool,
  pub entered: tokio::sync::Notify,
  pub resume: tokio::sync::Notify,
  pub commits: std::sync::atomic::AtomicUsize,
}

#[async_trait::async_trait]
impl Store for FaultStore {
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
    deadline: Option<u64>,
  ) -> anyhow::Result<bool> {
    let mixed = batch
      .writes
      .iter()
      .any(|(key, _)| key.starts_with("auth/"))
      && batch.writes.iter().any(|(key, _)| {
        key.starts_with("logging/authority/v1/pending/")
      });
    if mixed {
      self.commits.fetch_add(1, Ordering::SeqCst);
      if self.conflict.swap(false, Ordering::SeqCst) {
        return Ok(false);
      }
      if self.pause.swap(false, Ordering::SeqCst) {
        self.entered.notify_one();
        self.resume.notified().await;
      }
    }
    let applied =
      self.store.commit_before(batch, deadline).await?;
    if mixed && self.lose.swap(false, Ordering::SeqCst) {
      anyhow::bail!("synthetic_private_db_error");
    }
    Ok(applied)
  }
}

pub(crate) fn operation(
  rows: &[Record],
  op: Operation,
) -> Vec<&Record> {
  rows
    .iter()
    .filter(|row| row.operation == Some(op))
    .collect()
}

pub(crate) fn verified(
  rows: &[Record],
  op: Operation,
) -> &Record {
  let matches = operation(rows, op);
  assert_eq!(matches.len(), 1);
  assert_eq!(matches[0].outcome, Some(Outcome::Success));
  assert!(matches[0].actor_hash.is_some());
  assert!(matches[0].key_id.is_some());
  matches[0]
}
