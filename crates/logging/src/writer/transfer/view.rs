//! Only the publisher's own directories and files are withdrawn.
//! A complete replacement is prepared behind a private directory.
use super::Session;
use crate::{Code, Service};
use nix::{
  errno::Errno,
  fcntl::{AtFlags, OFlag, RenameFlags, openat, renameat2},
  sys::stat::{
    FileStat, Mode, SFlag, fchmod, fstat, fstatat, mkdirat,
  },
  unistd::{Gid, UnlinkatFlags, fchown, geteuid, unlinkat},
};
use sousarc_log_reader::{Export, Manifest, Target};
use std::{fs::File, io::Write};

const DIR: OFlag = OFlag::O_DIRECTORY
  .union(OFlag::O_RDONLY)
  .union(OFlag::O_NOFOLLOW)
  .union(OFlag::O_CLOEXEC);
const NEW: OFlag = OFlag::O_CREAT
  .union(OFlag::O_EXCL)
  .union(OFlag::O_WRONLY)
  .union(OFlag::O_NOFOLLOW)
  .union(OFlag::O_CLOEXEC)
  .union(OFlag::O_NONBLOCK);

type Result<T> = std::result::Result<T, Code>;
type Id = (u64, u64);

fn id(stat: &FileStat) -> Id {
  (stat.st_dev, stat.st_ino)
}

fn entry(
  parent: &File,
  name: &str,
) -> Result<Option<FileStat>> {
  match fstatat(parent, name, AtFlags::AT_SYMLINK_NOFOLLOW) {
    Ok(stat) => Ok(Some(stat)),
    Err(Errno::ENOENT) => Ok(None),
    Err(_) => Err(Code::LogIo),
  }
}

fn directory(parent: &File, name: &str) -> Result<File> {
  openat(parent, name, DIR, Mode::empty())
    .map(File::from)
    .map_err(|_| Code::LogIo)
}

struct Rights {
  group: Gid,
  dir: u32,
  file: u32,
}

impl Rights {
  fn new(root: &File) -> Result<Self> {
    let stat = fstat(root).map_err(|_| Code::LogIo)?;
    let dir = stat.st_mode & 0o7777;
    if stat.st_uid != geteuid().as_raw()
      || !matches!(dir, 0o700 | 0o750)
    {
      return Err(Code::AuditLookupDenied);
    }
    let rights = Self {
      group: Gid::from_raw(stat.st_gid),
      dir,
      file: if dir == 0o750 { 0o440 } else { 0o400 },
    };
    rights.check_root(root)?;
    Ok(rights)
  }

  fn check(&self, stat: &FileStat, mode: u32) -> Result<()> {
    if stat.st_uid != geteuid().as_raw()
      || stat.st_gid != self.group.as_raw()
      || stat.st_mode & 0o7777 != mode
    {
      return Err(Code::AuditLookupDenied);
    }
    Ok(())
  }

  fn check_root(&self, root: &File) -> Result<()> {
    self.check(
      &fstat(root).map_err(|_| Code::LogIo)?,
      self.dir,
    )?;
    let grant = entry(root, "grant.json")?
      .ok_or(Code::AuditLookupDenied)?;
    if grant.st_mode & 0o040 != 0
      && grant.st_gid != self.group.as_raw()
    {
      return Err(Code::AuditLookupDenied);
    }
    Ok(())
  }

  fn set(&self, file: &File, mode: u32) -> Result<()> {
    if fstat(file).map_err(|_| Code::LogIo)?.st_gid
      != self.group.as_raw()
    {
      fchown(file, None, Some(self.group))
        .map_err(|_| Code::LogIo)?;
    }
    fchmod(file, Mode::from_bits_truncate(mode))
      .map_err(|_| Code::LogIo)?;
    self.check(&fstat(file).map_err(|_| Code::LogIo)?, mode)
  }
}

struct Parent {
  name: &'static str,
  dir: File,
  created: bool,
}

