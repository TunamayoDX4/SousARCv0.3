use crate::{
  Error, Invalid, MAX_BYTES,
  files::{Failure, Info},
  reader::IssueKind,
};
use sousarc_log_schema::{MAX_LINE, Record};
use std::{
  fs::File,
  io::{BufRead, BufReader, Read, Seek, SeekFrom},
  os::unix::fs::FileExt,
};

const BUFFER: usize = 8192;

/// 保留は当該実体と一緒に保持する。超過後は LF まで数えるだけ。
#[derive(Default)]
pub(crate) struct Framer {
  bytes: Vec<u8>,
  oversized: bool,
  deferred: Option<Box<Record>>,
  pub consumed: u64,
  hash: blake3::Hasher,
}

pub(crate) enum Frame {
  Row(Box<Record>),
  Bad(IssueKind),
  Pending,
}

impl Framer {
  pub fn pending(&self) -> bool {
    self.oversized
      || !self.bytes.is_empty()
      || self.deferred.is_some()
  }

  pub fn deferred(&self) -> bool {
    self.deferred.is_some()
  }

  pub fn defer(&mut self, row: Box<Record>) {
    self.deferred = Some(row);
  }

  /// 追記・改名と、同じ inode を切り詰めて再伸長した場合を区別する。
  /// バイト列や指紋を診断に出さない。
  pub fn verify(
    &self,
    file: &File,
    info: Info,
    check: impl Fn() -> Result<(), Error>,
  ) -> Result<(), Error> {
    if self.consumed > info.length || self.consumed > MAX_BYTES
    {
      return Err(Error::Incomplete);
    }
    let mut hash = blake3::Hasher::new();
    let mut buf = [0u8; BUFFER];
    let mut offset = 0;
    while offset < self.consumed {
      check()?;
      let len =
        (self.consumed - offset).min(BUFFER as u64) as usize;
      let n = file
        .read_at(&mut buf[..len], offset)
        .map_err(|_| Error::Incomplete)?;
      if n == 0 {
        return Err(Error::Incomplete);
      }
      hash.update(&buf[..n]);
      offset += n as u64;
    }
    if hash.finalize() != self.hash.finalize() {
      return Err(Error::Incomplete);
    }
    Ok(())
  }

  pub fn next(
    &mut self,
    input: &mut impl BufRead,
    allowance: u64,
    check: impl Fn() -> Result<(), Error>,
  ) -> Result<Frame, Error> {
    // 各行の先頭（保留からの再開を含む）と、長い行の途中で
    // バッファを補充するたびに、許可と中断を確認する。
    check()?;
    if let Some(row) = self.deferred.take() {
      return Ok(Frame::Row(row));
    }
    let start = self.consumed;
    while self.consumed - start < allowance {
      if self.consumed > start {
        check()?;
      }
      let buf =
        input.fill_buf().map_err(|_| Error::Incomplete)?;
      if buf.is_empty() {
        return Ok(Frame::Pending);
      }
      let available = (allowance - (self.consumed - start))
        .min(buf.len() as u64) as usize;
      let buf = &buf[..available];
      let lf = buf.iter().position(|&b| b == b'\n');
      let used = lf.map_or(buf.len(), |n| n + 1);
      let part = &buf[..used];
      self.hash.update(part);
      if !self.oversized {
        let len = self.bytes.len() + used;
        if len > MAX_LINE || (len == MAX_LINE && lf.is_none()) {
          self.oversized = true;
          self.bytes.clear();
        } else {
          self.bytes.extend_from_slice(part);
        }
      }
      input.consume(used);
      self.consumed += used as u64;
      if lf.is_some() {
        return Ok(self.finish(true));
      }
    }
    Ok(Frame::Pending)
  }

  pub fn finish(&mut self, terminated: bool) -> Frame {
    let result = if self.oversized && !terminated {
      Frame::Bad(IssueKind::OversizedUnfinished)
    } else if self.oversized {
      Frame::Bad(IssueKind::Invalid(Invalid::Size))
    } else if !terminated {
      Frame::Bad(IssueKind::Unfinished)
    } else {
      match Record::from_line(&self.bytes) {
        Ok(record) => Frame::Row(Box::new(record)),
        Err(reason) => Frame::Bad(IssueKind::Invalid(reason)),
      }
    };
    self.bytes.clear();
    self.oversized = false;
    result
  }
}

pub(crate) fn buffer(
  file: &mut File,
  offset: u64,
  end: u64,
) -> Result<impl BufRead + '_, Failure> {
  file
    .seek(SeekFrom::Start(offset))
    .map_err(|_| Failure::Unreadable)?;
  Ok(BufReader::with_capacity(
    BUFFER,
    file.take(end - offset),
  ))
}
