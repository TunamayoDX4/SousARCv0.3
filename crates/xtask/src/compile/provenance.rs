use super::Plan;
use anyhow::{Context, Result, ensure};
use sousarc_layout::{
  Build, BuildInfo, Environment, GitInfo, LOG_SCHEMA_VERSION,
  LogsBuildInfo, Mode, Paths, Role, SCHEMA_VERSION,
};
use std::{
  env, io,
  path::Path,
  process::{Command, Stdio},
};
use time::{
  OffsetDateTime, format_description::well_known::Rfc3339,
};

pub(super) struct Provenance {
  git: GitInfo,
  pub(super) environment: Environment,
  built_at: String,
}

impl Provenance {
  pub(super) fn collect(
    workspace: &Path,
    mut cargo: Command,
  ) -> Result<Self> {
    let git = git_info(workspace)?;
    let rustc = rustc_info(workspace)?;
    let target = host_target(&rustc)?;
    let version = tool_release(&rustc, "rustc")?;
    let cargo = command_output(
      cargo.current_dir(workspace).arg("--version"),
      "Cargo version",
    )?;
    Ok(Self {
      git,
      environment: Environment {
        os: env::consts::OS.into(),
        arch: env::consts::ARCH.into(),
        rustc: version,
        cargo: tool_release(&cargo, "cargo")?,
        target: target.into(),
      },
      built_at: OffsetDateTime::now_utc().format(&Rfc3339)?,
    })
  }

  pub(super) fn json(
    &self,
    plan: &Plan<'_>,
    role: Role,
    target: &str,
    release: bool,
  ) -> Result<String> {
    let info = BuildInfo {
      schema_version: SCHEMA_VERSION,
      ssdf_schema_version: Some(sousarc_ssdf::SCHEMA_VERSION),
      log_schema_version: (target != "web")
        .then_some(LOG_SCHEMA_VERSION),
      component: role,
      version: env!("CARGO_PKG_VERSION").into(),
      git: self.git.clone(),
      environment: self.environment.clone(),
      built_at: self.built_at.clone(),
      build: Build {
        command: plan.command.into(),
        mode: plan.mode,
        target: target.into(),
        release,
        destination: if plan.mode == Mode::System {
          "/"
        } else {
          "."
        }
        .into(),
      },
      paths: Paths::for_role(role),
    };
    let bytes = serde_json::to_string(&info)?;
    BuildInfo::check_public(bytes.as_bytes(), role)?;
    Ok(bytes)
  }

  pub(super) fn logs_json(
    &self,
    binary: &Path,
  ) -> Result<Vec<u8>> {
    LogsBuildInfo::generate(binary, &self.environment.target)
  }
}

pub(super) fn rustc_info(workspace: &Path) -> Result<String> {
  let rustc = env::var_os("RUSTC")
    .or_else(|| env::var_os("CARGO_BUILD_RUSTC"))
    .unwrap_or_else(|| "rustc".into());
  command_output(
    sousarc_installer::child::command(rustc)
      .current_dir(workspace)
      .arg("-vV"),
    "rustc version",
  )
}

pub(super) fn host_target(rustc: &str) -> Result<&str> {
  rustc
    .lines()
    .find_map(|line| line.strip_prefix("host: "))
    .filter(|target| *target == BuildInfo::NATIVE_TARGET)
    .context("Missing host target in rustc version")
}

fn git_info(workspace: &Path) -> Result<GitInfo> {
  let commit = command_output(
    sousarc_installer::child::command("git")
      .current_dir(workspace)
      .args(["rev-parse", "HEAD"]),
    "Git commit",
  )?;
  // Drain without retaining paths. Branch names are arbitrary input and
  // have no role in checking the commit or the signed artifact.
  let mut child = sousarc_installer::child::command("git")
    .current_dir(workspace)
    .args([
      "status",
      "--porcelain=v1",
      "--untracked-files=normal",
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .spawn()
    .context("Git status")?;
  let size = io::copy(
    &mut child.stdout.take().context("Git status")?,
    &mut io::sink(),
  );
  ensure!(child.wait()?.success(), "Git status");
  Ok(GitInfo {
    commit,
    branch: None,
    dirty: size? != 0,
  })
}

fn tool_release(output: &str, tool: &str) -> Result<String> {
  let mut parts = output.split_ascii_whitespace();
  ensure!(
    parts.next() == Some(tool),
    "Unexpected tool version"
  );
  let version = parts.next().context("Missing tool version")?;
  Ok(format!("{tool} {version}"))
}

fn command_output(
  command: &mut Command,
  what: &'static str,
) -> Result<String> {
  let (status, bytes) =
    sousarc_installer::child::capture(command, 4096)
      .context(what)?;
  ensure!(status.success(), "Cannot read build metadata");
  Ok(
    std::str::from_utf8(&bytes)
      .context(what)?
      .trim()
      .to_owned(),
  )
}
