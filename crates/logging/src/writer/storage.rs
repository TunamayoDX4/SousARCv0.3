use super::{
  Destination, Failure, Result, SegmentReader, Snapshot,
  fs::{Directory, Identity},
  health::Health,
  maintenance::{self, Spool},
  queue::{Queue, Work},
};
use crate::{
  Code, EmitFailure, Event, Level, Logger, LoggingSettings,
  MAX_LINE, Outcome, Prepared, Record, RollingPolicy, Service,
  Timestamp, record::LogLine,
};
use std::{
  collections::BTreeMap,
  fs::File,
  io::{BufRead, BufReader, Read, Write},
  path::Path,
  sync::{Arc, Weak},
  time::{Duration, Instant},
};
#[cfg(not(target_os = "linux"))]
use time::{Date, macros::format_description};

pub(super) mod catalog;
use catalog::{State, day, days, window};

const MIB: u64 = 1024 * 1024;
const TICK: Duration = Duration::from_secs(1);

trait Output: Write {
  fn sync(&self) -> std::io::Result<()>;
}

impl Output for File {
  fn sync(&self) -> std::io::Result<()> {
    self.sync_all()
  }
}

fn write_line(
  file: &mut impl Output,
  segment: &mut catalog::Segment,
  line: LogLine<'_>,
  durable: bool,
) -> Result<()> {
  if line.destination() != segment.dest {
    return Err(Failure::Invalid);
  }
  if file.write_all(line.bytes()).is_err() {
    // A prefix may already be on disk. Only a new
    // segment can receive a retry of this event.
    segment.damaged = true;
    return Err(Failure::Fragment);
  }
  segment.length += line.bytes().len() as u64;
  if durable {
    file
      .flush()
      .and_then(|_| file.sync())
      .map_err(|_| Failure::Sync)?;
  }
  Ok(())
}

fn destinations(
  service: Service,
) -> impl Iterator<Item = Destination> {
  service
    .categories()
    .into_iter()
    .map(Destination::Full)
    .chain([Destination::Error])
}

pub(super) fn recognize(
  service: Service,
  name: &str,
) -> Option<Destination> {
  destinations(service).find(|dest| {
    let fixed = dest.file_name();
    name == fixed || archive(fixed, name)
  })
}

#[cfg(target_os = "linux")]
fn archive(fixed: &str, name: &str) -> bool {
  sousarc_log_access::archive(fixed, name).is_some()
}

#[cfg(not(target_os = "linux"))]
fn archive(fixed: &str, name: &str) -> bool {
  let Some(stem) = name
    .strip_prefix(fixed.trim_end_matches(".log"))
    .and_then(|s| s.strip_prefix('.'))
    .and_then(|s| s.strip_suffix(".log"))
  else {
    return false;
  };
  let Some((date, serial)) = stem.split_once('.') else {
    return false;
  };
  date.len() == 8
    && date.bytes().all(|b| b.is_ascii_digit())
    && Date::parse(
      date,
      format_description!("[year][month][day]"),
    )
    .is_ok()
    && serial.len() == 6
    && serial.bytes().all(|b| b.is_ascii_digit())
    && serial != "000000"
}

fn now() -> Result<Timestamp> {
  Timestamp::now().map_err(|_| Failure::Invalid)
}

// Bound the read even if a damaged file contains no LF.
// A broken suffix must never be joined to the next row.
fn inspect(
  log: &Directory,
  service: Service,
  dest: Destination,
  name: &str,
) -> Result<(bool, Option<Timestamp>)> {
  let mut file = BufReader::new(log.read(name)?);
  let mut line = Vec::new();
  let mut latest = None;
  loop {
    line.clear();
    if file
      .by_ref()
      .take(MAX_LINE as u64 + 1)
      .read_until(b'\n', &mut line)?
      == 0
    {
      return Ok((false, latest));
    }
    let Ok(row) = Record::from_line(&line) else {
      return Ok((true, latest));
    };
    row
      .check_source(service, dest.file_name())
      .map_err(|_| Failure::Invalid)?;
    latest = latest.max(Some(row.timestamp));
  }
}

pub(super) struct Backend {
  health: Health,
  disk: Option<Disk>,
  spool: Option<Spool>,
  failed: bool,
}

