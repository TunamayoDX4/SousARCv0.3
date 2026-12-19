mod artifacts;
mod provenance;

use crate::build::{check_dist, copy_tree};
use anyhow::{Context, Result, ensure};
use provenance::Provenance;
use sousarc_layout::{Layout, Mode, Role};
use std::{fs, path::Path, process::Command};
use tempfile::TempDir;

pub(crate) struct Plan<'a> {
  pub command: &'a str,
  pub target: &'a str,
  pub mode: Mode,
  pub roles: &'a [(Role, bool)],
  pub web: Option<bool>,
}

pub(crate) fn stage(
  workspace: &Path,
  stage: &Path,
  destination: &Path,
  plan: &Plan<'_>,
) -> Result<()> {
  stage_with(
    workspace,
    stage,
    destination,
    plan,
    crate::cargo,
    crate::build::web,
  )
}

fn stage_with(
  workspace: &Path,
  stage: &Path,
  destination: &Path,
  plan: &Plan<'_>,
  cargo: impl Fn() -> Command,
  web: impl Fn(&Path) -> Result<TempDir>,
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
        let json = provenance.json(
          plan,
          destination,
          role,
          plan.target,
          release,
        )?;
        group.push((role, json));
      }
    }
    if group.is_empty() {
      continue;
    }
    let paths = artifacts::build_servers(
      cargo(),
      &workspace,
      &provenance.environment.target,
      release,
      &group,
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
  if let Some(release) = plan.web {
    let layout = Layout::new(stage, Role::Content);
    let json = provenance.json(
      plan,
      destination,
      Role::Content,
      "web",
      release,
    )?;
    let built = web(&workspace)?;
    let dist = built.path().join("dist");
    check_dist(&dist)?;
    copy_tree(&dist, &layout.frontend())?;
    fs::create_dir_all(layout.info())?;
    fs::write(layout.web_info(), json)?;
  }
  Ok(())
}

#[cfg(test)]
mod tests;
