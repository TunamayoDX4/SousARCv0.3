use anyhow::Result;
use sousarc_documents::hooks::{
  DocumentEvent, DocumentHooks, EventType,
};

#[path = "../contract.rs"]
mod contract;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn fjall_consumers() -> Result<()> {
  let dir = tempfile::tempdir()?;
  let store = sousarc_fjall::open(&dir.path().join("db"))?;
  contract::competing_consumers(store.clone(), store).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn fjall_restart() -> Result<()> {
  let dir = tempfile::tempdir()?;
  let path = dir.path().join("db");
  contract::restart(async || sousarc_fjall::open(&path)).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn fjall_stalled_renewal() -> Result<()> {
  let dir = tempfile::tempdir()?;
  let store = sousarc_fjall::open(&dir.path().join("db"))?;
  contract::stalled_renewal(store.clone(), store).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires schema creation in SOUSARC_TEST_DATABASE_URL"]
async fn postgres() -> Result<()> {
  let mut url = url::Url::parse(&std::env::var(
    "SOUSARC_TEST_DATABASE_URL",
  )?)?;
  let admin = sqlx::PgPool::connect(url.as_str()).await?;
  let schema =
    format!("hook_test_{}", uuid::Uuid::now_v7().simple());
  sqlx::query(&format!("CREATE SCHEMA {schema}"))
    .execute(&admin)
    .await?;
  url.query_pairs_mut().append_pair(
    "options",
    &format!("-c search_path={schema}"),
  );
  let result = tokio::spawn(async move {
    let open = || {
      let url = url.clone();
      async move { sousarc_postgres::open(url.as_str()).await }
    };
    let (writer, peer) = tokio::try_join!(open(), open())?;
    contract::competing_consumers(writer, peer).await?;
    let (writer, peer) = tokio::try_join!(open(), open())?;
    contract::stalled_renewal(writer, peer).await?;
    contract::restart(open).await
  })
  .await;
  sqlx::query(&format!("DROP SCHEMA {schema} CASCADE"))
    .execute(&admin)
    .await?;
  result?
}
