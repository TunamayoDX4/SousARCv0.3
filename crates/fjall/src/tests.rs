use super::*;
use sousarc_store::verify_contract;
use tempfile::tempdir;

#[tokio::test]
async fn satisfies_shared_contract() -> Result<()> {
  let dir = tempdir()?;
  verify_contract(open(dir.path())?).await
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
  assert!(matches!(
    error.downcast_ref(),
    Some(fjall::Error::Locked)
  ));
  drop(store);
  open(dir.path())?;
  Ok(())
}

#[test]
fn rejects_unknown_or_missing_format() -> Result<()> {
  for (marker, message) in [
    (
      Some(b"99".as_slice()),
      "unsupported SousARC Fjall format version",
    ),
    (None, "missing SousARC Fjall format version"),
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
    assert_eq!(error.root_cause().to_string(), message);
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
