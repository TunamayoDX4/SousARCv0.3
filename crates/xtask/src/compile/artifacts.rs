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
  use sousarc_installer::diagnostic::Cause;
  let mut child = command
    .stdin(Stdio::null())
    .stderr(Stdio::null())
    .stdout(Stdio::piped())
    .spawn()
    .context(Cause::BuildProcess)?;
  let artifacts = child
    .stdout
    .take()
    .context(Cause::InvalidOutput)
    .and_then(|pipe| read_artifacts(BufReader::new(pipe)));
  if artifacts.is_err() {
    let _ = child.kill();
  }
  let status = child.wait().context(Cause::BuildProcess)?;
  let artifacts = artifacts.context(Cause::InvalidOutput)?;
  ensure!(status.success(), Cause::BuildProcess);
  Ok(artifacts)
}

fn read_artifacts(
  mut stdout: impl BufRead,
) -> Result<Vec<Value>> {
  const LINE_LIMIT: u64 = 4 * 1024 * 1024;
  const MAX_ARTIFACTS: usize = 4096;
  let mut artifacts = Vec::new();
  let mut line = Vec::new();
  loop {
    line.clear();
    use std::io::Read;
    if (&mut stdout)
      .take(LINE_LIMIT + 1)
      .read_until(b'\n', &mut line)?
      == 0
    {
      break;
    }
    ensure!(
      line.len() as u64 <= LINE_LIMIT,
      "Oversized Cargo response"
    );
    let message: Value = serde_json::from_slice(&line)
      .context("Invalid Cargo response")?;
    if message["reason"] == "compiler-artifact"
      && message["executable"].is_string()
    {
      ensure!(
        artifacts.len() < MAX_ARTIFACTS,
        "Too many Cargo artifacts"
      );
      let path = message["executable"]
        .as_str()
        .context("Missing executable")?;
      ensure!(
        Path::new(path).is_absolute()
          && !path.chars().any(char::is_control),
        "Invalid executable"
      );
      artifacts.push(serde_json::json!({
        "target": {"name": message["target"]["name"], "kind": [message["target"]["kind"][0]]},
        "package_id": message["package_id"],
        "profile": {"test": message["profile"]["test"]},
        "executable": path
      }));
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
    assert!(
      paths[&Role::Authority]
        == Path::new("/arbitrary target/authority-server")
    );
    assert!(server_paths(Vec::new(), &roles).is_err());
  }

  #[test]
  fn reject_unbounded_or_malformed_output_without_diagnostic_text()
   {
    for bytes in [
      b"private-value".to_vec(),
      vec![b'x'; 4 * 1024 * 1024 + 1],
    ] {
      let error = read_artifacts(&bytes[..]).unwrap_err();
      let diagnostic =
        sousarc_installer::diagnostic::Diagnostic::new(
          sousarc_installer::diagnostic::Stage::Build,
          &error,
        )
        .to_string();
      assert!(!diagnostic.contains("private-value"));
    }
    let diagnostic = br#"{"reason":"compiler-message","message":{"rendered":"PrivateValue"}}"#;
    assert!(
      read_artifacts(&diagnostic[..]).unwrap().is_empty()
    );
  }
}
