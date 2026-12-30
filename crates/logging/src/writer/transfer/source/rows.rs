//! Keep the raw prefix private. Only project after matching every copy
//! of a candidate ID, including copies in an unselected destination.
use super::{
  Directory, Input, Result, Session, Stamp, catalog,
};
use crate::{Code, LogEventId, MAX_LINE, Record, Timestamp};
use sousarc_log_reader::{
  Error, Export, MAX_BYTES, MAX_EVENTS, MAX_LINES, MAX_MEMORY,
  Original, Target, extract,
};
use std::{
  collections::{BTreeMap, BTreeSet},
  io::Read,
  ops::Range,
};

#[derive(Default)]
pub(super) struct Budget {
  bytes: u64,
  lines: u64,
}

impl Budget {
  fn reserve(
    &mut self,
    bytes: u64,
    lines: usize,
  ) -> Result<()> {
    self.bytes =
      self.bytes.checked_add(bytes).ok_or(Code::LogCapacity)?;
    self.lines += lines as u64;
    // Account for input, encoded output and the per-line indexes.
    if self.bytes > MAX_BYTES
      || self.lines > MAX_LINES
      || self.bytes * 2 + self.lines * 256 > MAX_MEMORY as u64
    {
      return Err(Code::LogCapacity);
    }
    Ok(())
  }
}

struct Row {
  id: LogEventId,
  timestamp: Timestamp,
  expires: Timestamp,
  range: Range<usize>,
}

pub(super) struct Block {
  target: Target,
  name: String,
  stamp: Option<Stamp>,
  closed: bool,
  days: u32,
  bytes: Vec<u8>,
  rows: Vec<Row>,
}

impl Block {
  pub fn new(target: Target) -> Self {
    Self {
      target,
      name: String::new(),
      stamp: None,
      closed: false,
      days: 0,
      bytes: Vec::new(),
      rows: Vec::new(),
    }
  }

  pub fn affects(
    &self,
    start: usize,
    session: &Session,
    candidates: &BTreeSet<LogEventId>,
  ) -> bool {
    let selected =
      session.grant.targets().any(|t| t == self.target);
    self.rows[start..].iter().any(|row| {
      candidates.contains(&row.id)
        || (selected
          && session.grant.period().contains(&row.timestamp))
    })
  }

  pub fn update(
    &mut self,
    session: &Session,
    budget: &mut Budget,
    input: Input,
  ) -> Result<usize> {
    let Input {
      mut file,
      name,
      stamp,
      target,
      days,
      closed,
    } = input;
    let start_row = self.rows.len();
    budget.reserve(stamp.len, self.rows.len())?;
    if target != self.target || days < self.days {
      return Err(Code::AuditIntegrity);
    }
    if let Some(old) = self.stamp {
      if old.id != stamp.id
        || stamp.len < old.len
        || (self.closed
          && (!closed
            || old.len != stamp.len
            || (self.name == name && old != stamp)))
      {
        return Err(Code::LogRotation);
      }
      if old == stamp
        && self.days == days
        && self.closed == closed
      {
        self.name = name;
        return Ok(start_row);
      }
    }
    // Only a changed active file needs its old prefix compared.
    // An append after a truncate must not splice two generations.
    let mut buffer = [0; 8192];
    for prefix in self.bytes.chunks(buffer.len()) {
      session.check()?;
      let part = &mut buffer[..prefix.len()];
      file.read_exact(part).map_err(|_| Code::LogIo)?;
      if part != prefix {
        return Err(Code::LogRotation);
      }
    }
    let previous = self.bytes.len();
    let end = stamp.len as usize;
    let start = self.rows.last().map_or(0, |row| row.range.end);
    self.bytes.resize(end, 0);
    for part in self.bytes[previous..].chunks_mut(8192) {
      session.check()?;
      file.read_exact(part).map_err(|_| Code::LogIo)?;
    }
    let retention_changed = self.days != days;
    if retention_changed {
      for row in &mut self.rows {
        row.expires = catalog::deadline(row.timestamp, days)
          .map_err(|_| Code::AuditIntegrity)?;
      }
    }
    let mut offset = start;
    for line in
      self.bytes[start..].split_inclusive(|b| *b == b'\n')
    {
      session.check()?;
      if !line.ends_with(b"\n") {
        if closed || line.len() >= MAX_LINE {
          return Err(Code::LogInvalid);
        }
        break;
      }
      budget.reserve(0, 1)?;
      let record = Record::from_line(line)
        .map_err(|_| Code::LogInvalid)?;
      record
        .check_source(target.service, target.file.name())
        .map_err(|_| Code::LogInvalid)?;
      let expires = catalog::deadline(record.timestamp, days)
        .map_err(|_| Code::AuditIntegrity)?;
      self.rows.push(Row {
        id: record.log_event_id,
        timestamp: record.timestamp,
        expires,
        range: offset..offset + line.len(),
      });
      offset += line.len();
    }
    self.name = name;
    self.stamp = Some(stamp);
    self.closed = closed;
    self.days = days;
    Ok(if retention_changed { 0 } else { start_row })
  }

  pub fn verify(&self, log: &Directory) -> Result<()> {
    let (_, actual) = Stamp::read(log, &self.name)?;
    let expected = self.stamp.ok_or(Code::AuditIntegrity)?;
    if actual.id != expected.id
      || actual.len < expected.len
      || (actual.len == expected.len && actual != expected)
      || (self.closed && actual != expected)
    {
      return Err(Code::LogRotation);
    }
    Ok(())
  }
}

pub(super) fn export(
  session: &Session,
  blocks: &BTreeMap<u64, Block>,
  now: Timestamp,
  ids: &mut BTreeSet<LogEventId>,
) -> Result<(Export, Timestamp)> {
  let allowed: BTreeSet<_> = session.grant.targets().collect();
  ids.clear();
  let mut until = session.grant.expires();
  for block in
    blocks.values().filter(|b| allowed.contains(&b.target))
  {
    session.check()?;
    for row in &block.rows {
      if !session.grant.period().contains(&row.timestamp)
        || now >= row.expires
      {
        continue;
      }
      if row.timestamp > now {
        until = until.min(row.timestamp);
        continue;
      }
      ids.insert(row.id);
      if ids.len() > MAX_EVENTS {
        return Err(Code::LogCapacity);
      }
    }
  }
  let mut originals = Vec::new();
  for block in blocks.values() {
    session.check()?;
    for row in &block.rows {
      if !ids.contains(&row.id) || now >= row.expires {
        continue;
      }
      if row.timestamp > now {
        until = until.min(row.timestamp);
        continue;
      }
      until = until.min(row.expires);
      originals.push(Original {
        target: block.target,
        line: &block.bytes[row.range.clone()],
      });
    }
  }
  let export = extract(&originals, || session.current())
    .map_err(|err| match err {
      Error::Limit => Code::LogCapacity,
      Error::Denied | Error::Revoked => Code::AuditLookupDenied,
      _ => Code::LogInvalid,
    })?;
  Ok((export, until))
}
