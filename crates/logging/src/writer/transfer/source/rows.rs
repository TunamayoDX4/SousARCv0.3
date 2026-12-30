//! Index complete lines without retaining the original bytes. Re-read
//! every live copy of a candidate ID before projecting any fields.
use super::{
  Directory, Input, Result, Session, Stamp, catalog,
};
use crate::{Code, LogEventId, MAX_LINE, Record, Timestamp};
use sousarc_log_reader::{
  Error, Export, ExportBudget, MAX_BYTES, MAX_LINES, Original,
  Target, extract, original_fingerprint,
};
use std::{
  collections::{BTreeMap, BTreeSet},
  fs::File,
  io::{BufRead, BufReader, Read},
  os::unix::fs::FileExt,
};

const BUFFER: usize = 64 * 1024;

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
    if self.bytes > MAX_BYTES || self.lines > MAX_LINES {
      return Err(Code::LogCapacity);
    }
    Ok(())
  }
}

struct Line {
  len: usize,
  fingerprint: [u8; 32],
}

impl Line {
  fn new(line: &[u8]) -> Self {
    Self {
      len: line.len(),
      fingerprint: original_fingerprint(line),
    }
  }

  fn check(&self, line: &[u8]) -> Result<()> {
    if original_fingerprint(line) != self.fingerprint {
      return Err(Code::LogRotation);
    }
    Ok(())
  }
}

struct Row {
  id: LogEventId,
  timestamp: Timestamp,
  expires: Timestamp,
  offset: u64,
  line: Line,
}

pub(super) struct Block {
  target: Target,
  name: String,
  stamp: Option<Stamp>,
  closed: bool,
  days: u32,
  tail: Option<Line>,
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
      tail: None,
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

  // Recheck only changed files. The previous unfinished line is
  // part of the prefix, even though it has no indexed event yet.
  fn prefix(
    &self,
    session: &Session,
    input: &mut BufReader<impl Read>,
    line: &mut Vec<u8>,
  ) -> Result<()> {
    for previous in self
      .rows
      .iter()
      .map(|row| &row.line)
      .chain(self.tail.as_ref())
    {
      if input.buffer().len() < previous.len {
        session.check()?;
      }
      line.resize(previous.len, 0);
      input.read_exact(line).map_err(|_| Code::LogIo)?;
      previous.check(line)?;
    }
    if self.tail.is_none() {
      line.clear();
    }
    Ok(())
  }

  pub fn update(
    &mut self,
    session: &Session,
    budget: &mut Budget,
    input: Input,
  ) -> Result<usize> {
    let Input {
      file,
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
    let mut input =
      BufReader::with_capacity(BUFFER, file.take(stamp.len));
    let mut line = Vec::with_capacity(MAX_LINE);
    self.prefix(session, &mut input, &mut line)?;
    // A checkpoint change can cause a retry. Commit the suffix
    // only after all of it has passed framing and source checks.
    let mut added = Vec::new();
    let mut tail = None;
    let mut offset =
      self.stamp.map_or(0, |old| old.len) - line.len() as u64;
    while offset < stamp.len {
      session.check()?;
      let remaining = MAX_LINE - line.len();
      input
        .by_ref()
        .take(remaining as u64)
        .read_until(b'\n', &mut line)
        .map_err(|_| Code::LogIo)?;
      if !line.ends_with(b"\n") {
        if closed || line.len() >= MAX_LINE {
          return Err(Code::LogInvalid);
        }
        if offset + line.len() as u64 != stamp.len {
          return Err(Code::LogIo);
        }
        tail = Some(Line::new(&line));
        break;
      }
      budget.reserve(0, 1)?;
      let record = Record::from_line(&line)
        .map_err(|_| Code::LogInvalid)?;
      record
        .check_source(target.service, target.file.name())
        .map_err(|_| Code::LogInvalid)?;
      let expires = catalog::deadline(record.timestamp, days)
        .map_err(|_| Code::AuditIntegrity)?;
      added.push(Row {
        id: record.log_event_id,
        timestamp: record.timestamp,
        expires,
        offset,
        line: Line::new(&line),
      });
      offset += line.len() as u64;
      line.clear();
    }
    let retention_changed = self.days != days;
    if retention_changed {
      for row in &mut self.rows {
        row.expires = catalog::deadline(row.timestamp, days)
          .map_err(|_| Code::AuditIntegrity)?;
      }
    }
    if self.rows.is_empty() {
      self.rows = added;
    } else {
      self.rows.extend(added);
    }
    self.tail = tail;
    self.name = name;
    self.stamp = Some(stamp);
    self.closed = closed;
    self.days = days;
    Ok(if retention_changed { 0 } else { start_row })
  }

  fn reopen(
    &self,
    log: &Directory,
  ) -> Result<(File, Option<u64>)> {
    let (file, actual) = Stamp::read(log, &self.name)?;
    let expected = self.stamp.ok_or(Code::AuditIntegrity)?;
    if actual.id != expected.id
      || actual.len < expected.len
      || (actual.len == expected.len && actual != expected)
      || (self.closed && actual != expected)
    {
      return Err(Code::LogRotation);
    }
    Ok((
      file,
      (actual.len > expected.len).then_some(expected.len),
    ))
  }

  pub fn verify(
    &self,
    log: &Directory,
    session: &Session,
  ) -> Result<()> {
    session.check()?;
    let (file, prefix) = self.reopen(log)?;
    // Growth during staging is safe only if the published prefix
    // is intact. The next poll will process the appended bytes.
    if let Some(len) = prefix {
      let mut input =
        BufReader::with_capacity(BUFFER, file.take(len));
      self.prefix(session, &mut input, &mut Vec::new())?;
    }
    Ok(())
  }
}

pub(super) fn export(
  session: &Session,
  log: &Directory,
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
    }
  }
  // Bound all matching copies before allocating or re-reading
  // any original. A broad grant must fail as a whole.
  let mut selected = Vec::new();
  let mut budget = ExportBudget::default();
  for block in blocks.values() {
    session.check()?;
    let mut matching = Vec::new();
    for row in &block.rows {
      if !ids.contains(&row.id) || now >= row.expires {
        continue;
      }
      if row.timestamp > now {
        until = until.min(row.timestamp);
      }
      until = until.min(row.expires);
      budget
        .reserve(row.line.len)
        .map_err(|_| Code::LogCapacity)?;
      matching.push(row);
    }
    if !matching.is_empty() {
      selected.push((block, matching));
    }
  }
  let mut copies = Vec::new();
  for (block, rows) in selected {
    session.check()?;
    let (file, _) = block.reopen(log)?;
    for row in rows {
      session.check()?;
      let mut line = vec![0; row.line.len];
      file
        .read_exact_at(&mut line, row.offset)
        .map_err(|_| Code::LogIo)?;
      row.line.check(&line)?;
      copies.push((block.target, line));
    }
  }
  let originals: Vec<_> = copies
    .iter()
    .map(|&(target, ref line)| Original { target, line })
    .collect();
  let export = extract(&originals, || session.current())
    .map_err(|err| match err {
      Error::Limit => Code::LogCapacity,
      Error::Denied | Error::Revoked => Code::AuditLookupDenied,
      _ => Code::LogInvalid,
    })?;
  Ok((export, until))
}
