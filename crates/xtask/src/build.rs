//! Web and WASM builds and reusable staging operations.
use crate::{cargo, run};
use anyhow::{Context, Result, bail, ensure};
use std::{
  env, fs,
  path::{Path, PathBuf},
  process::Command,
};
use tempfile::{Builder, TempDir};

pub(crate) const ISOLATED_TARGET: &str = "target/xtask/build";
pub(crate) const PROTECTED_WORKSPACE_DIRS: &[&str] = &[
  ".cargo",
  ".git",
  ".sousarc",
  "crates",
  "doc",
  "examples",
  "graphify-out",
  "scripts",
  "skills",
  "src",
  "tests",
  "web",
];

pub(crate) fn target_base(root: &Path) -> Result<PathBuf> {
  let root = std::path::absolute(root)?;
  let target = env::var_os("SOUSARC_XTASK_TARGET_DIR")
    .map(PathBuf::from)
    .unwrap_or_else(|| root.join(ISOLATED_TARGET));
  ensure!(
    target.is_absolute(),
    "SOUSARC_XTASK_TARGET_DIR must be an absolute path"
  );
  let target = sousarc_layout::absolute_root(&target)?;
  ensure!(
    !root.starts_with(&target)
      && PROTECTED_WORKSPACE_DIRS
        .iter()
        .all(|path| !target.starts_with(root.join(path))),
    "Cargo target overlaps the workspace or a source directory: {}",
    target.display()
  );
  Ok(target)
}

// A user-selected base can be shared between worktrees. Cargo publishes
// same-named binaries there, but xtask still has to copy them after Cargo
// finishes. Keep the default layout and namespace only the external base.
pub(crate) fn target_dir(root: &Path) -> Result<PathBuf> {
  let base = target_base(root)?;
  if env::var_os("SOUSARC_XTASK_TARGET_DIR").is_none() {
    return Ok(base);
  }
  use sha2::{Digest, Sha256};
  let workspace = root.canonicalize()?;
  let key =
    Sha256::digest(workspace.as_os_str().as_encoded_bytes());
  sousarc_layout::absolute_root(
    &base.join(format!("workspace-{key:x}")),
  )
}

pub(crate) fn web(
  root: &Path,
  release: bool,
) -> Result<TempDir> {
  let web = root.join("web");
  let stage = stage_in(&web)?;
  let out = stage
    .path()
    .file_name()
    .context("Web staging directory name")?;
  let relative_dist = Path::new(out).join("dist");
  let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
  run(
    Command::new(npm).current_dir(&web).arg("ci"),
    "Install Web dependencies",
  )?;
  run(
    Command::new(npm)
      .current_dir(&web)
      .env("CARGO_TARGET_DIR", target_dir(root)?)
      .env(
        "SOUSARC_WASM_PROFILE",
        if release { "release" } else { "debug" },
      )
      .args(["run", "build", "--", "--outDir"])
      .arg(relative_dist),
    "Build Web client",
  )?;
  check_dist(&stage.path().join("dist"))?;
  Ok(stage)
}

pub(crate) fn stage_in(parent: &Path) -> Result<TempDir> {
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

pub(crate) fn create_private_dir(dir: &Path) -> Result<()> {
  #[cfg(unix)]
  {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(dir)?;
  }
  #[cfg(not(unix))]
  fs::create_dir(dir)?;
  Ok(())
}

pub(crate) fn check_dist(dist: &Path) -> Result<()> {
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

pub(crate) fn copy_tree(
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

pub(crate) fn test_wasm(root: &Path) -> Result<()> {
  ensure!(
    root.join("web/node_modules/prosemirror-model").is_dir(),
    "Install Web dependencies first with npm --prefix web ci"
  );
  let stage = tempfile::tempdir()
    .context("Create WASM test directory")?;
  let scratch = stage.path();
  let target = scratch.join("target");
  run(
    cargo()
      .current_dir(root)
      .env("SSDF_WASM_FIXTURES", scratch.join("fixtures"))
      .args([
        "test",
        "--locked",
        "-p",
        "sousarc-ssdf",
        "--test",
        "contract",
        "write_wasm_fixtures",
        "--",
        "--exact",
      ]),
    "Generate SSDF fixtures",
  )?;
  run(
    cargo()
      .current_dir(root)
      .args([
        "build",
        "--locked",
        "-p",
        "sousarc-ssdf",
        "--target",
        "wasm32-unknown-unknown",
        "--target-dir",
      ])
      .arg(&target),
    "Build SSDF for WASM tests",
  )?;
  run(
    Command::new("wasm-bindgen")
      .args(["--target", "nodejs", "--out-dir"])
      .arg(scratch.join("bindings"))
      .arg(target.join(
        "wasm32-unknown-unknown/debug/sousarc_ssdf.wasm",
      )),
    "Generate Node.js WASM bindings",
  )?;
  for script in
    ["crates/ssdf/tests/wasm.cjs", "web/tests/editor-wire.ts"]
  {
    run(
      Command::new("node")
        .current_dir(root)
        .arg(script)
        .arg(scratch),
      script,
    )?;
  }
  Ok(())
}
