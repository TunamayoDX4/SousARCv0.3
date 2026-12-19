use crate::{
  Component, RollbackFailed, cargo, check_absent, lock, parent,
  run,
};
use anyhow::{Context, Result, anyhow, bail, ensure};
use serde_json::Value;
use std::{
  fs,
  io::{BufRead, BufReader},
  path::{Path, PathBuf},
  process::{Command, Stdio},
};
use tempfile::{Builder, TempDir};

pub(crate) const SERVERS: [&str; 2] =
  ["sousarc-authority", "sousarc-content"];
pub(crate) const ISOLATED_TARGET: &str = "target/xtask/build";

pub(crate) fn build(
  root: &Path,
  component: Component,
  release: bool,
  web_out: Option<&Path>,
) -> Result<()> {
  if matches!(component, Component::Servers) {
    ensure!(
      web_out.is_none(),
      "--web-out-dir requires a Web build"
    );
  }
  if let Some(dest) = web_out {
    check_absent(dest)?;
  }
  if !matches!(component, Component::Web) {
    for binary in servers(root, release, false)? {
      println!("{}", binary.display());
    }
  }
  if !matches!(component, Component::Servers) {
    let stage = web(root)?;
    let source = stage.path().join("dist");
    if let Some(dest) = web_out {
      publish_new(dest, |stage| copy_tree(&source, stage))?;
      println!("{}", dest.display());
    } else {
      let dist = root.join("web/dist");
      replace_dist(&source, &dist)?;
      println!("{}", dist.display());
    }
  }
  Ok(())
}

pub(crate) fn deploy(
  root: &Path,
  dest: &Path,
  release: bool,
) -> Result<()> {
  publish_new(dest, |stage| {
    let binaries = servers(root, release, true)?;
    let web = web(root)?;
    let bin = stage.join("bin");
    fs::create_dir(&bin)?;
    for binary in binaries {
      fs::copy(
        &binary,
        bin
          .join(binary.file_name().context("Server filename")?),
      )
      .with_context(|| {
        format!("Copy server {}", binary.display())
      })?;
    }
    copy_tree(&web.path().join("dist"), &stage.join("web/dist"))
  })?;
  println!("Deployed to {}", dest.display());
  Ok(())
}

fn publish_new(
  dest: &Path,
  fill: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
  check_absent(dest)?;
  let _lock = lock(&parent(dest).join(".sousarc-deploy.lock"))?;
  check_absent(dest)?;
  let stage = stage_in(parent(dest))?;
  fill(stage.path())?;
  check_absent(dest)?;
  fs::rename(stage.path(), dest)
    .with_context(|| format!("Publish {}", dest.display()))?;
  Ok(())
}

pub(crate) fn servers(
  root: &Path,
  release: bool,
  isolated: bool,
) -> Result<[PathBuf; 2]> {
  let mut command = cargo();
  command.current_dir(root).args([
    "build",
    "--locked",
    "--bins",
    "--message-format=json-render-diagnostics",
  ]);
  for name in SERVERS {
    command.args(["-p", name]);
  }
  if release {
    command.arg("--release");
  }
  if isolated {
    command
      .arg("--target-dir")
      .arg(root.join(ISOLATED_TARGET));
  }
  let mut child = command
    .stdout(Stdio::piped())
    .spawn()
    .context("Run Cargo server build")?;
  let mut paths = [None, None];
  let stdout =
    child.stdout.take().expect("Cargo stdout is piped");
  let read = (|| -> Result<()> {
    for line in BufReader::new(stdout).lines() {
      let line = line?;
      let Ok(message) = serde_json::from_str::<Value>(&line)
      else {
        println!("{line}");
        continue;
      };
      if message["reason"] == "compiler-message"
        && let Some(rendered) =
          message["message"]["rendered"].as_str()
      {
        eprint!("{rendered}");
      }
      if message["reason"] != "compiler-artifact"
        || message["target"]["kind"][0] != "bin"
      {
        continue;
      }
      if let Some(path) = message["executable"].as_str() {
        for (name, result) in
          SERVERS.into_iter().zip(&mut paths)
        {
          if message["target"]["name"] == name {
            *result = Some(PathBuf::from(path));
          }
        }
      }
    }
    Ok(())
  })();
  let status =
    child.wait().context("Wait for Cargo server build")?;
  read.context("Read Cargo build output")?;
  ensure!(
    status.success(),
    "Cargo server build failed: {status}"
  );
  let [Some(authority), Some(content)] = paths else {
    bail!("Cargo did not report both server executables");
  };
  Ok([authority, content])
}