impl Backend {
  pub fn open(
    service: Service,
    settings: LoggingSettings,
    log: &Path,
    data: &Path,
    maintenance: bool,
    mut health: Health,
  ) -> Result<Self> {
    #[cfg(target_os = "linux")]
    let mut log = Directory::open_log(log, service)?;
    #[cfg(not(target_os = "linux"))]
    let mut log = Directory::open(log)?;
    let data = Directory::open(data)?;
    if log.id()? == data.id()? {
      return Err(Failure::Invalid);
    }
    let exclusive = log.try_lock()?;
    if !exclusive && !maintenance {
      return Err(Failure::Io);
    }
    let mut state_dir = data.child("log-state")?;
    let spool_dir = state_dir.child("maintenance")?;
    let at = now()?;
    if !exclusive {
      let state =
        State::load(&state_dir, log.id()?, service, at)?;
      if state.entries.is_empty() {
        return Err(Failure::Io);
      }
      let spool = Spool {
        log,
        dir: spool_dir,
        capacity: u64::from(
          settings
            .operational_cap_mib
            .min(state.operational_cap_mib),
        ) * MIB,
      };
      return Ok(Self {
        health,
        disk: None,
        spool: Some(spool),
        failed: false,
      });
    }
    if !state_dir.try_lock()? {
      return Err(Failure::Io);
    }
    let mut state =
      State::load(&state_dir, log.id()?, service, at)?;
    state.operational_cap_mib = settings.operational_cap_mib;
    let mut disk = Disk {
      service,
      settings,
      log,
      state_dir,
      spool_dir,
      state,
      files: BTreeMap::new(),
      leases: Vec::new(),
      untracked: [0; 2],
      spool_bytes: 0,
      dirty: false,
      prune_due: false,
    };
    disk.recover(at, &mut health)?;
    if let Err(e) = disk.collect(&mut health) {
      health.notice(None, e.code(), 1);
    }
    Ok(Self {
      health,
      disk: Some(disk),
      spool: None,
      failed: false,
    })
  }

  fn tick(&mut self, stopping: bool, logger: &Logger) {
    if let Some(disk) = &mut self.disk {
      let result = disk.maintain(stopping, &mut self.health);
      if let Err(e) = result {
        self.failed = true;
        self.health.notice(None, e.code(), 1);
      }
      // stderr has already been notified. Never feed the writer's
      // own notices back into its queue, retries or eviction policy.
      let notices = self.health.take_notices();
      if notices.is_empty() {
        return;
      }
      for ((level, code), count) in notices {
        let outcome = match level {
          Level::Error => Outcome::Failure,
          Level::Info => Outcome::Success,
          _ => Outcome::Unknown,
        };
        let report = logger
          .root()
          .and_then(|ctx| {
            ctx
              .event(Event::LogHealth, level)
              .code(code)
              .count(count)
              .outcome(outcome)
              .build()
          })
          .and_then(Prepared::from_record);
        match report {
          Ok(item) if disk.write_health(&item).is_ok() => {}
          Err(EmitFailure::Disabled) => {}
          _ => self.health.notice_failed(),
        }
      }
      // A final diagnostic can itself finish a segment after the
      // last maintenance pass. Apply retention without evicting
      // records to make room for a diagnostic.
      if stopping
        && disk.prune_due
        && disk.settings.rolling.max_files != 0
        && disk.can_prune()
        && let Err(e) = disk.trim_archives(disk.state.high)
      {
        self.failed = true;
        self.health.notice(None, e.code(), 1);
      }
      disk.update_status(&self.health);
    }
  }

