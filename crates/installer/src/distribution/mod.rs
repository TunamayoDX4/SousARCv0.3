//! One deployment path shared by the CLI, both interactive menus and preview.
pub mod bundle;
mod inspect;
mod plan;
mod tls;
mod transaction;

use crate::{permissions::Policy, staging};
use crate::{
  settings::{self, Decision, Revision},
  tui::Flow,
};
#[cfg(not(target_os = "linux"))]
use anyhow::bail;
use anyhow::{Context, Result, ensure};
use clap::{Args, ValueEnum};
pub(crate) use inspect::Installed;
use inspect::installed;
#[cfg(target_os = "linux")]
use inspect::managed;
pub use plan::Selection;
use plan::stage_installation;
use sousarc_layout::{
  BuildInfo, Layout, LogsBuildInfo, Mode, Role, absolute_root,
  signature,
};
use std::{
  fs::{self, File},
  path::{Path, PathBuf},
};
pub use tls::TlsOptions;
pub(crate) use tls::issue_internal;
use transaction::{Entry, Scratch};

#[derive(
  Clone, Copy, Debug, Eq, PartialEq, Hash, ValueEnum,
)]
pub enum Target {
  All,
  Authority,
  Content,
}

impl Target {
  pub fn roles(self) -> &'static [Role] {
    match self {
      Self::All => &Role::ALL,
      Self::Authority => &[Role::Authority],
      Self::Content => &[Role::Content],
    }
  }

  pub fn label(self) -> &'static str {
    match self {
      Self::All => "all",
      Self::Authority => "authority",
      Self::Content => "content",
    }
  }
}

#[derive(
  Clone, Copy, Debug, Eq, PartialEq, Hash, ValueEnum,
)]
pub enum Component {
  All,
  Authority,
  Content,
  Servers,
  Web,
}

impl Component {
  pub fn label(self) -> &'static str {
    match self {
      Self::All => "all",
      Self::Authority => "authority",
      Self::Content => "content",
      Self::Servers => "servers",
      Self::Web => "web",
    }
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation<'a> {
  Install { tls: &'a TlsOptions },
  Update { with_logs: bool },
}

#[derive(Debug, Args)]
pub struct Options {
  /// Default to the supplied services, restricted to installed services on update.
  #[arg(value_enum)]
  pub target: Option<Target>,
  /// Deployment root. Only root can apply a prepared bundle to /.
  #[arg(long, value_name = "DIR")]
  pub dest: PathBuf,
  /// Force release. Updates preserve each previous profile by default.
  #[arg(long, conflicts_with = "from")]
  pub release: bool,
  /// Review service settings in the TUI before installing.
  #[arg(long)]
  pub interactive: bool,
  /// Apply an extracted payload directory without invoking build tools.
  #[arg(long, value_name = "DIR")]
  pub from: Option<PathBuf>,
  /// Check the bundle index against the index SHA-256 printed at packaging.
  #[arg(long, value_name = "HEX", requires = "from")]
  pub sha256: Option<String>,
}

pub(crate) fn verify(
  dest: &Path,
  with_logs: bool,
) -> Result<()> {
  verified(dest, |_, found| {
    ensure!(
      !with_logs || found.logs.is_some(),
      crate::diagnostic::Cause::LogsMissing
    );
    for (&role, info) in &found.roles {
      report(Some(role), info)?;
    }
    if let Some(web) = &found.web {
      report(None, web)?;
    }
    if found.logs.is_some() {
      crate::diagnostic::Progress::LogsVerified.send()?;
    }
    crate::diagnostic::Progress::Verified.send()
  })
}

/// Keep a shared destination lock while reading the separate Web
/// record and the files checked by startup diagnostics.
pub(crate) fn verified<T>(
  dest: &Path,
  inspect: impl FnOnce(&Path, &inspect::Installed) -> Result<T>,
) -> Result<T> {
  let root = absolute_root(dest)?;
  let _guard = Destination::read_lock(&root)?;
  let found = installed(&root, true)?;
  ensure!(
    !found.roles.is_empty(),
    "配備済みのサーバーがありません {}",
    root.display()
  );
  let roles: Vec<_> = found.roles.keys().copied().collect();
  let policy = crate::permissions::Policy::new(
    root.parent().is_none(),
    &roles,
  )?;
  for &role in &roles {
    policy.check_logging(&Layout::new(&root, role), false)?;
  }
  let scratch = scratch(root.parent().is_none())?;
  // Also validate private/public key pair consistency as the installer.
  signature::stage_keys(&root, scratch.path(), &roles)?;
  inspect(&root, &found)
}

#[expect(
  clippy::disallowed_methods,
  reason = "Validated public build metadata and fixed version label only"
)]
fn report(
  server: Option<Role>,
  info: &BuildInfo,
) -> Result<()> {
  use std::io::Write;
  // Legacy signed metadata can contain arbitrary version strings.
  // The commit, command and target have closed validation in BuildInfo.
  info.validate(server.unwrap_or(Role::Content))?;
  let component = server.map_or("web", Role::binary);
  let version = if info.version == env!("CARGO_PKG_VERSION") {
    env!("CARGO_PKG_VERSION")
  } else {
    "旧版"
  };
  writeln!(
    std::io::stdout().lock(),
    "{component}  {version}  {}{}  {}  command={} target={}",
    info.git.commit,
    if info.git.dirty { "+dirty" } else { "" },
    if info.build.release {
      "release"
    } else {
      "debug"
    },
    info.build.command,
    info.build.target,
  )?;
  Ok(())
}

