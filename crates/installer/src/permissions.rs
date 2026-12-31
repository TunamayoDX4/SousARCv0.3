//! Permissions for the fixed SousARC deployment layout.

#[cfg(all(test, unix))]
mod tests;
#[cfg(unix)]
mod unix;

use anyhow::{Context, Result, ensure};
use sousarc_layout::{Layout, LogsPaths, Role};
use std::path::{Component, Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Owner {
  Distribution,
  Config(Role),
  Runtime(Role),
}

#[derive(Clone, Copy, Debug)]
struct Rule {
  // Dedicated Windows roots inherit the owner's protected staging ACL.
  #[cfg_attr(not(unix), allow(dead_code))]
  owner: Owner,
  directory: Option<u32>,
  file: Option<u32>,
}

impl Rule {
  const fn directory(owner: Owner, mode: u32) -> Self {
    Self {
      owner,
      directory: Some(mode),
      file: None,
    }
  }

  const fn file(owner: Owner, mode: u32) -> Self {
    Self {
      owner,
      directory: None,
      file: Some(mode),
    }
  }

  fn tree(
    path: &Path,
    base: &Path,
    owner: Owner,
    directory: u32,
    file: u32,
  ) -> Option<Self> {
    if path == base {
      Some(Self::directory(owner, directory))
    } else if path.starts_with(base) {
      Some(Self {
        owner,
        directory: Some(directory),
        file: Some(file),
      })
    } else {
      None
    }
  }

  fn mode(self, is_dir: bool, path: &Path) -> Result<u32> {
    let mode = if is_dir { self.directory } else { self.file };
    mode.with_context(|| {
      format!("配置項目の種類が違います {}", path.display())
    })
  }
}

const DIRECTORY: Rule =
  Rule::directory(Owner::Distribution, 0o755);
const FILE: Rule = Rule::file(Owner::Distribution, 0o644);
const PRIVATE_DIRECTORY: Rule =
  Rule::directory(Owner::Distribution, 0o500);
const PRIVATE_KEY: Rule =
  Rule::file(Owner::Distribution, 0o400);

pub(crate) struct Policy {
  system: bool,
  layouts: Vec<Layout>,
  #[cfg(unix)]
  accounts: unix::Accounts,
}

impl Policy {
  pub(crate) fn new(
    system: bool,
    roles: &[Role],
  ) -> Result<Self> {
    #[cfg(not(unix))]
    ensure!(!system, "OS 直下への配置は Unix 専用です。");

    Ok(Self {
      system,
      layouts: Role::ALL
        .into_iter()
        .filter(|role| roles.contains(role))
        .map(|role| Layout::new("", role))
        .collect(),
      #[cfg(unix)]
      accounts: unix::Accounts::new(system, roles)?,
    })
  }

  /// Apply to one existing entry. For shared OS directories, the caller
  /// must invoke this only on newly created directories.
  pub(crate) fn apply(
    &self,
    root: &Path,
    path: &Path,
  ) -> Result<()> {
    let rule = self.rule(root, path)?;
    #[cfg(unix)]
    {
      unix::Entry::open(path)?
        .apply(rule, self.accounts.owner(rule.owner)?)
    }
    #[cfg(not(unix))]
    {
      check_entry(path, rule)
    }
  }

  pub(crate) fn check(
    &self,
    root: &Path,
    path: &Path,
  ) -> Result<()> {
    let rule = self.rule(root, path)?;
    #[cfg(unix)]
    {
      unix::Entry::open(path)?
        .check(rule, self.accounts.owner(rule.owner)?)
        .context(crate::diagnostic::Cause::InvalidPermissions)
    }
    #[cfg(not(unix))]
    {
      check_entry(path, rule)
    }
  }

  /// An old installation can be missing the new directories. Validate
  /// every present entry before creating anything, and never repair a
  /// pre-existing inode or rename mutable state into a rollback tree.
  pub(crate) fn check_logging(
    &self,
    layout: &Layout,
    allow_missing: bool,
  ) -> Result<()> {
    let root = layout.root();
    #[cfg(unix)]
    let owner = Owner::Runtime(layout.role());
    self.check(root, &layout.data())?;
    // Only the role's log directory can be delegated. Creation
    // and all other runtime paths still use the private rules.
    #[cfg(target_os = "linux")]
    {
      let log = layout.log();
      let rule = self.rule(root, &log)?;
      unix::Entry::open(&log)?
        .check_logs(
          layout.role(),
          self.accounts.owner(rule.owner)?,
        )
        .context(
          crate::diagnostic::Cause::InvalidPermissions,
        )?;
    }
    #[cfg(not(target_os = "linux"))]
    self.check(root, &layout.log())?;
    if layout.role() == Role::Content {
      for name in ["log-keys", "log-admin"] {
        let dir = layout.data().join(name);
        ensure!(
          matches!(dir.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound),
          crate::diagnostic::Cause::InvalidPermissions
        );
      }
    }
    for dir in layout.logging_directories() {
      match dir.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
          if allow_missing {
            continue;
          }
          anyhow::bail!(
            crate::diagnostic::Cause::MissingLogDirectory
          )
        }
        Ok(meta) => ensure!(
          meta.is_dir(),
          crate::diagnostic::Cause::InvalidPermissions
        ),
        Err(e) => return Err(e.into()),
      }
      self.check(root, &dir)?;
    }
    for dir in [
      #[cfg(not(target_os = "linux"))]
      layout.log(),
      layout.log_state(),
    ]
    .into_iter()
    .chain(layout.log_keys())
    .chain(layout.log_admin())
    {
      if allow_missing
        && matches!(dir.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
      {
        continue;
      }
      #[cfg(unix)]
      {
        let rule = self.rule(root, &dir)?;
        unix::Entry::open(&dir)?
          .check_tree(
            Rule {
              file: Some(0o600),
              ..rule
            },
            self.accounts.owner(owner)?,
          )
          .context(
            crate::diagnostic::Cause::InvalidPermissions,
          )?;
      }
      #[cfg(not(unix))]
      self.check_tree(root, &dir)?;
    }
    Ok(())
  }

  #[cfg(not(unix))]
  fn check_tree(&self, root: &Path, dir: &Path) -> Result<()> {
    self.check(root, dir)?;
    if dir.is_dir() {
      for item in std::fs::read_dir(dir)? {
        self.check_tree(root, &item?.path())?;
      }
    }
    Ok(())
  }

  pub(crate) fn prepare_logging(
    &self,
    layout: &Layout,
  ) -> Result<()> {
    self.check_logging(layout, true)?;
    for dir in layout.logging_directories() {
      if matches!(dir.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
      {
        #[cfg(unix)]
        {
          let parent = unix::Entry::open(crate::parent(&dir))?;
          let owner = self
            .accounts
            .owner(Owner::Runtime(layout.role()))?;
          parent.create_directory(
            &dir,
            self.rule(layout.root(), &dir)?,
            owner,
          )?;
        }
        #[cfg(not(unix))]
        crate::staging::create_private_dir(&dir)?;
      }
    }
    self.check_logging(layout, false)
  }

  fn rule(&self, root: &Path, path: &Path) -> Result<Rule> {
    ensure!(
      root.is_absolute() && path.is_absolute(),
      "配置パスは絶対パスで指定してください。"
    );
    ensure!(
      !root
        .components()
        .chain(path.components())
        .any(|c| c == Component::ParentDir),
      "管理パスに .. は使えません {}",
      path.display()
    );
    ensure!(
      self.system || root.parent().is_some(),
      "OS 直下には管理者用の権限規則が必要です。"
    );
    let relative =
      path.strip_prefix(root).with_context(|| {
        format!("配置ルートの外のパスです {}", path.display())
      })?;

    shared_rule(relative)
      .or_else(|| {
        self
          .layouts
          .iter()
          .find_map(|layout| role_rule(relative, layout))
      })
      .with_context(|| {
        format!("管理対象外の配置パスです {}", path.display())
      })
  }
}

fn shared_rule(path: &Path) -> Option<Rule> {
  if path == Path::new(LogsPaths::EXECUTABLE) {
    return Some(Rule::file(Owner::Distribution, 0o755));
  }
  if [
    LogsPaths::BUILD_INFO,
    LogsPaths::MANIFEST,
    LogsPaths::SIGNATURE,
  ]
  .iter()
  .any(|name| path == Path::new(name))
  {
    return Some(FILE);
  }
  let layout = Layout::new("", Role::Authority);
  if [
    "usr",
    "usr/bin",
    "usr/share",
    "etc",
    "var",
    "var/lib",
    "var/log",
    "var/cache",
    "etc/sousarc",
    "var/lib/sousarc",
    "var/log/sousarc",
    "var/cache/sousarc",
  ]
  .iter()
  .any(|dir| path == Path::new(dir))
    || path == layout.share()
    || path == layout.info()
  {
    return Some(DIRECTORY);
  }
  signing_rule(path, &layout.keys(), "signature", false)
    .or_else(|| {
      Rule::tree(
        path,
        &layout.dictionaries(),
        Owner::Distribution,
        0o755,
        0o644,
      )
    })
}

fn signing_rule(
  path: &Path,
  base: &Path,
  key: &str,
  signed: bool,
) -> Option<Rule> {
  let private = base.join("private");
  let public = base.join("public");
  if path == base || path == public {
    Some(DIRECTORY)
  } else if path == private {
    Some(PRIVATE_DIRECTORY)
  } else if path == private.join(format!("{key}-priv.pem")) {
    Some(PRIVATE_KEY)
  } else if path == public.join(format!("{key}.pem"))
    || (signed && path == public.join(format!("{key}.pem.sig")))
  {
    Some(FILE)
  } else {
    None
  }
}

fn role_rule(path: &Path, layout: &Layout) -> Option<Rule> {
  let role = layout.role();
  if path == layout.executable() {
    return Some(Rule::file(Owner::Distribution, 0o755));
  }
  if path == layout.build_info()
    || path == layout.manifest()
    || path == layout.manifest_signature()
    || (role == Role::Content && path == layout.web_info())
  {
    return Some(FILE);
  }
  if let Some(rule) = signing_rule(
    path,
    &layout.product_keys(),
    role.product_key(),
    true,
  ) {
    return Some(rule);
  }
  if role == Role::Content {
    for base in [layout.frontend(), layout.assets()] {
      if let Some(rule) = Rule::tree(
        path,
        &base,
        Owner::Distribution,
        0o755,
        0o644,
      ) {
        return Some(rule);
      }
    }
  }
  let config = Owner::Config(role);
  if path == layout.config_dir() {
    return Some(Rule::directory(config, 0o750));
  }
  if path == layout.config() {
    return Some(Rule::file(config, 0o640));
  }
  if let Some(rule) =
    Rule::tree(path, &layout.tls(), config, 0o750, 0o640)
  {
    return Some(rule);
  }

  let runtime = Owner::Runtime(role);
  let connect_keys = layout.connect_keys();
  if path == layout.data() || path == connect_keys {
    return Some(Rule::directory(runtime, 0o700));
  }
  for base in [
    layout.db(),
    layout.log_state(),
    connect_keys.join("private"),
    connect_keys.join("public"),
    layout.log(),
    layout.cache(),
  ]
  .into_iter()
  .chain(layout.log_admin())
  {
    if let Some(rule) =
      Rule::tree(path, &base, runtime, 0o700, 0o600)
    {
      return Some(rule);
    }
  }
  if let Some(keys) = layout.log_keys() {
    if let Some(rule) =
      Rule::tree(path, &keys, runtime, 0o700, 0o600)
    {
      return Some(rule);
    }
    return Rule::tree(
      path,
      &layout.images(),
      runtime,
      0o700,
      0o600,
    );
  }
  None
}

// Windows has no Unix ownership and mode bits. Dedicated roots still
// require a managed path, a regular file/directory and no reparse points.
#[cfg(not(unix))]
fn check_entry(path: &Path, rule: Rule) -> Result<()> {
  sousarc_layout::check_path(path)?;
  let meta = path.symlink_metadata()?;
  #[cfg(windows)]
  {
    use std::os::windows::fs::MetadataExt;
    ensure!(
      meta.file_attributes() & 0x400 == 0,
      "再解析ポイントは使用できません {}",
      path.display()
    );
  }
  ensure!(
    meta.is_dir() || meta.is_file(),
    "通常ファイルまたはディレクトリではありません {}",
    path.display()
  );
  rule.mode(meta.is_dir(), path)?;
  Ok(())
}
