use super::{
  Component, Destination, Entry, Operation, Options, Pending,
  Scratch, Target, bundle,
  inspect::{Installed, present},
  transaction,
};
use crate::{config, permissions::Policy, settings::Revision};
use anyhow::{Context, Result, ensure};
use sousarc_layout::{
  BuildInfo, Layout, LogsBuildInfo, LogsPaths, Mode, Role,
  signature,
};
use std::{
  fs,
  path::{Path, PathBuf},
};

pub struct Selection {
  pub command: &'static str,
  pub target: &'static str,
  pub mode: Mode,
  pub roles: Vec<Role>,
  pub servers: Vec<(Role, bool)>,
  pub web: Option<bool>,
  pub complete: bool,
  pub(super) tls: Vec<super::tls::Issuance>,
  pub(super) logs: Option<LogsBuildInfo>,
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
      tls: Vec::new(),
      logs: None,
      complete: !matches!(
        component,
        Component::Web | Component::Servers
      ),
    }
  }

  // Always resolve the requested roles against the *verified* index. A
  // subset is published without editing the original, embedded metadata.
  pub(super) fn deployment(
    options: &Options,
    operation: Operation<'_>,
    existing: &Installed,
    supplied: &bundle::Contents,
  ) -> Result<Self> {
    let update = matches!(operation, Operation::Update { .. });
    let available: Vec<_> =
      supplied.servers.iter().map(|(role, _)| *role).collect();
    ensure!(
      !available.is_empty()
        && available.contains(&Role::Content)
          == supplied.web.is_some(),
      "配備には対象サーバーと Content 用の Web 一式が必要です。"
    );
    let roles = if let Some(target) = options.target {
      target.roles().to_vec()
    } else if update && supplied.version != 1 {
      available
        .iter()
        .copied()
        .filter(|r| existing.roles.contains_key(r))
        .collect()
    } else {
      available.clone()
    };
    ensure!(!roles.is_empty(), "更新可能な配備がありません。");
    ensure!(
      supplied.version != 1 || roles == available,
      "旧準備物と指定されたサーバーが一致しません。"
    );
    let mut selection = Self::full(
      if update { "update" } else { "deploy" },
      supplied.mode,
      roles,
      existing,
      options.release,
    );
    for (role, release) in &mut selection.servers {
      let actual = supplied
        .servers
        .iter()
        .find(|(r, _)| r == role)
        .with_context(|| {
          format!("{} は同梱されていません。", role.name())
        })?
        .1;
      if update {
        ensure!(
          existing.roles.contains_key(role),
          "{} は未配置です。先に deploy してください。",
          role.name()
        );
        ensure!(
          supplied.version == 1 || *release == actual,
          "{} のプロファイルが異なります。",
          role.name()
        );
      }
      *release = actual;
    }
    if selection.web.is_some() {
      ensure!(
        !update
          || supplied.version == 1
          || selection.web == supplied.web,
        "Web のプロファイルが異なります。"
      );
      selection.web = supplied.web;
    }
    if matches!(
      operation,
      Operation::Update { with_logs: true }
    ) {
      selection.logs =
        Some(supplied.logs.clone().context(
          crate::diagnostic::Cause::LogsUnavailable,
        )?);
    } else if update || existing.logs.is_none() {
      // Adding a role keeps the existing shared viewer.
      selection
        .select_default_logs(existing, supplied.logs.clone());
    }
    Ok(selection)
  }

  pub(super) fn select_default_logs(
    &mut self,
    existing: &Installed,
    supplied: Option<LogsBuildInfo>,
  ) {
    // Wait for the last pre-JSONL server during a rolling upgrade.
    // Staging still checks the resulting set of servers against the viewer.
    let legacy_peer =
      existing.roles.iter().any(|(role, info)| {
        info.build.target != "web"
          && info.log_schema_version.is_none()
          && !self
            .servers
            .iter()
            .any(|(selected, _)| selected == role)
      });
    if !legacy_peer {
      self.logs = supplied;
    }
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
      tls: Vec::new(),
      logs: None,
    }
  }
}

