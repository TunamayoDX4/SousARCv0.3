use super::{Owner, Rule};
use anyhow::{Context, Result, ensure};
use nix::{
  fcntl::{OFlag, open, openat},
  sys::stat::{FileStat, Mode, SFlag, fstat},
  unistd::{Gid, Group, Uid, User, getegid, geteuid},
};
use sousarc_layout::Role;
use std::{
  collections::BTreeMap,
  os::fd::OwnedFd,
  path::{Component, Path},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Account {
  pub(super) uid: Uid,
  pub(super) gid: Gid,
}

pub(super) struct Accounts {
  installer: Account,
  services: BTreeMap<Role, Account>,
}

impl Accounts {
  pub(super) fn new(
    system: bool,
    roles: &[Role],
  ) -> Result<Self> {
    let installer = Account {
      uid: geteuid(),
      gid: getegid(),
    };
    let mut services = BTreeMap::new();
    ensure!(
      !system || installer.uid.is_root(),
      "OS 直下への配備は root で実行してください。"
    );
    for role in Role::ALL
      .into_iter()
      .filter(|role| roles.contains(role))
    {
      let account = if system {
        let name = role.package();
        let user =
          User::from_name(name)?.with_context(|| {
            format!("サービスユーザー {name} が存在しません。")
          })?;
        let group =
          Group::from_name(name)?.with_context(|| {
            format!("サービスグループ {name} が存在しません。")
          })?;
        ensure!(
          user.gid == group.gid
            || group.mem.iter().any(|member| member == name),
          "サービスユーザー {name} を同名のグループに所属させてください。"
        );
        let account = Account {
          uid: user.uid,
          gid: group.gid,
        };
        validate_account(account, services.values().copied())
          .with_context(|| {
          format!("サービスアカウント {name} が不正です。")
        })?;
        account
      } else {
        installer
      };
      services.insert(role, account);
    }
    Ok(Self {
      installer: if system {
        Account {
          uid: Uid::from_raw(0),
          gid: Gid::from_raw(0),
        }
      } else {
        installer
      },
      services,
    })
  }

  pub(super) fn owner(&self, owner: Owner) -> Result<Account> {
    Ok(match owner {
      Owner::Distribution => self.installer,
      Owner::Config(role) => Account {
        uid: self.installer.uid,
        gid: self.service(role)?.gid,
      },
      Owner::Runtime(role) => self.service(role)?,
    })
  }

  fn service(&self, role: Role) -> Result<Account> {
    self.services.get(&role).copied().with_context(|| {
      format!(
        "権限規則にサービス {} がありません。",
        role.name()
      )
    })
  }
}

pub(super) fn validate_account(
  account: Account,
  others: impl IntoIterator<Item = Account>,
) -> Result<()> {
  ensure!(
    account.uid.as_raw() != 0 && account.gid.as_raw() != 0,
    "サービスの UID/GID に 0 は使用できません。"
  );
  ensure!(
    others.into_iter().all(|other| account.uid != other.uid
      && account.gid != other.gid),
    "サービス同士の UID/GID を共有できません。"
  );
  Ok(())
}

pub(super) struct Entry<'a> {
  path: &'a Path,
  fd: OwnedFd,
}

impl<'a> Entry<'a> {
  pub(super) fn open(path: &'a Path) -> Result<Self> {
    // Resolve every component using a held directory descriptor and never
    // follow intermediate or final filesystem links. Linux O_PATH also
    // allows a file to be inspected without reading it or opening devices.
    let directory_flags = entry_flags() | OFlag::O_DIRECTORY;
    let mut fd =
      open(Path::new("/"), directory_flags, Mode::empty())?;
    let mut components = path.components().peekable();
    ensure!(
      components.next() == Some(Component::RootDir),
      "絶対パスが必要です。"
    );
    while let Some(component) = components.next() {
      let Component::Normal(name) = component else {
        anyhow::bail!("不正な配置パスです {}", path.display());
      };
      fd = if components.peek().is_some() {
        openat(&fd, name, directory_flags, Mode::empty())
      } else {
        open_last(&fd, name)
      }
      .with_context(|| {
        format!(
          "配置パスを開けません {} ({})",
          path.display(),
          name.to_string_lossy()
        )
      })?;
    }
    Ok(Self { path, fd })
  }

  pub(super) fn create_directory(
    &self,
    path: &Path,
    rule: Rule,
    owner: Account,
  ) -> Result<()> {
    self.check(rule, owner)?;
    let name = path
      .file_name()
      .context("ログ領域の名前がありません。")?;
    nix::sys::stat::mkdirat(
      &self.fd,
      name,
      Mode::from_bits_truncate(0o700),
    )?;
    let child = Entry {
      path,
      fd: open_last(&self.fd, name)?,
    };
    // Only the newly created directory may be assigned to the service.
    let stat = fstat(&child.fd)?;
    ensure!(
      stat.st_uid == geteuid().as_raw()
        && stat.st_mode & 0o777 == 0o700,
      crate::diagnostic::Cause::InvalidPermissions
    );
    child.apply(rule, owner)
  }

