//! The viewer is a single shared distribution component with no server role.
use crate::{BuildInfo, signature::files};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
  io,
  path::{Path, PathBuf},
};

/// JSONL version understood by the v0.3 viewer and emitted by both servers.
pub use sousarc_log_schema::SCHEMA_VERSION as LOG_SCHEMA_VERSION;
const INFO_VERSION: u32 = 1;

pub struct LogsPaths;

impl LogsPaths {
  pub const BINARY: &'static str = "sousarc-logs";
  pub const EXECUTABLE: &'static str = "usr/bin/sousarc-logs";
  pub const BUILD_INFO: &'static str =
    "usr/share/sousarc/info/build-info-logs.json";
  pub const MANIFEST: &'static str =
    "usr/share/sousarc/info/manifest-logs.json";
  pub const SIGNATURE: &'static str =
    "usr/share/sousarc/info/manifest-logs.json.sig";

  pub fn managed(root: &Path) -> [PathBuf; 4] {
    [
      Self::EXECUTABLE,
      Self::BUILD_INFO,
      Self::MANIFEST,
      Self::SIGNATURE,
    ]
    .map(|name| root.join(name))
  }
}

#[derive(
  Clone, Debug, Eq, PartialEq, Deserialize, Serialize,
)]
#[serde(deny_unknown_fields)]
pub struct LogsBuildInfo {
  schema_version: u32,
  component: String,
  pub version: String,
  target: String,
  pub log_schema_version: u8,
  release: bool,
  sha256: String,
}

impl LogsBuildInfo {
  /// For the producer only. The installer reads the binary as data.
  pub fn generate(
    binary: &Path,
    target: &str,
  ) -> Result<Vec<u8>> {
    let info = Self {
      schema_version: INFO_VERSION,
      component: LogsPaths::BINARY.into(),
      version: env!("CARGO_PKG_VERSION").into(),
      target: target.into(),
      log_schema_version: LOG_SCHEMA_VERSION,
      release: true,
      sha256: digest(binary)?,
    };
    info.validate()?;
    Ok(serde_json::to_vec(&info)?)
  }

  pub fn read(root: &Path) -> Result<Self> {
    let bytes =
      BuildInfo::read_bytes(&root.join(LogsPaths::BUILD_INFO))?;
    let info: Self = serde_json::from_slice(&bytes)?;
    info.validate()?;
    ensure!(
      serde_json::to_vec(&info)? == bytes
        && info.sha256
          == digest(&root.join(LogsPaths::EXECUTABLE))?,
      "閲覧ツールのビルド情報またはハッシュが不正です。"
    );
    Ok(info)
  }

  fn validate(&self) -> Result<()> {
    let mut version = self.version.split('.');
    ensure!(
      cfg!(target_os = "linux")
        && self.schema_version == INFO_VERSION
        && self.component == LogsPaths::BINARY
        && (0..3).all(|_| version.next().is_some_and(|part| {
          part
            .parse::<u32>()
            .is_ok_and(|n| n.to_string() == part)
        }))
        && version.next().is_none()
        && self.target == BuildInfo::NATIVE_TARGET
        && self.log_schema_version == LOG_SCHEMA_VERSION
        && self.release,
      "閲覧ツールの版・対象・プロファイルを確認してください。"
    );
    Ok(())
  }
}

fn digest(path: &Path) -> Result<String> {
  let mut hash = Sha256::new();
  ensure!(
    io::copy(&mut files::open(path)?, &mut hash)? > 0,
    "閲覧ツールが空です。"
  );
  Ok(format!("{:x}", hash.finalize()))
}