fn scratch(system: bool) -> Result<Scratch> {
  if system {
    #[cfg(target_os = "linux")]
    return Ok(Scratch(staging::stage_in(Path::new(
      "/var/tmp",
    ))?));
    #[cfg(not(target_os = "linux"))]
    bail!("システムルートへの配置は Linux に対応しています。");
  }
  Ok(Scratch(staging::stage_in(&std::env::temp_dir())?))
}

pub(crate) fn with_settings_lock(
  root: &Path,
  save: impl FnOnce() -> Result<()>,
) -> Result<()> {
  let _guard = Destination::open(absolute_root(root)?, true)?;
  save()
}

struct Destination {
  root: PathBuf,
  _lock: crate::FileLock,
  fresh: bool,
}

impl Destination {
  // Keep inspection read-only while preventing a concurrent publication.
  fn read_lock(root: &Path) -> Result<Option<crate::FileLock>> {
    if !root.try_exists()? {
      return Ok(None);
    }
    ensure!(
      root.is_dir(),
      "配備先のディレクトリを指定してください。"
    );
    #[cfg(unix)]
    let file = File::open(root)?;
    #[cfg(not(unix))]
    let file = {
      let path = root.join(".sousarc.lock");
      sousarc_layout::check_path(&path)?;
      if !path.try_exists()? {
        return Ok(None);
      }
      ensure!(
        path.is_file(),
        "配備先のロックファイルが不正です。"
      );
      File::open(path)?
    };
    file
      .try_lock_shared()
      .context("配備先を他の処理が変更しています。")?;
    Ok(Some(crate::FileLock(file)))
  }

  fn open(root: PathBuf, create: bool) -> Result<Self> {
    let fresh = !root.try_exists()?;
    if fresh {
      ensure!(create, "更新先がありません {}", root.display());
      let mut builder = fs::DirBuilder::new();
      #[cfg(unix)]
      {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
      }
      builder.recursive(true).create(&root)?;
    }
    ensure!(
      root.is_dir(),
      "配置先はディレクトリを指定してください。"
    );
    // Different worktrees can address the same destination.
    #[cfg(unix)]
    let lock = {
      let dir = File::open(&root)?;
      dir
        .try_lock()
        .context("配備先を他の処理が使用しています。")?;
      dir
    };
    #[cfg(not(unix))]
    let lock = crate::lock(&root.join(".sousarc.lock"))?;
    Ok(Self {
      root,
      _lock: crate::FileLock(lock),
      fresh,
    })
  }
}

