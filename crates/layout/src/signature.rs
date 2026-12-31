//! Sign and verify the managed deployment artifacts for each server.
mod algorithm;
pub(crate) mod files;
mod keys;
mod logs;
mod manifest;

pub use logs::{sign_logs, verify_logs};

use crate::{Layout, Role};
use anyhow::{Result, ensure};
use std::path::Path;

const MAX_MANIFEST_BYTES: u64 = 16 * 1024 * 1024;

/// Validate reusable keys and generate only the missing key sets in stage.
/// The caller owns stage and installs it only after all checks have passed.
pub fn stage_keys(
  existing: &Path,
  stage: &Path,
  roles: &[Role],
) -> Result<()> {
  files::check_roots(existing, stage)?;
  keys::stage(existing, stage, roles)
}

/// Sign the artifacts already assembled in stage using a certified product key.
pub fn sign(
  existing: &Path,
  stage: &Path,
  role: Role,
) -> Result<()> {
  files::check_roots(existing, stage)?;
  let layout = Layout::new(stage, role);
  let key = keys::signing_key(existing, stage, role)?;
  let manifest = manifest::Manifest::collect(&layout, false)?;
  let bytes = serde_json::to_vec_pretty(&manifest)?;
  ensure!(
    bytes.len() as u64 <= MAX_MANIFEST_BYTES,
    "マニフェストが大きすぎます。"
  );
  let signature = key.sign(&bytes)?;

  // Do not replace even a partially prepared manifest.
  ensure!(
    !files::is_file(&layout.manifest())?
      && !files::is_file(&layout.manifest_signature())?,
    "署名済みマニフェストが既に存在します。"
  );
  files::write_new(&layout.manifest(), &bytes, 0o644)?;
  files::write_new(
    &layout.manifest_signature(),
    &signature,
    0o644,
  )
}

/// Verify the public-key chain, signature and entire managed artifact set.
/// Private keys are deliberately inaccessible to this operation.
pub fn verify(
  root: &Path,
  role: Role,
  complete: bool,
) -> Result<()> {
  let root = crate::absolute_root(root)?;
  let layout = Layout::new(&root, role);
  let key = keys::verifying_key(&root, role)?;
  let bytes = files::read_limited(
    &layout.manifest(),
    MAX_MANIFEST_BYTES,
  )?;
  let signature = files::read(&layout.manifest_signature())?;
  key.verify(&bytes, &signature)?;
  let signed = manifest::Manifest::decode(&bytes, role)?;
  let actual = manifest::Manifest::collect(&layout, complete)?;
  ensure!(
    signed == actual,
    "署名された成果物の一覧またはハッシュが一致しません。"
  );
  Ok(())
}

#[cfg(test)]
mod tests;