  pub fn run(
    mut self,
    queue: &Queue,
    logger: &Logger,
  ) -> Result<(), EmitFailure> {
    let mut deadline = Instant::now() + TICK;
    let mut rejected = Default::default();
    loop {
      match queue.next(deadline) {
        Work::Stop => {
          queue
            .notify_rejections(&mut self.health, &mut rejected);
          self.tick(true, logger);
          return if self.failed {
            Err(EmitFailure::Io)
          } else {
            Ok(())
          };
        }
        Work::Tick => {
          queue
            .notify_rejections(&mut self.health, &mut rejected);
          self.tick(false, logger);
          deadline = Instant::now() + TICK;
        }
        Work::Snapshot(request) => {
          if !request.reply.is_closed() {
            let result = self
              .disk
              .as_mut()
              .ok_or(Failure::Io)
              .and_then(|disk| disk.snapshot(request.audit))
              .map_err(EmitFailure::from);
            let _ = request.reply.send(result);
          }
        }
        Work::Item(item) => {
          let reserved = item.receipt.is_some();
          let result = if let Some(disk) = &mut self.disk {
            disk.write(&item.data, reserved, &mut self.health)
          } else if let Some(spool) = &self.spool {
            let result = spool.stage(&item.data);
            if let Err(e) = result {
              self.health.failed(
                Destination::Full(item.data.record().category),
                e,
                true,
              );
            }
            result
          } else {
            Err(Failure::Io)
          };
          if let Some(tx) = item.receipt {
            let _ = tx.send(result.map_err(EmitFailure::from));
          } else if result.is_err() {
            self.failed = true;
          }
        }
      }
    }
  }
}

struct Disk {
  service: Service,
  settings: LoggingSettings,
  log: Directory,
  state_dir: Directory,
  spool_dir: Directory,
  state: State,
  files: BTreeMap<Destination, File>,
  leases: Vec<Weak<Instant>>,
  untracked: [u64; 2],
  spool_bytes: u64,
  dirty: bool,
  prune_due: bool,
}

impl Disk {
  fn save(&mut self) -> Result<()> {
    self.dirty = true;
    self.state.save(&self.state_dir)?;
    self.dirty = false;
    Ok(())
  }

  fn clock(&mut self, at: Timestamp, health: &mut Health) {
    if at < self.state.high {
      self.dirty |= !self.state.incomplete;
      self.state.incomplete = true;
      health.notice(None, Code::LogRotation, 1);
    }
    self.prune_due |= day(self.state.high) != day(at);
    self.state.high = self.state.high.max(at);
  }

  fn recover(
    &mut self,
    at: Timestamp,
    health: &mut Health,
  ) -> Result<()> {
    let mut existing = BTreeMap::new();
    for name in self.log.names()? {
      if recognize(self.service, &name).is_some() {
        existing.insert(
          name.clone(),
          self.log.entry(&name)?.ok_or(Failure::Io)?,
        );
      }
    }
    self.clock(at, health);
    // Reconcile missing members of an interrupted removal batch
    // in one pass. Any other missing generation blocks pruning.
    self.state.entries.retain(|s| {
      !s.removing || existing.contains_key(&s.name())
    });
    let mut index = 0;
    while index < self.state.entries.len() {
      let s = &self.state.entries[index];
      let name = s.name();
      let mut entry = existing.remove(&name);
      if entry.is_none() && s.closed.is_some() {
        let fixed = s.dest.file_name();
        if existing
          .get(fixed)
          .is_some_and(|e| e.id == s.id && e.len == s.length)
        {
          #[cfg(target_os = "linux")]
          self.log.verify(fixed, s.id, s.length)?;
          self.log.rename(fixed, &name)?;
          entry = existing.remove(fixed);
        }
      }
      let Some(entry) = entry else {
        self.state.incomplete = true;
        self.state.entries.remove(index);
        continue;
      };
      if entry.id != s.id
        || entry.len < s.length
        || (s.closed.is_some() && entry.len != s.length)
      {
        return Err(Failure::Io);
      }
      let dest = s.dest;
      let (damaged, latest) =
        inspect(&self.log, self.service, dest, &name)?;
      let s = &mut self.state.entries[index];
      s.length = entry.len;
      s.removing = false;
      s.damaged |= damaged;
      s.retain(
        s.closed
          .unwrap_or(s.opened)
          .max(latest.unwrap_or(s.opened)),
        days(self.settings, dest),
      )?;
      if damaged {
        health.notice(Some(dest), Code::LogInvalid, 1);
      }
      if s.closed.is_none() {
        self.files.insert(dest, self.log.append(&name)?);
      }
      index += 1;
    }
    for name in existing.keys() {
      let dest = recognize(self.service, name)
        .ok_or(Failure::Invalid)?;
      if name != dest.file_name() {
        self.state.observe_archive(dest, name)?;
      }
    }
    for (name, entry) in existing {
      let dest = recognize(self.service, &name)
        .ok_or(Failure::Invalid)?;
      let (damaged, latest) =
        inspect(&self.log, self.service, dest, &name)?;
      if name == dest.file_name() {
        if entry.len > 0 {
          self.state.incomplete = true;
        }
        let index = self.state.add(
          dest,
          entry.id,
          at,
          days(self.settings, dest),
          entry.len,
        )?;
        let s = &mut self.state.entries[index];
        s.damaged = damaged;
        s.retain(
          latest.unwrap_or(at),
          days(self.settings, dest),
        )?;
        self.files.insert(dest, self.log.append(&name)?);
      } else {
        self.state.incomplete = true;
        self.untracked[dest.audit() as usize] = self.untracked
          [dest.audit() as usize]
          .checked_add(entry.len)
          .ok_or(Failure::Capacity)?;
      }
      if damaged {
        health.notice(Some(dest), Code::LogInvalid, 1);
      }
    }
    self.save()?;
    for dest in destinations(self.service) {
      self.prepare(dest, at, 0)?;
    }
    self.log.sync()?;
    self.save()?;
    self.spool_bytes =
      maintenance::usage(&self.spool_dir.locked()?, false)?
        .bytes;
    self.prune_due = false;
    if let Err(e) = self.prune(at, health) {
      self.prune_due = true;
      health.notice(None, e.code(), 1);
    }
    self.publish(health);
    Ok(())
  }

