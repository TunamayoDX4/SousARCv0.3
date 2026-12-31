use crate::{
  Error, Invalid, MAX_BYTES, files::Failure, reader::IssueKind,
};
use sousarc_log_schema::{MAX_LINE, Record};
use std::{
  fs::File,
  io::{BufRead, BufReader, Read, Seek, SeekFrom},
  os::unix::fs::FileExt,
};

pub(crate) const BUFFER: usize = 8192;

// The wire limit includes the final LF, even when it has not arrived yet.
fn oversized(len: usize, terminated: bool) -> bool {
  len > MAX_LINE || (len == MAX_LINE && !terminated)
}

/// 保留は当該実体と一緒に保持する。超過後は LF まで数えるだけ。
#[derive(Default)]
pub(crate) struct Framer {
  bytes: Vec<u8>,
  oversized: bool,
  skipped: bool,
  deferred: Option<Box<Record>>,
  pub consumed: u64,
  base: u64,
  hash: blake3::Hasher,
}

pub(crate) enum Frame {
  Row(Box<Record>),
  Bad(IssueKind),
  Pending,
  Partial(Box<Framer>),
}

impl Framer {
  pub fn pending(&self) -> bool {
    self.skipped
      || self.oversized
      || !self.bytes.is_empty()
      || self.deferred.is_some()
  }

  pub fn discard_partial(&mut self) {
    self.skipped = true;
  }

  pub fn deferred(&self) -> bool {
    self.deferred.is_some()
  }

  pub fn defer(&mut self, row: Box<Record>) {
    self.deferred = Some(row);
  }

  pub fn at(base: u64) -> Self {
    Self {
      base,
      consumed: base,
      ..Self::default()
    }
  }

  pub fn verify(
    &self,
    file: &File,
    check: &impl Fn() -> Result<(), Error>,
  ) -> Result<(), Error> {
    verify(
      file,
      self.base..self.consumed,
      false,
      &self.hash,
      check,
    )
  }

