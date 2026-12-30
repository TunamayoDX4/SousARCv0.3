mod artifacts;
mod output;
mod provenance;

mod standalone;

pub(crate) use output::{check_location, outside_build_output};
pub(crate) use sousarc_installer::request::{
  BuildArgs, Resource,
};
pub(crate) use standalone::{build_installer, standalone};

use crate::build::{check_dist, copy_tree};
use anyhow::{Context, Result, ensure};
use provenance::Provenance;
use sousarc_layout::{Layout, LogsPaths, Mode, Role};
use std::{fs, path::Path, process::Command};
use tempfile::TempDir;

pub(crate) struct Plan<'a> {
  pub command: &'a str,
  pub target: &'a str,
  pub mode: Mode,
  pub roles: &'a [(Role, bool)],
  pub web: Option<bool>,
}

impl Plan<'_> {
  pub fn includes_logs(&self) -> bool {
    cfg!(target_os = "linux") && !self.roles.is_empty()
  }
}

pub(crate) fn stage(
  workspace: &Path,
  stage: &Path,
  plan: &Plan<'_>,
) -> Result<()> {
  stage_with(
    workspace,
    stage,
    plan,
    crate::cargo,
    crate::build::web,
  )
}

fn stage_with(
  workspace: &Path,
  stage: &Path,
  plan: &Plan<'_>,
  cargo: impl Fn() -> Command,
  web: impl Fn(&Path, bool) -> Result<TempDir>,
) -> Result<()> {
  ensure!(
    fs::read_dir(stage)?.next().is_none(),
    "Staging directory is not empty: {}",
    stage.display()
  );
  for role in Role::ALL {
    ensure!(
      plan.roles.iter().filter(|(r, _)| *r == role).count()
        <= 1,
      "Duplicate build role: {}",
      role.name()
    );
  }
  let workspace = std::path::absolute(workspace)?;
  let provenance = Provenance::collect(&workspace, cargo())?;
  for release in [false, true] {
    let mut group = Vec::new();
    for &(role, role_release) in plan.roles {
      if role_release == release {
        let json =
          provenance.json(plan, role, plan.target, release)?;
        group.push((role, json));
      }
    }
    if group.is_empty() {
      continue;
    }
    let mut command = cargo();
    let roles: Vec<_> = group
      .iter()
      .map(|(role, json)| {
        command.env(role.build_info_env(), json);
        *role
      })
      .collect();
    let paths = artifacts::build_servers(
      command,
      &workspace,
      &provenance.environment.target,
      release,
      &roles,
    )?;
    for (role, json) in group {
      let layout = Layout::new(stage, role);
      fs::create_dir_all(layout.bin())?;
      let source = &paths[&role];
      fs::copy(source, layout.executable()).with_context(
        || format!("Copy server {}", source.display()),
      )?;
      fs::create_dir_all(layout.info())?;
      // The exact same UTF-8 bytes were passed to Cargo.
      fs::write(layout.build_info(), json)?;
    }
  }
  if plan.includes_logs() {
    let binary = stage.join(LogsPaths::EXECUTABLE);
    standalone::build_binary(
      cargo(),
      &workspace,
      &provenance.environment.target,
      true,
      LogsPaths::BINARY,
      &binary,
    )?;
    let info = provenance.logs_json(&binary)?;
    fs::write(stage.join(LogsPaths::BUILD_INFO), info)?;
  }
  if let Some(release) = plan.web {
    let layout = Layout::new(stage, Role::Content);
    let json =
      provenance.json(plan, Role::Content, "web", release)?;
    let built = web(&workspace, release)?;
    let dist = built.path().join("dist");
    check_dist(&dist)?;
    copy_tree(&dist, &layout.frontend())?;
    fs::create_dir_all(layout.info())?;
    fs::write(layout.web_info(), json)?;
  }
  Ok(())
}

#[cfg(test)]
pub(crate) mod tests;