  fn open_new(
    &mut self,
    dest: Destination,
    at: Timestamp,
  ) -> Result<usize> {
    let name = dest.file_name();
    self.log.check_space()?;
    let file = self.log.create(name)?;
    file.sync_all()?;
    self.log.sync()?;
    let id = self.log.entry(name)?.ok_or(Failure::Io)?.id;
    let index = self.state.add(
      dest,
      id,
      at,
      days(self.settings, dest),
      0,
    )?;
    self.files.insert(dest, file);
    self.save()?;
    Ok(index)
  }

  fn verify_active(&self, index: usize) -> Result<()> {
    let s = &self.state.entries[index];
    let name = s.dest.file_name();
    #[cfg(target_os = "linux")]
    {
      let file = self.files.get(&s.dest).ok_or(Failure::Io)?;
      self.log.verify_open(name, file, s.id, s.length)
    }
    #[cfg(not(target_os = "linux"))]
    self.log.verify(name, s.id, s.length)
  }

  fn sync(&mut self, dest: Destination) -> Result<()> {
    let index = self.state.active(dest).ok_or(Failure::Io)?;
    self.verify_active(index)?;
    let file = self.files.get_mut(&dest).ok_or(Failure::Io)?;
    file
      .flush()
      .and_then(|_| file.sync_all())
      .map_err(|_| Failure::Sync)?;
    self.verify_active(index)
  }

  fn finish_rotation(
    &mut self,
    dest: Destination,
  ) -> Result<()> {
    if let Some(s) = self
      .state
      .entries
      .iter()
      .rev()
      .find(|s| s.dest == dest && s.closed.is_some())
    {
      let name = s.name();
      let fixed = dest.file_name();
      if self.log.entry(&name)?.is_none() {
        self.log.verify(fixed, s.id, s.length)?;
        self.log.rename(fixed, &name)?;
      }
      self.log.verify(&name, s.id, s.length)?;
    }
    Ok(())
  }

  fn prepare(
    &mut self,
    dest: Destination,
    at: Timestamp,
    bytes: u64,
  ) -> Result<usize> {
    let rolling = self.settings.rolling;
    let interval = rolling.interval_seconds;
    if at < self.state.high
      && (day(at) < day(self.state.high)
        || window(at, interval)
          < window(self.state.high, interval))
    {
      return Err(Failure::Rotation);
    }
    if self.dirty {
      self.save()?;
    }
    if let Some(index) = self.state.active(dest) {
      let s = &self.state.entries[index];
      if !s.damaged
        && s.length.saturating_add(bytes)
          <= u64::from(self.settings.segment_mib) * MIB
      {
        if s.in_window(at, interval) {
          return Ok(index);
        }
        // Keep the historical daily behaviour with default settings.
        // Short intervals must not fill the catalog with empty files
        // or evict a real record merely because a service was idle.
        if s.length == 0 && rolling != RollingPolicy::default()
        {
          if bytes != 0 {
            self.verify_active(index)?;
            self.state.start_empty(index, at)?;
            self.save()?;
          }
          return Ok(index);
        }
      }
      self.sync(dest)?;
      let s = &mut self.state.entries[index];
      let end = at.max(s.opened);
      s.retain(end, days(self.settings, dest))?;
      s.closed = Some(end);
      self.files.remove(&dest);
      self.save()?;
    }
    self
      .finish_rotation(dest)
      .map_err(|_| Failure::Rotation)?;
    // A failed rename can be retried on a later tick. Count the
    // archive once its replacement can actually be opened.
    self.prune_due = true;
    self.open_new(dest, at).map_err(|_| Failure::Rotation)
  }

