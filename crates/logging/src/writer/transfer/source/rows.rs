//! One bounded stream per generation. The optional row index
//! accelerates short histories. The chunk seals cover every byte
//! in either mode, including the unfinished suffix.
use super::{
  Directory, Input, Result, Session, Stamp, catalog,
};
use crate::{Code, LogEventId, MAX_LINE, Record, Timestamp};
use sousarc_log_reader::{
  Error, Export, ExportBudget, MAX_LINES, Original, Target,
  extract, original_fingerprint,
};
use std::{
  collections::{BTreeMap, BTreeSet},
  fs::File,
  io::{BufRead, BufReader, Read},
  os::unix::fs::FileExt,
};

const BUFFER: usize = 64 * 1024;
// End at the first LF at or beyond this size. Only the last
// complete chunk can be shorter, even under repeated appends.
const CHUNK: usize = 1024 * 1024;

struct Fingerprint {
  len: usize,
  digest: [u8; 32],
}

impl Fingerprint {
  fn new(bytes: &[u8]) -> Self {
    Self {
      len: bytes.len(),
      digest: original_fingerprint(bytes),
    }
  }

  fn check(&self, bytes: &[u8]) -> Result<()> {
    if original_fingerprint(bytes) != self.digest {
      return Err(Code::LogRotation);
    }
    Ok(())
  }

  fn read(
    &self,
    session: &Session,
    file: &mut File,
    bytes: &mut Vec<u8>,
  ) -> Result<()> {
    bytes.resize(self.len, 0);
    for part in bytes.chunks_mut(BUFFER) {
      session.check()?;
      file.read_exact(part).map_err(|_| Code::LogIo)?;
    }
    self.check(bytes)
  }
}

pub(super) struct Row {
  id: LogEventId,
  timestamp: Timestamp,
  expires: Timestamp,
  offset: u64,
  len: usize,
}

impl Row {
  fn decode(
    target: Target,
    days: u32,
    offset: u64,
    line: &[u8],
  ) -> Result<Self> {
    let row =
      Record::from_line(line).map_err(|_| Code::LogInvalid)?;
    row
      .check_source(target.service, target.file.name())
      .map_err(|_| Code::LogInvalid)?;
    Ok(Self {
      id: row.log_event_id,
      timestamp: row.timestamp,
      expires: catalog::deadline(row.timestamp, days)
        .map_err(|_| Code::AuditIntegrity)?,
      offset,
      len: line.len(),
    })
  }
}

pub(super) struct Block {
  pub target: Target,
  name: String,
  stamp: Option<Stamp>,
  closed: bool,
  days: u32,
  chunks: Vec<Fingerprint>,
  tail: Option<Fingerprint>,
}

impl Block {
  pub fn new(target: Target) -> Self {
    Self {
      target,
      name: String::new(),
      stamp: None,
      closed: false,
      days: 0,
      chunks: Vec::new(),
      tail: None,
    }
  }

  // Read the entire pinned prefix. Keep the last short chunk
  // for extension and the incomplete line for LF completion.
  fn prefix(
    &self,
    session: &Session,
    file: &mut File,
    chunk: &mut Vec<u8>,
    line: &mut Vec<u8>,
  ) -> Result<()> {
    for previous in &self.chunks {
      previous.read(session, file, chunk)?;
    }
    if chunk.len() >= CHUNK {
      chunk.clear();
    }
    if let Some(tail) = &self.tail {
      tail.read(session, file, line)?;
    }
    Ok(())
  }

