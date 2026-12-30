//! The forward, reverse and ordered expiry indexes are changed by a single durable CAS.
use super::snapshot::SnapshotCache;
use anyhow::{Result, ensure};
use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use serde::{Deserialize, Serialize};
use sousarc_logging::LogWrapper;
use sousarc_logging::{
  Code, Event, Level, LogContext, Logger, Operation, Outcome,
  Relation, Stage, storage::DbFailure,
};
use sousarc_store::{Batch, SharedStore};
use sousarc_transport::observation;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

pub(super) const LIFETIME: u64 = 7 * 24 * 60 * 60;

pub(super) fn now() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap_or_default()
    .as_secs()
}

#[derive(Clone)]
pub(super) struct Handle {
  pub id: String,
  pub key: Uuid,
  pub expires_at: u64,
}

#[derive(Serialize, Deserialize)]
struct Binding {
  owner: Uuid,
  key: Uuid,
  id: String,
  expires_at: u64,
}

impl Binding {
  fn forward(&self) -> String {
    forward(self.owner, self.key)
  }
  fn reverse(&self) -> String {
    reverse(&self.id)
  }
  fn expiry(&self) -> String {
    format!("expiry/{:016x}/{}", self.expires_at, self.id)
  }
  fn handle(&self) -> Handle {
    Handle {
      id: self.id.clone(),
      key: self.key,
      expires_at: self.expires_at,
    }
  }

  // All indexes contain the same small record. A sweep racing a refresh
  // cannot remove the new lease, even when the scan predates the refresh.
  fn remove(&self, batch: &mut Batch, bytes: &[u8]) {
    for index in [self.forward(), self.reverse(), self.expiry()]
    {
      batch.checks.push((index.clone(), Some(bytes.to_vec())));
      batch.writes.push((index, None));
    }
  }

  fn insert(&self, batch: &mut Batch) -> Result<()> {
    let bytes = serde_json::to_vec(self)?;
    for index in [self.forward(), self.reverse(), self.expiry()]
    {
      batch.writes.push((index, Some(bytes.clone())));
    }
    Ok(())
  }
}

fn forward(owner: Uuid, key: Uuid) -> String {
  format!("document/{owner}/{key}")
}
fn reverse(id: &str) -> String {
  format!("handle/{id}")
}

fn fresh(key: Uuid) -> Result<String> {
  let mut nonce = [0u8; 32];
  getrandom::fill(&mut nonce)?;
  let hash = blake3::keyed_hash(&nonce, key.as_bytes());
  Ok(URL_SAFE_NO_PAD.encode(&hash.as_bytes()[..8]))
}

fn failure(
  ctx: &LogContext,
  event: Event,
  op: Operation,
  error: &anyhow::Error,
) -> LogWrapper {
  let mut row = ctx.event(event, Level::Error).operation(op);
  if let Some(db) = error.downcast_ref::<DbFailure>() {
    row = row.outcome(db.outcome).code(db.code);
    if let Some(id) = db.event {
      row = row.reference(Relation::CausedBy, id);
      observation::caused_by(id);
    }
    row
  } else {
    row.outcome(Outcome::Failure).code(Code::StorageFailed)
  }
}

fn outcome(op: Operation, stage: Stage, result: Outcome) {
  if let Some(ctx) = LogContext::current() {
    let level = if stage == Stage::Retry {
      Level::Warn
    } else {
      Level::Debug
    };
    let mut row = ctx
      .event(Event::ResourceOperation, level)
      .operation(op)
      .stage(stage)
      .outcome(result);
    if stage == Stage::Retry {
      row = row.code(Code::ResourceConflict);
    }
    let _ = row.emit();
  }
}

fn observed<T>(op: Operation, result: Result<T>) -> Result<T> {
  result.inspect_err(|error| {
    if let Some(ctx) = LogContext::current() {
      let row =
        failure(&ctx, Event::ResourceOperation, op, error);
      if let Ok(id) = row.emit() {
        observation::caused_by(id);
      }
    }
  })
}

#[derive(Clone)]
pub(crate) struct HandleStore {
  db: SharedStore,
  pub(super) snapshots: SnapshotCache,
  #[cfg(test)]
  _temporary: Option<std::sync::Arc<tempfile::TempDir>>,
}

impl HandleStore {
  pub(crate) fn new(db: SharedStore) -> Self {
    Self {
      db,
      snapshots: SnapshotCache::default(),
      #[cfg(test)]
      _temporary: None,
    }
  }

  // The service owns the task and waits for any ongoing sweep.
  pub(crate) async fn cleanup(
    &self,
    logger: &Logger,
    mut stop: tokio::sync::oneshot::Receiver<()>,
  ) {
    loop {
      tokio::select! {
        biased;
        _ = &mut stop => return,
        _ = tokio::time::sleep(std::time::Duration::from_secs(60)) => {}
      }
      logger.flush_recovery_failures();
      if let Ok(ctx) = logger.root() {
        let _ =
          ctx.scope(Self::reclaim(&self.db, now(), true)).await;
      } else {
        let _ = Self::reclaim(&self.db, now(), true).await;
      }
    }
  }

