//! Web and WASM builds and reusable staging operations.
use crate::{cargo, run};
use anyhow::{Context, Result, ensure};
use std::{
  env,
  path::{Path, PathBuf},
};
use tempfile::TempDir;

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
    sousarc_installer::child::command(npm)
      .current_dir(&web)
      .arg("ci"),
    "Install Web dependencies",
  )?;
  run(
    sousarc_installer::child::command(npm)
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

pub(crate) use sousarc_installer::staging::{
  check_dist, copy_tree, stage_in,
};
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
    sousarc_installer::child::command("wasm-bindgen")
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
      sousarc_installer::child::command("node")
        .current_dir(root)
        .arg(script)
        .arg(scratch),
      script,
    )?;
  }
  Ok(())
}
