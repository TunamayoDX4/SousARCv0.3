//! Workspace-only producer. No installation path enters compile::stage.
use crate::{build, compile};
use anyhow::{Result, ensure};
use sousarc_installer::distribution::{
  self, LocalPayload, SourcePlan, Target, bundle,
};
use sousarc_layout::{Mode, Role, absolute_root};
use std::{fs, path::Path};

pub(crate) fn prepare(
  workspace: &Path,
  out: &Path,
  target: Target,
  release: bool,
) -> Result<()> {
  let out = absolute_root(out)?;
  ensure!(out.parent().is_some(), "準備先に / は使えません。");
  check_destination(workspace, &out)?;
  bundle::check_output(&out)?;
  let review =
    sousarc_installer::conflict::Plan::review([out.clone()])?;
  let parent = crate::parent(&out);
  fs::create_dir_all(parent)?;
  let stage = build::stage_in(parent)?;
  let roles = target.roles();
  let servers: Vec<_> =
    roles.iter().map(|&role| (role, release)).collect();
  let plan = compile::Plan {
    command: "prepare",
    target: target.label(),
    mode: Mode::System,
    roles: &servers,
    web: roles.contains(&Role::Content).then_some(release),
  };
  let digest = if plan.includes_logs() {
    compile_payload(workspace, stage.path(), &plan)?
  } else {
    compile::stage(workspace, stage.path(), &plan)?;
    bundle::write(stage.path(), roles)?
  };
  review.replace(|| {
    crate::check_absent(&out)?;
    fs::rename(stage.path(), &out)?;
    Ok(())
  })?;
  sousarc_installer::diagnostic::Progress::Bundle(
    sousarc_installer::diagnostic::Fingerprint::new(&digest)?,
  )
  .send()?;
  Ok(())
}

pub(crate) fn check_destination(
  workspace: &Path,
  root: &Path,
) -> Result<()> {
  ensure!(
    root != workspace && !workspace.starts_with(root),
    "ワークスペースの上書きはできません。"
  );
  compile::outside_build_output(root)?;
  let target = build::target_base(workspace)?;
  ensure!(
    !root.starts_with(&target) && !target.starts_with(root),
    "ビルド作業領域と配置先が重複しています {}",
    target.display()
  );
  for relative in [
    build::ISOLATED_TARGET,
    "web",
    "crates",
    ".git",
    "graphify-out",
  ] {
    ensure!(
      !root.starts_with(workspace.join(relative)),
      "ソースやビルド作業領域は配置先に指定できません {}",
      root.display()
    );
  }
  Ok(())
}

pub(crate) fn package(
  workspace: &Path,
  plan: SourcePlan,
) -> Result<LocalPayload> {
  let selection = &plan.selection;
  let base = build::target_dir(workspace)?;
  fs::create_dir_all(&base)?;
  let dir = build::stage_in(&base)?;
  let spec = compile::Plan {
    command: selection.command,
    target: selection.target,
    mode: selection.mode,
    roles: &selection.servers,
    web: selection.web,
  };
  let digest = compile_payload(workspace, dir.path(), &spec)?;
  Ok(LocalPayload { dir, digest, plan })
}

pub(crate) fn compile_payload(
  workspace: &Path,
  payload: &Path,
  spec: &compile::Plan<'_>,
) -> Result<String> {
  compile::stage(workspace, payload, spec)?;
  if spec.includes_logs() {
    bundle::write_v3(payload, spec.roles, spec.web, spec.mode)
  } else {
    bundle::write_v2(payload, spec.roles, spec.web, spec.mode)
  }
}

pub(crate) fn prepare_local(
  workspace: &Path,
  root: &Path,
  task: &sousarc_installer::Task,
) -> Result<LocalPayload> {
  use sousarc_installer::Task;
  let plan = match task {
    Task::Deploy { options, debug, .. } => {
      // Reject an obviously unsafe CLI destination before doing expensive work.
      ensure!(
        !root.join("bin").try_exists()?,
        "旧形式の配備先は使用できません。"
      );
      SourcePlan::install(
        options.target.unwrap_or(Target::All),
        *debug,
      )
    }
    Task::Update { options, .. } => SourcePlan::update(
      root,
      options.target,
      options.release,
      options.interactive,
      false,
    )?,
    _ => unreachable!(),
  };
  package(workspace, plan)
}

pub(crate) fn develop(
  workspace: &Path,
  dest: &Path,
  component: distribution::Component,
  release: bool,
) -> Result<()> {
  let root = absolute_root(dest)?;
  check_destination(workspace, &root)?;
  let payload = package(
    workspace,
    SourcePlan::development(component, release),
  )?;
  distribution::stage_local(&root, payload)?.install(|| Ok(()))
}

#[cfg(target_os = "linux")]
pub(crate) fn prepare_preview(
  workspace: &Path,
  root: &Path,
) -> Result<distribution::Pending> {
  check_destination(workspace, root)?;
  let plan = SourcePlan::update(
    root,
    Some(Target::All),
    false,
    false,
    true,
  )?;
  distribution::stage_local(root, package(workspace, plan)?)
}
