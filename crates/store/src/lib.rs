//! 権威 DB の共通契約。成功時には全書込を永続化し、比較不一致では変更しない。
use anyhow::Result;
use async_trait::async_trait;
use std::{
  sync::Arc,
  time::{SystemTime, UNIX_EPOCH},
};

pub type SharedStore = Arc<dyn Store>;
pub type Record = (String, Vec<u8>);

#[derive(Debug, Default, Clone)]
pub struct Batch {
  pub checks: Vec<(String, Option<Vec<u8>>)>,
  pub writes: Vec<(String, Option<Vec<u8>>)>,
}

/// Unix 秒で表した排他的な期限。期限なしのバッチでは時刻を読まない。
pub fn deadline_expired(expires_at: Option<u64>) -> bool {
  expires_at.is_some_and(|expires| {
    SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .unwrap_or_default()
      .as_secs()
      >= expires
  })
}

#[async_trait]
pub trait Store: Send + Sync {
  async fn get(&self, key: &str) -> Result<Option<Vec<u8>>>;
  /// UTF-8 のバイト順で、一貫した時点の prefix 一覧を返す。
  async fn scan(&self, prefix: &str) -> Result<Vec<Record>>;
  /// Read at most `limit` rows in the same order as `scan`.
  async fn scan_limited(
    &self,
    prefix: &str,
    limit: usize,
  ) -> Result<Vec<Record>> {
    let mut rows = self.scan(prefix).await?;
    rows.truncate(limit);
    Ok(rows)
  }
  /// Read at most `limit` rows in reverse order within `prefix`. If provided,
  /// `before` is a key suffix relative to `prefix` and the bound is exclusive.
  async fn scan_before(
    &self,
    prefix: &str,
    before: Option<&str>,
    limit: usize,
  ) -> Result<Vec<Record>> {
    let before =
      before.map(|suffix| format!("{prefix}{suffix}"));
    Ok(
      self
        .scan(prefix)
        .await?
        .into_iter()
        .rev()
        .filter(|(key, _)| {
          before.as_ref().is_none_or(|end| key < end)
        })
        .take(limit)
        .collect(),
    )
  }
  async fn commit(&self, batch: Batch) -> Result<bool> {
    self.commit_before(batch, None).await
  }
  /// writer を取得し、確定直前に Unix 秒の期限を確認する。
  /// 期限到達・比較不一致のいずれも全書込を破棄して false を返す。
  async fn commit_before(
    &self,
    batch: Batch,
    expires_at: Option<u64>,
  ) -> Result<bool>;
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
  assert!(store.scan_limited(&prefix, 0).await?.is_empty());
  assert_eq!(
    store.scan_limited(&prefix, 1).await?,
    vec![(a.clone(), vec![1])]
  );
  assert_eq!(
    store.scan_before(&prefix, None, 1).await?,
    vec![(b.clone(), vec![2])]
  );
  assert_eq!(
    store.scan_before(&prefix, Some("B%"), 2).await?,
    vec![(a.clone(), vec![1])]
  );
  assert!(
    store
      .scan_before(&prefix, Some("A_青"), 1)
      .await?
      .is_empty()
  );
  assert!(
    store.scan_before(&prefix, None, 0).await?.is_empty()
  );
  let mut remove = Batch {
    checks: vec![(a.clone(), Some(vec![3]))],
    writes: vec![(a.clone(), None), (b.clone(), None)],
  };
  assert!(!store.commit(remove.clone()).await?);
  assert_eq!(store.get(&b).await?, Some(vec![2]));
  remove.checks[0].1 = Some(vec![1]);
  assert!(!store.commit_before(remove.clone(), Some(0)).await?);
  assert_eq!(store.get(&a).await?, Some(vec![1]));
  assert_eq!(store.get(&b).await?, Some(vec![2]));
  assert!(store.commit_before(remove, Some(u64::MAX)).await?);
  assert!(store.scan(&prefix).await?.is_empty());
  Ok(())
}

/// 呼び出し側で取得した書込ロックを期限後に解放し、待機中のバッチが破棄されることを確認する。
#[cfg(feature = "contract-tests")]
pub async fn verify_queued_expiry(
  store: SharedStore,
  release_writer: impl Future<Output = Result<()>>,
) -> Result<()> {
  use std::time::Duration;

  let key = format!("test/{}/queued", uuid::Uuid::now_v7());
  let expires =
    SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() + 2;
  let request = store.commit_before(
    Batch {
      writes: vec![(key.clone(), Some(vec![1]))],
      ..Batch::default()
    },
    Some(expires),
  );
  tokio::pin!(request);
  let remaining = (UNIX_EPOCH + Duration::from_secs(expires))
    .duration_since(SystemTime::now())?;
  tokio::select! {
    biased;
    result = &mut request => panic!("batch completed with writer held: {result:?}"),
    () = tokio::time::sleep(remaining) => {}
  }
  release_writer.await?;
  assert!(!request.await?);
  assert_eq!(store.get(&key).await?, None);
  Ok(())
}
