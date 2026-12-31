use anyhow::{Context, Result, ensure};
use sousarc_lindera::DictionaryAnalyzer;
use std::{
  env,
  fs::File,
  io::{self, Write},
  path::PathBuf,
  time::{Duration, Instant},
};
use tempfile::TempDir;
use zip::ZipArchive;

// Each integration test binary has one manual fixture runner. Protect
// dependency panics as well as explicit test failures in that process.
pub fn protect_panics() {
  std::panic::set_hook(Box::new(|_| write_notice(PanicNotice)));
}

struct PanicNotice;

#[expect(
  clippy::disallowed_methods,
  reason = "The fixture runner emits one fixed notice for dependency panics"
)]
fn write_notice(_: PanicNotice) {
  let _ = io::stderr().write_all(b"test.lindera.panic\n");
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dictionary {
  Ipadic,
  IpadicNeologd,
}

impl Dictionary {
  pub const ALL: [Self; 2] =
    [Self::Ipadic, Self::IpadicNeologd];

  pub fn name(self) -> &'static str {
    match self {
      Self::Ipadic => "ipadic",
      Self::IpadicNeologd => "ipadic-neologd",
    }
  }

  fn fingerprint(self) -> &'static str {
    match self {
      Self::Ipadic => {
        "46a7bc91df8649425f1628ce2943ab951eb82a39693cb1e888e750015d2eac50"
      }
      Self::IpadicNeologd => {
        "d7475a6cd4b52c7d865e4eef6357f423c48ad3ab21fae67b00e2e069fd77291d"
      }
    }
  }
}

pub fn open_dictionary(
  kind: Dictionary,
) -> Result<(TempDir, DictionaryAnalyzer, Duration)> {
  let name = kind.name();
  let archives = env::var_os("SOUSARC_LINDERA_FIXTURES")
    .context(
      "set SOUSARC_LINDERA_FIXTURES to the two ZIPs' directory",
    )?;
  let archive = PathBuf::from(archives)
    .join(format!("lindera-{name}-7.3.0.zip"));
  let file =
    File::open(&archive).context("open fixture ZIP")?;
  let temp = tempfile::tempdir()?;
  ZipArchive::new(file)?.extract(temp.path())?;

  let start = Instant::now();
  let dictionary = DictionaryAnalyzer::load(
    &temp.path().join(format!("lindera-{name}")),
  )?;
  let elapsed = start.elapsed();
  ensure!(
    dictionary.name == name
      && dictionary.fingerprint == kind.fingerprint(),
    "unexpected dictionary fixture"
  );
  Ok((temp, dictionary, elapsed))
}
