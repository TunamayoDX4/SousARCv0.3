//! Local NTFS. Only the volume root is opened by path.
//! Keep every ancestor open without FILE_SHARE_DELETE.
//! The writer and the key store use the same private
//! directory and single-component file operations.

#[path = "windows/native.rs"]
mod native;
#[path = "windows/security.rs"]
mod security;
#[cfg(test)]
#[path = "windows/tests.rs"]
mod tests;

use super::{Failure, Result};
use native::Access;
use serde::{Deserialize, Serialize};
use std::{
  fs::{File, TryLockError},
  io::Read,
  path::{Component, Path, Prefix},
  sync::Arc,
};

#[derive(
  Clone, Copy, Eq, PartialEq, Hash, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub(crate) struct Identity {
  dev: u64,
  inode: u64,
}

pub(crate) struct Entry {
  pub id: Identity,
  pub len: u64,
}

// Windows locks byte ranges on files. The sentinel stays
// in place across runs so all processes lock the same inode.
const LOCK: &str = ".sousarc.lock";

fn component(name: &str) -> Result<Vec<u16>> {
  let wide: Vec<_> = name.encode_utf16().collect();
  if wide.is_empty()
    || wide.len() > 255
    || name.ends_with(['.', ' '])
    || name
      .chars()
      .any(|c| c.is_control() || "\\/:*?\"<>|".contains(c))
  {
    return Err(Failure::Invalid);
  }
  let stem = name
    .split('.')
    .next()
    .unwrap_or_default()
    .trim_end_matches(' ')
    .to_ascii_uppercase();
  if matches!(
    stem.as_str(),
    "CON"
      | "PRN"
      | "AUX"
      | "NUL"
      | "CONIN$"
      | "CONOUT$"
      | "CLOCK$"
  ) || stem
    .strip_prefix("COM")
    .or_else(|| stem.strip_prefix("LPT"))
    .is_some_and(|n| {
      matches!(n, "¹" | "²" | "³")
        || (n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
    })
  {
    return Err(Failure::Invalid);
  }
  Ok(wide)
}

fn managed(name: &str) -> Result<Vec<u16>> {
  if name.eq_ignore_ascii_case(LOCK)
    || !name.bytes().all(|b| {
      b.is_ascii_alphanumeric()
        || matches!(b, b'.' | b'-' | b'_')
    })
  {
    return Err(Failure::Invalid);
  }
  component(name)
}

pub(crate) struct Directory {
  pub(in crate::writer) file: File,
  ancestors: Vec<Arc<File>>,
  // Index of the first directory with a protected, owner-only
  // DACL, counting the current directory after the ancestors.
  private_from: usize,
  lock: Option<File>,
}

impl Drop for Directory {
  fn drop(&mut self) {
    if let Some(lock) = &self.lock {
      let _ = lock.unlock();
    }
  }
}

impl Directory {
  pub fn open(path: &Path) -> Result<Self> {
    if path.as_os_str().is_empty()
      || path
        .components()
        .any(|c| matches!(c, Component::ParentDir))
      || (!path.is_absolute()
        && (path.has_root()
          || matches!(
            path.components().next(),
            Some(Component::Prefix(_))
          )))
    {
      return Err(Failure::Invalid);
    }
    // Reject reserved syntax before Windows can normalize it.
    for part in path.components() {
      if let Component::Normal(name) = part {
        component(name.to_str().ok_or(Failure::Invalid)?)?;
      }
    }
    let absolute = std::path::absolute(path)?;
    let mut parts = absolute.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
      return Err(Failure::Invalid);
    };
    let (Prefix::Disk(drive) | Prefix::VerbatimDisk(drive)) =
      prefix.kind()
    else {
      return Err(Failure::Invalid);
    };
    if !matches!(parts.next(), Some(Component::RootDir)) {
      return Err(Failure::Invalid);
    }
    let mut file = native::volume(drive)?;
    let mut ancestors = Vec::new();
    let mut parts = parts.peekable();
    while let Some(part) = parts.next() {
      let Component::Normal(name) = part else {
        return Err(Failure::Invalid);
      };
      let name =
        component(name.to_str().ok_or(Failure::Invalid)?)?;
      let access = if parts.peek().is_some() {
        Access::Traverse
      } else {
        Access::Directory
      };
      let next = native::open(&file, &name, access)?
        .ok_or(Failure::Io)?;
      ancestors.push(Arc::new(file));
      file = next;
    }
    if ancestors.is_empty() {
      return Err(Failure::Invalid);
    }
    // Existing deployments inherit the staging ACL. Follow
    // inheritance only through an unbroken private subtree.
    let mut private_from = ancestors.len();
    if !security::check(&file, true)? {
      loop {
        private_from =
          private_from.checked_sub(1).ok_or(Failure::Io)?;
        if security::check(&ancestors[private_from], true)? {
          break;
        }
      }
    }
    let dir = Self {
      file,
      ancestors,
      private_from,
      lock: None,
    };
    dir.id()?;
    Ok(dir)
  }

  pub fn id(&self) -> Result<Identity> {
    for (index, parent) in self.ancestors.iter().enumerate() {
      native::check(parent, true)?;
      if index >= self.private_from {
        let protected = security::check(parent, true)?;
        if index == self.private_from && !protected {
          return Err(Failure::Io);
        }
      }
    }
    let id = native::check(&self.file, true)?.id;
    if !security::check(&self.file, true)?
      && self.private_from == self.ancestors.len()
    {
      return Err(Failure::Io);
    }
    if let Some(lock) = &self.lock
      && Self::inspect(lock)?.len != 0
    {
      return Err(Failure::Io);
    }
    Ok(id)
  }

  fn subdir(&self, name: &str, access: Access) -> Result<Self> {
    self.id()?;
    let file =
      native::open(&self.file, &managed(name)?, access)?
        .ok_or(Failure::Io)?;
    let mut ancestors = self.ancestors.clone();
    ancestors.push(Arc::new(self.file.try_clone()?));
    let child = Self {
      file,
      ancestors,
      private_from: self.private_from,
      lock: None,
    };
    child.id()?;
    Ok(child)
  }

  pub fn child(&self, name: &str) -> Result<Self> {
    let child = self.subdir(name, Access::CreateDirectory)?;
    child.sync()?;
    self.sync()?;
    Ok(child)
  }

  pub fn existing(&self, name: &str) -> Result<Self> {
    self.subdir(name, Access::Directory)
  }

  // An unknown handoff directory is never opened for writing.
  // Inspect the pinned directory without hiding lock files.
  pub(super) fn empty_child_bytes(
    &self,
    name: &str,
  ) -> Result<u64> {
    let child = self.existing(name)?;
    if !native::names(&child.file)?.is_empty() {
      return Err(Failure::Io);
    }
    let entry = native::check(&child.file, true)?;
    if entry.id.dev != self.id()?.dev
      || entry.id != child.id()?
    {
      return Err(Failure::Io);
    }
    Ok(entry.len)
  }

  fn lock_file(&self) -> Result<File> {
    self.id()?;
    let file = native::open(
      &self.file,
      &component(LOCK)?,
      Access::Lock,
    )?
    .ok_or(Failure::Io)?;
    if Self::inspect(&file)?.len != 0 {
      return Err(Failure::Io);
    }
    Ok(file)
  }

  pub fn try_lock(&mut self) -> Result<bool> {
    if self.lock.is_some() {
      return Err(Failure::Io);
    }
    let lock = self.lock_file()?;
    match lock.try_lock() {
      Ok(()) => {
        self.lock = Some(lock);
        if let Err(e) = self.id() {
          self.lock.take();
          return Err(e);
        }
        Ok(true)
      }
      Err(TryLockError::WouldBlock) => Ok(false),
      Err(TryLockError::Error(_)) => Err(Failure::Io),
    }
  }

  pub fn locked(&self) -> Result<Self> {
    let lock = self.lock_file()?;
    lock.lock()?;
    let dir = Self {
      file: self.file.try_clone()?,
      ancestors: self.ancestors.clone(),
      private_from: self.private_from,
      lock: Some(lock),
    };
    dir.id()?;
    Ok(dir)
  }

  pub fn sync(&self) -> Result<()> {
    self.id()?;
    self.file.sync_all().map_err(|_| Failure::Sync)
  }

  pub fn check_space(&self) -> Result<()> {
    self.id()?;
    native::check_space(&self.file)
  }

  pub fn names(&self) -> Result<Vec<String>> {
    self.id()?;
    let mut names = native::names(&self.file)?;
    names.retain(|name| name != LOCK);
    for name in &names {
      managed(name)?;
    }
    Ok(names)
  }

  fn inspect(file: &File) -> Result<Entry> {
    let entry = native::check(file, false)?;
    security::check(file, false)?;
    Ok(entry)
  }

  pub fn entry(&self, name: &str) -> Result<Option<Entry>> {
    self.id()?;
    native::open(&self.file, &managed(name)?, Access::Metadata)?
      .as_ref()
      .map(Self::inspect)
      .transpose()
  }

  pub fn verify(
    &self,
    name: &str,
    id: Identity,
    len: u64,
  ) -> Result<()> {
    let entry = self.entry(name)?.ok_or(Failure::Io)?;
    if entry.id != id || entry.len != len {
      return Err(Failure::Io);
    }
    Ok(())
  }

  fn file(&self, name: &str, access: Access) -> Result<File> {
    let before = self.entry(name)?;
    if before.is_none() != (access == Access::Create) {
      return Err(Failure::Io);
    }
    let file =
      native::open(&self.file, &managed(name)?, access)?
        .ok_or(Failure::Io)?;
    let actual = Self::inspect(&file)?;
    if before.is_some_and(|e| e.id != actual.id) {
      return Err(Failure::Io);
    }
    self.verify(name, actual.id, actual.len)?;
    Ok(file)
  }

  pub fn create(&self, name: &str) -> Result<File> {
    self.file(name, Access::Create)
  }

  pub fn append(&self, name: &str) -> Result<File> {
    self.file(name, Access::Append)
  }

  pub fn read(&self, name: &str) -> Result<File> {
    self.file(name, Access::Read)
  }

  pub fn read_bytes(
    &self,
    name: &str,
    limit: u64,
  ) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    self
      .read(name)?
      .take(limit.saturating_add(1))
      .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
      return Err(Failure::Invalid);
    }
    Ok(bytes)
  }

  pub fn rename(&self, from: &str, to: &str) -> Result<()> {
    self.move_file(from, to, false)
  }

  pub fn replace_state(
    &self,
    from: &str,
    to: &str,
  ) -> Result<()> {
    // Only the catalog writer under the state lock may replace
    // an existing destination. The maintenance CLI only reads it.
    if from != "segments.tmp"
      || to != "segments.json"
      || self.lock.is_none()
    {
      return Err(Failure::Invalid);
    }
    self.move_file(from, to, true)
  }

  fn move_file(
    &self,
    from: &str,
    to: &str,
    replace: bool,
  ) -> Result<()> {
    let target = managed(to)?;
    let file = self.file(from, Access::Change)?;
    let source = Self::inspect(&file)?;
    if let Some(existing) = self.entry(to)?
      && (!replace || existing.id == source.id)
    {
      return Err(Failure::Io);
    }
    native::rename(&file, &target, replace)?;
    self.verify(to, source.id, source.len)?;
    self.sync()
  }

  pub fn remove(&self, name: &str) -> Result<()> {
    let file = self.file(name, Access::Change)?;
    native::remove(&file)?;
    drop(file);
    if self.entry(name)?.is_some() {
      return Err(Failure::Io);
    }
    self.sync()
  }
}
