use super::*;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
mod storage;
use anyhow::bail;
use sousarc_store::{verify_contract, verify_queued_expiry};
#[cfg(not(unix))]
use tempfile::tempdir;

#[cfg(unix)]
fn tempdir() -> std::io::Result<tempfile::TempDir> {
  use std::{fs::Permissions, os::unix::fs::PermissionsExt};
  tempfile::Builder::new()
    .permissions(Permissions::from_mode(0o700))
    .tempdir()
}

#[cfg(unix)]
#[test]
fn creates_private_directories_and_rejects_broad_permissions()
-> Result<()> {
  use std::{fs, os::unix::fs::PermissionsExt};

  let dir = tempdir()?;
  let path = dir.path().join("nested/db");
  drop(open(&path)?);
  assert_eq!(
    fs::metadata(&path)?.permissions().mode() & 0o777,
    0o700
  );

  for mode in [0o750, 0o701] {
    fs::set_permissions(
      &path,
      fs::Permissions::from_mode(mode),
    )?;
    let error = open(&path)
      .err()
      .context("accepted broad permissions")?;
    assert!(error.to_string().contains("chmod 700"));
    assert!(
      !error.to_string().contains(path.to_str().unwrap())
    );
    assert_eq!(
      fs::metadata(&path)?.permissions().mode() & 0o777,
      mode
    );
  }
  fs::set_permissions(
    &path,
    fs::Permissions::from_mode(0o700),
  )?;
  open(&path)?;
  Ok(())
}

#[tokio::test]
async fn satisfies_shared_contract() -> Result<()> {
  let dir = tempdir()?;
  verify_contract(open(dir.path())?).await
}

#[tokio::test]
async fn writer_wait_checks_expiry() -> Result<()> {
  let dir = tempdir()?;
  let db =
    SingleWriterTxDatabase::builder(dir.path()).open()?;
  let keyspace =
    db.keyspace(KEYSPACE, KeyspaceCreateOptions::default)?;
  let store = Arc::new(FjallStore {
    db: db.clone(),
    keyspace,
  });
  let writer = db.write_tx();
  verify_queued_expiry(store, async move {
    drop(writer);
    Ok(())
  })
  .await
}

#[tokio::test]
async fn reopens_committed_records() -> Result<()> {
  let dir = tempdir()?;
  let path = dir.path();
  let store = open(path)?;
  assert!(store.scan("").await?.is_empty());
  assert!(
    store
      .commit(Batch {
        checks: vec![
          ("".into(), None),
          ("format-version".into(), None)
        ],
        writes: vec![
          ("".into(), Some(vec![])),
          ("format-version".into(), Some(vec![0, 255])),
          ("青".into(), Some(vec![1])),
          ("青".into(), Some(vec![2])),
        ],
      })
      .await?
  );
  drop(store);

  let store = open(path)?;
  assert_eq!(store.get("").await?, Some(vec![]));
  assert_eq!(
    store.scan("").await?,
    vec![
      ("".into(), vec![]),
      ("format-version".into(), vec![0, 255]),
      ("青".into(), vec![2]),
    ]
  );
  assert!(
    store
      .commit(Batch {
        checks: vec![("青".into(), Some(vec![2]))],
        writes: vec![("".into(), None), ("青".into(), None)],
      })
      .await?
  );
  drop(store);

  let store = open(path)?;
  assert_eq!(
    store.scan("").await?,
    vec![("format-version".into(), vec![0, 255])]
  );
  Ok(())
}

#[test]
fn opens_exclusively() -> Result<()> {
  let dir = tempdir()?;
  let store = open(dir.path())?;
  let Err(error) = open(dir.path()) else {
    bail!("opened an already locked store");
  };
  assert!(error.is::<StartupError>());
  assert!(error.to_string().contains("ロックされています"));
  drop(store);
  open(dir.path())?;
  Ok(())
}

#[test]
fn rejects_unknown_or_missing_format() -> Result<()> {
  for (marker, message) in [
    (
      Some(b"99".as_slice()),
      "SousARC の保存形式に対応していません",
    ),
    (None, "SousARC の保存形式の情報がありません"),
  ] {
    let dir = tempdir()?;
    let db =
      SingleWriterTxDatabase::builder(dir.path()).open()?;
    let keyspace =
      db.keyspace(KEYSPACE, KeyspaceCreateOptions::default)?;
    let mut tx =
      db.write_tx().durability(Some(PersistMode::SyncAll));
    tx.insert(&keyspace, b"\0record", b"value");
    if let Some(marker) = marker {
      tx.insert(&keyspace, FORMAT_KEY, marker);
    }
    tx.commit()?;
    drop(keyspace);
    drop(db);

    let Err(error) = open(dir.path()) else {
      bail!("opened a store with an invalid format marker");
    };
    assert!(error.is::<StartupError>());
    assert!(error.to_string().contains(message));
  }
  Ok(())
}

#[tokio::test]
async fn oversized_key_aborts_batch() -> Result<()> {
  let dir = tempdir()?;
  let store = open(dir.path())?;
  let oversized = "a".repeat(usize::from(u16::MAX));
  assert_eq!(store.get(&oversized).await?, None);
  assert!(store.scan(&oversized).await?.is_empty());
  let batch = Batch {
    checks: vec![],
    writes: vec![
      ("valid".into(), Some(vec![1])),
      (oversized.clone(), Some(vec![2])),
    ],
  };
  assert!(store.commit(batch).await.is_err());
  assert!(store.scan("").await?.is_empty());
  let longest = oversized[..oversized.len() - 1].to_owned();
  assert!(
    store
      .commit(Batch {
        checks: vec![(oversized, None)],
        writes: vec![(longest.clone(), Some(vec![1]))],
      })
      .await?
  );
  assert_eq!(store.get(&longest).await?, Some(vec![1]));
  Ok(())
}