pub(super) fn stage_installation(
  dest: Destination,
  existing: Installed,
  selection: Selection,
  stage: Scratch,
  revisions: Option<Vec<Revision>>,
) -> Result<Pending> {
  let root = &dest.root;
  let logs = selection.logs.as_ref().or(existing.logs.as_ref());
  if let Some(viewer) = logs {
    for role in Role::ALL {
      if selection.servers.iter().any(|&(r, _)| r == role) {
        let info = BuildInfo::read(
          &Layout::new(stage.path(), role).build_info(),
          role,
        )?;
        super::inspect::check_compatible(viewer, &info)?;
      } else if let Some(info) = existing.roles.get(&role) {
        super::inspect::check_compatible(viewer, info)?;
      }
    }
  }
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
  if !fresh.is_empty() {
    initial_files(root, staged, &fresh, &mut entries)?;
  }
  // Reserve the complete output set before running OpenSSL. A new TLS
  // directory is published as a unit, existing ones only file by file.
  for issuance in &selection.tls {
    for path in &issuance.paths {
      if !entries
        .iter()
        .any(|e| Some(e.relative.as_path()) == path.parent())
      {
        add(&mut entries, path.clone(), true);
      }
    }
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
  if selection.logs.is_some() {
    signature::sign_logs(root, staged)?;
    for relative in LogsPaths::managed(Path::new("")) {
      add(&mut entries, relative, existing.logs.is_some());
    }
  }
  Ok(Pending {
    dest,
    stage,
    roles: selection.roles,
    entries,
    policy,
    complete: selection.complete,
    revisions: revisions.unwrap_or_default(),
    tls: selection.tls,
    logs_changed: selection.logs.is_some(),
    logs: selection.logs.or(existing.logs),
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
  // Internal TLS spans both roles. Add only the staged files so an
  // existing directory can keep independently managed public HTTPS keys.
  for role in Role::ALL {
    let tls = Layout::new("", role).tls();
    if stage.join(&tls).is_dir() {
      if present(&root.join(&tls))? {
        // A role using external TLS can already have a directory, even
        // before the other role requests its first development suite.
        // Only generated files are eligible for replacement.
        for file in fs::read_dir(stage.join(&tls))? {
          add(entries, tls.join(file?.file_name()), true);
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
    ]
    .into_iter()
    .chain(layout.logging_directories())
    {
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
  use super::super::inspect::installed;
  use super::*;
  use crate::{settings::Source, staging};
  use anyhow::bail;
  use sousarc_layout::Paths;
  use sousarc_test_assertions::{
    assert_eq_redacted as assert_eq,
    assert_ne_redacted as assert_ne,
  };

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
        "log_schema_version": sousarc_layout::LOG_SCHEMA_VERSION,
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
        info
          .as_object_mut()
          .unwrap()
          .remove("log_schema_version");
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
    candidate(root, revisions, label, false)
  }

  fn candidate(
    root: &Path,
    revisions: Vec<Revision>,
    label: &str,
    with_logs: bool,
  ) -> Result<Pending> {
    let dest = Destination::open(root.to_owned(), true)?;
    let existing = installed(root, true)?;
    let mut selection = Selection::full(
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
      Scratch(staging::stage_in(&std::env::temp_dir())?);
    artifacts(stage.path(), root, label)?;
    if with_logs {
      let [binary, info, _, _] =
        LogsPaths::managed(stage.path());
      fs::write(&binary, label)?;
      fs::write(
        info,
        LogsBuildInfo::generate(
          &binary,
          BuildInfo::NATIVE_TARGET,
        )?,
      )?;
      selection.logs = Some(LogsBuildInfo::read(stage.path())?);
    }
    stage_installation(
      dest,
      existing,
      selection,
      stage,
      Some(revisions),
    )
  }

  #[cfg(target_os = "linux")]
  #[test]
  fn update_and_verify_preserve_delegated_and_private_logs()
  -> Result<()> {
    let _choice = crate::conflict::select(
      crate::conflict::Choice::Overwrite,
    );
    use nix::unistd::{
      Gid, chown, getegid, geteuid, getgroups,
    };
    use std::os::unix::fs::{
      MetadataExt, OpenOptionsExt, PermissionsExt,
    };

    let root = Scratch(tempfile::tempdir()?);
    let path = root.path();
    let a = Layout::new(path, Role::Authority);
    let c = Layout::new(path, Role::Content);
    let install = |label| {
      pending(
        path,
        vec![
          draft(path, Role::Authority, "# authority\n")?,
          draft(path, Role::Content, "# content\n")?,
        ],
        label,
      )
    };
    let verify = || super::super::verified(path, |_, _| Ok(()));
    install("initial")?.install(|| Ok(()))?;
    for dir in [a.log(), c.log()] {
      let meta = dir.metadata()?;
      assert_eq!(meta.mode() & 0o7777, 0o700);
      assert_eq!(meta.uid(), geteuid().as_raw());
      assert_eq!(meta.gid(), getegid().as_raw());
    }

    let dir = a.log();
    let old = dir.join("application.log");
    let mut create = fs::OpenOptions::new();
    create.create_new(true).write(true).mode(0o600);
    create.open(&old)?;
    assert_eq!(old.metadata()?.gid(), getegid().as_raw());
    // Use a different GID when available so the original keeps
    // its service group while newly created logs inherit the reader group.
    let group = getgroups()?
      .into_iter()
      .find(|gid| gid.as_raw() != 0 && *gid != getegid())
      .unwrap_or_else(|| {
        if geteuid().is_root() {
          Gid::from_raw(4000)
        } else {
          getegid()
        }
      });
    chown(&dir, None, Some(group))?;
    fs::set_permissions(
      &dir,
      fs::Permissions::from_mode(0o2750),
    )?;
    let active = dir.join("conn_content.log");
    let archive = dir.join("error.20240229.000001.log");
    for file in [&active, &archive] {
      create.open(file)?;
      fs::set_permissions(
        file,
        fs::Permissions::from_mode(0o640),
      )?;
      assert_eq!(file.metadata()?.gid(), group.as_raw());
    }
    let protected = [dir, old, active, archive, c.log()];
    let snapshot = || {
      protected.each_ref().map(|item| {
        let meta = item.metadata().unwrap();
        (
          meta.ino(),
          meta.uid(),
          meta.gid(),
          meta.mode(),
          meta.ctime(),
          meta.ctime_nsec(),
        )
      })
    };
    let before = snapshot();
    verify()?;
    install("updated")?.install(|| Ok(()))?;
    verify()?;
    assert_eq!(snapshot(), before);

    if group != getegid() {
      // The old service GID is only valid while this file stays private.
      let old = &protected[1];
      fs::set_permissions(
        old,
        fs::Permissions::from_mode(0o640),
      )?;
      assert!(verify().is_err());
      assert!(install("wrong-group").is_err());
      assert_eq!(old.metadata()?.mode() & 0o7777, 0o640);
      fs::set_permissions(
        old,
        fs::Permissions::from_mode(0o600),
      )?;
    }
    let wrong_role = a.log().join("conn_authority.log");
    fs::rename(&protected[2], &wrong_role)?;
    assert!(verify().is_err());
    assert!(install("invalid").is_err());
    assert_eq!(wrong_role.metadata()?.mode() & 0o7777, 0o640);
    Ok(())
  }

  #[cfg(target_os = "linux")]
  #[test]
  fn viewer_and_servers_roll_back_together_after_failed_verification()
  -> Result<()> {
    let _choice = crate::conflict::select(
      crate::conflict::Choice::Overwrite,
    );
    let root = Scratch(tempfile::tempdir()?);
    let path = root.path();
    let files = LogsPaths::managed(path);
    let a = Layout::new(path, Role::Authority);
    let revisions = || -> Result<Vec<Revision>> {
      Ok(vec![
        draft(path, Role::Authority, "# authority\n")?,
        draft(path, Role::Content, "# content\n")?,
      ])
    };
    let install =
      |label| candidate(path, revisions()?, label, true);
    assert!(
      install("initial")?
        .install(|| bail!("test failure"))
        .is_err()
    );
    assert!(files.iter().all(|p| !p.exists()));
    install("first")?.install(|| Ok(()))?;
    let before = installed(path, true)?;
    let original =
      files.each_ref().map(|item| fs::read(item).unwrap());
    let protected = [
      a.db().join("pending"),
      a.log().join("application.log"),
      a.log().join("application.log.1"),
      a.log_keys().unwrap().join("key"),
      a.log_state().join("state"),
    ];
    for file in &protected {
      fs::write(file, b"preserve")?;
      use std::os::unix::fs::PermissionsExt;
      fs::set_permissions(
        file,
        fs::Permissions::from_mode(0o600),
      )?;
    }
    let pending = install("second")?;
    assert!(
      pending
        .install(|| {
          assert_eq!(fs::read(&files[0])?, b"second");
          signature::verify_logs(path)?;
          bail!("test failure")
        })
        .is_err()
    );
    assert!(installed(path, true)? == before);
    for (file, bytes) in files.iter().zip(original) {
      assert!(fs::read(file)? == bytes);
    }
    for file in protected {
      assert!(fs::read(file)? == b"preserve");
    }
    Ok(())
  }

  #[test]
  fn accepted_settings_share_publication_and_rollback_with_artifacts()
  -> Result<()> {
    let _choice = crate::conflict::select(
      crate::conflict::Choice::Overwrite,
    );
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
    let _choice = crate::conflict::select(
      crate::conflict::Choice::Overwrite,
    );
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
  fn concurrent_edits_before_staging_leave_the_previous_deployment()
  -> Result<()> {
    let root = Scratch(tempfile::tempdir()?);
    let path = root.path();
    let files = || -> Result<Vec<Revision>> {
      Ok(vec![
        draft(path, Role::Authority, "# original\n")?,
        draft(path, Role::Content, "# content\n")?,
      ])
    };
    pending(path, files()?, "first")?.install(|| Ok(()))?;
    let a = Layout::new(path, Role::Authority);
    let before = fs::read(a.executable())?;
    let mut approved = files()?;
    approved[0].text = "# accepted\n".into();
    fs::write(a.config(), "# concurrent\n")?;
    let Err(error) = pending(path, approved, "replacement")
    else {
      panic!("changed config accepted")
    };
    assert!(
      error
        .to_string()
        .contains("編集中に設定が変更されました")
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
