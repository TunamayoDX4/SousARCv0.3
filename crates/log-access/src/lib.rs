//! Linux の役割別ログ専用。DB・鍵・管理領域には適用しない。
#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]

use nix::sys::stat::{FileStat, Mode, SFlag, fchmod, fstat};
use rustix::{fs, io::Errno};
use sousarc_log_schema::Service;
use std::{
  io::{ErrorKind, Result},
  os::fd::{AsFd, AsRawFd},
};
use time::Date;

const ACCESS: &str = "system.posix_acl_access";
const DEFAULT: &str = "system.posix_acl_default";

// The group bits can be an ACL mask. Check for named entries even
// before widening a private file's mode, which could unmask them.
fn no_acl(fd: &impl AsFd, name: &str) -> Result<()> {
  let result = match fs::fgetxattr_query(fd, name) {
    // Installer inspection uses O_PATH to avoid opening special files.
    // Follow only the kernel link to that held, type-checked descriptor.
    Err(Errno::BADF) => fs::getxattr_query(
      format!("/proc/self/fd/{}", fd.as_fd().as_raw_fd()),
      name,
    ),
    other => other,
  };
  match result {
    Err(Errno::NODATA | Errno::NOTSUP) => Ok(()),
    Ok(_) => Err(ErrorKind::PermissionDenied.into()),
    Err(error) => Err(error.into()),
  }
}

/// これはディレクトリの属性だけを表す。配備と書き込みでは別途、
/// 期待する実行 UID と照合する。閲覧者の UID と同じとは限らない。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Policy {
  uid: u32,
  gid: u32,
  shared: bool,
}

impl Policy {
  /// 呼出元がリンクをたどらずに開いた役割別ディレクトリを確認する。
  pub fn from_dir(fd: &impl AsFd) -> Result<Self> {
    let stat = fstat(fd)?;
    if SFlag::from_bits_truncate(stat.st_mode) != SFlag::S_IFDIR
    {
      return Err(ErrorKind::InvalidInput.into());
    }
    let shared = match stat.st_mode & 0o7777 {
      0o700 => false,
      0o2750 if stat.st_gid != 0 => true,
      _ => return Err(ErrorKind::PermissionDenied.into()),
    };
    no_acl(fd, ACCESS)?;
    no_acl(fd, DEFAULT)?;
    Ok(Self {
      uid: stat.st_uid,
      gid: stat.st_gid,
      shared,
    })
  }

  pub fn uid(self) -> u32 {
    self.uid
  }

  pub fn gid(self) -> u32 {
    self.gid
  }

  pub fn shared(self) -> bool {
    self.shared
  }

  /// 名前の事前検査用。開いた FD は check_file で再検査する。
  /// 既存の非共有原本は委任後も保存し、読み取り範囲を広げない。
  pub fn accepts(self, stat: &FileStat) -> bool {
    stat.st_uid == self.uid
      && SFlag::from_bits_truncate(stat.st_mode)
        == SFlag::S_IFREG
      && stat.st_nlink == 1
      && match stat.st_mode & 0o7777 {
        0o600 => true,
        0o640 => self.shared && stat.st_gid == self.gid,
        _ => false,
      }
  }

  pub fn check_file(self, fd: &impl AsFd) -> Result<FileStat> {
    let stat = fstat(fd)?;
    if !self.accepts(&stat) {
      return Err(ErrorKind::PermissionDenied.into());
    }
    no_acl(fd, ACCESS)?;
    Ok(stat)
  }

  /// O_CREAT | O_EXCL と 0600 で作成した直後の FD に限り使用する。
  pub fn initialize_file(
    self,
    fd: &impl AsFd,
  ) -> Result<FileStat> {
    let stat = self.check_file(fd)?;
    if stat.st_mode & 0o7777 != 0o600 || stat.st_size != 0 {
      return Err(ErrorKind::PermissionDenied.into());
    }
    if !self.shared {
      return Ok(stat);
    }
    if stat.st_gid != self.gid {
      return Err(ErrorKind::PermissionDenied.into());
    }
    fchmod(fd, Mode::from_bits_truncate(0o640))?;
    let stat = self.check_file(fd)?;
    if stat.st_mode & 0o7777 != 0o640 {
      return Err(ErrorKind::PermissionDenied.into());
    }
    Ok(stat)
  }
}

/// `<分類>.YYYYMMDD.NNNNNN.log` の日付と連番。
pub fn archive(fixed: &str, name: &str) -> Option<(Date, u32)> {
  let suffix = name
    .strip_prefix(fixed.strip_suffix(".log")?)?
    .strip_prefix('.')?
    .strip_suffix(".log")?;
  let (day, serial) = suffix.split_once('.')?;
  if day.len() != 8
    || serial.len() != 6
    || !day
      .bytes()
      .chain(serial.bytes())
      .all(|b| b.is_ascii_digit())
  {
    return None;
  }
  let year = day[..4].parse().ok()?;
  let month = day[4..6].parse::<u8>().ok()?.try_into().ok()?;
  let date = Date::from_calendar_date(
    year,
    month,
    day[6..].parse().ok()?,
  )
  .ok()?;
  let number = serial.parse().ok()?;
  (year > 0 && number > 0).then_some((date, number))
}

/// 配備検査でグループ読取を認めるのはその役割の正規ログだけ。
pub fn is_log_name(role: &str, name: &str) -> bool {
  let Ok(service) = role.parse::<Service>() else {
    return false;
  };
  service
    .categories()
    .into_iter()
    .map(|c| c.file_name())
    .chain(["error.log"])
    .any(|fixed| {
      name == fixed || archive(fixed, name).is_some()
    })
}

#[cfg(test)]
mod tests;
