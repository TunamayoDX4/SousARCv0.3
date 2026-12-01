use std::{path::Path, sync::Arc};

use anyhow::{Context, Result, bail, ensure};
use async_trait::async_trait;
use fjall::{
  KeyspaceCreateOptions, PersistMode, Readable,
  SingleWriterTxDatabase, SingleWriterTxKeyspace,
};
use sousarc_store::{Batch, Record, SharedStore, Store};
use tokio::task::spawn_blocking;

const KEYSPACE: &str = "sousarc";
const FORMAT_KEY: &[u8] = b"format-version";
const FORMAT_VERSION: &[u8] = b"1";
const RECORD_PREFIX: &[u8] = b"\0";

#[derive(Clone)]
struct FjallStore {
  db: SingleWriterTxDatabase,
  keyspace: SingleWriterTxKeyspace,
}

/// Opens or creates the store and holds Fjall's exclusive lock.
/// Async callers can run this synchronous startup work on the blocking pool.
/// Records support keys up to 65,534 UTF-8 bytes.
pub fn open(path: &Path) -> Result<SharedStore> {
  let db = SingleWriterTxDatabase::builder(path)
    .open()
    .with_context(|| {
      format!("open Fjall at {}", path.display())
    })?;
  ensure!(
    db.keyspace_exists(KEYSPACE) || db.keyspace_count() == 0,
    "missing SousARC keyspace in Fjall at {}",
    path.display(),
  );
  let keyspace = db
    .keyspace(KEYSPACE, KeyspaceCreateOptions::default)
    .context("open SousARC keyspace")?;
  validate_format(&db, &keyspace).with_context(|| {
    format!("validate Fjall format at {}", path.display())
  })?;

  Ok(Arc::new(FjallStore { db, keyspace }))
}

fn validate_format(
  db: &SingleWriterTxDatabase,
  keyspace: &SingleWriterTxKeyspace,
) -> Result<()> {
  let mut tx =
    db.write_tx().durability(Some(PersistMode::SyncAll));
  match tx.get(keyspace, FORMAT_KEY)?.as_deref() {
    Some(FORMAT_VERSION) => Ok(()),
    Some(_) => {
      bail!("unsupported SousARC Fjall format version")
    }
    None => {
      ensure!(
        tx.is_empty(keyspace)?,
        "missing SousARC Fjall format version"
      );
      tx.insert(keyspace, FORMAT_KEY, FORMAT_VERSION);
      tx.commit()?;
      Ok(())
    }
  }
}

fn encode_key(key: &str) -> Option<Vec<u8>> {
  // Preserve UTF-8 ordering, keep even the empty key nonempty in Fjall,
  // and confine scans to user records.
  let max_key_len = usize::from(u16::MAX) - RECORD_PREFIX.len();
  (key.len() <= max_key_len)
    .then(|| [RECORD_PREFIX, key.as_bytes()].concat())
}

#[async_trait]
impl Store for FjallStore {
  async fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
    let Some(key) = encode_key(key) else {
      return Ok(None);
    };
    let store = self.clone();
    spawn_blocking(move || {
      let value =
        store.keyspace.get(key).context("read Fjall record")?;
      Ok(value.map(|bytes| bytes.to_vec()))
    })
    .await
    .context("join Fjall read task")?
  }

  async fn scan(&self, prefix: &str) -> Result<Vec<Record>> {
    let Some(prefix) = encode_key(prefix) else {
      return Ok(Vec::new());
    };
    let store = self.clone();
    spawn_blocking(move || {
      let snapshot = store.db.read_tx();
      snapshot
        .prefix(&store.keyspace, prefix)
        .map(|entry| {
          let (key, value) = entry
            .into_inner()
            .context("read Fjall scan entry")?;
          let key =
            std::str::from_utf8(&key[RECORD_PREFIX.len()..])
              .context("invalid UTF-8 in Fjall record key")?;
          Ok((key.to_owned(), value.to_vec()))
        })
        .collect()
    })
    .await
    .context("join Fjall scan task")?
  }

  async fn commit(&self, batch: Batch) -> Result<bool> {
    let store = self.clone();
    spawn_blocking(move || {
      let mut tx = store
        .db
        .write_tx()
        .durability(Some(PersistMode::SyncAll));
      for (key, expected) in batch.checks {
        let actual = match encode_key(&key) {
          Some(key) => tx.get(&store.keyspace, key)?,
          None => None,
        };
        if actual.as_deref() != expected.as_deref() {
          return Ok(false);
        }
      }
      for (key, value) in batch.writes {
        let key = encode_key(&key)
          .context("Fjall record key is too long")?;
        match value {
          Some(value) => {
            ensure!(
              u32::try_from(value.len()).is_ok(),
              "Fjall record value is too long"
            );
            tx.insert(&store.keyspace, key, value);
          }
          None => tx.remove(&store.keyspace, key),
        }
      }
      tx.commit().context("commit Fjall batch")?;
      Ok(true)
    })
    .await
    .context("join Fjall commit task")?
  }
}

#[cfg(test)]
mod tests;
