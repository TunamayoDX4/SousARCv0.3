//! Native Lindera analyzer for deployment-managed Japanese dictionaries.
#![forbid(unsafe_code)]

use std::{
  fs::File,
  io::{self, Read},
  path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use lindera::{
  analysis::tokenizer::Tokenizer,
  dictionary::{Metadata, load_fs_dictionary_with_options},
  mode::Mode,
  segmenter::Segmenter,
};
use sha2::{Digest, Sha256};
use sousarc_search::{Analyzer, Token};

/// Required analyzer inputs in fingerprint order.
pub const DICTIONARY_FILES: [&str; 9] = [
  "char_def.bin",
  "dict.trie",
  "dict.vals",
  "dict.valsidx",
  "dict.words",
  "dict.wordsidx",
  "matrix.mtx",
  "metadata.json",
  "unk.bin",
];

/// Whether `name` is a public dictionary asset, including the license notice.
pub fn is_dictionary_asset(name: &str) -> bool {
  name == "NOTICE.txt" || DICTIONARY_FILES.contains(&name)
}

/// Computes the fingerprint of an immutable IPADIC directory without loading a tokenizer.
pub fn ipadic_fingerprint(dir: &Path) -> Result<String> {
  let metadata = read_metadata(dir)?;
  ensure!(
    metadata.name == "ipadic",
    "expected IPADIC, found {:?}",
    metadata.name
  );
  fingerprint(dir)
}

pub struct DictionaryAnalyzer {
  pub name: String,
  pub fingerprint: String,
  dir: PathBuf,
  tokenizer: Tokenizer,
}

impl DictionaryAnalyzer {
  /// Opens a trusted, extracted IPADIC or IPADIC-NEologd directory.
  ///
  /// Its files must stay immutable during loading and for the lifetime
  /// of this analyzer. The large binaries are memory mapped.
  pub fn load(dir: &Path) -> Result<Self> {
    let dir = dir.canonicalize().with_context(|| {
      format!("resolve dictionary directory {}", dir.display())
    })?;
    ensure!(
      dir.is_dir(),
      "dictionary path is not an extracted directory: {}",
      dir.display()
    );

    let metadata = read_metadata(&dir)?;
    ensure!(
      matches!(
        metadata.name.as_str(),
        "ipadic" | "ipadic-neologd"
      ),
      "unsupported Lindera dictionary name {:?}",
      metadata.name
    );
    ensure!(
      metadata.format_version == 3,
      "unsupported Lindera dictionary format {} (expected 3)",
      metadata.format_version
    );
    let version = lindera::get_version();
    ensure!(
      metadata.lindera_version.as_deref() == Some(version),
      "unsupported Lindera dictionary engine version {:?} (expected {version})",
      metadata.lindera_version
    );
    for (index, field) in [
      (4, "part_of_speech"),
      (10, "base_form"),
      (11, "reading"),
    ] {
      ensure!(
        metadata.dictionary_schema.get_field_index(field)
          == Some(index),
        "invalid IPADIC dictionary schema: expected {field} at column {index}"
      );
    }

    let fingerprint = fingerprint(&dir)?;
    let dictionary =
      load_fs_dictionary_with_options(&dir, true)
        .with_context(|| {
          format!("load Lindera dictionary {}", dir.display())
        })?;
    let tokenizer = Tokenizer::new(Segmenter::new(
      Mode::Normal,
      dictionary,
      None,
    ));
    Ok(Self {
      name: metadata.name,
      fingerprint,
      dir,
      tokenizer,
    })
  }

  /// Returns the resolved directory backing the dictionary identity.
  pub fn dir(&self) -> &Path {
    &self.dir
  }
}

impl Analyzer for DictionaryAnalyzer {
  fn analyze(&self, text: &str) -> Result<Vec<Token>, String> {
    let tokens = self
      .tokenizer
      .tokenize(text)
      .map_err(|error| error.to_string())?;
    Ok(
      tokens
        .into_iter()
        .map(|mut token| Token {
          base_form: detail(token.get("base_form")),
          reading: detail(token.get("reading")),
          part_of_speech: detail(token.get("part_of_speech")),
          start: token.byte_start,
          end: token.byte_end,
          surface: token.surface.into_owned(),
        })
        .collect(),
    )
  }
}

fn detail(value: Option<&str>) -> Option<String> {
  value
    .filter(|value| !matches!(*value, "" | "*" | "UNK"))
    .map(str::to_owned)
}

fn read_metadata(dir: &Path) -> Result<Metadata> {
  let path = dir.join("metadata.json");
  let mut bytes = Vec::new();
  open_component(&path)?
    .0
    .read_to_end(&mut bytes)
    .with_context(|| format!("read {}", path.display()))?;
  Metadata::load(&bytes)
    .with_context(|| format!("parse {}", path.display()))
}

fn open_component(path: &Path) -> Result<(File, u64)> {
  let metadata =
    path.symlink_metadata().with_context(|| {
      format!("inspect dictionary component {}", path.display())
    })?;
  ensure!(
    metadata.is_file() && metadata.len() > 0,
    "dictionary component must be a nonempty regular file: {}",
    path.display()
  );
  let file = File::open(path).with_context(|| {
    format!("open dictionary component {}", path.display())
  })?;
  Ok((file, metadata.len()))
}

fn fingerprint(dir: &Path) -> Result<String> {
  let mut digest = Sha256::new();
  digest.update(b"sousarc-lindera-dictionary-v1\0");
  for name in DICTIONARY_FILES {
    let path = dir.join(name);
    let (mut file, len) = open_component(&path)?;
    digest.update((name.len() as u32).to_be_bytes());
    digest.update(name.as_bytes());
    digest.update(len.to_be_bytes());
    let copied = io::copy(&mut file, &mut digest)
      .with_context(|| format!("hash {}", path.display()))?;
    ensure!(
      copied == len,
      "dictionary component changed while hashing: {}",
      path.display()
    );
  }
  Ok(format!("{:x}", digest.finalize()))
}

#[cfg(test)]
mod tests {
  use std::fs;

  use super::*;

  fn metadata() -> Metadata {
    let mut fields = lindera::dictionary::Schema::default()
      .get_all_fields()
      .to_vec();
    fields[4] = "part_of_speech".into();
    Metadata {
      name: "ipadic".into(),
      format_version: 3,
      lindera_version: Some("7.3.0".into()),
      dictionary_schema: lindera::dictionary::Schema::new(
        fields,
      ),
      ..Metadata::default()
    }
  }

  fn load_error(dir: &Path, metadata: &Metadata) -> String {
    let json = serde_json::to_vec(metadata).unwrap();
    fs::write(dir.join("metadata.json"), json).unwrap();
    format!(
      "{:#}",
      DictionaryAnalyzer::load(dir).err().unwrap()
    )
  }

  #[test]
  fn rejects_unsupported_metadata_before_opening_binaries() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    assert!(
      load_error(
        path,
        &Metadata {
          name: "unidic".into(),
          ..metadata()
        },
      )
      .contains("unsupported Lindera dictionary name")
    );
    assert!(
      load_error(
        path,
        &Metadata {
          format_version: 2,
          ..metadata()
        },
      )
      .contains("unsupported Lindera dictionary format")
    );
    for version in [None, Some("7.2.0".into())] {
      assert!(
        load_error(
          path,
          &Metadata {
            lindera_version: version,
            ..metadata()
          },
        )
        .contains(
          "unsupported Lindera dictionary engine version"
        )
      );
    }
    assert!(
      load_error(
        path,
        &Metadata {
          dictionary_schema:
            lindera::dictionary::Schema::default(),
          ..metadata()
        },
      )
      .contains("invalid IPADIC dictionary schema")
    );
  }

  #[test]
  fn rejects_missing_or_empty_binary() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    assert!(
      load_error(path, &metadata()).contains("char_def.bin")
    );
    fs::write(path.join("char_def.bin"), []).unwrap();
    assert!(
      load_error(path, &metadata())
        .contains("must be a nonempty regular file")
    );
  }

  #[test]
  fn fingerprints_binary_contents_and_ignores_unrelated_files()
  {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    for name in DICTIONARY_FILES {
      fs::write(path.join(name), b"a").unwrap();
    }
    let first = fingerprint(path).unwrap();
    fs::write(path.join("NOTICE.txt"), b"notice").unwrap();
    assert_eq!(fingerprint(path).unwrap(), first);
    fs::write(path.join("dict.words"), b"b").unwrap();
    assert_ne!(fingerprint(path).unwrap(), first);
  }
}
