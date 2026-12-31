use crate::{Error, FileState, LogFile, Target};
use nix::{
  errno::Errno,
  fcntl::{OFlag, open, openat},
  sys::stat::{Mode, fstat},
};
use sousarc_log_access::{Policy, archive};
use sousarc_log_schema::Service;
use std::{
  fs::File,
  os::fd::{AsRawFd, OwnedFd},
  path::{Component, Path, PathBuf},
  time::SystemTime,
};
use time::Date;

#[derive(
  Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd,
)]
pub enum Generation {
  Dated { day: Date, number: u32 },
  Active,
}

impl Generation {
  pub fn parse(file: LogFile, name: &str) -> Option<Self> {
    if name == file.name() {
      return Some(Self::Active);
    }
    let (day, number) = archive(file.name(), name)?;
    Some(Self::Dated { day, number })
  }

  pub fn name(self, file: LogFile) -> String {
    match self {
      Self::Active => file.name().to_owned(),
      Self::Dated { day, number } => {
        let base = file.name().trim_end_matches(".log");
        format!(
          "{base}.{:04}{:02}{:02}.{number:06}.log",
          day.year(),
          day.month() as u8,
          day.day()
        )
      }
    }
  }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Failure {
  Missing,
  Unreadable,
}

impl From<Errno> for Failure {
  fn from(err: Errno) -> Self {
    if err == Errno::ENOENT {
      Self::Missing
    } else {
      Self::Unreadable
    }
  }
}

const FLAGS: OFlag = OFlag::O_RDONLY
  .union(OFlag::O_NOFOLLOW)
  .union(OFlag::O_CLOEXEC)
  .union(OFlag::O_NONBLOCK);
const DIRECTORY: OFlag = FLAGS.union(OFlag::O_DIRECTORY);
const SEARCH: OFlag = DIRECTORY.union(OFlag::O_PATH);

/// 検索権だけの親を列挙せず、すべての要素を FD 基準でたどる。
fn parent(root: &Path) -> Result<OwnedFd, Failure> {
  let mut fd = open("/", SEARCH, Mode::empty())?;
  for component in root.components() {
    match component {
      Component::RootDir | Component::CurDir => {}
      Component::Normal(name) => {
        fd = openat(&fd, name, SEARCH, Mode::empty())?
      }
      Component::ParentDir | Component::Prefix(_) => {
        return Err(Failure::Unreadable);
      }
    }
  }
  for name in ["var", "log", "sousarc"] {
    fd = openat(&fd, name, SEARCH, Mode::empty())?;
  }
  Ok(fd)
}

#[derive(
  Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd,
)]
pub(crate) struct Identity(u64, u64);

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Role {
  Missing,
  Denied,
  Ready(Identity, Policy),
}

impl Role {
  pub fn state(self) -> FileState {
    match self {
      Self::Missing => FileState::NotDeployed,
      Self::Denied => FileState::Unreadable,
      Self::Ready(..) => FileState::Ready,
    }
  }
}

pub(crate) struct Directory {
  pub fd: OwnedFd,
  pub policy: Policy,
  pub id: Identity,
}

impl Directory {
  fn open(
    parent: &OwnedFd,
    service: Service,
  ) -> Result<Self, Failure> {
    let fd = openat(
      parent,
      service.as_str(),
      DIRECTORY,
      Mode::empty(),
    )?;
    let policy =
      Policy::from_dir(&fd).map_err(|_| Failure::Unreadable)?;
    let stat = fstat(&fd)?;
    Ok(Self {
      fd,
      policy,
      id: Identity(stat.st_dev, stat.st_ino),
    })
  }

  pub fn stamp(&self) -> Result<(i64, i64), Error> {
    let stat =
      fstat(&self.fd).map_err(|_| Error::Incomplete)?;
    Ok((stat.st_ctime, stat.st_ctime_nsec))
  }

  pub fn open_log(
    &self,
    file: LogFile,
    generation: Generation,
  ) -> Result<(File, Info), Failure> {
    let name = generation.name(file);
    // 先に O_PATH で固定し、FIFO・デバイス・リンクを開く前に排除する。
    let pinned = openat(
      &self.fd,
      name.as_str(),
      OFlag::O_PATH | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
      Mode::empty(),
    )?;
    if !self.policy.accepts(&fstat(&pinned)?) {
      return Err(Failure::Unreadable);
    }
    // カーネルが保持する同じ実体を、現在の利用者の読取権で開き直す。
    let descriptor =
      format!("/proc/self/fd/{}", pinned.as_raw_fd());
    let fd = open(
      descriptor.as_str(),
      OFlag::O_RDONLY | OFlag::O_CLOEXEC | OFlag::O_NONBLOCK,
      Mode::empty(),
    )
    .map_err(|_| Failure::Unreadable)?;
    let file = File::from(fd);
    let info = self.inspect(&file)?;
    Ok((file, info))
  }