  fn used(&self, audit: bool) -> u64 {
    let base = self.untracked[audit as usize]
      .saturating_add(if audit { 0 } else { self.spool_bytes });
    self
      .state
      .entries
      .iter()
      .filter(|s| s.dest.audit() == audit)
      .fold(base, |bytes, s| bytes.saturating_add(s.length))
  }

  fn cap(&self, audit: bool) -> u64 {
    u64::from(if audit {
      self.settings.audit_cap_mib
    } else {
      self.settings.operational_cap_mib
    }) * MIB
  }

  fn update_status(&self, health: &Health) -> bool {
    let audit = self.used(true);
    let warning = audit >= self.cap(true) * 4 / 5;
    let mut status =
      health.status.lock().unwrap_or_else(|e| e.into_inner());
    status.operational_bytes = self.used(false);
    status.audit_bytes = audit;
    status.maintenance_bytes = self.spool_bytes;
    status.audit_warning = warning;
    status.retention_blocked = self.state.incomplete;
    warning
  }

  fn publish(&self, health: &mut Health) {
    if self.update_status(health) {
      health.notice(None, Code::LogCapacity, 1);
    } else {
      health.recovered(None, Code::LogCapacity);
    }
    if self.state.incomplete {
      health.notice(None, Code::AuditIntegrity, 1);
    }
  }

  fn can_prune(&mut self) -> bool {
    self.leases.retain(|lease| {
      lease
        .upgrade()
        .is_some_and(|until| Instant::now() < *until)
    });
    !self.state.incomplete
      && !self.dirty
      && self.leases.is_empty()
  }

  // Checkpoint a whole batch before unlinking anything. On restart,
  // recover() reconciles each intent with its original file identity.
  fn remove(&mut self, indices: &[usize]) -> Result<()> {
    if indices.is_empty() {
      return Ok(());
    }
    for &index in indices {
      let s = &self.state.entries[index];
      if s.closed.is_none() {
        return Err(Failure::Invalid);
      }
      self.log.verify(&s.name(), s.id, s.length)?;
    }
    for &index in indices {
      self.state.entries[index].removing = true;
    }
    self.save()?;
    let mut removed = Vec::with_capacity(indices.len());
    let result = indices.iter().try_for_each(|&index| {
      self.state.check_checkpoint(&self.state_dir)?;
      let s = &self.state.entries[index];
      let name = s.name();
      self.log.verify(&name, s.id, s.length)?;
      self.log.remove(&name)?;
      removed.push(s.generation);
      Ok(())
    });
    // Both sequences are oldest first. On partial failure only
    // forget files whose removal was confirmed.
    let mut removed = removed.into_iter().peekable();
    self
      .state
      .entries
      .retain(|s| removed.next_if_eq(&s.generation).is_none());
    self.save()?;
    result
  }

  fn prune(
    &mut self,
    at: Timestamp,
    health: &mut Health,
  ) -> Result<()> {
    if !self.can_prune() {
      return Ok(());
    }
    self.trim_archives(at)?;
    while self.used(false) > self.cap(false) {
      self.evict(health)?;
    }
    Ok(())
  }

  fn trim_archives(&mut self, at: Timestamp) -> Result<()> {
    let limit = self.settings.rolling.max_files;
    let mut kept = BTreeMap::new();
    let mut remove = Vec::new();
    // Generation order also distinguishes simultaneous size rolls.
    for (index, s) in
      self.state.entries.iter().enumerate().rev()
    {
      if s.closed.is_none() {
        continue;
      }
      if at < s.expires {
        // Don't shorten audit retention or count a closure whose
        // replacement file has not yet been opened successfully.
        if limit == 0
          || s.dest.audit()
          || !self.files.contains_key(&s.dest)
        {
          continue;
        }
        let count = kept.entry(s.dest).or_insert(0);
        if *count < limit {
          *count += 1;
          continue;
        }
      }
      remove.push(index);
    }
    remove.reverse();
    self.remove(&remove)
  }

