//! The forward, reverse and ordered expiry indexes are changed by a single durable CAS.
use super::snapshot::SnapshotCache;
use anyhow::{Result, ensure};
use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use serde::{Deserialize, Serialize};
use sousarc_store::{Batch, SharedStore};
use std::{
  path::Path,
  sync::Arc,
  time::{Duration, SystemTime, UNIX_EPOCH},
};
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

#[derive(Clone)]
pub(crate) struct HandleStore {
  db: SharedStore,
  pub(super) snapshots: SnapshotCache,
  #[cfg(test)]
  _temporary: Option<std::sync::Arc<tempfile::TempDir>>,
}

impl HandleStore {
  pub(crate) fn open(path: &Path) -> Result<Self> {
    let db = sousarc_fjall::open(path)?;
    // Issuance also sweeps on demand, including when opened outside Tokio.
    // A running server can reclaim idle users' records without new traffic.
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
      let weak = Arc::downgrade(&db);
      runtime.spawn(async move {
        loop {
          tokio::time::sleep(Duration::from_secs(60)).await;
          let Some(db) = weak.upgrade() else {
            return;
          };
          if let Err(e) = Self::reclaim(&db, now()).await {
            eprintln!(
              "external handle expiry cleanup failed: {e}"
            );
          }
        }
      });
    }
    Ok(Self {
      db,
      snapshots: SnapshotCache::default(),
      #[cfg(test)]
      _temporary: None,
    })
  }

  #[cfg(test)]
  pub(crate) fn temporary() -> Self {
    let dir = tempfile::tempdir().unwrap();
    let mut store =
      Self::open(&dir.path().join("handles")).unwrap();
    store._temporary = Some(std::sync::Arc::new(dir));
    store
  }

  async fn reclaim(db: &SharedStore, time: u64) -> Result<()> {
    for (_, bytes) in db.scan_limited("expiry/", 32).await? {
      let binding: Binding = serde_json::from_slice(&bytes)?;
      if binding.expires_at > time {
        break;
      }
      let mut batch = Batch::default();
      binding.remove(&mut batch, &bytes);
      db.commit(batch).await?;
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
    Self::reclaim(&self.db, time).await?;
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
        return Ok(binding.handle());
      }
    }
  }

  /// Resolving a handle alone must never extend its life.
  pub(super) async fn lookup(
    &self,
    owner: Uuid,
    id: &str,
    time: u64,
  ) -> Result<Option<Handle>> {
    if id.len() != 11 || URL_SAFE_NO_PAD.decode(id).is_err() {
      return Ok(None);
    }
    let Some(bytes) = self.db.get(&reverse(id)).await? else {
      return Ok(None);
    };
    let binding: Binding = serde_json::from_slice(&bytes)?;
    Ok(
      (binding.owner == owner && binding.expires_at > time)
        .then(|| binding.handle()),
    )
  }

  /// Extend the caller's leases together, after checking the final reply.
  pub(super) async fn touch_batch(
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
          return Ok(None);
        };
        let mut binding: Binding =
          serde_json::from_slice(&bytes)?;
        if binding.owner != owner
          || binding.key != handle.key
          || binding.expires_at <= time
        {
          return Ok(None);
        }
        if binding.expires_at < time + LIFETIME {
          binding.remove(&mut batch, &bytes);
          binding.expires_at = time + LIFETIME;
          binding.insert(&mut batch)?;
        }
        renewed.push(binding.handle());
      }
      if batch.writes.is_empty()
        || self.db.commit(batch).await?
      {
        return Ok(Some(renewed));
      }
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