impl Drop for Destination {
  fn drop(&mut self) {
    if self.fresh {
      // Only remove a directory created by this transaction if still empty.
      let _ = fs::remove_dir(&self.root);
    }
  }
}

pub struct Pending {
  dest: Destination,
  stage: Scratch,
  roles: Vec<Role>,
  entries: Vec<Entry>,
  policy: Policy,
  complete: bool,
  revisions: Vec<Revision>,
  tls: Vec<tls::Issuance>,
  logs: Option<LogsBuildInfo>,
  logs_changed: bool,
}

impl Pending {
  #[cfg(target_os = "linux")]
  pub fn save_previous(&self, dir: &Path) -> Result<()> {
    for &role in &self.roles {
      for item in managed(role) {
        let file = self.dest.root.join(&item);
        transaction::copy(&file, &dir.join(&item))?;
      }
    }
    if self.logs_changed {
      for item in
        sousarc_layout::LogsPaths::managed(Path::new(""))
      {
        let file = self.dest.root.join(&item);
        if file.try_exists()? {
          transaction::copy(&file, &dir.join(&item))?;
        }
      }
    }
    Ok(())
  }

  pub fn review(&self) -> Result<crate::conflict::Plan> {
    let root = &self.dest.root;
    for entry in &self.entries {
      if !entry.replace {
        crate::check_absent(&root.join(&entry.relative))?;
      }
    }
    crate::conflict::Plan::review(
      self
        .entries
        .iter()
        .map(|entry| root.join(&entry.relative)),
    )
  }

  pub fn install(
    self,
    check: impl FnOnce() -> Result<()>,
  ) -> Result<()> {
    let plan = self.review()?;
    self.install_reviewed(plan, check)
  }

  pub fn install_reviewed(
    self,
    plan: crate::conflict::Plan,
    check: impl FnOnce() -> Result<()>,
  ) -> Result<()> {
    let root = &self.dest.root;
    for issuance in &self.tls {
      issuance.stage(root, self.stage.path())?;
    }
    // An upgrade adds private directories outside the artifact transaction.
    // A running writer may already have populated them when rollback starts.
    for &role in &self.roles {
      let layout = Layout::new(root, role);
      if layout.data().is_dir() {
        self.policy.prepare_logging(&layout)?;
      }
    }
    transaction::publish(
      root,
      self.stage.path(),
      &self.entries,
      &self.policy,
      &self.revisions,
      plan,
      || {
        for issuance in &self.tls {
          issuance.check_published(root)?;
        }
        for &role in &self.roles {
          self
            .policy
            .check_logging(&Layout::new(root, role), false)?;
          inspect::check_role(
            root,
            role,
            &self.policy,
            self.complete,
          )?;
        }
        ensure!(
          inspect::check_logs(root, &self.policy)? == self.logs,
          crate::diagnostic::Cause::InvalidSignature
        );
        check()
      },
    )?;
    for issuance in &self.tls {
      issuance.report()?;
    }
    settings::report_single_service(&self.revisions)?;
    for &role in &self.roles {
      crate::diagnostic::Progress::Installed(role).send()?;
    }
    if self.logs_changed {
      crate::diagnostic::Progress::LogsInstalled.send()?;
    }
    Ok(())
  }
}

/// A snapshot for an update built on this host. The build receives only
/// the selection. Configuration and the installed revision stay here.
pub struct SourcePlan {
  pub selection: Selection,
  previous: Option<(Installed, Vec<settings::Source>)>,
}