  pub fn next(
    &mut self,
    input: &mut BufReader<impl Read>,
    allowance: u64,
    check: &impl Fn() -> Result<(), Error>,
  ) -> Result<Frame, Error> {
    // バッファの補充前に現物と中断を確認する。
    if let Some(row) = self.deferred.take() {
      return Ok(Frame::Row(row));
    }
    let start = self.consumed;
    while self.consumed - start < allowance {
      if input.buffer().is_empty() {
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
      if !self.oversized && !self.skipped {
        let len = self.bytes.len() + used;
        if oversized(len, lf.is_some()) {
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
    let result = if self.skipped {
      Frame::Bad(IssueKind::Unfinished)
    } else if self.oversized && !terminated {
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
    self.skipped = false;
    result
  }
}

/// 先頭を飛ばしたファイルでは、読んだ末尾と追記だけを照合する。
fn verify(
  file: &File,
  range: std::ops::Range<u64>,
  reverse: bool,
  expected: &blake3::Hasher,
  check: &impl Fn() -> Result<(), Error>,
) -> Result<(), Error> {
  let mut left = range.end - range.start;
  if left > MAX_BYTES {
    return Err(Error::Incomplete);
  }
  let mut hash = blake3::Hasher::new();
  let mut buf = [0u8; BUFFER];
  while left != 0 {
    check()?;
    let size = left.min(BUFFER as u64) as usize;
    let offset = if reverse {
      range.start + left - size as u64
    } else {
      range.end - left
    };
    let block = &mut buf[..size];
    file
      .read_exact_at(block, offset)
      .map_err(|_| Error::Incomplete)?;
    if reverse {
      block.reverse();
    }
    hash.update(block);
    left -= size as u64;
  }
  if hash.finalize() != expected.finalize() {
    return Err(Error::Incomplete);
  }
  Ok(())
}

/// 逆順の読み取りは行の境界が見つかるまで、有界の保留だけを持つ。
pub(crate) struct Tail {
  end: u64,
  pub offset: u64,
  pub start: u64,
  line: Framer,
  terminated: bool,
  hash: blake3::Hasher,
}

impl Tail {
  pub fn new(end: u64) -> Self {
    Self {
      end,
      offset: end,
      start: end,
      line: Framer::at(end),
      terminated: false,
      hash: blake3::Hasher::new(),
    }
  }

  pub fn verify(
    &self,
    file: &File,
    check: &impl Fn() -> Result<(), Error>,
  ) -> Result<(), Error> {
    verify(file, self.offset..self.end, true, &self.hash, check)
  }

  pub fn defer(&mut self, row: Box<Record>) {
    self.line.defer(row);
  }

  pub fn pending(&self) -> bool {
    self.offset < self.start
  }

  /// 初回の上限に達した場合は、走査済みのハッシュだけ残す。
  /// 末尾の行そのものが途中で切れたときだけ、次の LF まで捨てる。
  pub fn freeze(&mut self) -> bool {
    let truncated = self.pending()
      && self.start == self.end
      && !self.terminated;
    self.line = Framer::at(self.end);
    self.start = self.offset;
    truncated
  }

  pub fn next(
    &mut self,
    file: &File,
    block: &mut [u8; BUFFER],
    buffered: &mut usize,
    allowance: u64,
    check: &impl Fn() -> Result<(), Error>,
    live: bool,
  ) -> Result<Frame, Error> {
    if let Some(row) = self.line.deferred.take() {
      return Ok(Frame::Row(row));
    }
    let mut left = allowance;
    while self.offset != 0 {
      if *buffered == 0 {
        if left == 0 {
          return Ok(Frame::Pending);
        }
        check()?;
        *buffered =
          self.offset.min(left).min(BUFFER as u64) as usize;
        file
          .read_exact_at(
            &mut block[..*buffered],
            self.offset - *buffered as u64,
          )
          .map_err(|_| Error::Incomplete)?;
      }
      let bytes = &block[..*buffered];
      // A terminating LF belongs to this row. The preceding LF belongs to
      // the next row and remains in the buffer.
      let skip = usize::from(self.offset == self.start);
      if skip != 0 {
        self.terminated = bytes.last() == Some(&b'\n');
      }
      let used = bytes[..bytes.len() - skip]
        .iter()
        .rev()
        .position(|&b| b == b'\n')
        .map_or(bytes.len(), |n| n + skip);
      let part = &mut block[*buffered - used..*buffered];
      part.reverse();
      self.hash.update(part);
      if !self.line.oversized {
        if oversized(
          self.line.bytes.len() + used,
          self.terminated,
        ) {
          self.line.bytes.clear();
          self.line.oversized = true;
        } else {
          self.line.bytes.extend_from_slice(part);
        }
      }
      self.offset -= used as u64;
      left -= used as u64;
      *buffered -= used;
      if *buffered > 0 {
        break;
      }
    }
    self.line.bytes.reverse();
    if !self.terminated && self.start == self.end && live {
      return Ok(Frame::Partial(Box::new(std::mem::replace(
        &mut self.line,
        Framer::at(self.end),
      ))));
    }
    Ok(self.line.finish(self.terminated))
  }
}

pub(crate) fn buffer(
  mut file: &File,
  offset: u64,
  end: u64,
) -> Result<BufReader<impl Read + '_>, Failure> {
  file
    .seek(SeekFrom::Start(offset))
    .map_err(|_| Failure::Unreadable)?;
  Ok(BufReader::with_capacity(
    BUFFER,
    file.take(end - offset),
  ))
}

#[cfg(test)]
mod tests {
  use super::*;
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;
  use std::{cell::Cell, io::Cursor};

  #[test]
  fn interrupted_refill_keeps_only_the_consumed_part_of_the_line()
   {
    let mut bytes = vec![b'x'; MAX_LINE + 1];
    bytes.extend_from_slice(b"\n{}\n");
    let mut input =
      BufReader::with_capacity(BUFFER, Cursor::new(bytes));
    let mut frame = Framer::default();
    let calls = Cell::new(0);
    let check = || {
      calls.set(calls.get() + 1);
      if calls.get() == 2 {
        Err(Error::Cancelled)
      } else {
        Ok(())
      }
    };
    assert!(matches!(
      frame.next(&mut input, MAX_BYTES, &check),
      Err(Error::Cancelled)
    ));
    assert_eq!(frame.consumed, BUFFER as u64);
    assert!(frame.pending());
    assert!(matches!(
      frame.next(&mut input, MAX_BYTES, &check),
      Ok(Frame::Bad(IssueKind::Invalid(Invalid::Size)))
    ));
    assert_eq!(frame.consumed, MAX_LINE as u64 + 2);
    assert!(!frame.pending());
    assert!(matches!(
      frame.next(&mut input, MAX_BYTES, &check),
      Ok(Frame::Bad(_))
    ));
    assert_eq!(frame.consumed, MAX_LINE as u64 + 5);
  }
}
