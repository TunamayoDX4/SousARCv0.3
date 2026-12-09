use std::{path::Path, sync::Arc};

use anyhow::{Context, Result, ensure};
use async_trait::async_trait;
use fjall::{
  KeyspaceCreateOptions, PersistMode, Readable,
  SingleWriterTxDatabase, SingleWriterTxKeyspace,
};
use sousarc_startup::{StartupError, io_cause};
use sousarc_store::{
  Batch, Record, SharedStore, Store, deadline_expired,
};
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

/// ストアを開くか新規作成し、fjall の排他ロックを保持する。
/// 同期処理のため、非同期の実行中は必要に応じて blocking pool で呼ぶ。
/// キーの上限は UTF-8 で 65,534 バイト。
pub fn open(path: &Path) -> Result<SharedStore> {
  #[cfg(unix)]
  prepare_directory(path)?;
  let db = SingleWriterTxDatabase::builder(path)
    .open()
    .map_err(|error| open_failure(path, error))?;
  if !db.keyspace_exists(KEYSPACE) && db.keyspace_count() != 0 {
    return Err(
      format_failure(path, "SousARC の保存領域がありません。")
        .into(),
    );
  }
  let keyspace = db
    .keyspace(KEYSPACE, KeyspaceCreateOptions::default)
    .map_err(|error| open_failure(path, error))?;
  validate_format(path, &db, &keyspace)?;
  Ok(Arc::new(FjallStore { db, keyspace }))
}

fn open_failure(
  path: &Path,
  error: fjall::Error,
) -> StartupError {
  match error {
    fjall::Error::Locked => StartupError::new(
      "Fjall の初期化",
      "データディレクトリがロックされています。",
      "同じデータディレクトリを使うプロセスを確認し、そのプロセスを停止してから起動してください。",
    ).with_target(path.display()),
    fjall::Error::InvalidVersion(_) => format_failure(path, "Fjall の保存形式に対応していません。"),
    fjall::Error::Io(error) => directory_failure(path, &error),
    _ => StartupError::new(
      "Fjall の初期化",
      "Fjall のデータを読み込みまたは初期化できません。",
      "指定先と空き容量を確認してください。既存のデータは対応する SousARC のバージョンで開いてください。",
    ).with_target(path.display()),
  }
}

fn directory_failure(
  path: &Path,
  error: &std::io::Error,
) -> StartupError {
  StartupError::new(
    "Fjall の初期化",
    format!("データディレクトリを利用できません。{}", io_cause(error)),
    "ディレクトリの場所、空き容量、起動ユーザーの読み書き権限を確認してください。",
  ).with_target(path.display())
}

fn format_failure(
  path: &Path,
  cause: &'static str,
) -> StartupError {
  StartupError::new(
    "Fjall の保存形式の確認",
    cause,
    "指定先が SousARC のデータディレクトリか確認し、保存形式に対応するバージョンで開いてください。",
  ).with_target(path.display())
}

#[cfg(unix)]
fn prepare_directory(path: &Path) -> Result<(), StartupError> {
  use std::{
    fs,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
  };

  fs::DirBuilder::new()
    .mode(0o700)
    .recursive(true)
    .create(path)
    .map_err(|error| directory_failure(path, &error))?;
  let mode = fs::metadata(path)
    .map_err(|error| directory_failure(path, &error))?
    .permissions()
    .mode()
    & 0o777;
  if mode & 0o077 != 0 {
    return Err(StartupError::new(
      "Fjall の初期化",
      format!("データディレクトリの権限 {mode:04o} で他のユーザーもアクセスできます。"),
      "起動ユーザーの専用ディレクトリであることを確認し、そのディレクトリを chmod 700 で所有者専用にしてください。",
    ).with_target(path.display()));
  }
  Ok(())
}

fn validate_format(
  path: &Path,
  db: &SingleWriterTxDatabase,
  keyspace: &SingleWriterTxKeyspace,
) -> Result<(), StartupError> {
  let mut tx =
    db.write_tx().durability(Some(PersistMode::SyncAll));
  match tx
    .get(keyspace, FORMAT_KEY)
    .map_err(|error| open_failure(path, error))?
    .as_deref()
  {
    Some(FORMAT_VERSION) => Ok(()),
    Some(_) => Err(format_failure(
      path,
      "SousARC の保存形式に対応していません。",
    )),
    None => {
      if !tx
        .is_empty(keyspace)
        .map_err(|error| open_failure(path, error))?
      {
        return Err(format_failure(
          path,
          "SousARC の保存形式の情報がありません。",
        ));
      }
      tx.insert(keyspace, FORMAT_KEY, FORMAT_VERSION);
      tx.commit().map_err(|error| open_failure(path, error))?;
      Ok(())
    }
  }
}

fn encode_key(key: &str) -> Option<Vec<u8>> {
  // 共通の接頭辞で空キーも格納でき、UTF-8 順を保ったまま利用者のレコードだけを走査できる。
  let max_key_len = usize::from(u16::MAX) - RECORD_PREFIX.len();
  (key.len() <= max_key_len)
    .then(|| [RECORD_PREFIX, key.as_bytes()].concat())
}

fn scan_records(
  entries: impl Iterator<Item = fjall::Guard>,
  limit: usize,
) -> Result<Vec<Record>> {
  entries
    .take(limit)
    .map(|entry| {
      let (key, value) =
        entry.into_inner().context("read Fjall scan entry")?;
      let key =
        std::str::from_utf8(&key[RECORD_PREFIX.len()..])
          .context("invalid UTF-8 in Fjall record key")?;
      Ok((key.to_owned(), value.to_vec()))
    })
    .collect()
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
    self.scan_limited(prefix, usize::MAX).await
  }

  async fn scan_limited(
    &self,
    prefix: &str,
    limit: usize,
  ) -> Result<Vec<Record>> {
    let Some(prefix) = encode_key(prefix) else {
      return Ok(Vec::new());
    };
    let store = self.clone();
    spawn_blocking(move || {
      let snapshot = store.db.read_tx();
      scan_records(
        snapshot.prefix(&store.keyspace, prefix),
        limit,
      )
    })
    .await
    .context("join Fjall scan task")?
  }

  async fn scan_before(
    &self,
    prefix: &str,
    before: Option<&str>,
    limit: usize,
  ) -> Result<Vec<Record>> {
    let Some(prefix) = encode_key(prefix) else {
      return Ok(Vec::new());
    };
    let end = before.map(|suffix| {
      [prefix.as_slice(), suffix.as_bytes()].concat()
    });
    let store = self.clone();
    spawn_blocking(move || {
      let snapshot = store.db.read_tx();
      let entries = match end {
        Some(end) => {
          snapshot.range(&store.keyspace, prefix..end)
        }
        None => snapshot.prefix(&store.keyspace, prefix),
      };
      scan_records(entries.rev(), limit)
    })
    .await
    .context("join Fjall scan task")?
  }

  async fn commit_before(
    &self,
    batch: Batch,
    expires_at: Option<u64>,
  ) -> Result<bool> {
    let store = self.clone();
    spawn_blocking(move || {
      let mut tx = store
        .db
        .write_tx()
        .durability(Some(PersistMode::SyncAll));
      if deadline_expired(expires_at) {
        return Ok(false);
      }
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
      if deadline_expired(expires_at) {
        return Ok(false);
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