impl SourcePlan {
  pub fn development(
    component: Component,
    release: bool,
  ) -> Self {
    Self {
      selection: Selection::development(component, release),
      previous: None,
    }
  }
  pub fn install(target: Target, debug: bool) -> Self {
    let mode = if debug {
      Mode::Development
    } else {
      Mode::Deployment
    };
    Self {
      selection: Selection::full(
        "deploy",
        mode,
        target.roles().to_vec(),
        &Installed::default(),
        !debug,
      ),
      previous: None,
    }
  }

  pub fn update(
    dest: &Path,
    target: Option<Target>,
    release: bool,
    interactive: bool,
    preview: bool,
  ) -> Result<Self> {
    let root = absolute_root(dest)?;
    ensure!(
      root.parent().is_some(),
      "/ には準備物が必要です。"
    );
    let _guard = Destination::read_lock(&root)?;
    let found = installed(&root, true)?;
    let roles = target
      .map(|t| t.roles().to_vec())
      .unwrap_or_else(|| found.roles.keys().copied().collect());
    ensure!(
      !roles.is_empty()
        && roles.iter().all(|r| found.roles.contains_key(r)),
      "更新可能な配備がありません。"
    );
    let mode = found.roles[&roles[0]].build.mode;
    if preview {
      ensure!(
        mode == Mode::Development && roles == Role::ALL,
        "両サーバーが揃った開発用ルートを指定してください。"
      );
    }
    let sources = roles
      .iter()
      .map(|&role| settings::Source::at_root(&root, role))
      .collect::<Result<Vec<_>>>()?;
    if !preview && !interactive {
      settings::deployment(
        &root, &roles, false, "", &mut None,
      )?;
    }
    Ok(Self {
      selection: Selection::full(
        if preview { "preview" } else { "update" },
        mode,
        roles,
        &found,
        release,
      ),
      previous: Some((found, sources)),
    })
  }
  fn recheck(&self, current: &Installed) -> Result<()> {
    if let Some((old, sources)) = &self.previous {
      ensure!(
        old == current,
        "ビルド中に配置が変更されました。"
      );
      for source in sources {
        source.check_current()?;
      }
    }
    Ok(())
  }
}

/// Keep a temporary package alive across interactive retries.
pub struct LocalPayload {
  pub dir: tempfile::TempDir,
  pub digest: String,
  pub plan: SourcePlan,
}

/// Partial dev builds and preview publish through the same verified import.
pub fn stage_local(
  root: &Path,
  payload: LocalPayload,
) -> Result<Pending> {
  let root = absolute_root(root)?;
  ensure!(
    root.parent().is_some(),
    "開発ビルドに / は使用できません。"
  );
  staging::outside_build_output(&root)?;
  let stage = scratch(false)?;
  let contents = bundle::import(
    payload.dir.path(),
    stage.path(),
    Some(&payload.digest),
  )?;
  let selection = &payload.plan.selection;
  ensure!(
    contents.mode == Mode::Development
      && contents.servers == selection.servers
      && contents.web == selection.web
      && contents.logs.is_some()
        == (cfg!(target_os = "linux")
          && !selection.servers.is_empty()),
    "開発用成果物が一致しません。"
  );
  let preview = payload.plan.previous.is_some();
  let dest = Destination::open(root, !preview)?;
  let found = installed(&dest.root, preview)?;
  payload.plan.recheck(&found)?;
  let mut selection = payload.plan.selection;
  selection.select_default_logs(&found, contents.logs);
  stage_installation(dest, found, selection, stage, None)
}

