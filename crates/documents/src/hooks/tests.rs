use super::{DocumentEvent, DocumentHooks, EventType};
use anyhow::Result;
use async_trait::async_trait;
use sousarc_store::{
  Batch, Record, SharedStore, Store, deadline_expired,
};
use std::{
  collections::BTreeMap,
  sync::{Arc, Mutex},
};

mod backends;
pub(super) mod contract;
mod process;

#[derive(Default)]
pub(super) struct Memory(Mutex<BTreeMap<String, Vec<u8>>>);

#[async_trait]
impl Store for Memory {
  async fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
    Ok(self.0.lock().unwrap().get(key).cloned())
  }

  async fn scan(&self, prefix: &str) -> Result<Vec<Record>> {
    Ok(
      self
        .0
        .lock()
        .unwrap()
        .range(prefix.to_owned()..)
        .take_while(|(key, _)| key.starts_with(prefix))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect(),
    )
  }

  async fn commit_before(
    &self,
    batch: Batch,
    deadline: Option<u64>,
  ) -> Result<bool> {
    tokio::task::yield_now().await;
    let mut rows = self.0.lock().unwrap();
    if deadline_expired(deadline)
      || batch.checks.iter().any(|(key, expected)| {
        rows.get(key) != expected.as_ref()
      })
    {
      return Ok(false);
    }
    for (key, value) in batch.writes {
      if let Some(value) = value {
        rows.insert(key, value);
      } else {
        rows.remove(&key);
      }
    }
    Ok(true)
  }
}

#[test]
fn stable_registration() {
  let mut hooks = DocumentHooks::standard();
  assert_eq!(hooks.subscribers.len(), 1);
  assert!(hooks.register("", |_| async { Ok(()) }).is_err());
  hooks
    .register("search/v1", |_| async { Ok(()) })
    .unwrap();
  assert!(
    hooks
      .register("search/v1", |_| async { Ok(()) })
      .is_err()
  );
  assert_eq!(hooks.clone().subscribers.len(), 2);
}

#[tokio::test]
async fn competing_consumers() -> Result<()> {
  let store: SharedStore = Arc::new(Memory::default());
  contract::competing_consumers(store.clone(), store).await
}

#[tokio::test]
async fn restart() -> Result<()> {
  let store: SharedStore = Arc::new(Memory::default());
  contract::restart(async || Ok(store.clone())).await
}

#[tokio::test]
async fn stalled_renewal() -> Result<()> {
  let store: SharedStore = Arc::new(Memory::default());
  contract::stalled_renewal(store.clone(), store).await
}
