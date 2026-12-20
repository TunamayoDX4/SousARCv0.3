use super::{
  Component, Destination, Entry, Operation, Options, Pending,
  Scratch, Target, bundle,
  inspect::{Installed, installed, present},
  transaction,
};
use crate::{
  compile, config, permissions::Policy, settings::Revision,
};
use anyhow::{Context, Result, ensure};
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
  pub internal_tls: Option<super::mtls::Issuance>,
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
      internal_tls: None,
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
      (None, None, true) => {
        existing.roles.keys().copied().collect()
      }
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
          existing.roles.contains_key(role),
          "{} は未配置です。先に deploy してください。",
          role.name()
        );
      } else {
        ensure!(
          !existing.roles.contains_key(role),
          "{} は配置済みです。update を使用してください。",
          role.name()
        );
      }
    }
    let mode = match (supplied.is_some(), operation) {
      (true, _) => Mode::System,
      (_, Operation::Update) => {
        existing.roles[&roles[0]].build.mode
      }
      (_, Operation::Install { debug: true, .. }) => {
        Mode::Development
      }
      (_, Operation::Install { debug: false, .. }) => {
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
          .roles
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
      web: roles.contains(&Role::Content).then(|| {
        force_release
          || existing.web.as_ref().map_or_else(
            || release(&Role::Content),
            |info| info.build.release,
          )
      }),
      roles,
      complete: true,
      internal_tls: None,
    }
  }
}

pub(super) fn stage_installation(
  workspace: Option<&Path>,
  dest: Destination,
  existing: Installed,
  selection: Selection,
  stage: Scratch,
  revisions: Option<Vec<Revision>>,
) -> Result<Pending> {
  let root = &dest.root;
  let system = selection.mode == Mode::System;
  let dev = selection.mode == Mode::Development;
  if let Some(revisions) = &revisions {
    check_revisions(
      root,
      &selection.roles,
      &existing,
      revisions,
    )?;
  }
  ensure!(
    existing
      .roles
      .values()
      .all(|info| info.build.mode == selection.mode),
    "開発用と本番用を同じ配備先に混在できません。"
  );
  if !system && existing.roles.is_empty() {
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
        || existing.roles.contains_key(role)
        || selection.roles.contains(role)
    })
    .collect();
  let policy = Policy::new(system, &roles)?;
  let fresh: Vec<_> = selection
    .roles
    .iter()
    .copied()
    .filter(|role| !existing.roles.contains_key(role))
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
  if let Some(revisions) = &revisions {
    for revision in revisions {
      revision.source.check_current()?;
    }
  }

  let staged = stage.path();
  let mut entries = Vec::new();
  if let Some(revisions) = &revisions {
    config::stage_revisions(
      root, staged, revisions, &fresh, dev,
    )?;
    for revision in revisions.iter().filter(|r| r.changed()) {
      add(
        &mut entries,
        Layout::new("", revision.source.role).config(),
        revision.source.original.is_some(),
      );
    }
  } else if !fresh.is_empty() {
    config::stage_defaults(root, staged, &fresh, dev)?;
    for &role in &fresh {
      let relative = Layout::new("", role).config();
      if staged.join(&relative).is_file() {
        add(&mut entries, relative, false);
      }
    }
  }
  if let Some(issuance) = &selection.internal_tls {
    issuance.stage(root, staged)?;
  }
  if !fresh.is_empty() {
    initial_files(root, staged, &fresh, &mut entries)?;
  }
  signature::stage_keys(root, staged, &selection.roles)?;
  if existing.roles.is_empty() {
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
    revisions: revisions.unwrap_or_default(),
    internal_tls: selection.internal_tls,
  })
}