  // Return true if retention changed for previously read rows.
  pub fn update(
    &mut self,
    session: &Session,
    input: Input,
    mut visit: impl FnMut(Row, &[u8]) -> Result<()>,
  ) -> Result<bool> {
    let Input {
      mut file,
      name,
      stamp,
      target,
      days,
      closed,
    } = input;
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
        return Ok(false);
      }
    }
    let mut chunk = Vec::new();
    let mut line = Vec::with_capacity(MAX_LINE);
    self.prefix(session, &mut file, &mut chunk, &mut line)?;
    let replace_last = !chunk.is_empty();
    let previous = self.stamp.map_or(0, |s| s.len);
    let mut offset = previous - line.len() as u64;
    let mut input = BufReader::with_capacity(
      BUFFER,
      file.take(stamp.len - previous),
    );
    let mut added = Vec::new();
    while offset < stamp.len {
      if input.buffer().len() < MAX_LINE - line.len() {
        session.check()?;
      }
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
        break;
      }
      let row = Row::decode(target, days, offset, &line)?;
      visit(row, &line)?;
      offset += line.len() as u64;
      chunk.extend_from_slice(&line);
      if chunk.len() >= CHUNK {
        added.push(Fingerprint::new(&chunk));
        chunk.clear();
      }
      line.clear();
    }
    if !chunk.is_empty() {
      added.push(Fingerprint::new(&chunk));
    }
    // Do not commit a partial suffix on a failed checkpoint attempt.
    if replace_last {
      self.chunks.pop();
    }
    self.chunks.extend(added);
    self.tail =
      (!line.is_empty()).then(|| Fingerprint::new(&line));
    let retention_changed =
      self.stamp.is_some() && self.days != days;
    self.name = name;
    self.stamp = Some(stamp);
    self.closed = closed;
    self.days = days;
    Ok(retention_changed)
  }

  fn reopen(&self, log: &Directory) -> Result<(File, bool)> {
    let (file, actual) = Stamp::read(log, &self.name)?;
    let expected = self.stamp.ok_or(Code::AuditIntegrity)?;
    if actual.id != expected.id
      || actual.len < expected.len
      || (actual.len == expected.len && actual != expected)
      || (self.closed && actual != expected)
    {
      return Err(Code::LogRotation);
    }
    Ok((file, actual.len > expected.len))
  }

  // A second pass must observe exactly the same bytes, even in a
  // file with no permitted rows. Never follow a moving end here.
  fn reread(
    &self,
    session: &Session,
    log: &Directory,
    selected: Option<&Candidates>,
    mut visit: impl FnMut(&Row, &[u8]) -> Result<()>,
  ) -> Result<()> {
    session.check()?;
    let (mut file, _) = self.reopen(log)?;
    let mut bytes = Vec::new();
    let mut offset = 0;
    for chunk in &self.chunks {
      chunk.read(session, &mut file, &mut bytes)?;
      let mut checked = offset;
      for line in bytes.split_inclusive(|b| *b == b'\n') {
        if offset - checked >= BUFFER as u64 {
          session.check()?;
          checked = offset;
        }
        // The initial scan validated the entire chunk. Its bytes
        // were checked again above. On the copy pass decode all
        // fields only for potentially matching IDs.
        if let Some(selected) = selected
          && !selected
            .ids
            .contains(&crate::record::reread_event_id(line)?)
        {
          offset += line.len() as u64;
          continue;
        }
        let row =
          Row::decode(self.target, self.days, offset, line)?;
        visit(&row, line)?;
        offset += line.len() as u64;
      }
    }
    if let Some(tail) = &self.tail {
      tail.read(session, &mut file, &mut bytes)?;
    }
    Ok(())
  }

  pub fn verify(
    &self,
    log: &Directory,
    session: &Session,
  ) -> Result<()> {
    session.check()?;
    let (mut file, grown) = self.reopen(log)?;
    // Growth during staging is safe only if the published prefix
    // is intact. The next poll will process the appended bytes.
    if grown {
      self.prefix(
        session,
        &mut file,
        &mut Vec::new(),
        &mut Vec::new(),
      )?;
    }
    Ok(())
  }
}

struct Indexed {
  row: Row,
  digest: [u8; 32],
}

/// A bounded optimization. When either limit is crossed, drop
/// the whole index. The scan and its chunk checks continue.
#[derive(Default)]
pub(super) struct Index {
  rows: BTreeMap<u64, Vec<Indexed>>,
  count: u64,
}

impl Index {
  pub fn add(
    index: &mut Option<Self>,
    generation: u64,
    row: Row,
    line: &[u8],
  ) {
    let Some(current) = index else { return };
    if current.count >= MAX_LINES {
      *index = None;
      return;
    }
    current
      .rows
      .entry(generation)
      .or_default()
      .push(Indexed {
        row,
        digest: original_fingerprint(line),
      });
    current.count += 1;
  }

  pub fn remove(&mut self, generation: u64) {
    if let Some(rows) = self.rows.remove(&generation) {
      self.count -= rows.len() as u64;
    }
  }
}