  pub fn inspect(&self, file: &File) -> Result<Info, Failure> {
    let stat = self
      .policy
      .check_file(file)
      .map_err(|_| Failure::Unreadable)?;
    let meta =
      file.metadata().map_err(|_| Failure::Unreadable)?;
    Ok(Info {
      id: Identity(stat.st_dev, stat.st_ino),
      mode: stat.st_mode,
      gid: stat.st_gid,
      length: stat.st_size as u64,
      created: meta.created().ok(),
      changed: (stat.st_ctime, stat.st_ctime_nsec),
    })
  }
}

#[derive(Clone, Copy)]
pub(crate) struct Info {
  pub id: Identity,
  pub mode: u32,
  pub gid: u32,
  pub length: u64,
  pub created: Option<SystemTime>,
  pub changed: (i64, i64),
}

impl Info {
  pub fn unchanged(self, other: Self) -> bool {
    self.changed == other.changed && self.length == other.length
  }

  pub fn same_access(self, other: Self) -> bool {
    self.id == other.id
      && self.mode == other.mode
      && self.gid == other.gid
  }
}

/// 配備済みの役割と固定名の集合。権限は読取時に再検査する。
#[derive(Clone)]
pub struct Deployment {
  root: PathBuf,
  roles: Vec<(Service, Role)>,
}

impl Deployment {
  pub fn open(root: impl AsRef<Path>) -> Result<Self, Error> {
    let root = root.as_ref();
    if root.as_os_str().is_empty()
      || root.components().any(|c| c == Component::ParentDir)
    {
      return Err(Error::Denied);
    }
    let root = if root.is_absolute() {
      root.to_owned()
    } else {
      std::env::current_dir()
        .map_err(|_| Error::Denied)?
        .join(root)
    };
    let mut deployment = Self {
      root,
      roles: Vec::new(),
    };
    let parent = deployment.parent()?;
    for &service in Service::ALL {
      let (role, _) = Self::directory(&parent, service);
      if role != Role::Missing {
        deployment.roles.push((service, role));
      }
    }
    if deployment.roles.is_empty() {
      return Err(Error::NotDeployed);
    }
    if !deployment
      .roles
      .iter()
      .any(|(_, role)| matches!(role, Role::Ready(..)))
    {
      return Err(Error::Denied);
    }
    Ok(deployment)
  }

  pub fn role_state(&self, service: Service) -> FileState {
    self
      .roles
      .iter()
      .find(|(s, _)| *s == service)
      .map_or(FileState::NotDeployed, |(_, role)| role.state())
  }

  pub fn targets(&self) -> impl Iterator<Item = Target> + '_ {
    self.roles.iter().flat_map(|&(service, _)| {
      let source = match service {
        Service::Authority => 1,
        Service::Content => 2,
      };
      LogFile::all(service).into_iter().map(move |file| {
        Target {
          source,
          service,
          file,
        }
      })
    })
  }

  pub(crate) fn parent(&self) -> Result<OwnedFd, Error> {
    parent(&self.root).map_err(|e| match e {
      Failure::Missing => Error::NotDeployed,
      Failure::Unreadable => Error::Denied,
    })
  }

  pub(crate) fn directory(
    parent: &OwnedFd,
    service: Service,
  ) -> (Role, Option<Directory>) {
    match Directory::open(parent, service) {
      Ok(dir) => (Role::Ready(dir.id, dir.policy), Some(dir)),
      Err(Failure::Missing) => (Role::Missing, None),
      Err(Failure::Unreadable) => (Role::Denied, None),
    }
  }
}

pub(crate) fn generations(
  dir: &OwnedFd,
  file: LogFile,
  archive_limit: usize,
  mut check: impl FnMut() -> Result<(), Error>,
) -> Result<Vec<Generation>, Error> {
  let mut entries =
    nix::dir::Dir::openat(dir, ".", DIRECTORY, Mode::empty())
      .map_err(|_| Error::Incomplete)?;
  let mut result = Vec::new();
  for entry in entries.iter() {
    check()?;
    let entry = entry.map_err(|_| Error::Incomplete)?;
    if let Ok(name) = entry.file_name().to_str()
      && let Some(generation @ Generation::Dated { .. }) =
        Generation::parse(file, name)
    {
      if result.len() >= archive_limit {
        return Err(Error::Limit);
      }
      result.push(generation);
    }
  }
  result.sort_unstable();
  result.push(Generation::Active);
  Ok(result)
}

#[cfg(test)]
mod tests {
  use super::*;
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  #[test]
  fn archive_budget_keeps_the_slot_for_the_active_name() {
    let root = tempfile::tempdir().unwrap();
    let fd = OwnedFd::from(File::open(root.path()).unwrap());
    let list = |limit| {
      generations(&fd, LogFile::Error, limit, || Ok(()))
    };
    assert_eq!(list(0).unwrap(), [Generation::Active]);
    File::create(root.path().join("error.20261231.000001.log"))
      .unwrap();
    assert_eq!(list(0), Err(Error::Limit));
    assert_eq!(list(1).unwrap().len(), 2);
  }
}