pub(crate) fn deploy(
  source: &Path,
  options: &Options,
  operation: Operation<'_>,
  submission: &mut crate::Submission,
) -> Result<Flow> {
  let update = matches!(operation, Operation::Update { .. });
  let root = absolute_root(&options.dest)?;
  let system = root.parent().is_none();
  let input = absolute_root(source)?;
  if system {
    #[cfg(target_os = "linux")]
    ensure!(
      nix::unistd::geteuid().is_root(),
      "/ への配備・更新には root 権限が必要です。"
    );
    #[cfg(not(target_os = "linux"))]
    bail!("システムルートへの配置は Linux に対応しています。");
  } else {
    staging::outside_build_output(&root)?;
    ensure!(
      !input.starts_with(&root) && !root.starts_with(&input),
      "準備物と配備先が重複しています。"
    );
  }
  let stage = scratch(system)?;
  let expected = submission
    .local
    .as_ref()
    .map(|p| p.digest.as_str())
    .or(options.sha256.as_deref());
  let supplied =
    bundle::import(&input, stage.path(), expected)?;
  ensure!(
    (supplied.mode == Mode::System) == system,
    "システム用の準備物は / 専用です。通常用は専用ディレクトリに配備してください。"
  );
  ensure!(
    submission
      .digest
      .as_ref()
      .is_none_or(|d| *d == supplied.digest),
    "確認後に準備物が変更されました。"
  );
  submission.digest = Some(supplied.digest.clone());
  let read = Destination::read_lock(&root)?;
  let found = installed(&root, true)?;
  if let Some(local) = &submission.local {
    local.plan.recheck(&found)?;
  }
  let mut selection = Selection::deployment(
    options, operation, &found, &supplied,
  )?;
  ensure!(
    found
      .roles
      .values()
      .all(|info| info.build.mode == selection.mode),
    "開発用と本番用を同じ配備先に混在できません。"
  );
  if let Operation::Install { tls, .. } = operation {
    ensure!(
      selection.mode != Mode::Development
        || *tls == TlsOptions::default(),
      "開発用の証明書設定は変更できません。"
    );
    tls.check_target(&selection.roles)?;
  }
  let mut title = if update {
    String::from("アップデート")
  } else {
    String::from("新規展開")
  };
  for &(role, release) in &selection.servers {
    title.push_str(&format!(
      "  {} ({})",
      role.name(),
      if release { "Release" } else { "Debug" }
    ));
  }
  if selection.logs.is_some() {
    title.push_str("  sousarc-logs (Release)");
  }
  if !system
    && let Some(web) = selection.web
    && selection.servers.contains(&(Role::Content, !web))
  {
    title.push_str(if web {
      "  Web (Release)"
    } else {
      "  Web (Debug)"
    });
  }
  ensure!(
    submission
      .installed
      .as_ref()
      .is_none_or(|previous| previous == &found),
    "確認後に配備が変更されました。戻って最初からやり直してください。"
  );
  let revisions = match settings::deployment(
    &root,
    &selection.roles,
    options.interactive,
    &title,
    &mut submission.approved,
  )? {
    Decision::Back => return Ok(Flow::Back),
    Decision::Cancel => return Ok(Flow::Cancel),
    Decision::Accept(files) => files,
  };
  if options.interactive {
    submission.installed = Some(found.clone());
  }
  if let Operation::Install { tls, .. } = operation
    && selection.mode != Mode::Development
    && selection.roles.contains(&Role::Content)
  {
    let choices = if options.interactive {
      if submission.tls.is_none() {
        match tls.prompt(&revisions)? {
          Decision::Back => return Ok(Flow::Back),
          Decision::Cancel => return Ok(Flow::Cancel),
          Decision::Accept(choice) => {
            submission.tls = Some(choice)
          }
        }
      }
      submission.tls.as_ref().expect("confirmed TLS choices")
    } else {
      tls
    };
    selection.tls = choices.plan(&root, &revisions)?;
  }
  drop(read);
  let dest = Destination::open(absolute_root(&root)?, !update)?;
  ensure!(
    found == installed(&dest.root, true)?,
    "設定の確認中に配備が変更されました。最初からやり直してください。"
  );
  let issued = !selection.tls.is_empty();
  let pending = stage_installation(
    dest,
    found,
    selection,
    stage,
    Some(revisions),
  )?;
  pending.install(|| Ok(()))?;
  if update {
    crate::diagnostic::Progress::Updated.send()?;
  } else if !issued {
    crate::diagnostic::Progress::TlsRequired.send()?;
  }
  Ok(Flow::Done)
}