/// Only eligible rows can introduce a candidate. Charge each
/// before inserting its ID, including duplicate deliveries.
#[derive(Default)]
pub(super) struct Candidates {
  ids: BTreeSet<LogEventId>,
  budget: ExportBudget,
  pub future: Option<Timestamp>,
}

impl Candidates {
  pub fn consider(
    &mut self,
    session: &Session,
    now: Timestamp,
    target: Target,
    row: &Row,
  ) -> Result<bool> {
    if row.expires <= now {
      return Ok(false);
    }
    if session.grant.period().contains(&row.timestamp)
      && session.grant.targets().any(|t| t == target)
    {
      if row.timestamp > now {
        self.future = Some(
          self
            .future
            .unwrap_or(row.timestamp)
            .min(row.timestamp),
        );
        // A future row cannot introduce an ID yet. A conflicting
        // copy of an already public ID must still be checked now.
        return Ok(self.ids.contains(&row.id));
      }
      self
        .budget
        .reserve(row.len)
        .map_err(|_| Code::LogCapacity)?;
      self.ids.insert(row.id);
      return Ok(true);
    }
    Ok(self.ids.contains(&row.id))
  }
}

type Blocks = BTreeMap<u64, Block>;

pub(super) fn candidates(
  session: &Session,
  log: &Directory,
  blocks: &Blocks,
  index: Option<&Index>,
  now: Timestamp,
) -> Result<Candidates> {
  let mut selected = Candidates::default();
  for (generation, block) in blocks {
    session.check()?;
    if let Some(index) = index {
      for (i, entry) in index
        .rows
        .get(generation)
        .into_iter()
        .flatten()
        .enumerate()
      {
        if i % 256 == 0 {
          session.check()?;
        }
        selected.consider(
          session,
          now,
          block.target,
          &entry.row,
        )?;
      }
    } else {
      block.reread(session, log, None, |row, _| {
        selected.consider(session, now, block.target, row)?;
        Ok(())
      })?;
    }
  }
  Ok(selected)
}

pub(super) fn export(
  session: &Session,
  log: &Directory,
  blocks: &Blocks,
  index: Option<&Index>,
  now: Timestamp,
  selected: &Candidates,
) -> Result<(Export, Timestamp)> {
  let mut expires = session.grant.expires();
  let mut copies = Vec::new();
  let mut budget = ExportBudget::default();
  // Include all live copies, even in unselected files and outside
  // the authorized interval. Reserve before allocating any bytes.
  for (generation, block) in blocks {
    session.check()?;
    let mut matches = |row: &Row| -> Result<bool> {
      if row.expires <= now || !selected.ids.contains(&row.id) {
        return Ok(false);
      }
      budget.reserve(row.len).map_err(|_| Code::LogCapacity)?;
      expires = expires.min(row.expires);
      Ok(true)
    };
    if let Some(index) = index {
      let mut file = None;
      for (i, entry) in index
        .rows
        .get(generation)
        .into_iter()
        .flatten()
        .enumerate()
      {
        if i % 256 == 0 {
          session.check()?;
        }
        if !matches(&entry.row)? {
          continue;
        }
        session.check()?;
        if file.is_none() {
          file = Some(block.reopen(log)?.0);
        }
        let mut line = vec![0; entry.row.len];
        file
          .as_ref()
          .ok_or(Code::LogIo)?
          .read_exact_at(&mut line, entry.row.offset)
          .map_err(|_| Code::LogIo)?;
        if original_fingerprint(&line) != entry.digest {
          return Err(Code::LogRotation);
        }
        copies.push((block.target, line));
      }
    } else if !selected.ids.is_empty() {
      block.reread(
        session,
        log,
        Some(selected),
        |row, line| {
          if matches(row)? {
            copies.push((block.target, line.to_vec()));
          }
          Ok(())
        },
      )?;
    }
  }
  let originals: Vec<_> = copies
    .iter()
    .map(|&(target, ref line)| Original { target, line })
    .collect();
  let result = extract(&originals, || session.current());
  session.check()?;
  let export = result.map_err(|err| match err {
    Error::Limit => Code::LogCapacity,
    Error::Denied | Error::Revoked => Code::AuditLookupDenied,
    _ => Code::LogInvalid,
  })?;
  Ok((export, expires))
}
