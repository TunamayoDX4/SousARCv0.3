use crate::build::target_dir;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use sousarc_layout::Role;
use std::{
  collections::BTreeMap,
  io::{BufRead, BufReader},
  path::{Path, PathBuf},
  process::{Command, Stdio},
};

pub(super) fn build_servers(
  mut command: Command,
  workspace: &Path,
  target: &str,
  release: bool,
  roles: &[Role],
) -> Result<BTreeMap<Role, PathBuf>> {
  command.args(["build", "--bins"]);
  native_options(&mut command, workspace, target, release)?;
  for role in roles {
    command.args(["-p", role.package()]);
  }
  server_paths(run_artifacts(command)?, roles)
}

pub(super) fn native_options(
  command: &mut Command,
  workspace: &Path,
  target: &str,
  release: bool,
) -> Result<()> {
  command
    .current_dir(workspace)
    .args([
      "--locked",
      "--message-format=json-render-diagnostics",
      // Pin native builds to the host, even if Cargo is configured for
      // a different target.
      "--target",
      target,
      "--target-dir",
    ])
    .arg(target_dir(workspace)?);
  if release {
    command.arg("--release");
  }
  Ok(())
}

pub(super) fn run_artifacts(
  mut command: Command,
) -> Result<Vec<Value>> {
  let mut child = command
    .stdout(Stdio::piped())
    .spawn()
    .context("Run Cargo build")?;
  let stdout =
    child.stdout.take().expect("Cargo stdout is piped");
  let artifacts = read_artifacts(BufReader::new(stdout));
  let status = child.wait().context("Wait for Cargo build")?;
  ensure!(status.success(), "Cargo build failed: {status}");
  artifacts.context("Read Cargo build output")
}

fn read_artifacts(stdout: impl BufRead) -> Result<Vec<Value>> {
  let mut artifacts = Vec::new();
  for line in stdout.lines() {
    let line = line?;
    let Ok(message) = serde_json::from_str::<Value>(&line)
    else {
      continue;
    };
    if message["reason"] == "compiler-message"
      && let Some(rendered) =
        message["message"]["rendered"].as_str()
    {
      eprint!("{rendered}");
    }
    if message["reason"] == "compiler-artifact"
      && message["executable"].is_string()
    {
      artifacts.push(message);
    }
  }
  Ok(artifacts)
}

fn server_paths(
  artifacts: Vec<Value>,
  roles: &[Role],
) -> Result<BTreeMap<Role, PathBuf>> {
  let mut paths = BTreeMap::new();
  for message in artifacts {
    if message["target"]["kind"][0] != "bin" {
      continue;
    }
    for role in roles {
      if message["target"]["name"] == role.binary() {
        let path = PathBuf::from(
          message["executable"].as_str().unwrap(),
        );
        if let Some(previous) =
          paths.insert(*role, path.clone())
        {
          ensure!(
            previous == path,
            "Multiple executables reported for {}",
            role.binary()
          );
        }
      }
    }
  }
  for role in roles {
    ensure!(
      paths.contains_key(role),
      "Cargo did not report executable for {}",
      role.binary()
    );
  }
  Ok(paths)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn use_reported_executable_and_require_requested_roles() {
    let message = |name, kind, exe| {
      serde_json::json!({
        "reason": "compiler-artifact",
        "target": {"kind": [kind], "name": name},
        "executable": exe,
      })
      .to_string()
    };
    let output = [
      message(Role::Authority.binary(), "lib", "/ignored"),
      message(Role::Content.binary(), "bin", "/unrequested"),
      message(
        Role::Authority.binary(),
        "bin",
        "/arbitrary target/authority-server",
      ),
    ]
    .join("\n");
    let roles = [Role::Authority];
    let paths = server_paths(
      read_artifacts(output.as_bytes()).unwrap(),
      &roles,
    )
    .unwrap();
    assert_eq!(paths.len(), 1);
    assert_eq!(
      paths[&Role::Authority],
      Path::new("/arbitrary target/authority-server")
    );
    assert!(server_paths(Vec::new(), &roles).is_err());
  }
}
