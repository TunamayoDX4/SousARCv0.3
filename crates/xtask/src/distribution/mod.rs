//! One deployment path shared by the CLI, both interactive menus and preview.
mod bundle;
mod inspect;
mod mtls;
mod plan;
mod transaction;

use crate::{
  build, compile, config::Certificates, permissions::Policy,
};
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
pub(crate) use mtls::issue_internal;
use plan::{Selection, stage_installation};
use sousarc_layout::{
  BuildInfo, DEFAULT_ROOT, Layout, Mode, Role, absolute_root,
  signature,
};
use std::{
  fs::{self, File},
  path::{Path, PathBuf},
};
use transaction::{Entry, Scratch};

#[derive(
  Clone, Copy, Debug, Eq, PartialEq, Hash, ValueEnum,
)]
pub(crate) enum Target {
  All,
  Authority,
  Content,
}

impl Target {
  pub(crate) fn roles(self) -> &'static [Role] {
    match self {
      Self::All => &Role::ALL,
      Self::Authority => &[Role::Authority],
      Self::Content => &[Role::Content],
    }
  }

  pub(crate) fn label(self) -> &'static str {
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
pub(crate) enum Component {
  All,
  Authority,
  Content,
  Servers,
  Web,
}

impl Component {
  pub(crate) fn label(self) -> &'static str {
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
pub(crate) enum Operation {
  Install {
    debug: bool,
    internal_tls: Option<Certificates>,
  },
  Update,
}

#[derive(Debug, Args)]
pub(crate) struct Options {
  /// Deploy both by default. Update only installed roles by default.
  #[arg(value_enum)]
  pub target: Option<Target>,
  /// Deployment root. Only root can apply a prepared bundle to /.
  #[arg(long, value_name = "DIR")]
  pub dest: PathBuf,
  /// Force release. Updates preserve each previous profile by default.
  #[arg(long, conflicts_with = "from")]
  pub release: bool,
  /// Review service settings in the TUI before building or installing.
  #[arg(long)]
  pub interactive: bool,
  /// Apply a prepared bundle to / without invoking build tools.
  #[arg(long, value_name = "DIR")]
  pub from: Option<PathBuf>,
  /// Check the bundle index against the SHA-256 printed by prepare.
  #[arg(long, value_name = "HEX", requires = "from")]
  pub sha256: Option<String>,
}

pub(crate) fn verify(dest: &Path) -> Result<()> {
  verified(dest, |root, found| {
    for (&role, info) in &found.roles {
      report(role.binary(), info);
    }
    if let Some(web) = &found.web {
      report("web", web);
    }
    println!(
      "配備の検証に成功しました  {}",
      crate::display::path(root)
    );
    Ok(())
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
  let scratch = scratch(root.parent().is_none())?;
  // Also validate private/public key pair consistency as the installer.
  signature::stage_keys(&root, scratch.path(), &roles)?;
  inspect(&root, &found)
}

fn report(component: &str, info: &BuildInfo) {
  println!(
    "{component}  {}  {}{}  {}  {}  command={} target={}",
    info.version,
    info.git.commit,
    if info.git.dirty { "+dirty" } else { "" },
    if info.build.release {
      "release"
    } else {
      "debug"
    },
    info.built_at,
    info.build.command,
    info.build.target,
  );
}

pub(crate) fn prepare(
  workspace: &Path,
  out: &Path,
  target: Target,
  release: bool,
) -> Result<()> {
  let out = absolute_root(out)?;
  ensure!(out.parent().is_some(), "準備先に / は使えません。");
  check_destination(workspace, &out)?;
  crate::check_absent(&out)?;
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
  compile::stage(
    workspace,
    stage.path(),
    Path::new("/"),
    &plan,
  )?;
  let digest = bundle::write(stage.path(), roles)?;
  crate::check_absent(&out)?;
  fs::rename(stage.path(), &out)?;
  println!(
    "システム用の準備物  {}\nSHA-256  {digest}\n管理者は信頼できる xtask で deploy または update --dest / --from DIR --sha256 HEX を実行してください。",
    out.display()
  );
  Ok(())
}

fn scratch(system: bool) -> Result<Scratch> {
  if system {
    #[cfg(target_os = "linux")]
    return Ok(Scratch(build::stage_in(Path::new(
      "/var/tmp",
    ))?));
    #[cfg(not(target_os = "linux"))]
    bail!("システムルートへの配置は Linux に対応しています。");
  }
  Ok(Scratch(build::stage_in(&std::env::temp_dir())?))
}

fn check_destination(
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

pub(crate) struct Pending {
  dest: Destination,
  stage: Scratch,
  roles: Vec<Role>,
  entries: Vec<Entry>,
  policy: Policy,
  complete: bool,
  revisions: Vec<Revision>,
  internal_tls: Option<mtls::Issuance>,
}

impl Pending {
  #[cfg(target_os = "linux")]
  pub(crate) fn save_previous(&self, dir: &Path) -> Result<()> {
    for &role in &self.roles {
      for item in managed(role) {
        let file = self.dest.root.join(&item);
        transaction::copy(&file, &dir.join(&item))?;
      }
    }
    Ok(())
  }

  pub(crate) fn install(
    self,
    check: impl FnOnce() -> Result<()>,
  ) -> Result<()> {
    let root = &self.dest.root;
    transaction::publish(
      root,
      self.stage.path(),
      &self.entries,
      &self.policy,
      &self.revisions,
      || {
        if let Some(issuance) = &self.internal_tls {
          issuance.check_published(root)?;
        }
        for &role in &self.roles {
          inspect::check_role(
            root,
            role,
            &self.policy,
            self.complete,
          )?;
        }
        check()
      },
    )?;
    for &role in &self.roles {
      let layout = Layout::new(root, role);
      println!(
        "{}  {}",
        role.name(),
        crate::display::path(root)
      );
      for path in [
        layout.executable(),
        layout.build_info(),
        layout.config(),
      ] {
        if path.is_file() {
          println!("  {}", crate::display::path(&path));
        }
      }
      if role == Role::Content && layout.frontend().is_dir() {
        println!(
          "  {}",
          crate::display::path(&layout.frontend())
        );
      }
    }
    Ok(())
  }
}

pub(crate) fn develop(
  workspace: &Path,
  dest: Option<&Path>,
  component: Component,
  release: bool,
) -> Result<()> {
  let root = dest
    .map(Path::to_owned)
    .unwrap_or_else(|| workspace.join(DEFAULT_ROOT));
  let root = absolute_root(&root)?;
  ensure!(
    root.parent().is_some(),
    "開発ビルドに / は使用できません。"
  );
  check_destination(workspace, &root)?;
  let dest = Destination::open(root, true)?;
  let found = installed(&dest.root, false)?;
  let selection = Selection::development(component, release);
  let pending = stage_installation(
    Some(workspace),
    dest,
    found,
    selection,
    scratch(false)?,
    None,
  )?;
  pending.install(|| Ok(()))
}

pub(crate) fn deploy(
  workspace: &Path,
  options: &Options,
  operation: Operation,
  submission: &mut crate::Submission,
) -> Result<Flow> {
  let update = operation == Operation::Update;
  let root = absolute_root(&options.dest)?;
  let system = root.parent().is_none();
  if system {
    #[cfg(target_os = "linux")]
    {
      ensure!(
        nix::unistd::geteuid().is_root(),
        "/ への配備・更新には root 権限が必要です。"
      );
      ensure!(
        options.from.is_some(),
        "/ への配備には prepare の成果物を --from DIR で指定してください。"
      );
    }
    #[cfg(not(target_os = "linux"))]
    bail!("システムルートへの配置は Linux に対応しています。");
  } else {
    ensure!(
      options.from.is_none(),
      "--from は / への配備専用です。"
    );
    check_destination(workspace, &root)?;
  }
  // Do not create the destination, its ancestors or a lock file when
  // the user backs out. Recheck our snapshot under the publication lock.
  let read = Destination::read_lock(&root)?;
  let found = installed(&root, true)?;
  let stage = scratch(system)?;
  let supplied = if let Some(source) = &options.from {
    let input = absolute_root(source)?;
    Some(bundle::import(
      &input,
      stage.path(),
      options.sha256.as_deref(),
    )?)
  } else {
    None
  };
  let mut selection = Selection::deployment(
    options, operation, &found, supplied,
  )?;
  ensure!(
    found
      .roles
      .values()
      .all(|info| info.build.mode == selection.mode),
    "開発用と本番用を同じ配備先に混在できません。"
  );
  let dual_install = !update
    && selection.mode != Mode::Development
    && selection.roles.len() == Role::ALL.len();
  let requested = match operation {
    Operation::Install { internal_tls, .. } => internal_tls,
    Operation::Update => None,
  };
  ensure!(
    dual_install || requested != Some(Certificates::Generate),
    "相互 TLS の自動生成には Authority と Content の同時展開が必要です。個別に展開する場合は両方の展開後に keys mtls を実行してください。"
  );
  let mut title = if update {
    String::from("アップデート")
  } else {
    String::from("新規展開")
  };
  for &(role, release) in &selection.servers {
    let release = if system {
      BuildInfo::read(
        &Layout::new(stage.path(), role).build_info(),
        role,
      )?
      .build
      .release
    } else {
      release
    };
    title.push_str(&format!(
      "  {} ({})",
      role.name(),
      if release { "Release" } else { "Debug" }
    ));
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
  if dual_install {
    let method = match requested.or(submission.internal_tls) {
      Some(method) => method,
      None if options.interactive => {
        let origin = mtls::origin(&revisions)?;
        let choice =
          match crate::menu::choose_internal_tls(&origin)? {
            Decision::Back => return Ok(Flow::Back),
            Decision::Cancel => return Ok(Flow::Cancel),
            Decision::Accept(method) => method,
          };
        submission.internal_tls = Some(choice);
        choice
      }
      None => Certificates::Existing,
    };
    if method == Certificates::Generate {
      selection.internal_tls =
        Some(mtls::Issuance::new(&root, &revisions)?);
    }
  }
  drop(read);
  let dest = Destination::open(absolute_root(&root)?, !update)?;
  ensure!(
    found == installed(&dest.root, true)?,
    "設定の確認中に配備が変更されました。最初からやり直してください。"
  );
  let issued = selection.internal_tls.is_some();
  let pending = stage_installation(
    (!system).then_some(workspace),
    dest,
    found,
    selection,
    stage,
    Some(revisions),
  )?;
  pending.install(|| Ok(()))?;
  if issued {
    mtls::report();
  } else if update {
    println!(
      "更新が完了しました。稼働中のサーバーには再起動後に反映されます。"
    );
  } else {
    println!(
      "TLS 証明書、接続先と認証設定を確認してから起動してください。"
    );
  }
  Ok(Flow::Done)
}

#[cfg(target_os = "linux")]
pub(crate) fn prepare_preview(
  workspace: &Path,
  root: &Path,
) -> Result<Pending> {
  let root = absolute_root(root)?;
  check_destination(workspace, &root)?;
  let dest = Destination::open(root, false)?;
  let found = installed(&dest.root, true)?;
  ensure!(
    found.roles.len() == 2
      && found
        .roles
        .values()
        .all(|info| info.build.mode == Mode::Development),
    "両サーバーが揃った開発用ルートを指定してください。"
  );
  let selection = Selection::full(
    "preview",
    Mode::Development,
    Role::ALL.to_vec(),
    &found,
    false,
  );
  stage_installation(
    Some(workspace),
    dest,
    found,
    selection,
    scratch(false)?,
    None,
  )
}
