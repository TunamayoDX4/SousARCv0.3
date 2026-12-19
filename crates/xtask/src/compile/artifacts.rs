use crate::build::ISOLATED_TARGET;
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
  group: &[(Role, String)],
) -> Result<BTreeMap<Role, PathBuf>> {
  command
    .current_dir(workspace)
    .args([
      "build",
      "--locked",
      "--bins",
      "--message-format=json-render-diagnostics",
      // Deployment uses native executable names and a single platform.
      // Pin the target to the same host triple recorded in BuildInfo.
      "--target",
      target,
      "--target-dir",
    ])
    .arg(workspace.join(ISOLATED_TARGET));
  if release {
    command.arg("--release");
  }
  for (role, json) in group {
    command
      .args(["-p", role.package()])
      .env(role.build_info_env(), json);
  }
  let mut child = command
    .stdout(Stdio::piped())
    .spawn()
    .context("Run Cargo server build")?;
  let stdout =
    child.stdout.take().expect("Cargo stdout is piped");
  let paths = read_artifacts(BufReader::new(stdout), group);
  let status =
    child.wait().context("Wait for Cargo server build")?;
  ensure!(
    status.success(),
    "Cargo server build failed: {status}"
  );
  paths.context("Read Cargo build output")
}

fn read_artifacts(
  stdout: impl BufRead,
  group: &[(Role, String)],
) -> Result<BTreeMap<Role, PathBuf>> {
  let mut paths = BTreeMap::new();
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
    if message["reason"] != "compiler-artifact"
      || message["target"]["kind"][0] != "bin"
    {
      continue;
    }
    if let Some(executable) = message["executable"].as_str() {
      for (role, _) in group {
        if message["target"]["name"] == role.binary() {
          let path = PathBuf::from(executable);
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
  }
  for (role, _) in group {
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
    let group = [(Role::Authority, String::new())];
    let paths =
      read_artifacts(output.as_bytes(), &group).unwrap();
    assert_eq!(paths.len(), 1);
    assert_eq!(
      paths[&Role::Authority],
      Path::new("/arbitrary target/authority-server")
    );
    assert!(read_artifacts(b"".as_slice(), &group).is_err());
  }
}