  #[cfg(test)]
  pub(crate) fn temporary() -> Self {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Self::new(
      sousarc_fjall::open(&dir.path().join("handles")).unwrap(),
    );
    store._temporary = Some(std::sync::Arc::new(dir));
    store
  }

  async fn reclaim(
    db: &SharedStore,
    time: u64,
    periodic: bool,
  ) -> Result<()> {
    let mut count = 0;
    let result = Self::sweep(db, time, &mut count).await;
    if let Some(ctx) = LogContext::current() {
      let event = if periodic {
        Event::JobRun
      } else {
        Event::ResourceOperation
      };
      let op = if periodic {
        Operation::HandlesReclaim
      } else {
        Operation::ExternalCleanup
      };
      let stage = if periodic {
        Stage::Expired
      } else {
        Stage::Prepare
      };
      if let Err(error) = &result {
        let mut row = failure(&ctx, event, op, error)
          .stage(stage)
          .count(count);
        if periodic
          && error.downcast_ref::<DbFailure>().is_none()
        {
          row = row.code(Code::JobFailed);
        }
        if let Ok(id) = row.emit()
          && !periodic
        {
          observation::caused_by(id);
        }
      } else {
        let level = if count == 0 {
          Level::Trace
        } else {
          Level::Debug
        };
        let _ = ctx
          .event(event, level)
          .operation(op)
          .stage(stage)
          .outcome(Outcome::Success)
          .count(count)
          .emit();
      }
    }
    result
  }

  async fn sweep(
    db: &SharedStore,
    time: u64,
    count: &mut u32,
  ) -> Result<()> {
    for (_, bytes) in db.scan_limited("expiry/", 32).await? {
      let binding: Binding = serde_json::from_slice(&bytes)?;
      if binding.expires_at > time {
        break;
      }
      let mut batch = Batch::default();
      binding.remove(&mut batch, &bytes);
      if db.commit(batch).await? {
        *count += 1;
      }
    }
    Ok(())
  }

  /// Called only after the authority has returned this document for this owner.
  pub(super) async fn issue(
    &self,
    owner: Uuid,
    key: Uuid,
    time: u64,
  ) -> Result<Handle> {
    self.bind(owner, key, time, true).await
  }

  pub(super) async fn for_search(
    &self,
    owner: Uuid,
    key: Uuid,
    time: u64,
  ) -> Result<Handle> {
    self.bind(owner, key, time, false).await
  }

  async fn bind(
    &self,
    owner: Uuid,
    key: Uuid,
    time: u64,
    renew: bool,
  ) -> Result<Handle> {
    Self::reclaim(&self.db, time, false).await?;
    observed(
      Operation::HandleIssue,
      self.bind_inner(owner, key, time, renew).await,
    )
  }

  async fn bind_inner(
    &self,
    owner: Uuid,
    key: Uuid,
    time: u64,
    renew: bool,
  ) -> Result<Handle> {
    let index = forward(owner, key);
    loop {
      let mut batch = Batch::default();
      let old = self.db.get(&index).await?;
      let existing = match old {
        Some(ref bytes) => {
          let binding: Binding = serde_json::from_slice(bytes)?;
          ensure!(
            binding.owner == owner && binding.key == key,
            "invalid document index"
          );
          if binding.expires_at > time
            && (!renew || binding.expires_at >= time + LIFETIME)
          {
            outcome(
              Operation::HandleIssue,
              Stage::Reused,
              Outcome::Success,
            );
            return Ok(binding.handle());
          }
          binding.remove(&mut batch, bytes);
          (binding.expires_at > time).then_some(binding.id)
        }
        None => {
          batch.checks.push((index.clone(), None));
          None
        }
      };
      let stage = if existing.is_some() {
        Stage::Updated
      } else {
        Stage::Created
      };
      let id = match existing {
        Some(id) => id,
        None => {
          let id = fresh(key)?;
          batch.checks.push((reverse(&id), None));
          id
        }
      };
      let binding = Binding {
        owner,
        key,
        id,
        expires_at: time + LIFETIME,
      };
      binding.insert(&mut batch)?;
      if self.db.commit(batch).await? {
        outcome(
          Operation::HandleIssue,
          stage,
          Outcome::Success,
        );
        return Ok(binding.handle());
      }
      outcome(
        Operation::HandleIssue,
        Stage::Retry,
        Outcome::Denied,
      );
    }
  }

  /// Resolving a handle alone must never extend its life.
  pub(super) async fn lookup(
    &self,
    owner: Uuid,
    id: &str,
    time: u64,
  ) -> Result<Option<Handle>> {
    observed(
      Operation::HandleLookup,
      self.lookup_inner(owner, id, time).await,
    )
  }

