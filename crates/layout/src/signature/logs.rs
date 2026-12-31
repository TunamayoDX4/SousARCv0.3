use super::{files, keys, manifest::Artifact};
use crate::{
  Layout, LogsBuildInfo, LogsPaths, Role, absolute_root,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
  schema_version: u32,
  component: String,
  files: [Artifact; 2],
}

impl Manifest {
  fn collect(root: &Path) -> Result<Self> {
    Ok(Self {
      schema_version: 1,
      component: LogsPaths::BINARY.into(),
      files: [
        Artifact::collect(
          root,
          &root.join(LogsPaths::EXECUTABLE),
        )?,
        Artifact::collect(
          root,
          &root.join(LogsPaths::BUILD_INFO),
        )?,
      ],
    })
  }
}

fn message(bytes: &[u8]) -> Vec<u8> {
  let mut message = b"sousarc-logs-manifest-v1\0".to_vec();
  message.extend_from_slice(bytes);
  message
}

/// Use the existing deployment's common key or the newly staged key.
pub fn sign_logs(existing: &Path, stage: &Path) -> Result<()> {
  files::check_roots(existing, stage)?;
  let [_, _, manifest, signature] = LogsPaths::managed(stage);
  ensure!(
    !files::is_file(&manifest)? && !files::is_file(&signature)?,
    "閲覧ツールの署名済み一覧が既に存在します。"
  );
  let key = keys::common_signing_key(existing, stage)?;
  LogsBuildInfo::read(stage)?;
  let bytes =
    serde_json::to_vec_pretty(&Manifest::collect(stage)?)?;
  let signed = key.sign(&message(&bytes))?;
  files::write_new(&manifest, &bytes, 0o644)?;
  files::write_new(&signature, &signed, 0o644)
}

/// Verify only the independently signed viewer and its metadata.
pub fn verify_logs(root: &Path) -> Result<LogsBuildInfo> {
  let root = absolute_root(root)?;
  Layout::new(&root, Role::Authority)
    .check_system_trust_path()?;
  let [_, _, manifest, signature] = LogsPaths::managed(&root);
  let key = keys::common_verifying_key(&root)?;
  let bytes = files::read(&manifest)?;
  key.verify(&message(&bytes), &files::read(&signature)?)?;
  let signed: Manifest = serde_json::from_slice(&bytes)?;
  ensure!(
    signed == Manifest::collect(&root)?,
    "閲覧ツールの署名対象が一致しません。"
  );
  LogsBuildInfo::read(&root)
}
