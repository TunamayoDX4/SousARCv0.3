use anyhow::{Context, Result};
use sousarc_lindera::DictionaryAnalyzer;
use std::{env, fs::File, path::PathBuf, time::Instant};
use tempfile::TempDir;
use zip::ZipArchive;

pub fn open_dictionary(
  name: &str,
) -> Result<(TempDir, DictionaryAnalyzer)> {
  let archives = env::var_os("SOUSARC_LINDERA_FIXTURES")
    .context(
      "set SOUSARC_LINDERA_FIXTURES to the two ZIPs' directory",
    )?;
  let archive = PathBuf::from(archives)
    .join(format!("lindera-{name}-7.3.0.zip"));
  let file = File::open(&archive)
    .with_context(|| format!("open {}", archive.display()))?;
  let temp = tempfile::tempdir()?;
  ZipArchive::new(file)?.extract(temp.path())?;

  let start = Instant::now();
  let dictionary = DictionaryAnalyzer::load(
    &temp.path().join(format!("lindera-{name}")),
  )?;
  eprintln!(
    "{} {} load: {:.3} ms",
    dictionary.name,
    dictionary.fingerprint,
    start.elapsed().as_secs_f64() * 1_000.0
  );
  Ok((temp, dictionary))
}
