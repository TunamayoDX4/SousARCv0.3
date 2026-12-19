use super::{
  Component, Destination, Entry, Operation, Options, Pending,
  Scratch, Target, bundle,
  inspect::{Installed, installed, present},
  transaction,
};
use crate::{compile, config, permissions::Policy};
use anyhow::{Result, ensure};
use sousarc_layout::{Layout, Mode, Role, signature};
use std::{
  fs,
  path::{Path, PathBuf},
};

pub(super) struct Selection {
  pub command: &'static str,
  pub target: &'static str,
  pub mode: Mode,
  pub roles: Vec<Role>,
  pub servers: Vec<(Role, bool)>,
  pub web: Option<bool>,
  pub complete: bool,
}

impl Selection {
  pub fn development(
    component: Component,
    release: bool,
  ) -> Self {
    let roles = match component {
      Component::All | Component::Servers => Role::ALL.to_vec(),
      Component::Authority => vec![Role::Authority],
      Component::Content | Component::Web => {
        vec![Role::Content]
      }
    };
    let servers = roles
      .iter()
      .filter(|_| component != Component::Web)
      .map(|&role| (role, release))
      .collect();
    let web = matches!(
      component,
      Component::All | Component::Content | Component::Web
    )
    .then_some(release);
    Self {
      command: "dev-build",
      target: component.label(),
      mode: Mode::Development,
      roles,
      servers,
      web,
      complete: !matches!(
        component,
        Component::Web | Component::Servers
      ),
    }
  }

  pub fn deployment(
    options: &Options,
    operation: Operation,
    existing: &Installed,
    supplied: Option<Vec<Role>>,
  ) -> Result<Self> {
    let update = operation == Operation::Update;
    let roles = match (options.target, &supplied, update) {
      (Some(target), _, _) => target.roles().to_vec(),
      (_, Some(prepared), _) => prepared.clone(),
      (None, None, true) => existing.keys().copied().collect(),
      (None, None, false) => Role::ALL.to_vec(),
    };
    ensure!(
      !roles.is_empty(),
      "更新可能な配備がありません。旧構成を移行する場合は別のルートで deploy してください。"
    );
    if let Some(prepared) = &supplied {
      ensure!(
        prepared == &roles,
        "準備物と指定されたサーバーが一致しません。"
      );
    }
    for role in &roles {
      if update {
        ensure!(
          existing.contains_key(role),
          "{} は未配置です。先に deploy してください。",
          role.name()
        );
      } else {
        ensure!(
          !existing.contains_key(role),
          "{} は配置済みです。update を使用してください。",
          role.name()
        );
      }
    }
    let mode = match (supplied.is_some(), operation) {
      (true, _) => Mode::System,
      (_, Operation::Update) => existing[&roles[0]].build.mode,
      (_, Operation::Install { debug: true }) => {
        Mode::Development
      }
      (_, Operation::Install { debug: false }) => {
        Mode::Deployment
      }
    };
    Ok(Self::full(
      if update { "update" } else { "deploy" },
      mode,
      roles,
      existing,
      options.release || (!update && mode == Mode::Deployment),
    ))
  }

  // A full deployment, including preview, inherits each installed server's
  // profile independently. Web is built with the Content selection.
  pub(super) fn full(
    command: &'static str,
    mode: Mode,
    roles: Vec<Role>,
    existing: &Installed,
    force_release: bool,
  ) -> Self {
    let release = |role: &Role| {
      force_release
        || existing
          .get(role)
          .is_some_and(|info| info.build.release)
    };
    let target = if roles.len() == 2 {
      Target::All.label()
    } else {
      roles[0].name()
    };
    Self {
      command,
      target,
      mode,
      servers: roles
        .iter()
        .map(|&role| (role, release(&role)))
        .collect(),
      web: roles
        .contains(&Role::Content)
        .then(|| release(&Role::Content)),
      roles,
      complete: true,
    }
  }
}