  async fn lookup_inner(
    &self,
    owner: Uuid,
    id: &str,
    time: u64,
  ) -> Result<Option<Handle>> {
    if id.len() != 11 || URL_SAFE_NO_PAD.decode(id).is_err() {
      outcome(
        Operation::HandleLookup,
        Stage::Lookup,
        Outcome::Denied,
      );
      return Ok(None);
    }
    let Some(bytes) = self.db.get(&reverse(id)).await? else {
      outcome(
        Operation::HandleLookup,
        Stage::Lookup,
        Outcome::Denied,
      );
      return Ok(None);
    };
    let binding: Binding = serde_json::from_slice(&bytes)?;
    if binding.owner != owner {
      outcome(
        Operation::HandleLookup,
        Stage::Lookup,
        Outcome::Denied,
      );
      return Ok(None);
    }
    if binding.expires_at <= time {
      outcome(
        Operation::HandleLookup,
        Stage::Expired,
        Outcome::Denied,
      );
      return Ok(None);
    }
    outcome(
      Operation::HandleLookup,
      Stage::Matched,
      Outcome::Success,
    );
    Ok(Some(binding.handle()))
  }

  /// Extend the caller's leases together, after checking the final reply.
  pub(super) async fn touch_batch(
    &self,
    owner: Uuid,
    handles: &[Handle],
    time: u64,
  ) -> Result<Option<Vec<Handle>>> {
    observed(
      Operation::HandleUpdate,
      self.touch_inner(owner, handles, time).await,
    )
  }

  async fn touch_inner(
    &self,
    owner: Uuid,
    handles: &[Handle],
    time: u64,
  ) -> Result<Option<Vec<Handle>>> {
    loop {
      let mut batch = Batch::default();
      let mut renewed = Vec::with_capacity(handles.len());
      for handle in handles {
        let Some(bytes) =
          self.db.get(&reverse(&handle.id)).await?
        else {
          outcome(
            Operation::HandleUpdate,
            Stage::Lookup,
            Outcome::Denied,
          );
          return Ok(None);
        };
        let mut binding: Binding =
          serde_json::from_slice(&bytes)?;
        if binding.owner != owner || binding.key != handle.key {
          outcome(
            Operation::HandleUpdate,
            Stage::Lookup,
            Outcome::Denied,
          );
          return Ok(None);
        }
        if binding.expires_at <= time {
          outcome(
            Operation::HandleUpdate,
            Stage::Expired,
            Outcome::Denied,
          );
          return Ok(None);
        }
        if binding.expires_at < time + LIFETIME {
          binding.remove(&mut batch, &bytes);
          binding.expires_at = time + LIFETIME;
          binding.insert(&mut batch)?;
        }
        renewed.push(binding.handle());
      }
      if batch.writes.is_empty() {
        outcome(
          Operation::HandleUpdate,
          Stage::Unchanged,
          Outcome::Success,
        );
        return Ok(Some(renewed));
      }
      if self.db.commit(batch).await? {
        outcome(
          Operation::HandleUpdate,
          Stage::Updated,
          Outcome::Success,
        );
        return Ok(Some(renewed));
      }
      outcome(
        Operation::HandleUpdate,
        Stage::Retry,
        Outcome::Denied,
      );
    }
  }

  /// Return the persisted lease if this handle is still usable.
  pub(super) async fn touch(
    &self,
    owner: Uuid,
    handle: &Handle,
    time: u64,
  ) -> Result<Option<Handle>> {
    Ok(
      self
        .touch_batch(owner, std::slice::from_ref(handle), time)
        .await?
        .and_then(|mut items| items.pop()),
    )
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[tokio::test]
  async fn lease_expiry_and_sweep_count_only_removed_entries() {
    let store = HandleStore::temporary();
    let owner = Uuid::nil();
    let handle = store.issue(owner, owner, 100).await.unwrap();
    let (logger, sink) = crate::logging_tests::capture();
    let ctx = logger.root().unwrap();
    ctx
      .scope(async {
        assert!(
          store
            .lookup(owner, &handle.id, handle.expires_at)
            .await
            .unwrap()
            .is_none()
        );
        assert!(
          store
            .touch(owner, &handle, handle.expires_at)
            .await
            .unwrap()
            .is_none()
        );
      })
      .await;
    for _ in 0..2 {
      logger
        .root()
        .unwrap()
        .scope(HandleStore::reclaim(
          &store.db,
          handle.expires_at,
          true,
        ))
        .await
        .unwrap();
    }
    let rows = sink.rows();
    assert_eq!(
      rows
        .iter()
        .filter(|r| r.outcome == Some(Outcome::Denied)
          && r.stage == Some(Stage::Expired))
        .count(),
      2
    );
    let jobs: Vec<_> = rows
      .iter()
      .filter(|row| row.event == Event::JobRun)
      .collect();
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[0].count, Some(1));
    assert_eq!(jobs[1].count, Some(0));
    assert!(jobs[0].trace_id != jobs[1].trace_id);
  }
}
