use super::Plan;
use anyhow::{Context, Result, ensure};
use sousarc_layout::{
  Build, BuildInfo, Environment, GitInfo, Paths, Role,
  SCHEMA_VERSION,
};
use std::{env, path::Path, process::Command};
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
    let version =
      rustc.lines().next().context("Missing rustc version")?;
    let cargo = command_output(
      cargo.current_dir(workspace).arg("--version"),
      "Cargo version",
    )?;
    Ok(Self {
      git,
      environment: Environment {
        os: env::consts::OS.into(),
        arch: env::consts::ARCH.into(),
        rustc: version.into(),
        cargo,
        target: target.into(),
      },
      built_at: OffsetDateTime::now_utc().format(&Rfc3339)?,
    })
  }

  pub(super) fn json(
    &self,
    plan: &Plan<'_>,
    destination: &Path,
    role: Role,
    target: &str,
    release: bool,
  ) -> Result<String> {
    let info = BuildInfo {
      schema_version: SCHEMA_VERSION,
      ssdf_schema_version: Some(sousarc_ssdf::SCHEMA_VERSION),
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
        destination: destination
          .to_str()
          .context("Destination is not UTF-8")?
          .into(),
      },
      paths: Paths::for_role(role),
    };
    info.validate(role)?;
    Ok(serde_json::to_string(&info)?)
  }
}

pub(super) fn rustc_info(workspace: &Path) -> Result<String> {
  let rustc = env::var_os("RUSTC")
    .or_else(|| env::var_os("CARGO_BUILD_RUSTC"))
    .unwrap_or_else(|| "rustc".into());
  command_output(
    Command::new(rustc).current_dir(workspace).arg("-vV"),
    "rustc version",
  )
}

pub(super) fn host_target(rustc: &str) -> Result<&str> {
  rustc
    .lines()
    .find_map(|line| line.strip_prefix("host: "))
    .filter(|target| !target.is_empty())
    .context("Missing host target in rustc version")
}

fn git_info(workspace: &Path) -> Result<GitInfo> {
  let commit = command_output(
    Command::new("git")
      .current_dir(workspace)
      .args(["rev-parse", "HEAD"]),
    "Git commit",
  )?;
  let branch = Command::new("git")
    .current_dir(workspace)
    .args(["symbolic-ref", "--quiet", "HEAD"])
    .output()
    .context("Read Git branch")?;
  let branch = if branch.status.success() {
    let reference = String::from_utf8(branch.stdout)?;
    Some(
      reference
        .trim()
        .strip_prefix("refs/heads/")
        .context("Invalid Git branch")?
        .to_owned(),
    )
  } else {
    ensure!(
      branch.status.code() == Some(1),
      "Read Git branch: {}",
      branch.status
    );
    None
  };
  let status = command_output(
    Command::new("git").current_dir(workspace).args([
      "status",
      "--porcelain=v1",
      "--untracked-files=normal",
    ]),
    "Git status",
  )?;
  Ok(GitInfo {
    commit,
    branch,
    dirty: !status.is_empty(),
  })
}

fn command_output(
  command: &mut Command,
  what: &str,
) -> Result<String> {
  let output = command
    .output()
    .with_context(|| format!("Read {what}"))?;
  ensure!(
    output.status.success(),
    "Read {what}: {}",
    output.status
  );
  Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}