pub(crate) fn web(root: &Path) -> Result<TempDir> {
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
  builder
    .prefix(".deploy.")
    .tempdir_in(parent)
    .with_context(|| {
      format!(
        "Create staging directory in {}",
        parent.display()
      )
    })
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

pub(crate) fn replace_dist(
  source: &Path,
  dest: &Path,
) -> Result<()> {
  match dest.symlink_metadata() {
    Err(error)
      if error.kind() == std::io::ErrorKind::NotFound =>
    {
      return fs::rename(source, dest).with_context(|| {
        format!("Install Web client at {}", dest.display())
      });
    }
    Ok(metadata) => ensure!(
      metadata.is_dir(),
      "Expected a regular directory at {}",
      dest.display()
    ),
    Err(error) => {
      return Err(error)
        .with_context(|| format!("Read {}", dest.display()));
    }
  }

  let backup = stage_in(parent(dest))?;
  let previous = backup.path().join("previous");
  fs::rename(dest, &previous).with_context(|| {
    format!("Move aside {}", dest.display())
  })?;
  if let Err(error) = fs::rename(source, dest) {
    if let Err(restore) = fs::rename(&previous, dest) {
      let path = backup.keep();
      return Err(anyhow!(
        "Install {}: {error}; restore: {restore}; previous Web client: {}",
        dest.display(),
        path.join("previous").display()
      ).context(RollbackFailed));
    }
    return Err(error).with_context(|| {
      format!("Install Web client at {}", dest.display())
    });
  }
  Ok(())
}

pub(crate) fn test_wasm(root: &Path) -> Result<()> {
  ensure!(
    root.join("web/node_modules/prosemirror-model").is_dir(),
    "Install Web dependencies first with cargo xtask build web or npm --prefix web ci"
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

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn web_replacement_restores_previous_dist_if_install_fails()
  -> Result<()> {
    let dir = tempfile::tempdir()?;
    let dist = dir.path().join("dist");
    fs::create_dir(&dist)?;
    fs::write(dist.join("index.html"), b"previous Web client")?;
    assert!(
      replace_dist(&dir.path().join("missing"), &dist).is_err()
    );
    assert_eq!(
      fs::read(dist.join("index.html"))?,
      b"previous Web client"
    );
    Ok(())
  }

  #[test]
  fn publication_keeps_existing_release_and_removes_failed_stage()
  -> Result<()> {
    let dir = tempfile::tempdir()?;
    let dest = dir.path().join("release with space");
    assert!(
      publish_new(&dest, |stage| {
        fs::write(stage.join("partial"), b"incomplete")?;
        bail!("build failed")
      })
      .is_err()
    );
    assert!(!dest.exists());
    assert!(fs::read_dir(dir.path())?.all(|entry| {
      entry.unwrap().file_name() == ".sousarc-deploy.lock"
    }));
    publish_new(&dest, |stage| {
      fs::write(stage.join("artifact"), b"release")?;
      Ok(())
    })?;
    assert!(
      publish_new(&dest, |_| panic!(
        "must refuse an existing release"
      ))
      .is_err()
    );
    assert_eq!(fs::read(dest.join("artifact"))?, b"release");
    Ok(())
  }
}
