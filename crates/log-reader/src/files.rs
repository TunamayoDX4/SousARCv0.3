use crate::{Error, LogFile, Source};
use nix::{
  errno::Errno,
  fcntl::{OFlag, open, openat},
  sys::stat::{Mode, SFlag, fstat},
};
use std::{
  ffi::CStr,
  fs::File,
  os::fd::{AsRawFd, OwnedFd},
  os::unix::fs::MetadataExt,
  path::{Component, Path},
  time::SystemTime,
};
use time::{Date, Month};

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
    let base = file.name().strip_suffix(".log")?;
    let suffix = name
      .strip_prefix(base)?
      .strip_prefix('.')?
      .strip_suffix(".log")?;
    let (day, number) = suffix.split_once('.')?;
    if day.len() != 8
      || number.len() != 6
      || !day
        .bytes()
        .chain(number.bytes())
        .all(|b| b.is_ascii_digit())
    {
      return None;
    }
    let year = day[..4].parse().ok()?;
    let month =
      Month::try_from(day[4..6].parse::<u8>().ok()?).ok()?;
    let day = Date::from_calendar_date(
      year,
      month,
      day[6..].parse().ok()?,
    )
    .ok()?;
    let number = number.parse().ok()?;
    (year > 0 && number > 0)
      .then_some(Self::Dated { day, number })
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

pub(crate) const FLAGS: OFlag = OFlag::O_RDONLY
  .union(OFlag::O_NOFOLLOW)
  .union(OFlag::O_CLOEXEC)
  .union(OFlag::O_NONBLOCK);
pub(crate) const DIRECTORY: OFlag =
  FLAGS.union(OFlag::O_DIRECTORY);

/// 全要素を FD 基準で開く。最初の / 以外は絶対パスを渡さない。
pub(crate) fn root(path: &Path) -> Result<OwnedFd, Failure> {
  if !path.is_absolute() || path.as_os_str().len() > 4096 {
    return Err(Failure::Unreadable);
  }
  let mut fd = open("/", DIRECTORY, Mode::empty())?;
  for component in path.components() {
    match component {
      Component::RootDir | Component::CurDir => {}
      Component::Normal(name) => {
        fd = openat(&fd, name, DIRECTORY, Mode::empty())?
      }
      _ => return Err(Failure::Unreadable),
    }
  }
  Ok(fd)
}

pub(crate) fn directory(
  source: &Source,
) -> Result<OwnedFd, Failure> {
  let mut fd = root(&source.root)?;
  for name in ["var", "log", "sousarc", source.service.as_str()]
  {
    fd = openat(&fd, name, DIRECTORY, Mode::empty())?;
    if source.published {
      let stat = fstat(&fd)?;
      if stat.st_uid != source.owner
        || stat.st_mode & 0o027 != 0
      {
        return Err(Failure::Unreadable);
      }
    }
  }
  let stat = fstat(&fd)?;
  if stat.st_uid != source.owner || stat.st_mode & 0o022 != 0 {
    return Err(Failure::Unreadable);
  }
  Ok(fd)
}

#[derive(
  Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd,
)]
pub(crate) struct Identity(pub u64, pub u64);

#[derive(Clone, Copy)]
pub(crate) struct Info {
  pub id: Identity,
  pub length: u64,
  pub created: Option<SystemTime>,
  pub changed: (i64, i64),
}

pub(crate) fn inspect(
  file: &File,
  owner: u32,
) -> Result<Info, Failure> {
  let stat = fstat(file)?;
  if SFlag::from_bits_truncate(stat.st_mode) & SFlag::S_IFMT
    != SFlag::S_IFREG
    || stat.st_nlink != 1
    || stat.st_uid != owner
    || stat.st_mode & 0o022 != 0
  {
    return Err(Failure::Unreadable);
  }
  let meta =
    file.metadata().map_err(|_| Failure::Unreadable)?;
  Ok(Info {
    id: Identity(meta.dev(), meta.ino()),
    length: meta.len(),
    created: meta.created().ok(),
    changed: (meta.ctime(), meta.ctime_nsec()),
  })
}

pub(crate) fn open_log(
  dir: &OwnedFd,
  source: &Source,
  file: LogFile,
  generation: Generation,
) -> Result<(File, Info), Failure> {
  let name = generation.name(file);
  let fd = openat(dir, name.as_str(), FLAGS, Mode::empty())?;
  let file = File::from(fd);
  let info = inspect(&file, source.owner)?;
  if source.published
    && !matches!(fstat(&file)?.st_mode & 0o7777, 0o400 | 0o440)
  {
    return Err(Failure::Unreadable);
  }
  Ok((file, info))
}

// nix の fs 機能だけで利用できる openat と、Linux の FD 基準の
// ディレクトリ列挙を組み合わせる。再びパスをたどらない。
struct Directory(*mut libc::DIR);

impl Drop for Directory {
  fn drop(&mut self) {
    // SAFETY: 成功した fdopendir が所有するストリームを一度だけ閉じる。
    unsafe {
      libc::closedir(self.0);
    }
  }
}

pub(crate) fn generations(
  dir: &OwnedFd,
  file: LogFile,
  mut check: impl FnMut() -> Result<(), Error>,
) -> Result<Vec<Generation>, Error> {
  let fd = openat(dir, ".", DIRECTORY, Mode::empty())
    .map_err(|_| Error::Incomplete)?;
  // SAFETY: fd は開いたディレクトリ。成功時のみ所有権を DIR へ移す。
  let ptr = unsafe { libc::fdopendir(fd.as_raw_fd()) };
  if ptr.is_null() {
    return Err(Error::Incomplete);
  }
  std::mem::forget(fd);
  let stream = Directory(ptr);
  let mut result = Vec::new();
  loop {
    check()?;
    Errno::clear();
    // SAFETY: ストリームはこの関数でのみ使用し、次の readdir の前に名前を消費する。
    let entry = unsafe { libc::readdir(stream.0) };
    if entry.is_null() {
      if Errno::last_raw() != 0 {
        return Err(Error::Incomplete);
      }
      break;
    }
    // SAFETY: readdir が返した d_name は NUL 終端。ポインタを保持しない。
    let name =
      unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) };
    if let Ok(name) = name.to_str()
      && let Some(generation @ Generation::Dated { .. }) =
        Generation::parse(file, name)
    {
      if result.len() >= 16_384 {
        return Err(Error::Limit);
      }
      result.push(generation);
    }
  }
  result.sort_unstable();
  result.push(Generation::Active);
  Ok(result)
}