fn check_revisions(
  root: &Path,
  roles: &[Role],
  existing: &Installed,
  revisions: &[Revision],
) -> Result<()> {
  ensure!(
    revisions.len() == roles.len(),
    "選択されたサーバーと設定の数が一致しません。"
  );
  for &role in roles {
    let mut matching =
      revisions.iter().filter(|r| r.source.role == role);
    let revision = matching.next().with_context(|| {
      format!("{} の設定がありません。", role.name())
    })?;
    ensure!(
      matching.next().is_none()
        && revision.source.path
          == Layout::new(root, role).config(),
      "{} の設定ファイルの指定が不正です。",
      role.name()
    );
    ensure!(
      !existing.roles.contains_key(&role)
        || revision.source.original.is_some(),
      "{} の配備済みの設定がありません。",
      role.name()
    );
    revision.source.check_current()?;
  }
  Ok(())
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
  // A TLS issuance spans both roles. Add only the staged files so an
  // existing directory can keep independently managed public HTTPS keys.
  for role in Role::ALL {
    let tls = Layout::new("", role).tls();
    if stage.join(&tls).is_dir() {
      if present(&root.join(&tls))? {
        // A role using external TLS can already have a directory, even
        // before the other role requests its first development suite.
        // Add only generated files and never replace existing material.
        for file in fs::read_dir(stage.join(&tls))? {
          add(entries, tls.join(file?.file_name()), false);
        }
      } else {
        add(entries, tls, false);
      }
    }
  }
  for &role in roles {
    let layout = Layout::new("", role);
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

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{build, settings::Source};
  use anyhow::bail;
  use sousarc_layout::Paths;

  fn draft(
    root: &Path,
    role: Role,
    text: &str,
  ) -> Result<Revision> {
    Ok(Revision {
      source: Source::at_root(root, role)?,
      text: text.to_owned(),
    })
  }

  // A supplied stage has the same file layout as a compiled stage. Use
  // inexpensive, but genuinely signed and verified, server artifacts.
  fn artifacts(
    stage: &Path,
    root: &Path,
    label: &str,
  ) -> Result<()> {
    for role in Role::ALL {
      let layout = Layout::new(stage, role);
      let mut info = serde_json::json!({
        "schema_version": 2, "ssdf_schema_version": 9,
        "component": role,
        "version": "0.3.0", "built_at": label,
        "git": {"commit": "0".repeat(40), "branch": "test", "dirty": false},
        "environment": {"os":"linux", "arch":"x86_64", "rustc":"test", "cargo":"test", "target":"host"},
        "build": {"command":"deploy", "mode":"deployment", "target":"all", "release":true, "destination":root},
        "paths": Paths::for_role(role),
      });
      let bytes = serde_json::to_vec(&info)?;
      fs::create_dir_all(layout.bin())?;
      fs::create_dir_all(layout.info())?;
      fs::write(layout.executable(), &bytes)?;
      fs::write(layout.build_info(), bytes)?;
      if role == Role::Content {
        info["build"]["target"] = "web".into();
        fs::write(
          layout.web_info(),
          serde_json::to_vec(&info)?,
        )?;
        let assets = layout.frontend().join("assets");
        fs::create_dir_all(&assets)?;
        fs::write(layout.frontend().join("index.html"), label)?;
        fs::write(assets.join("app.js"), "js")?;
        fs::write(assets.join("app.wasm"), "wasm")?;
      }
    }
    Ok(())
  }

  fn pending(
    root: &Path,
    revisions: Vec<Revision>,
    label: &str,
  ) -> Result<Pending> {
    let dest = Destination::open(root.to_owned(), true)?;
    let existing = installed(root, true)?;
    let selection = Selection::full(
      if existing.roles.is_empty() {
        "deploy"
      } else {
        "update"
      },
      Mode::Deployment,
      Role::ALL.to_vec(),
      &existing,
      true,
    );
    let stage =
      Scratch(build::stage_in(&std::env::temp_dir())?);
    artifacts(stage.path(), root, label)?;
    stage_installation(
      None,
      dest,
      existing,
      selection,
      stage,
      Some(revisions),
    )
  }

  #[test]
  fn accepted_settings_share_publication_and_rollback_with_artifacts()
  -> Result<()> {
    let root = Scratch(tempfile::tempdir()?);
    let a = Layout::new(root.path(), Role::Authority);
    let c = Layout::new(root.path(), Role::Content);
    // A config generated independently before deploying a new service.
    fs::create_dir_all(a.config_dir())?;
    fs::write(a.config(), "# original\n")?;
    let policy = Policy::new(false, &Role::ALL)?;
    policy.apply(root.path(), &a.config_dir())?;
    policy.apply(root.path(), &a.config())?;
    let new = || -> Result<Vec<Revision>> {
      Ok(vec![
        draft(root.path(), Role::Authority, "# edited\n")?,
        draft(root.path(), Role::Content, "# created\n")?,
      ])
    };
    let candidate = pending(root.path(), new()?, "first")?;
    let failure = candidate.install(|| {
      assert_eq!(fs::read_to_string(a.config())?, "# edited\n");
      assert_eq!(
        fs::read_to_string(c.config())?,
        "# created\n"
      );
      assert!(a.executable().is_file());
      bail!("test validation failure")
    });
    assert!(
      failure
        .unwrap_err()
        .to_string()
        .contains("test validation failure")
    );
    assert_eq!(fs::read_to_string(a.config())?, "# original\n");
    assert!(!c.config().exists());
    assert!(!a.executable().exists());
    assert!(!a.keys().exists());

    pending(root.path(), new()?, "first")?
      .install(|| Ok(()))?;
    let initial_executable = fs::read(a.executable())?;
    let initial_page =
      fs::read(c.frontend().join("index.html"))?;
    let original_key =
      fs::read(a.keys().join("private/signature-priv.pem"))?;
    fs::write(a.db().join("data"), "persistent")?;
    fs::write(c.tls().join("custom.key"), "certificate")?;
    let update = || -> Result<Vec<Revision>> {
      Ok(vec![
        draft(root.path(), Role::Authority, "# edited\n")?,
        draft(root.path(), Role::Content, "# changed\n")?,
      ])
    };
    #[cfg(unix)]
    let unchanged_inode = {
      use std::os::unix::fs::MetadataExt;
      a.config().metadata()?.ino()
    };
    drop(pending(root.path(), update()?, "discarded")?);
    assert_eq!(fs::read_to_string(c.config())?, "# created\n");
    assert_eq!(fs::read(a.executable())?, initial_executable);
    let failure = pending(root.path(), update()?, "failed")?
      .install(|| {
        assert_eq!(
          fs::read_to_string(c.config())?,
          "# changed\n"
        );
        assert_ne!(
          fs::read(a.executable())?,
          initial_executable
        );
        bail!("test validation failure")
      });
    assert!(failure.is_err());
    assert_eq!(fs::read_to_string(c.config())?, "# created\n");
    assert_eq!(fs::read(a.executable())?, initial_executable);
    assert_eq!(
      fs::read(c.frontend().join("index.html"))?,
      initial_page
    );
    pending(root.path(), update()?, "updated")?
      .install(|| Ok(()))?;
    assert_eq!(fs::read_to_string(a.config())?, "# edited\n");
    assert_eq!(fs::read_to_string(c.config())?, "# changed\n");
    #[cfg(unix)]
    {
      use std::os::unix::fs::{MetadataExt, PermissionsExt};
      assert_eq!(a.config().metadata()?.ino(), unchanged_inode);
      assert_eq!(
        c.config().metadata()?.permissions().mode() & 0o7777,
        0o640
      );
    }
    assert_eq!(
      fs::read(a.keys().join("private/signature-priv.pem"))?,
      original_key
    );
    assert_eq!(
      fs::read_to_string(a.db().join("data"))?,
      "persistent"
    );
    assert_eq!(
      fs::read_to_string(c.tls().join("custom.key"))?,
      "certificate"
    );
    // Settings remain editable even though the deployment is signed.
    fs::write(c.config(), "# operator change\n")?;
    for role in Role::ALL {
      signature::verify(root.path(), role, true)?;
    }
    Ok(())
  }

  #[test]
  fn revision_roles_paths_and_current_contents_must_match()
  -> Result<()> {
    let root = Scratch(tempfile::tempdir()?);
    let path = root.path();
    let existing = Installed::default();
    let authority = || draft(path, Role::Authority, "# new\n");
    let content = || draft(path, Role::Content, "# new\n");
    assert!(
      check_revisions(
        path,
        &Role::ALL,
        &existing,
        &[authority()?]
      )
      .is_err()
    );
    assert!(
      check_revisions(
        path,
        &Role::ALL,
        &existing,
        &[authority()?, authority()?]
      )
      .is_err()
    );
    let mut foreign = content()?;
    foreign.source.path =
      Layout::new(path.join("other"), Role::Content).config();
    assert!(
      check_revisions(
        path,
        &Role::ALL,
        &existing,
        &[authority()?, foreign]
      )
      .is_err()
    );
    let prior = authority()?;
    let config = prior.source.path.clone();
    fs::create_dir_all(crate::parent(&config))?;
    fs::write(&config, "# concurrent\n")?;
    assert!(
      pending(path, vec![prior, content()?], "stale").is_err()
    );
    assert_eq!(fs::read_to_string(&config)?, "# concurrent\n");

    // Even unchanged settings are rechecked after the publication copies
    // are prepared. A newly appearing file must also survive a conflict.
    let candidate = pending(
      path,
      vec![
        draft(path, Role::Authority, "# concurrent\n")?,
        content()?,
      ],
      "next",
    )?;
    fs::write(&config, "# later\n")?;
    assert!(candidate.install(|| Ok(())).is_err());
    assert_eq!(fs::read_to_string(&config)?, "# later\n");
    let candidate =
      pending(path, vec![authority()?, content()?], "next")?;
    let content_path =
      Layout::new(path, Role::Content).config();
    fs::create_dir_all(crate::parent(&content_path))?;
    fs::write(&content_path, "# appeared\n")?;
    assert!(candidate.install(|| Ok(())).is_err());
    assert_eq!(fs::read_to_string(&config)?, "# later\n");
    assert_eq!(
      fs::read_to_string(content_path)?,
      "# appeared\n"
    );
    assert!(
      !Layout::new(path, Role::Authority).executable().exists()
    );
    #[cfg(unix)]
    {
      let candidate = authority()?;
      let outside = tempfile::tempdir()?;
      let linked = outside.path().join("settings.toml");
      fs::hard_link(&config, &linked)?;
      assert!(
        check_revisions(
          path,
          &[Role::Authority],
          &existing,
          &[candidate]
        )
        .is_err()
      );
      assert_eq!(fs::read_to_string(linked)?, "# later\n");
    }
    Ok(())
  }

  #[test]
  fn failed_build_and_edits_during_build_leave_the_previous_deployment()
  -> Result<()> {
    use std::process::Command;

    let root = Scratch(tempfile::tempdir()?);
    let path = root.path();
    pending(
      path,
      vec![
        draft(path, Role::Authority, "# original\n")?,
        draft(path, Role::Content, "# content\n")?,
      ],
      "first",
    )?
    .install(|| Ok(()))?;
    let a = Layout::new(path, Role::Authority);
    let before = fs::read(a.executable())?;
    let workspace = tempfile::tempdir()?;
    let workspace = workspace.path();
    fs::create_dir_all(workspace.join("src"))?;
    fs::write(
      workspace.join("Cargo.toml"),
      "[package]\nname = \"sousarc-authority\"\nversion = \"0.0.0\"\nedition = \"2024\"\n[[bin]]\nname = \"sousarc-authority-server\"\npath = \"src/main.rs\"\n",
    )?;
    let source = workspace.join("src/main.rs");
    fs::write(
      &source,
      "compile_error!(\"test failure\"); fn main() {}",
    )?;
    let run = |command: &mut Command| -> Result<()> {
      let output = command.current_dir(workspace).output()?;
      ensure!(output.status.success(), "{output:?}");
      Ok(())
    };
    run(crate::cargo().arg("generate-lockfile"))?;
    run(Command::new("git").args(["init", "--quiet"]))?;
    run(Command::new("git").args(["add", "."]))?;
    run(Command::new("git").args([
      "-c",
      "user.name=Deployment Test",
      "-c",
      "user.email=test@example.invalid",
      "commit",
      "--quiet",
      "--no-gpg-sign",
      "-m",
      "Fixture",
    ]))?;

    let rebuild = || -> Result<Pending> {
      let dest = Destination::open(path.to_owned(), false)?;
      let existing = installed(path, true)?;
      let selection = Selection::full(
        "update",
        Mode::Deployment,
        vec![Role::Authority],
        &existing,
        false,
      );
      stage_installation(
        Some(workspace),
        dest,
        existing,
        selection,
        Scratch(build::stage_in(&std::env::temp_dir())?),
        Some(vec![draft(
          path,
          Role::Authority,
          "# accepted\n",
        )?]),
      )
    };
    let Err(error) = rebuild() else {
      panic!("failed build accepted")
    };
    assert!(
      error.to_string().contains("Cargo build failed"),
      "{error:#}"
    );
    assert_eq!(fs::read_to_string(a.config())?, "# original\n");
    assert_eq!(fs::read(a.executable())?, before);

    fs::write(
      &source,
      "fn main() { print!(\"{}\", env!(\"SOUSARC_BUILD_INFO_AUTHORITY\")); }",
    )?;
    fs::write(
      workspace.join("build.rs"),
      format!(
        "fn main() {{ std::fs::write({:?}, \"# concurrent\\n\").unwrap(); }}",
        a.config()
      ),
    )?;
    let Err(error) = rebuild() else {
      panic!("changed config accepted")
    };
    assert!(
      error
        .to_string()
        .contains("編集中に設定が変更されました"),
      "{error:#}"
    );
    assert_eq!(
      fs::read_to_string(a.config())?,
      "# concurrent\n"
    );
    assert_eq!(fs::read(a.executable())?, before);
    signature::verify(path, Role::Authority, true)?;
    Ok(())
  }
}
