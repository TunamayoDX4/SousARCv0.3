//! Durable generation metadata. A closure is recorded
//! before renaming, so either name can be reconciled
//! against the same device and inode after interruption.
use super::{
  Destination, Directory, Failure, Identity, Result, Service,
  Timestamp,
};
use crate::LoggingSettings;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, io::Write};

pub(in crate::writer) const STATE: &str = "segments.json";
const TEMP: &str = "segments.tmp";
const LIMIT: u64 = 64 * 1024 * 1024;
const DAY_MS: i64 = 86_400_000;

pub(in crate::writer) fn days(
  settings: LoggingSettings,
  dest: Destination,
) -> u32 {
  use crate::Category::*;
  match dest {
    Destination::Error => settings.error_days,
    Destination::Full(Application) => settings.application_days,
    Destination::Full(Db) => settings.db_days,
    Destination::Full(ConnContent | ConnAuthority) => {
      settings.connection_days
    }
    Destination::Full(UserImportantOps | UserSecurityOps) => {
      settings.audit_days
    }
  }
}

pub(super) fn day(time: Timestamp) -> i32 {
  let d = time.datetime();
  d.year() * 10_000
    + d.month() as i32 * 100
    + i32::from(d.day())
}

// UTC windows do not shift on restart or on a size roll.
// In particular, 86400 preserves the midnight boundary.
pub(super) fn window(time: Timestamp, seconds: u32) -> i64 {
  time.millis().div_euclid(i64::from(seconds) * 1000)
}

pub(in crate::writer) fn deadline(
  time: Timestamp,
  days: u32,
) -> Result<Timestamp> {
  let ms = time
    .millis()
    .checked_add(i64::from(days) * DAY_MS)
    .ok_or(Failure::Invalid)?;
  Timestamp::from_millis(ms).map_err(|_| Failure::Invalid)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::writer) struct Segment {
  pub dest: Destination,
  pub id: Identity,
  pub generation: u64,
  pub opened: Timestamp,
  pub serial: u32,
  pub closed: Option<Timestamp>,
  pub expires: Timestamp,
  pub length: u64,
  pub damaged: bool,
  pub removing: bool,
  pub(in crate::writer) keep_days: u32,
}

impl Segment {
  pub(super) fn in_window(
    &self,
    at: Timestamp,
    seconds: u32,
  ) -> bool {
    // Even a long interval must let this destination age out.
    let age = at.millis() - self.opened.millis();
    age < i64::from(self.keep_days) * DAY_MS
      && window(self.opened, seconds) == window(at, seconds)
  }

  pub fn name(&self) -> String {
    let fixed = self.dest.file_name();
    if self.closed.is_none() {
      return fixed.to_owned();
    }
    let base = fixed.trim_end_matches(".log");
    format!(
      "{base}.{:08}.{:06}.log",
      day(self.opened),
      self.serial
    )
  }

  pub fn retain(
    &mut self,
    at: Timestamp,
    days: u32,
  ) -> Result<()> {
    self.keep_days = self.keep_days.max(days);
    self.expires =
      self.expires.max(deadline(at, self.keep_days)?);
    Ok(())
  }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::writer) struct State {
  version: u8,
  service: Service,
  log: Identity,
  pub high: Timestamp,
  pub incomplete: bool,
  pub operational_cap_mib: u32,
  pub(in crate::writer) next: u64,
  cursors: Vec<Cursor>,
  pub entries: Vec<Segment>,
  #[serde(skip)]
  checkpoint: Option<(Identity, u64)>,
}

// Keep the high-water mark even after physical removal.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Cursor {
  dest: Destination,
  day: i32,
  serial: u32,
}

impl State {
  pub fn load(
    dir: &Directory,
    log: Identity,
    service: Service,
    now: Timestamp,
  ) -> Result<Self> {
    let Some(entry) = dir.entry(STATE)? else {
      return Ok(Self {
        version: 1,
        service,
        log,
        high: now,
        incomplete: false,
        operational_cap_mib: 0,
        next: 1,
        entries: Vec::new(),
        cursors: Vec::new(),
        checkpoint: None,
      });
    };
    let bytes = dir.read_bytes(STATE, LIMIT)?;
    let mut state: Self = serde_json::from_slice(&bytes)
      .map_err(|_| Failure::Invalid)?;
    state.checkpoint = Some((entry.id, entry.len));
    if state.version != 1
      || state.service != service
      || state.log != log
      || state.next == 0
      || !(4..=1_048_576).contains(&state.operational_cap_mib)
    {
      return Err(Failure::Invalid);
    }
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    let mut previous = 0;
    let mut destinations = HashSet::new();
    if state.cursors.iter().any(|c| {
      !destinations.insert(c.dest)
        || c.serial > 999_999
        || c.day > day(state.high)
    }) {
      return Err(Failure::Invalid);
    }
    for segment in &state.entries {
      let time = segment.closed.unwrap_or(segment.opened);
      if segment.generation <= previous
        || segment.generation >= state.next
        || !ids.insert(segment.id)
        || !names.insert(segment.name())
        || !(1..=999_999).contains(&segment.serial)
        || !(1..=3650).contains(&segment.keep_days)
        || segment.expires < deadline(time, segment.keep_days)?
        || (segment.removing && segment.closed.is_none())
        || !state.cursors.iter().any(|c| {
          c.dest == segment.dest
            && (c.day > day(segment.opened)
              || (c.day == day(segment.opened)
                && c.serial >= segment.serial))
        })
        || super::recognize(service, &segment.name())
          != Some(segment.dest)
      {
        return Err(Failure::Invalid);
      }
      previous = segment.generation;
    }
    Ok(state)
  }