  fn evict(&mut self, health: &mut Health) -> Result<()> {
    if !self.can_prune() {
      return Err(Failure::Capacity);
    }
    let index = self
      .state
      .entries
      .iter()
      .enumerate()
      .filter(|(_, s)| !s.dest.audit() && s.closed.is_some())
      .min_by_key(|(_, s)| (s.closed, s.generation))
      .map(|(i, _)| i)
      .ok_or(Failure::Capacity)?;
    let dest = self.state.entries[index].dest;
    self.remove(&[index])?;
    let mut status =
      health.status.lock().unwrap_or_else(|e| e.into_inner());
    status.early_removals =
      status.early_removals.saturating_add(1);
    drop(status);
    health.notice(Some(dest), Code::LogDropped, 1);
    Ok(())
  }

  fn append(
    &mut self,
    line: LogLine<'_>,
    at: Timestamp,
    durable: bool,
    health: &mut Health,
  ) -> Result<()> {
    let dest = line.destination();
    let size = line.bytes().len() as u64;
    let before = self.state.next;
    self.prepare(dest, at, size)?;
    let audit = dest.audit();
    let rolled = self.state.next != before
      && !audit
      && self.settings.rolling.max_files != 0;
    if self.prune_due
      && (rolled
        || self.used(audit).saturating_add(size)
          > self.cap(audit))
    {
      // Expire eligible generations before considering early
      // operational eviction. A different lane's failure must
      // not veto an otherwise healthy destination.
      if let Err(e) = self.prune(at, health) {
        health.notice(None, e.code(), 1);
      }
    }
    while self.used(audit).saturating_add(size)
      > self.cap(audit)
    {
      if audit {
        return Err(Failure::Capacity);
      }
      self.evict(health)?;
    }
    let index = self.state.active(dest).ok_or(Failure::Io)?;
    self.write_ready(index, line, durable)
  }

  fn write_ready(
    &mut self,
    index: usize,
    line: LogLine<'_>,
    durable: bool,
  ) -> Result<()> {
    let dest = line.destination();
    self.verify_active(index)?;
    let s = &mut self.state.entries[index];
    let name = dest.file_name();
    let file = self.files.get_mut(&dest).ok_or(Failure::Io)?;
    let result = write_line(file, s, line, durable);
    if result == Err(Failure::Fragment)
      && let Some(entry) = self.log.entry(name)?
      && entry.id == s.id
    {
      s.length = entry.len;
    }
    result?;
    if durable {
      self.verify_active(index)?;
    }
    Ok(())
  }

  // Only called after the regular flush, outside the originating
  // operation. Never remove another record to store a diagnostic.
  fn write_health(&mut self, item: &Prepared) -> Result<()> {
    let row = item.record();
    if row.event != Event::LogHealth
      || row.service != self.service
    {
      return Err(Failure::Invalid);
    }
    let dir = self.spool_dir.locked()?;
    self.spool_bytes = maintenance::usage(&dir, false)?.bytes;
    if self
      .used(false)
      .saturating_add(item.encoded_len() as u64)
      > self.cap(false)
    {
      return Err(Failure::Capacity);
    }
    self.prune_due |=
      day(self.state.high) != day(row.timestamp);
    self.state.high = self.state.high.max(row.timestamp);
    for line in item.lines() {
      let dest = line.destination();
      let index = self.prepare(
        dest,
        row.timestamp,
        line.bytes().len() as u64,
      )?;
      self.write_ready(index, line, true)?;
      self.state.entries[index]
        .retain(row.timestamp, days(self.settings, dest))?;
    }
    self.save()
  }