pub(super) fn stage_installation(
  workspace: Option<&Path>,
  dest: Destination,
  existing: Installed,
  selection: Selection,
  stage: Scratch,
) -> Result<Pending> {
  let root = &dest.root;
  let system = selection.mode == Mode::System;
  let dev = selection.mode == Mode::Development;
  ensure!(
    existing
      .values()
      .all(|info| info.build.mode == selection.mode),
    "開発用と本番用を同じ配備先に混在できません。"
  );
  if !system && existing.is_empty() {
    for entry in fs::read_dir(root)? {
      let name = entry?.file_name();
      ensure!(
        name == "etc" || name == ".sousarc.lock",
        "空のディレクトリまたは新形式の配置先を指定してください。"
      );
    }
  }
  // A second installation must not reuse the first service's UID or GID.
  // Development TLS issues both halves on the initial installation.
  let roles: Vec<_> = Role::ALL
    .into_iter()
    .filter(|role| {
      dev
        || existing.contains_key(role)
        || selection.roles.contains(role)
    })
    .collect();
  let policy = Policy::new(system, &roles)?;
  let fresh: Vec<_> = selection
    .roles
    .iter()
    .copied()
    .filter(|role| !existing.contains_key(role))
    .collect();
  if let Some(workspace) = workspace {
    let plan = compile::Plan {
      command: selection.command,
      target: selection.target,
      mode: selection.mode,
      roles: &selection.servers,
      web: selection.web,
    };
    compile::stage(workspace, stage.path(), root, &plan)?;
    ensure!(
      existing == installed(root, !dev)?,
      "ビルド中に配置が変更されました。"
    );
  }

  let staged = stage.path();
  let mut entries = Vec::new();
  if !fresh.is_empty() {
    config::stage_defaults(root, staged, &fresh, dev)?;
    initial_files(root, staged, &fresh, &mut entries)?;
  }
  signature::stage_keys(root, staged, &selection.roles)?;
  if existing.is_empty() {
    add(
      &mut entries,
      Layout::new("", Role::Authority).keys(),
      false,
    );
  } else {
    for &role in &fresh {
      add(
        &mut entries,
        Layout::new("", role).product_keys(),
        false,
      );
    }
  }
  for &role in &selection.roles {
    let layout = Layout::new("", role);
    let server =
      selection.servers.iter().any(|(r, _)| *r == role);
    let web = selection.web.is_some();
    let mut artifact =
      |relative: PathBuf, changed: bool| -> Result<()> {
        if changed {
          add(&mut entries, relative, !fresh.contains(&role));
        } else if present(&root.join(&relative))? {
          // A development Web-only or servers-only build must sign both
          // halves without replacing the unchanged files or inventing metadata.
          transaction::copy(
            &root.join(&relative),
            &staged.join(&relative),
          )?;
        }
        Ok(())
      };
    artifact(layout.executable(), server)?;
    artifact(layout.build_info(), server)?;
    if role == Role::Content {
      artifact(layout.frontend(), web)?;
      artifact(layout.web_info(), web)?;
    }
    if server {
      bundle::check_embedded(&Layout::new(staged, role))?;
    }
    signature::sign(root, staged, role)?;
    add(
      &mut entries,
      layout.manifest(),
      !fresh.contains(&role),
    );
    add(
      &mut entries,
      layout.manifest_signature(),
      !fresh.contains(&role),
    );
  }
  Ok(Pending {
    dest,
    stage,
    roles: selection.roles,
    entries,
    policy,
    complete: selection.complete,
  })
}

fn add(
  entries: &mut Vec<Entry>,
  relative: PathBuf,
  replace: bool,
) {
  entries.push(Entry { relative, replace });
}

fn initial_files(
  root: &Path,
  stage: &Path,
  roles: &[Role],
  entries: &mut Vec<Entry>,
) -> Result<()> {
  let shared = Layout::new("", Role::Content);
  if !present(&root.join(shared.dictionaries()))? {
    fs::create_dir_all(stage.join(shared.dictionaries()))?;
    add(entries, shared.dictionaries(), false);
  }
  if roles.contains(&Role::Content)
    && !present(&root.join(shared.assets()))?
  {
    for sub in ["images", "fonts", "sounds"] {
      fs::create_dir_all(
        stage.join(shared.assets()).join(sub),
      )?;
    }
    add(entries, shared.assets(), false);
  }
  // Development TLS represents one paired suite, even on the first
  // single-role build. Only files staged by the generator can be installed.
  for role in Role::ALL {
    let tls = Layout::new("", role).tls();
    if stage.join(&tls).is_dir() {
      add(entries, tls, false);
    }
  }
  for &role in roles {
    let layout = Layout::new("", role);
    if stage.join(layout.config()).is_file() {
      add(entries, layout.config(), false);
    }
    if !stage.join(layout.tls()).exists()
      && !present(&root.join(layout.tls()))?
    {
      fs::create_dir_all(stage.join(layout.tls()))?;
      add(entries, layout.tls(), false);
    }
    for dir in [
      layout.db(),
      layout.connect_keys().join("private"),
      layout.connect_keys().join("public"),
      layout.log(),
      layout.cache(),
    ] {
      fs::create_dir_all(stage.join(dir))?;
    }
    if role == Role::Authority {
      fs::create_dir_all(stage.join(layout.images()))?;
    }
    for dir in [layout.data(), layout.cache(), layout.log()] {
      ensure!(
        !present(&root.join(&dir))?,
        "既存の実行時領域を保護しました {}",
        root.join(&dir).display()
      );
      add(entries, dir, false);
    }
  }
  Ok(())
}
