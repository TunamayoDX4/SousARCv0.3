//! Read-only snapshots of the writer's catalog and its pinned files.
use super::Session;
use crate::{
  Code, LogEventId, LoggingSettings, Service, Timestamp,
  writer::{
    Destination, Failure,
    fs::{Directory, Identity},
    storage::{
      catalog::{self, State},
      recognize,
    },
  },
};
use nix::{dir::Dir, fcntl::OFlag, sys::stat::Mode};
use sousarc_log_reader::{Export, LogFile, Target};
use std::{
  collections::{BTreeMap, BTreeSet},
  fs::File,
  os::unix::fs::MetadataExt,
  path::{Path, PathBuf},
};

mod rows;
#[cfg(test)]
mod tests;
use rows::{Block, Budget};

type Result<T> = std::result::Result<T, Code>;
const MAX_SEGMENTS: usize = 16_384;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
  id: Identity,
  len: u64,
  changed: (i64, i64),
}

impl Stamp {
  fn read(dir: &Directory, name: &str) -> Result<(File, Self)> {
    let before = dir
      .entry(name)
      .map_err(Failure::code)?
      .ok_or(Code::LogIo)?;
    let file = dir.read(name).map_err(Failure::code)?;
    let meta = file.metadata().map_err(|_| Code::LogIo)?;
    let entry = dir
      .entry(name)
      .map_err(Failure::code)?
      .ok_or(Code::LogIo)?;
    if entry.id != before.id || entry.len < meta.len() {
      return Err(Code::LogRotation);
    }
    Ok((
      file,
      Self {
        id: entry.id,
        len: meta.len(),
        changed: (meta.ctime(), meta.ctime_nsec()),
      },
    ))
  }
}

struct Catalog {
  stamp: Stamp,
  state: State,
}

struct Input {
  file: File,
  name: String,
  stamp: Stamp,
  target: Target,
  closed: bool,
  days: u32,
}

pub(super) struct Source {
  service: Service,
  settings: LoggingSettings,
  log_path: PathBuf,
  state_path: PathBuf,
  log: Directory,
  state_dir: Directory,
  catalog: Option<Catalog>,
  blocks: BTreeMap<u64, Block>,
  candidates: BTreeSet<LogEventId>,
  now: Timestamp,
  refresh_at: Option<Timestamp>,
}

impl Source {
  pub fn open(
    service: Service,
    settings: LoggingSettings,
    log: &Path,
    data: &Path,
    view: &Path,
  ) -> Result<Self> {
    let absolute = |path: &Path| {
      std::path::absolute(path).map_err(|_| Code::LogIo)
    };
    let log_path = absolute(log)?;
    let data = absolute(data)?;
    for path in [&log_path, &data] {
      if path.starts_with(view) || view.starts_with(path) {
        return Err(Code::AuditLookupDenied);
      }
    }
    let state_path = data.join("log-state");
    let log =
      Directory::open(&log_path).map_err(Failure::code)?;
    let state_dir =
      Directory::open(&state_path).map_err(Failure::code)?;
    let data = Directory::open(&data).map_err(Failure::code)?;
    let log_id = log.id().map_err(Failure::code)?;
    if log_id == data.id().map_err(Failure::code)?
      || log_id == state_dir.id().map_err(Failure::code)?
    {
      return Err(Code::LogInvalid);
    }
    Ok(Self {
      service,
      settings,
      log_path,
      state_path,
      log,
      state_dir,
      catalog: None,
      blocks: BTreeMap::new(),
      candidates: BTreeSet::new(),
      now: Timestamp::now().map_err(|_| Code::LogRotation)?,
      refresh_at: None,
    })
  }

  fn check_paths(&self) -> Result<()> {
    for (path, held) in [
      (&self.log_path, &self.log),
      (&self.state_path, &self.state_dir),
    ] {
      let dir = Directory::open(path).map_err(Failure::code)?;
      if dir.id().map_err(Failure::code)?
        != held.id().map_err(Failure::code)?
      {
        return Err(Code::LogRotation);
      }
    }
    Ok(())
  }

  fn checkpoint(&self) -> Result<Stamp> {
    Stamp::read(&self.state_dir, catalog::STATE)
      .map(|(_, stamp)| stamp)
  }

  fn load(&mut self, stamp: Stamp) -> Result<()> {
    if self.catalog.as_ref().is_some_and(|c| c.stamp == stamp) {
      return Ok(());
    }
    let state = State::load(
      &self.state_dir,
      self.log.id().map_err(Failure::code)?,
      self.service,
      self.now,
    )
    .map_err(|_| Code::AuditIntegrity)?;
    if state.incomplete
      || state.entries.is_empty()
      || state.high > self.now
    {
      return Err(Code::AuditIntegrity);
    }
    if state.entries.len() > MAX_SEGMENTS {
      return Err(Code::LogCapacity);
    }
    if let Some(old) = &self.catalog {
      // A generation created and lost between polls cannot be reconstructed.
      let added = state
        .entries
        .iter()
        .filter(|s| s.generation >= old.state.next)
        .count();
      if state.high < old.state.high
        || state.next.checked_sub(old.state.next)
          != Some(added as u64)
      {
        return Err(Code::LogRotation);
      }
    }
    self.catalog = Some(Catalog { stamp, state });
    Ok(())
  }