  #[cfg(target_os = "linux")]
  pub(super) fn check_logs(
    &self,
    role: Role,
    owner: Account,
  ) -> Result<()> {
    use sousarc_log_access::{Policy, is_log_name};

    let policy = Policy::from_dir(&self.fd)?;
    ensure!(
      policy.uid() == owner.uid.as_raw()
        && (policy.shared()
          || policy.gid() == owner.gid.as_raw()),
      crate::diagnostic::Cause::InvalidPermissions
    );
    // Enumerate and open children relative to the same checked
    // directory, even if the path is replaced during inspection.
    let mut entries = nix::dir::Dir::openat(
      &self.fd,
      ".",
      OFlag::O_RDONLY
        | OFlag::O_DIRECTORY
        | OFlag::O_NOFOLLOW
        | OFlag::O_CLOEXEC,
      Mode::empty(),
    )?;
    for entry in entries.iter() {
      let entry = entry?;
      let name = entry.file_name();
      if matches!(name.to_bytes(), b"." | b"..") {
        continue;
      }
      let fd =
        openat(&self.fd, name, entry_flags(), Mode::empty())?;
      let stat = policy.check_file(&fd)?;
      // Private originals can retain their old GID after delegation.
      ensure!(
        policy.shared() || stat.st_gid == owner.gid.as_raw(),
        crate::diagnostic::Cause::InvalidPermissions
      );
      ensure!(
        stat.st_mode & 0o7777 == 0o600
          || name
            .to_str()
            .is_ok_and(|name| is_log_name(role.name(), name)),
        crate::diagnostic::Cause::InvalidPermissions
      );
    }
    Ok(())
  }

  pub(super) fn check_tree(
    &self,
    rule: Rule,
    owner: Account,
  ) -> Result<()> {
    let is_dir =
      SFlag::from_bits_truncate(fstat(&self.fd)?.st_mode)
        == SFlag::S_IFDIR;

    self.check(rule, owner)?;
    if is_dir {
      #[cfg(target_os = "linux")]
      let directory = {
        use std::os::fd::AsRawFd;
        std::path::PathBuf::from(format!(
          "/proc/self/fd/{}",
          self.fd.as_raw_fd()
        ))
      };
      #[cfg(not(target_os = "linux"))]
      let directory = self.path.to_path_buf();
      for item in std::fs::read_dir(directory)? {
        let name = item?.file_name();
        let path = self.path.join(&name);
        let fd = open_last(&self.fd, &name)?;
        Entry { path: &path, fd }.check_tree(rule, owner)?;
      }
    }
    Ok(())
  }

  fn stat(&self, rule: Rule) -> Result<(FileStat, u32)> {
    let stat = fstat(&self.fd)?;
    let kind = SFlag::from_bits_truncate(stat.st_mode);
    let is_dir = kind == SFlag::S_IFDIR;
    ensure!(
      is_dir || kind == SFlag::S_IFREG,
      "通常ファイルまたはディレクトリではありません {}",
      self.path.display()
    );
    // A hard link would also change the permissions outside the managed
    // path, even if we never follow a symlink.
    ensure!(
      is_dir || stat.st_nlink == 1,
      "ハードリンクは使用できません {}",
      self.path.display()
    );
    Ok((stat, rule.mode(is_dir, self.path)?))
  }

  pub(super) fn apply(
    &self,
    rule: Rule,
    owner: Account,
  ) -> Result<()> {
    let (stat, mode) = self.stat(rule)?;
    if stat.st_uid != owner.uid.as_raw()
      || stat.st_gid != owner.gid.as_raw()
    {
      set_owner(&self.fd, owner).with_context(|| {
        format!(
          "所有者を設定できません {}",
          self.path.display()
        )
      })?;
    }
    // chown may clear mode bits. Apply permissions after ownership, which
    // also removes any setgid bit inherited from the parent directory.
    let mode = Mode::from_bits_truncate(mode as _);
    if stat.st_mode & 0o7777 != mode.bits() {
      set_mode(&self.fd, mode).with_context(|| {
        format!("権限を設定できません {}", self.path.display())
      })?;
    }
    self.check(rule, owner)
  }

