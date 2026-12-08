use super::{contract, process};
use anyhow::Result;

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

#[tokio::test]
async fn fjall_process_restart() -> Result<()> {
  process::restart("fjall").await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires a dedicated SOUSARC_TEST_POSTGRES_URL schema"]
async fn postgres() -> Result<()> {
  let url = std::env::var("SOUSARC_TEST_POSTGRES_URL")?;
  let open = || {
    let url = url.clone();
    async move { sousarc_postgres::open(&url).await }
  };
  let (writer, peer) = tokio::try_join!(open(), open())?;
  contract::competing_consumers(writer, peer).await?;
  let (writer, peer) = tokio::try_join!(open(), open())?;
  contract::stalled_renewal(writer, peer).await?;
  contract::restart(open).await?;
  process::restart("postgres").await
}
