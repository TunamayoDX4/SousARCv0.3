use super::{generate_files, openssl, prepare};
use anyhow::{Result, ensure};
use std::path::Path;

const PRIVATE: &str = "ed25519-private.pem";
pub(super) const PUBLIC: &str = "ed25519-public.pem";

pub(crate) fn generate_ed25519(dir: &Path) -> Result<()> {
  let dir = sousarc_layout::absolute_root(dir)?;
  crate::compile::outside_build_output(&dir)?;
  prepare(&dir)?;
  let destinations = [dir.join(PRIVATE), dir.join(PUBLIC)];
  generate_files(&dir, &destinations, |scratch| {
    openssl(
      scratch,
      "Generate Ed25519 private key",
      &["genpkey", "-algorithm", "ED25519", "-out", PRIVATE],
    )?;
    openssl(
      scratch,
      "Export Ed25519 public key",
      &["pkey", "-in", PRIVATE, "-pubout", "-out", PUBLIC],
    )?;
    verify_pair(scratch)
  })?;
  println!(
    "Ed25519 鍵ペアを生成しました  {}",
    crate::display::path(&dir)
  );
  Ok(())
}

fn verify_pair(dir: &Path) -> Result<()> {
  // Compare the public SPKI in the two files. Neither command
  // writes private key bytes to stdout.
  let expected = openssl(
    dir,
    "Check Ed25519 private key",
    &["pkey", "-in", PRIVATE, "-pubout", "-outform", "DER"],
  )?;
  let actual = openssl(
    dir,
    "Check Ed25519 public key",
    &[
      "pkey", "-pubin", "-in", PUBLIC, "-pubout", "-outform",
      "DER",
    ],
  )?;
  ensure!(
    !expected.is_empty() && expected == actual,
    "Ed25519 の秘密鍵と公開鍵が一致しません。"
  );
  Ok(())
}

#[cfg(test)]
#[test]
fn mismatched_pair_is_rejected() -> Result<()> {
  let root = tempfile::tempdir()?;
  let a = root.path().join("a");
  let b = root.path().join("b");
  generate_ed25519(&a)?;
  generate_ed25519(&b)?;
  std::fs::copy(a.join(PUBLIC), b.join(PUBLIC))?;
  assert!(verify_pair(&b).is_err());
  Ok(())
}
