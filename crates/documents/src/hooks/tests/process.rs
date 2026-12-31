use super::contract::{document_batch, event, wait_empty};
use super::{DocumentEvent, DocumentHooks};
use anyhow::{Context, Result, bail, ensure};
use std::{
  fs::{self, OpenOptions},
  io::Write,
  path::{Path, PathBuf},
  process::Stdio,
  time::Duration,
};
use tokio::{process::Command, time::timeout};
use uuid::Uuid;

const CRASH_AFTER_EFFECT: i32 = 83;
const WORKER: &str = "hooks::tests::process::delivery_worker";

pub(super) async fn restart(backend: &str) -> Result<()> {
  let dir = tempfile::tempdir()?;
  let document = format!("process/{}", Uuid::now_v7());
  let events = [event(&document, 1), event(&document, 2)];
  fs::write(
    dir.path().join("events"),
    serde_json::to_vec(&events)?,
  )?;
  run_worker(backend, dir.path(), "crash", CRASH_AFTER_EFFECT)
    .await?;
  run_worker(backend, dir.path(), "resume", 0).await?;

  let log = fs::read_to_string(dir.path().join("effects"))?;
  let observed: Vec<DocumentEvent> = log
    .lines()
    .map(serde_json::from_str)
    .collect::<Result<_, _>>()?;
  assert!(
    observed
      == [
        events[0].clone(),
        events[0].clone(),
        events[1].clone()
      ]
  );
  Ok(())
}

async fn run_worker(
  backend: &str,
  dir: &Path,
  phase: &str,
  code: i32,
) -> Result<()> {
  let mut child = Command::new(std::env::current_exe()?)
    .args(["--exact", WORKER, "--ignored"])
    .env("SOUSARC_HOOK_TEST_DIRECTORY", dir)
    .env("SOUSARC_HOOK_TEST_BACKEND", backend)
    .env("SOUSARC_HOOK_TEST_PHASE", phase)
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .kill_on_drop(true)
    .spawn()?;
  let status = timeout(Duration::from_secs(45), child.wait()).await
    .with_context(|| format!("通知試験の子プロセスが時間内に終了しませんでした ({backend}, {phase})"))??;
  ensure!(
    status.code() == Some(code),
    "通知試験の子プロセスの結果が不正です ({backend}, {phase}, {status})"
  );
  Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "通知の実プロセス再開試験から起動する"]
async fn delivery_worker() -> Result<()> {
  let Some(dir) =
    std::env::var_os("SOUSARC_HOOK_TEST_DIRECTORY")
  else {
    return Ok(());
  };
  let dir = PathBuf::from(dir);
  let events: [DocumentEvent; 2] =
    serde_json::from_slice(&fs::read(dir.join("events"))?)?;
  let crash =
    std::env::var("SOUSARC_HOOK_TEST_PHASE")? == "crash";
  let store = match std::env::var("SOUSARC_HOOK_TEST_BACKEND")?
    .as_str()
  {
    "fjall" => sousarc_fjall::open(&dir.join("db"))?,
    "postgres" => {
      sousarc_postgres::open(&std::env::var(
        "SOUSARC_TEST_POSTGRES_URL",
      )?)
      .await?
    }
    _ => bail!("不明な通知試験バックエンド"),
  };
  let log = dir.join("effects");
  let mut hooks = DocumentHooks::default();
  hooks.register("process/observer", move |event| {
    let log = log.clone();
    async move {
      let mut file = OpenOptions::new()
        .append(true)
        .create(true)
        .open(log)?;
      writeln!(file, "{}", serde_json::to_string(&event)?)?;
      file.sync_all()?;
      // 副作用だけが確定した時点で OS プロセスを終了し、配送記録を未確認のまま残す。
      if crash {
        std::process::exit(CRASH_AFTER_EFFECT);
      }
      Ok(())
    }
  })?;
  if crash {
    for event in &events {
      ensure!(
        store.commit(document_batch(&hooks, event)?).await?,
        "文書版を確定できませんでした"
      );
    }
  } else {
    let key = format!("fixture/doc/{}", events[0].document);
    assert!(
      store.get(&key).await?
        == Some(2u64.to_be_bytes().to_vec())
    );
  }
  let worker = hooks.spawn(store.clone());
  wait_empty(&store, "documents/hooks/").await?;
  worker.abort();
  ensure!(!crash, "初回の副作用が実行されませんでした");
  Ok(())
}