  fn write(
    &mut self,
    item: &Prepared,
    reserved: bool,
    health: &mut Health,
  ) -> Result<()> {
    let row = item.record();
    let at = now()?;
    self.clock(at, health);
    // A reserved audit or a staged maintenance item is
    // acknowledged only after every destination is durable.
    let durable = reserved
      || row.category.is_audit()
      || row.level == Level::Error;
    let mut result = Ok(());
    for line in item.lines() {
      let dest = line.destination();
      let written = if dest.audit() {
        self.append(line, at, durable, health)
      } else {
        self.spool_dir.locked().and_then(|dir| {
          self.spool_bytes =
            maintenance::usage(&dir, false)?.bytes;
          self.append(line, at, durable, health)
        })
      };
      let written = written.and_then(|_| {
        let i = self.state.active(dest).ok_or(Failure::Io)?;
        let segment = &mut self.state.entries[i];
        segment
          .retain(row.timestamp, days(self.settings, dest))?;
        if dest.audit()
          && let Some(deadline) = item.audit_deadline()
          && (segment.expires < deadline || self.dirty)
        {
          segment.expires = segment.expires.max(deadline);
          // A receipt permits the DB to forget the reservation.
          self.save()?;
        }
        Ok(())
      });
      if let Err(e) = written {
        health.failed(dest, e, !reserved);
        result = Err(e);
      } else {
        health.success(dest);
      }
    }
    self.publish(health);
    result
  }

  fn collect(&mut self, health: &mut Health) -> Result<()> {
    let dir = self.spool_dir.locked()?;
    let pending = maintenance::usage(&dir, true)?;
    self.spool_bytes = pending.bytes;
    if pending.damaged > 0 {
      health.notice(None, Code::LogInvalid, pending.damaged);
    }
    drop(dir);
    let mut failed = false;
    for file in pending.ready {
      let item = match file.read(&self.spool_dir) {
        Ok(item) => item,
        Err(Failure::Invalid) => {
          file.finish(&self.spool_dir.locked()?, false)?;
          health.notice(None, Code::LogInvalid, 1);
          continue;
        }
        Err(_) => {
          failed = true;
          continue;
        }
      };
      if self.write(&item, true, health).is_ok() {
        file.finish(&self.spool_dir.locked()?, true)?;
        self.spool_bytes =
          self.spool_bytes.saturating_sub(file.len);
      } else {
        failed = true;
      }
    }
    self.publish(health);
    if failed {
      return Err(Failure::Io);
    }
    Ok(())
  }

  fn maintain(
    &mut self,
    stopping: bool,
    health: &mut Health,
  ) -> Result<()> {
    let mut result = self.collect(health);
    // A staged write may already have entered the next interval.
    let at = now()?;
    self.clock(at, health);
    for dest in destinations(self.service) {
      let check =
        self.prepare(dest, at, 0).and_then(|_index| {
          if stopping {
            self.sync(dest)
          } else {
            #[cfg(target_os = "linux")]
            self.verify_active(_index)?;
            self
              .files
              .get_mut(&dest)
              .ok_or(Failure::Io)?
              .flush()
              .map_err(|_| Failure::Sync)
          }
        });
      if let Err(e) = check {
        health.failed(dest, e, false);
        result = Err(e);
      }
    }
    if self.prune_due || stopping || self.dirty {
      if stopping || self.dirty || self.leases.is_empty() {
        self.save()?;
      }
      self.prune(at, health)?;
      // A snapshot postpones deletion, not the next attempt. Retry
      // after the lease ends even if no further records arrive.
      self.prune_due =
        !self.state.incomplete && !self.leases.is_empty();
    }
    self.publish(health);
    result
  }

  fn snapshot(&mut self, audit: bool) -> Result<Snapshot> {
    self.state.check_checkpoint(&self.state_dir)?;
    if self.state.incomplete || self.dirty {
      return Err(Failure::Invalid);
    }
    let limit =
      super::snapshot_limit(audit.then(|| self.used(true)));
    let lease = Arc::new(Instant::now() + limit);
    let mut segments = Vec::new();
    for s in &self.state.entries {
      if audit && !s.dest.audit() {
        continue;
      }
      if s.damaged || s.removing {
        return Err(Failure::Invalid);
      }
      let name = s.name();
      self.log.verify(&name, s.id, s.length)?;
      segments.push(SegmentReader {
        destination: s.dest,
        generation: s.generation,
        opened: s.opened,
        closed: s.closed,
        expires: s.expires,
        lease: lease.clone(),
        file: self.log.read(&name)?,
        end: s.length,
        position: 0,
      });
    }
    self.leases.push(Arc::downgrade(&lease));
    Ok(Snapshot { lease, segments })
  }
}

#[cfg(all(test, unix))]
mod tests;