  pub(super) fn check(
    &self,
    rule: Rule,
    owner: Account,
  ) -> Result<()> {
    let (stat, mode) = self.stat(rule)?;
    ensure!(
      stat.st_uid == owner.uid.as_raw()
        && stat.st_gid == owner.gid.as_raw(),
      "所有者が違います {} (UID/GID {}/{}, 期待値 {}/{})",
      self.path.display(),
      stat.st_uid,
      stat.st_gid,
      owner.uid,
      owner.gid
    );
    ensure!(
      stat.st_mode & 0o7777
        == Mode::from_bits_truncate(mode as _).bits(),
      "権限が違います {} ({:04o}, 期待値 {:04o})",
      self.path.display(),
      stat.st_mode & 0o7777,
      mode
    );
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn entry_flags() -> OFlag {
  OFlag::O_PATH | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC
}

#[cfg(target_os = "linux")]
fn open_last(
  dir: &OwnedFd,
  name: &std::ffi::OsStr,
) -> nix::Result<OwnedFd> {
  openat(dir, name, entry_flags(), Mode::empty())
}

#[cfg(target_os = "linux")]
fn set_owner(fd: &OwnedFd, owner: Account) -> nix::Result<()> {
  use nix::{fcntl::AtFlags, unistd::fchownat};
  fchownat(
    fd,
    "",
    Some(owner.uid),
    Some(owner.gid),
    AtFlags::AT_EMPTY_PATH,
  )
}

#[cfg(target_os = "linux")]
fn set_mode(fd: &OwnedFd, mode: Mode) -> nix::Result<()> {
  use nix::{
    fcntl::AT_FDCWD,
    sys::stat::{FchmodatFlags, fchmodat},
  };
  use std::os::fd::AsRawFd;
  // O_PATH descriptors cannot be passed to fchmod. The procfs descriptor
  // link addresses the already opened inode, even if its name is changed.
  // This also works on kernels without fchmodat2's AT_EMPTY_PATH support.
  let descriptor = format!("/proc/self/fd/{}", fd.as_raw_fd());
  fchmodat(
    AT_FDCWD,
    descriptor.as_str(),
    mode,
    FchmodatFlags::FollowSymlink,
  )
}

#[cfg(not(target_os = "linux"))]
fn entry_flags() -> OFlag {
  OFlag::O_RDONLY
    | OFlag::O_NONBLOCK
    | OFlag::O_NOFOLLOW
    | OFlag::O_CLOEXEC
}

#[cfg(not(target_os = "linux"))]
fn open_last(
  dir: &OwnedFd,
  name: &std::ffi::OsStr,
) -> nix::Result<OwnedFd> {
  use nix::{errno::Errno, fcntl::AtFlags, sys::stat::fstatat};
  let stat = fstatat(dir, name, AtFlags::AT_SYMLINK_NOFOLLOW)?;
  let kind = SFlag::from_bits_truncate(stat.st_mode);
  let flags = match kind {
    SFlag::S_IFDIR => entry_flags() | OFlag::O_DIRECTORY,
    SFlag::S_IFREG => entry_flags(),
    _ => return Err(Errno::EINVAL),
  };
  let fd = openat(dir, name, flags, Mode::empty())?;
  let opened = fstat(&fd)?;
  if stat.st_dev != opened.st_dev
    || stat.st_ino != opened.st_ino
  {
    return Err(Errno::ESTALE);
  }
  Ok(fd)
}

#[cfg(not(target_os = "linux"))]
fn set_owner(fd: &OwnedFd, owner: Account) -> nix::Result<()> {
  nix::unistd::fchown(fd, Some(owner.uid), Some(owner.gid))
}

#[cfg(not(target_os = "linux"))]
fn set_mode(fd: &OwnedFd, mode: Mode) -> nix::Result<()> {
  nix::sys::stat::fchmod(fd, mode)
}

#[cfg(test)]
mod tests {
  use super::*;
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  #[test]
  fn system_ownership() {
    let account = |uid, gid| Account {
      uid: Uid::from_raw(uid),
      gid: Gid::from_raw(gid),
    };
    let authority = account(101, 102);
    let content = account(103, 104);
    let accounts = Accounts {
      installer: account(0, 0),
      services: [
        (Role::Authority, authority),
        (Role::Content, content),
      ]
      .into(),
    };
    assert_eq!(
      accounts.owner(Owner::Distribution).unwrap(),
      account(0, 0)
    );
    assert_eq!(
      accounts.owner(Owner::Config(Role::Authority)).unwrap(),
      account(0, 102)
    );
    assert_eq!(
      accounts.owner(Owner::Config(Role::Content)).unwrap(),
      account(0, 104)
    );
    assert_eq!(
      accounts.owner(Owner::Runtime(Role::Authority)).unwrap(),
      authority
    );
    assert_eq!(
      accounts.owner(Owner::Runtime(Role::Content)).unwrap(),
      content
    );
  }
}