struct PublishedFile {
  name: &'static str,
  id: Id,
  stamp: (i64, i64, i64),
}

fn stamp(stat: &FileStat) -> (i64, i64, i64) {
  (stat.st_size, stat.st_ctime, stat.st_ctime_nsec)
}

struct Area {
  parent: File,
  name: &'static str,
  dir: File,
  files: Vec<PublishedFile>,
  manifest: Option<Manifest>,
  removed: bool,
}

// Keep the filename tied to its authorized payload. The publisher
// cannot be used to write an arbitrary path or byte stream.
enum ViewFile<'a> {
  Rows(Target, &'a Export),
  Metadata(&'a Manifest),
}

impl Area {
  fn create(parent: &File, name: &'static str) -> Result<Self> {
    let parent = parent.try_clone().map_err(|_| Code::LogIo)?;
    mkdirat(&parent, name, Mode::from_bits_truncate(0o700))
      .map_err(|_| Code::LogIo)?;
    let dir = directory(&parent, name)?;
    Ok(Self {
      parent,
      name,
      dir,
      files: Vec::new(),
      manifest: None,
      removed: false,
    })
  }

  fn stage_rows(
    &mut self,
    session: &Session,
    rights: &Rights,
    service: Service,
    export: Export,
    until: crate::Timestamp,
    previous: Option<&Manifest>,
  ) -> Result<()> {
    for target in
      session.grant.targets().filter(|t| t.service == service)
    {
      self.write_file(
        session,
        rights,
        ViewFile::Rows(target, &export),
      )?;
    }
    let manifest = Manifest::prepare(
      &session.permit,
      service,
      &self.dir,
      until,
      &export,
      previous,
    )
    .map_err(|_| Code::LogIo)?;
    self.write_file(
      session,
      rights,
      ViewFile::Metadata(&manifest),
    )?;
    self.manifest = Some(manifest);
    Ok(())
  }

  fn write_file(
    &mut self,
    session: &Session,
    rights: &Rights,
    source: ViewFile<'_>,
  ) -> Result<()> {
    session.check()?;
    let name = match source {
      ViewFile::Rows(target, _) => target.file.name(),
      ViewFile::Metadata(_) => Manifest::NAME,
    };
    let fd = openat(
      &self.dir,
      name,
      NEW,
      Mode::from_bits_truncate(0o600),
    )
    .map_err(|_| Code::LogIo)?;
    let mut file = File::from(fd);
    let before = fstat(&file).map_err(|_| Code::LogIo)?;
    self.files.push(PublishedFile {
      name,
      id: id(&before),
      stamp: stamp(&before),
    });
    if before.st_nlink != 1
      || before.st_uid != geteuid().as_raw()
    {
      return Err(Code::LogIo);
    }
    match source {
      ViewFile::Rows(target, export) => {
        for row in
          export.lines.iter().filter(|row| row.target == target)
        {
          session.check()?;
          file.write_all(&row.line).map_err(|_| Code::LogIo)?;
        }
      }
      ViewFile::Metadata(manifest) => {
        let bytes =
          manifest.encode().map_err(|_| Code::LogIo)?;
        file.write_all(&bytes).map_err(|_| Code::LogIo)?;
      }
    }
    rights.set(&file, rights.file)?;
    let after = fstat(&file).map_err(|_| Code::LogIo)?;
    self.files.last_mut().ok_or(Code::LogIo)?.stamp =
      stamp(&after);
    Ok(())
  }

  fn check(&self, rights: &Rights) -> Result<()> {
    let stat =
      entry(&self.parent, self.name)?.ok_or(Code::LogIo)?;
    if id(&stat)
      != id(&fstat(&self.dir).map_err(|_| Code::LogIo)?)
    {
      return Err(Code::LogIo);
    }
    rights.check(&stat, rights.dir)?;
    for file in &self.files {
      let stat =
        entry(&self.dir, file.name)?.ok_or(Code::LogIo)?;
      if id(&stat) != file.id
        || stat.st_nlink != 1
        || SFlag::from_bits_truncate(stat.st_mode)
          != SFlag::S_IFREG
        || stamp(&stat) != file.stamp
      {
        return Err(Code::LogIo);
      }
      rights.check(&stat, rights.file)?;
    }
    Ok(())
  }

  fn remove(&mut self) -> Result<()> {
    if self.removed {
      return Ok(());
    }
    // Revoke search first. A moved directory is still pinned by the FD.
    let mut result =
      fchmod(&self.dir, Mode::from_bits_truncate(0o700))
        .map_err(|_| Code::LogIo);
    for file in &self.files {
      match entry(&self.dir, file.name) {
        Ok(Some(stat)) if id(&stat) == file.id => {
          if unlinkat(
            &self.dir,
            file.name,
            UnlinkatFlags::NoRemoveDir,
          )
          .is_err()
          {
            result = Err(Code::LogIo);
          }
        }
        Ok(None) => (),
        _ => result = Err(Code::LogIo),
      }
    }
    let stat = fstat(&self.dir).map_err(|_| Code::LogIo)?;
    if !entry(&self.parent, self.name)?
      .is_some_and(|s| id(&s) == id(&stat))
    {
      return Err(Code::LogIo);
    }
    unlinkat(&self.parent, self.name, UnlinkatFlags::RemoveDir)
      .map_err(|_| Code::LogIo)?;
    self.removed = true;
    result
  }
}

impl Drop for Area {
  fn drop(&mut self) {
    let _ = self.remove();
  }
}

pub(super) struct View {
  root: File,
  rights: Rights,
  parents: Vec<Parent>,
  service: Service,
  public: Option<Area>,
  stage: Option<Area>,
}

impl View {
  pub fn open(
    session: &Session,
    service: Service,
  ) -> Result<Self> {
    let root = File::from(
      session
        .permit
        .directory()
        .ok_or(Code::AuditLookupDenied)?,
    );
    // Keep the shared parent tree stable while the two role publishers start.
    let lock = root.try_clone().map_err(|_| Code::LogIo)?;
    for attempt in 0..=10 {
      session.check()?;
      match lock.try_lock() {
        Ok(()) => break,
        Err(std::fs::TryLockError::WouldBlock)
          if attempt < 10 =>
        {
          std::thread::sleep(std::time::Duration::from_millis(
            10,
          ));
        }
        Err(_) => return Err(Code::LogIo),
      }
    }
    let rights = Rights::new(&root)?;
    let mut view = Self {
      root,
      rights,
      parents: Vec::new(),
      service,
      public: None,
      stage: None,
    };
    for name in ["var", "log", "sousarc"] {
      session.check()?;
      let parent = view.parent();
      let created = match mkdirat(
        parent,
        name,
        Mode::from_bits_truncate(0o700),
      ) {
        Ok(()) => true,
        Err(Errno::EEXIST) => false,
        Err(_) => return Err(Code::LogIo),
      };
      let dir = directory(parent, name)?;
      view.parents.push(Parent { name, dir, created });
      if created {
        view.rights.set(view.parent(), view.rights.dir)?;
      } else {
        view.rights.check(
          &fstat(view.parent()).map_err(|_| Code::LogIo)?,
          view.rights.dir,
        )?;
      }
    }
    if entry(view.parent(), service.as_str())?.is_some() {
      return Err(Code::LogIo);
    }
    let stage = match service {
      Service::Authority => ".authority",
      Service::Content => ".content",
    };
    let private = Area::create(view.parent(), stage)?;
    view.rights.set(&private.dir, 0o700)?;
    view.stage = Some(private);
    lock.unlock().map_err(|_| Code::LogIo)?;
    Ok(view)
  }

  fn parent(&self) -> &File {
    self.parents.last().map_or(&self.root, |p| &p.dir)
  }

  pub fn check(&self) -> Result<()> {
    self.rights.check_root(&self.root)?;
    let mut parent = &self.root;
    for item in &self.parents {
      let stat =
        entry(parent, item.name)?.ok_or(Code::LogIo)?;
      if id(&stat)
        != id(&fstat(&item.dir).map_err(|_| Code::LogIo)?)
      {
        return Err(Code::LogIo);
      }
      self.rights.check(&stat, self.rights.dir)?;
      parent = &item.dir;
    }
    let stage = self.stage.as_ref().ok_or(Code::LogIo)?;
    let stat = entry(parent, stage.name)?.ok_or(Code::LogIo)?;
    if id(&stat)
      != id(&fstat(&stage.dir).map_err(|_| Code::LogIo)?)
    {
      return Err(Code::LogIo);
    }
    self.rights.check(&stat, 0o700)?;
    if let Some(area) = &self.public {
      area.check(&self.rights)?;
    }
    Ok(())
  }

  pub fn publish(
    &mut self,
    session: &Session,
    export: Export,
    until: crate::Timestamp,
    verify: impl FnOnce() -> Result<()>,
  ) -> Result<()> {
    let name = self.service.as_str();
    let stage = self.stage.as_ref().ok_or(Code::LogIo)?;
    let mut next = Area::create(&stage.dir, "next")?;
    next.stage_rows(
      session,
      &self.rights,
      self.service,
      export,
      until,
      self
        .public
        .as_ref()
        .and_then(|area| area.manifest.as_ref()),
    )?;
    self.check()?;
    verify()?;
    session.check()?;
    self.rights.set(&next.dir, self.rights.dir)?;
    session.check()?;
    let flags = if self.public.is_some() {
      RenameFlags::RENAME_EXCHANGE
    } else {
      RenameFlags::RENAME_NOREPLACE
    };
    let parent =
      self.parent().try_clone().map_err(|_| Code::LogIo)?;
    let stage_parent =
      stage.dir.try_clone().map_err(|_| Code::LogIo)?;
    renameat2(&stage.dir, "next", &parent, name, flags)
      .map_err(|_| Code::LogIo)?;
    next.name = name;
    next.parent = parent;
    if let Some(mut previous) = self.public.replace(next) {
      previous.name = "next";
      previous.parent = stage_parent;
      previous.remove()?;
    }
    session.check()?;
    self.check()
  }

  pub fn withdraw(&mut self) -> Result<()> {
    if let Some(mut area) = self.public.take() {
      area.remove()?;
    }
    Ok(())
  }

  pub fn close(&mut self) -> Result<()> {
    let result = self.withdraw();
    if let Some(mut stage) = self.stage.take() {
      stage.remove()?;
    }
    if self.parents.is_empty() {
      return result;
    }
    // Withdrawal is already complete. Another publisher may be using
    // the common parents, which can safely remain as empty directories.
    match self.root.try_lock() {
      Ok(()) => (),
      Err(std::fs::TryLockError::WouldBlock) => return result,
      Err(_) => return Err(Code::LogIo),
    }
    while let Some(item) = self.parents.pop() {
      if !item.created {
        continue;
      }
      let stat = fstat(&item.dir).map_err(|_| Code::LogIo)?;
      if !entry(self.parent(), item.name)?
        .is_some_and(|s| id(&s) == id(&stat))
      {
        return Err(Code::LogIo);
      }
      match unlinkat(
        self.parent(),
        item.name,
        UnlinkatFlags::RemoveDir,
      ) {
        Ok(()) => (),
        Err(Errno::ENOTEMPTY) => break,
        Err(_) => return Err(Code::LogIo),
      }
    }
    self.root.unlock().map_err(|_| Code::LogIo)?;
    result
  }
}

impl Drop for View {
  fn drop(&mut self) {
    let _ = self.close();
  }
}
