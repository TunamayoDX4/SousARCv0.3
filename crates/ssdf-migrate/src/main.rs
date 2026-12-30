//! 少量の PostgreSQL 本文を対象とするオフライン移行。
//! 旧表の解釈は端末下書きと同じ TypeScript に限定する。
#![forbid(unsafe_code)]

mod converter;
mod output;
use converter::convert;
use output::{
  Failure, LogWrapperMigration, diagnostic, progress,
};

use anyhow::{Context, Result, ensure};
use clap::{Parser, ValueEnum};
use serde_json::Value;
use sousarc_ssdf::{
  Document, decode_named, pack_with_limit, unpack,
};
use sousarc_store::{Batch, SharedStore};
use std::{
  collections::{BTreeMap, BTreeSet},
  env,
  io::Read,
  path::PathBuf,
  process::ExitCode,
};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, ValueEnum)]
enum Mode {
  /// 全件を変換し、検証だけを行う
  Check,
  /// 停止中の DB に一括適用し、読み戻して索引を再構築する
  Apply,
  /// 旧版を拒否して保存済みの全件を検査する
  Verify,
}

#[derive(Parser)]
#[command(
  name = "sousarc-ssdf-migrate",
  bin_name = "sousarc-ssdf-migrate"
)]
struct Args {
  #[arg(value_enum, default_value = "check")]
  mode: Mode,
  #[arg(long, default_value_t = sousarc_transport::default_document_limit())]
  max_bytes: usize,
  #[arg(long, default_value = "scripts/upgrade-ssdf-v9.ts")]
  converter: PathBuf,
}

const PREFIXES: [&str; 2] =
  ["documents/body/", "documents/working-body/"];

fn decode(bytes: &[u8], limit: usize) -> Result<Value> {
  let mut decoder =
    zstd::stream::read::Decoder::with_buffer(bytes)?;
  let window = limit.max(2 * 1024 * 1024);
  decoder.window_log_max(
    (usize::BITS - (window - 1).leading_zeros()).min(30),
  )?;
  let mut raw = Vec::new();
  decoder
    .by_ref()
    .take((limit as u64).saturating_add(1))
    .read_to_end(&mut raw)?;
  ensure!(raw.len() <= limit, "expanded SSDF exceeds limit");
  decode_named(&raw)
}

#[derive(Default)]
struct Plan {
  batch: Batch,
  versions: BTreeMap<u64, usize>,
  owners: BTreeSet<Uuid>,
}

async fn inspect(
  store: &SharedStore,
  args: &Args,
) -> Result<Plan> {
  let mut plan = Plan::default();
  // Include scopes with no visible documents. The body scan also covers
  // old saved versions hidden behind working copies and deleted documents.
  for (key, revision) in
    store.scan("documents/revision/").await?
  {
    let owner = &key["documents/revision/".len()..];
    if let Ok(owner) = Uuid::parse_str(owner) {
      plan.owners.insert(owner);
    }
    plan.batch.checks.push((key, Some(revision)));
  }
  let mut counts = [0; 2];
  for (index, prefix) in PREFIXES.into_iter().enumerate() {
    let records = store.scan(prefix).await?;
    counts[index] = records.len();
    for (key, bytes) in records {
      let result: Result<Option<Vec<u8>>> = async {
        let value = decode(&bytes, args.max_bytes)?;
        let version = value["schema_version"]
          .as_u64()
          .context("missing schema_version")?;
        *plan.versions.entry(version).or_default() += 1;
        ensure!(
          (1..=u64::from(sousarc_ssdf::SCHEMA_VERSION))
            .contains(&version),
          "unsupported version {version}"
        );
        if version >= 10 {
          // Never pass a v10 or later document to the legacy table converter.
          unpack(&bytes, args.max_bytes)?;
          return Ok(None);
        }
        if version == 9 {
          // The preview stored block cells under the same version.
          // Never re-encode a valid current body. For check/apply the
          // converter must positively identify an old cell shape.
          let current = unpack(&bytes, args.max_bytes);
          if current.is_ok() || args.mode == Mode::Verify {
            current?;
            return Ok(None);
          }
        }
        ensure!(
          args.mode != Mode::Verify,
          "legacy SSDF v{version}"
        );
        let document =
          convert(&value, &args.converter, args.max_bytes)
            .await?;
        let new_bytes =
          pack_with_limit(&document, args.max_bytes)?;
        ensure!(
          unpack(&new_bytes, args.max_bytes)? == document,
          "SSDF round-trip failed"
        );
        Ok(Some(new_bytes))
      }
      .await;
      if let Some(new_bytes) = result? {
        plan.batch.writes.push((key.clone(), Some(new_bytes)));
      }
      plan.batch.checks.push((key, Some(bytes)));
    }
  }
  progress(LogWrapperMigration::Counts(
    args.mode,
    counts[0],
    counts[1],
    plan.batch.writes.len(),
  ));
  for (&version, &count) in &plan.versions {
    progress(LogWrapperMigration::Version(version, count));
  }
  Ok(plan)
}

fn main() -> ExitCode {
  std::panic::set_hook(Box::new(|_| {
    use std::io::Write;
    let _ = std::io::stderr().write_all(b"SSDF PANIC\n");
  }));
  let args = match Args::try_parse() {
    Ok(args) if args.max_bytes > 0 => args,
    Err(e)
      if e.kind() == clap::error::ErrorKind::DisplayHelp =>
    {
      progress(LogWrapperMigration::Usage);
      return ExitCode::SUCCESS;
    }
    _ => {
      diagnostic(LogWrapperMigration::Usage);
      return ExitCode::from(2);
    }
  };
  match execute(args) {
    Ok(()) => ExitCode::SUCCESS,
    Err(reason) => {
      diagnostic(LogWrapperMigration::Failed(reason));
      ExitCode::FAILURE
    }
  }
}

fn execute(args: Args) -> Result<(), Failure> {
  let runtime = sousarc_transport::startup_runtime()
    .map_err(|_| Failure::Runtime)?;
  runtime.block_on(async {
    let url = env::var("SOUSARC_DATABASE_URL")
      .map_err(|_| Failure::Database)?;
    let db = sousarc_postgres::open_existing(&url)
      .await
      .map_err(|_| Failure::Database)?;
    run(&db, args).await
  })
}

async fn run(
  db: &SharedStore,
  mut args: Args,
) -> Result<(), Failure> {
  let plan = inspect(db, &args).await.map_err(|err| {
    err.downcast::<Failure>().unwrap_or(Failure::Inspect)
  })?;
  if args.mode == Mode::Apply {
    let count = plan.versions.values().sum::<usize>();
    if count == 0 {
      return Err(Failure::Inspect);
    }
    if !plan.batch.writes.is_empty()
      && !db
        .commit(plan.batch)
        .await
        .map_err(|_| Failure::UnknownCommit)?
    {
      return Err(Failure::Conflict);
    }
    args.mode = Mode::Verify;
    let actual = inspect(db, &args)
      .await
      .map_err(|_| Failure::ReadBack)?;
    if actual.versions.values().sum::<usize>() != count
      || !actual
        .versions
        .range(10..)
        .eq(plan.versions.range(10..))
    {
      return Err(Failure::ReadBack);
    }
    for owner in plan.owners {
      sousarc_documents::prepare_search_index(
        db,
        owner,
        args.max_bytes,
      )
      .await
      .map_err(|_| Failure::Index)?;
    }
    progress(LogWrapperMigration::Indexed);
  }
  Ok(())
}

#[cfg(test)]
mod tests;
