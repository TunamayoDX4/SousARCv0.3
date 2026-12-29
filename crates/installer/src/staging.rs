use anyhow::{Context, Result, bail, ensure};
use std::{fs, path::Path};
use tempfile::{Builder, TempDir};
pub fn stage_in(parent: &Path) -> Result<TempDir> {
  let mut builder = Builder::new();
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    builder.permissions(fs::Permissions::from_mode(0o700));
  }
  let stage = builder
    .prefix(".deploy.")
    .tempdir_in(parent)
    .with_context(|| {
      format!(
        "Create staging directory in {}",
        parent.display()
      )
    })?;
  #[cfg(windows)]
  crate::certs::restrict_stage(stage.path())?;
  Ok(stage)
}

pub fn create_private_dir(dir: &Path) -> Result<()> {
  #[cfg(unix)]
  {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(dir)?;
  }
  #[cfg(not(unix))]
  fs::create_dir(dir)?;
  Ok(())
}

pub fn check_dist(dist: &Path) -> Result<()> {
  ensure!(
    dist.join("index.html").is_file(),
    "Missing index.html in {}",
    dist.display()
  );
  let mut has_js = false;
  let mut has_wasm = false;
  for entry in
    fs::read_dir(dist.join("assets")).with_context(|| {
      format!("Read assets in {}", dist.display())
    })?
  {
    let entry = entry?;
    if entry.file_type()?.is_file() {
      let path = entry.path();
      has_js |= path
        .extension()
        .is_some_and(|extension| extension == "js");
      has_wasm |= path
        .extension()
        .is_some_and(|extension| extension == "wasm");
    }
  }
  ensure!(
    has_js && has_wasm,
    "Missing JavaScript or WASM in {}",
    dist.display()
  );
  Ok(())
}

pub fn copy_tree(
  source: &Path,
  dest: &Path,
) -> Result<()> {
  fs::create_dir_all(dest)?;
  for entry in fs::read_dir(source)
    .with_context(|| format!("Read {}", source.display()))?
  {
    let entry = entry?;
    let ty = entry.file_type()?;
    let dest = dest.join(entry.file_name());
    if ty.is_dir() {
      copy_tree(&entry.path(), &dest)?;
    } else if ty.is_file() {
      fs::copy(entry.path(), &dest)
        .with_context(|| format!("Copy {}", dest.display()))?;
    } else {
      bail!(
        "Unexpected entry in artifacts: {}",
        entry.path().display()
      );
    }
  }
  Ok(())
}

pub const MARKER: &str = ".sousarc-compile";
/// A compile directory can replace tests/ and wasm/ as complete trees.
/// Reserve the directory for compiler output to prevent nested installations.
pub fn outside_build_output(path: &Path) -> Result<()> {
  for ancestor in
    path.ancestors().filter(|p| p.parent().is_some())
  {
    ensure!(
      !ancestor.join(MARKER).try_exists()?,
      "コンパイル成果物と配備・設定の保存先を分けてください。"
    );
  }
  Ok(())
}