  pub fn check_checkpoint(
    &mut self,
    dir: &Directory,
  ) -> Result<()> {
    if let Some((id, len)) = self.checkpoint
      && dir.verify(STATE, id, len).is_err()
    {
      self.incomplete = true;
      return Err(Failure::Io);
    }
    Ok(())
  }

  pub fn save(&mut self, dir: &Directory) -> Result<()> {
    self.check_checkpoint(dir)?;
    let bytes =
      serde_json::to_vec(self).map_err(|_| Failure::Invalid)?;
    if bytes.len() as u64 > LIMIT {
      return Err(Failure::Capacity);
    }
    if dir.entry(TEMP)?.is_some() {
      dir.remove(TEMP)?;
    }
    let mut file = dir.create(TEMP)?;
    file.write_all(&bytes)?;
    file.flush()?;
    file.sync_all()?;
    drop(file);
    let new = dir.entry(TEMP)?.ok_or(Failure::Io)?;
    let result = dir.replace_state(TEMP, STATE);
    if dir.verify(STATE, new.id, new.len).is_ok() {
      self.checkpoint = Some((new.id, new.len));
    }
    result
  }

  pub fn active(&self, dest: Destination) -> Option<usize> {
    self
      .entries
      .iter()
      .position(|s| s.dest == dest && s.closed.is_none())
  }

  fn cursor(
    &mut self,
    dest: Destination,
    date: i32,
  ) -> Result<&mut Cursor> {
    if let Some(index) =
      self.cursors.iter().position(|c| c.dest == dest)
    {
      let cursor = &mut self.cursors[index];
      if date < cursor.day {
        return Err(Failure::Rotation);
      }
      if date > cursor.day {
        cursor.day = date;
        cursor.serial = 0;
      }
      return Ok(cursor);
    }
    self.cursors.push(Cursor {
      dest,
      day: date,
      serial: 0,
    });
    self.cursors.last_mut().ok_or(Failure::Invalid)
  }

  pub fn observe_archive(
    &mut self,
    dest: Destination,
    name: &str,
  ) -> Result<()> {
    let mut parts = name.split('.');
    let date = parts
      .nth(1)
      .and_then(|s| s.parse::<i32>().ok())
      .ok_or(Failure::Invalid)?;
    let serial = parts
      .next()
      .and_then(|s| s.parse::<u32>().ok())
      .ok_or(Failure::Invalid)?;
    if date > day(self.high) {
      return Err(Failure::Rotation);
    }
    if self
      .cursors
      .iter()
      .any(|c| c.dest == dest && c.day > date)
    {
      return Ok(());
    }
    let cursor = self.cursor(dest, date)?;
    cursor.serial = cursor.serial.max(serial);
    Ok(())
  }

  fn next_serial(
    &mut self,
    dest: Destination,
    opened: Timestamp,
  ) -> Result<u32> {
    let cursor = self.cursor(dest, day(opened))?;
    let serial = cursor.serial + 1;
    if serial > 999_999 {
      return Err(Failure::Rotation);
    }
    cursor.serial = serial;
    Ok(serial)
  }

  // No bytes were written in the previous window. Keep the
  // same live file and generation, assigning its date and serial
  // before the first write after an idle period.
  pub(super) fn start_empty(
    &mut self,
    index: usize,
    at: Timestamp,
  ) -> Result<()> {
    let s = &self.entries[index];
    if day(at) != day(s.opened) {
      self.entries[index].serial =
        self.next_serial(s.dest, at)?;
    }
    let s = &mut self.entries[index];
    s.opened = at;
    s.retain(at, s.keep_days)
  }

  pub fn add(
    &mut self,
    dest: Destination,
    id: Identity,
    opened: Timestamp,
    days: u32,
    length: u64,
  ) -> Result<usize> {
    let serial = self.next_serial(dest, opened)?;
    let generation = self.next;
    self.next =
      generation.checked_add(1).ok_or(Failure::Rotation)?;
    self.entries.push(Segment {
      dest,
      id,
      generation,
      opened,
      serial,
      closed: None,
      expires: deadline(opened, days)?,
      length,
      damaged: false,
      removing: false,
      keep_days: days,
    });
    Ok(self.entries.len() - 1)
  }
}
