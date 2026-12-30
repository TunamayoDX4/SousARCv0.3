//! Read-only snapshots of the writer's catalog and its pinned files.
use super::Session;
use crate::{
  Code, LoggingSettings, Service, Timestamp,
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
use rows::{Block, Candidates, Index};

type Result<T> = std::result::Result<T, Code>;
// The writer's 64 MiB catalog cannot encode this many
// segments (each entry exceeds 128 bytes). Also bound a
// directory full of untracked names.
const MAX_SEGMENTS: usize = 1 << 19;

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
  index: Option<Index>,
  candidates: Option<Candidates>,
  now: Timestamp,
  refresh_at: Option<Timestamp>,
  expires: Timestamp,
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
    let now =
      Timestamp::now().map_err(|_| Code::LogRotation)?;
    Ok(Self {
      service,
      settings,
      log_path,
      state_path,
      log,
      state_dir,
      catalog: None,
      blocks: BTreeMap::new(),
      index: Some(Index::default()),
      candidates: Some(Candidates::default()),
      now,
      refresh_at: None,
      expires: now,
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
    // The writer replaces the catalog atomically. Obtain all three
    // fields from a single checked stat, never across two versions.
    let entry = self
      .state_dir
      .entry(catalog::STATE)
      .map_err(Failure::code)?
      .ok_or(Code::LogIo)?;
    Ok(Stamp {
      id: entry.id,
      len: entry.len,
      changed: entry.changed,
    })
  }

  // The writer records its intent before renaming or unlinking. A
  // reader may see the changed names before the next checkpoint.
  fn in_transition(&self, stamp: Stamp) -> bool {
    self.catalog.as_ref().is_some_and(|catalog| {
      let entries = &catalog.state.entries;
      catalog.stamp == stamp
        && (entries.iter().any(|s| s.removing)
          || entries
            .iter()
            .filter(|s| s.closed.is_none())
            .count()
            < self.service.categories().len() + 1)
    })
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
    for (i, item) in dir.iter().enumerate() {
      session.check()?;
      if i >= MAX_SEGMENTS {
        return Err(Code::LogCapacity);
      }
      let item = item.map_err(|_| Code::LogIo)?;
      if let Ok(name) = item.file_name().to_str()
        && recognize(self.service, name).is_some()
      {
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
    let limit = (u64::from(self.settings.operational_cap_mib)
      + u64::from(self.settings.audit_cap_mib))
      << 20;
    // The catalog lengths are lower bounds. Skip even the
    // temporary index when the history is already known to be large.
    if self.index.is_some() {
      let mut lower = 0_u64;
      for segment in &state.entries {
        if !segment.removing && self.now < segment.expires {
          lower = lower.saturating_add(segment.length);
        }
      }
      if lower > sousarc_log_reader::MAX_BYTES {
        self.index = None;
      }
    }
    let mut bytes = 0_u64;
    let mut changed = self.candidates.is_none();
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
      bytes = bytes
        .checked_add(stamp.len)
        .ok_or(Code::LogCapacity)?;
      if bytes > limit {
        return Err(Code::LogCapacity);
      }
      if bytes > sousarc_log_reader::MAX_BYTES {
        self.index = None;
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
      let retention_changed =
        block.update(session, input, |row, line| {
          if let Some(selected) = &mut self.candidates {
            changed |= selected
              .consider(session, self.now, target, &row)?;
          }
          Index::add(
            &mut self.index,
            segment.generation,
            row,
            line,
          );
          Ok(())
        })?;
      if retention_changed {
        // Cached per-row expiry and eligibility both depend on days.
        self.index = None;
        self.candidates = None;
        changed = true;
      }
    }
    if !names.is_empty() {
      return Err(Code::LogRotation);
    }
    self.blocks.retain(|generation, _| {
      if live.contains(generation) {
        return true;
      }
      if let Some(index) = &mut self.index {
        index.remove(*generation);
      }
      self.candidates = None;
      changed = true;
      false
    });
    Ok(changed)
  }

  #[cfg(test)]
  fn refresh(
    &mut self,
    session: &Session,
  ) -> Result<Option<Export>> {
    self.refresh_with(session, |_, export| Ok(export))
  }

  pub(super) fn refresh_with<T>(
    &mut self,
    session: &Session,
    mut publish: impl FnMut(&Self, Export) -> Result<T>,
  ) -> Result<Option<T>> {
    // A single roll writes several checkpoints. Give the writer
    // time to finish, sharing one retry budget through publication.
    for delay_ms in [0, 5, 25] {
      if delay_ms != 0 {
        session.check()?;
        self.candidates = None;
        std::thread::sleep(std::time::Duration::from_millis(
          delay_ms,
        ));
      }
      session.check()?;
      self.check_paths()?;
      let stamp = self.checkpoint()?;
      let now =
        Timestamp::now().map_err(|_| Code::LogRotation)?;
      if now < self.now {
        return Err(Code::LogRotation);
      }
      self.now = now;
      if self.refresh_at.is_some_and(|at| now >= at) {
        self.candidates = None;
      }
      let scanned =
        self.load(stamp).and_then(|_| self.scan(session));
      if scanned.is_err() {
        // A failed attempt may have indexed a partial suffix.
        self.index = None;
      }
      let result = scanned
        .and_then(|changed| self.prepare(session, changed));
      session.check()?;
      if self.checkpoint()? != stamp {
        continue;
      }
      let export = match result {
        Err(Code::LogIo | Code::LogRotation)
          if self.in_transition(stamp) =>
        {
          continue;
        }
        Ok(Some(export)) => export,
        Ok(None) => return Ok(None),
        Err(code) => return Err(code),
      };
      // The final verification runs before the directory exchange.
      // A rejected staging area is dropped without becoming visible.
      let published = publish(self, export);
      if matches!(published, Err(Code::LogRotation)) {
        session.check()?;
        if self.checkpoint()? != stamp
          || self.in_transition(stamp)
        {
          continue;
        }
      }
      return published.map(Some);
    }
    Err(Code::LogRotation)
  }

  fn prepare(
    &mut self,
    session: &Session,
    changed: bool,
  ) -> Result<Option<Export>> {
    if self.candidates.is_none() {
      self.candidates = Some(rows::candidates(
        session,
        &self.log,
        &self.blocks,
        self.index.as_ref(),
        self.now,
      )?);
    }
    let selected =
      self.candidates.as_ref().ok_or(Code::AuditIntegrity)?;
    if changed || self.refresh_at.is_none() {
      let (export, expires) = rows::export(
        session,
        &self.log,
        &self.blocks,
        self.index.as_ref(),
        self.now,
        selected,
      )?;
      let state = &self
        .catalog
        .as_ref()
        .ok_or(Code::AuditIntegrity)?
        .state;
      self.expires = state
        .entries
        .iter()
        .filter(|s| !s.removing && s.expires > self.now)
        .map(|s| s.expires)
        .fold(expires, Timestamp::min);
      self.refresh_at = Some(
        selected
          .future
          .unwrap_or(self.expires)
          .min(self.expires),
      );
      return Ok(Some(export));
    }
    // A newly appended future row can advance the next refresh
    // even if the current publication is unchanged.
    if let Some(at) = selected.future {
      self.refresh_at = self.refresh_at.map(|old| old.min(at));
    }
    Ok(None)
  }

  pub fn expires(&self) -> Timestamp {
    self.expires
  }

  fn check_snapshot(&self) -> Result<Stamp> {
    self.check_paths()?;
    let now =
      Timestamp::now().map_err(|_| Code::LogRotation)?;
    let stamp =
      self.catalog.as_ref().ok_or(Code::AuditIntegrity)?.stamp;
    // A row written after this scan started can become eligible
    // before publication. It belongs to the next refresh. Only
    // expiry of the current snapshot invalidates these rows.
    if now < self.now
      || now >= self.expires
      || stamp != self.checkpoint()?
    {
      return Err(Code::LogRotation);
    }
    Ok(stamp)
  }

  pub fn verify(&self, session: &Session) -> Result<()> {
    self.check_snapshot()?;
    let checked = self
      .blocks
      .values()
      .try_for_each(|block| block.verify(&self.log, session));
    // A growing file can require a full prefix check. Recheck
    // even if a file disappeared during that work.
    let stamp = self.check_snapshot()?;
    match checked {
      Err(Code::LogIo) if self.in_transition(stamp) => {
        Err(Code::LogRotation)
      }
      result => result,
    }
  }
}