  fn names(
    &self,
    session: &Session,
  ) -> Result<BTreeSet<String>> {
    let mut dir = Dir::openat(
      &self.log.file,
      ".",
      OFlag::O_RDONLY
        | OFlag::O_DIRECTORY
        | OFlag::O_CLOEXEC
        | OFlag::O_NOFOLLOW,
      Mode::empty(),
    )
    .map_err(|_| Code::LogIo)?;
    let mut names = BTreeSet::new();
    for item in dir.iter() {
      session.check()?;
      let item = item.map_err(|_| Code::LogIo)?;
      if let Ok(name) = item.file_name().to_str()
        && recognize(self.service, name).is_some()
      {
        if names.len() >= MAX_SEGMENTS {
          return Err(Code::LogCapacity);
        }
        names.insert(name.to_owned());
      }
    }
    Ok(names)
  }

  fn scan(&mut self, session: &Session) -> Result<bool> {
    let state =
      &self.catalog.as_ref().ok_or(Code::AuditIntegrity)?.state;
    let mut names = self.names(session)?;
    let mut live = BTreeSet::new();
    let mut budget = Budget::default();
    let mut changed = false;
    for segment in &state.entries {
      session.check()?;
      let mut name = segment.name();
      if !names.remove(&name) {
        if segment.removing {
          continue;
        }
        // The close checkpoint precedes rename. Accept the old name
        // only for that same closed inode, before a new active exists.
        if segment.closed.is_none()
          || state.active(segment.dest).is_some()
        {
          return Err(Code::LogRotation);
        }
        name = segment.dest.file_name().to_owned();
        if !names.remove(&name) {
          return Err(Code::LogRotation);
        }
      }
      let (file, stamp) = Stamp::read(&self.log, &name)?;
      if stamp.id != segment.id
        || stamp.len < segment.length
        || (segment.closed.is_some()
          && stamp.len != segment.length)
        || segment.damaged
        || segment.opened > self.now
        || segment.closed.is_some_and(|end| {
          end < segment.opened || end > self.now
        })
      {
        return Err(Code::AuditIntegrity);
      }
      if segment.removing || self.now >= segment.expires {
        continue;
      }
      let target = Target {
        source: match self.service {
          Service::Authority => 1,
          Service::Content => 2,
        },
        service: self.service,
        file: match segment.dest {
          Destination::Full(category) => {
            LogFile::Category(category)
          }
          Destination::Error => LogFile::Error,
        },
      };
      let input = Input {
        file,
        name,
        stamp,
        target,
        days: catalog::days(self.settings, segment.dest)
          .max(segment.keep_days),
        closed: segment.closed.is_some(),
      };
      live.insert(segment.generation);
      let block = self
        .blocks
        .entry(segment.generation)
        .or_insert_with(|| Block::new(target));
      let previous =
        block.update(session, &mut budget, input)?;
      changed |=
        block.affects(previous, session, &self.candidates);
    }
    if !names.is_empty() {
      return Err(Code::LogRotation);
    }
    self.blocks.retain(|generation, block| {
      if live.contains(generation) {
        return true;
      }
      changed |= block.affects(0, session, &self.candidates);
      false
    });
    Ok(changed)
  }

  pub fn refresh(
    &mut self,
    session: &Session,
  ) -> Result<Option<Export>> {
    self.check_paths()?;
    let mut changed = false;
    // A writer may finish a rotation while we are opening the files.
    // Retry only for a changed checkpoint or a moving active end.
    for _ in 0..3 {
      session.check()?;
      let stamp = self.checkpoint()?;
      let now =
        Timestamp::now().map_err(|_| Code::LogRotation)?;
      if now < self.now {
        return Err(Code::LogRotation);
      }
      self.now = now;
      changed |= self.refresh_at.is_some_and(|at| now >= at);
      let result =
        self.load(stamp).and_then(|_| self.scan(session));
      if self.checkpoint()? != stamp {
        changed = true;
        continue;
      }
      changed |= result?;
      if !changed && self.refresh_at.is_some() {
        return Ok(None);
      }
      let (export, until) = rows::export(
        session,
        &self.log,
        &self.blocks,
        now,
        &mut self.candidates,
      )?;
      let state = &self
        .catalog
        .as_ref()
        .ok_or(Code::AuditIntegrity)?
        .state;
      self.refresh_at = Some(
        state
          .entries
          .iter()
          .filter(|s| !s.removing && s.expires > now)
          .map(|s| s.expires)
          .min()
          .unwrap_or(until)
          .min(until),
      );
      return Ok(Some(export));
    }
    Err(Code::LogRotation)
  }

  fn check_snapshot(&self) -> Result<()> {
    self.check_paths()?;
    let now =
      Timestamp::now().map_err(|_| Code::LogRotation)?;
    if now < self.now
      || self.refresh_at.is_some_and(|at| now >= at)
      || self
        .catalog
        .as_ref()
        .ok_or(Code::AuditIntegrity)?
        .stamp
        != self.checkpoint()?
    {
      return Err(Code::LogRotation);
    }
    Ok(())
  }

  pub fn verify(&self, session: &Session) -> Result<()> {
    self.check_snapshot()?;
    for block in self.blocks.values() {
      block.verify(&self.log, session)?;
    }
    // A growing file can require a full prefix check. Recheck
    // the catalog and retention deadline after that work.
    self.check_snapshot()
  }
}
