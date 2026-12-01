//! 権威 DB の共通契約。成功時には全書込を永続化し、比較不一致では変更しない。
use anyhow::Result;
use async_trait::async_trait;
use std::sync::Arc;

pub type SharedStore = Arc<dyn Store>;
pub type Record = (String, Vec<u8>);

#[derive(Debug, Default, Clone)]
pub struct Batch {
  pub checks: Vec<(String, Option<Vec<u8>>)>,
  pub writes: Vec<(String, Option<Vec<u8>>)>,
}

#[async_trait]
pub trait Store: Send + Sync {
  async fn get(&self, key: &str) -> Result<Option<Vec<u8>>>;
  /// UTF-8 のバイト順で、一貫した時点の prefix 一覧を返す。
  async fn scan(&self, prefix: &str) -> Result<Vec<Record>>;
  async fn commit(&self, batch: Batch) -> Result<bool>;
}

#[cfg(feature = "contract-tests")]
pub async fn verify_contract(store: SharedStore) -> Result<()> {
  let prefix = format!("test/{}/", uuid::Uuid::now_v7());
  let a = format!("{prefix}A_青");
  let b = format!("{prefix}B%");
  let batch = Batch {
    checks: vec![(a.clone(), None), (b.clone(), None)],
    writes: vec![
      (b.clone(), Some(vec![2])),
      (a.clone(), Some(vec![1])),
    ],
  };
  let (x, y) = tokio::join!(
    store.commit(batch.clone()),
    store.commit(batch)
  );
  assert_ne!(x?, y?);
  assert_eq!(
    store.scan(&prefix).await?,
    vec![(a.clone(), vec![1]), (b.clone(), vec![2])]
  );
  let mut remove = Batch {
    checks: vec![(a.clone(), Some(vec![3]))],
    writes: vec![(a.clone(), None), (b.clone(), None)],
  };
  assert!(!store.commit(remove.clone()).await?);
  assert_eq!(store.get(&b).await?, Some(vec![2]));
  remove.checks[0].1 = Some(vec![1]);
  assert!(store.commit(remove).await?);
  assert!(store.scan(&prefix).await?.is_empty());
  Ok(())
}
