use crate::{
  Error, Generation, Grant, Publication, Source, Target,
  files::{self, Failure, Identity, Info},
  lines::Framer,
  reader::{FileState, IssueKind, Position},
};
use std::{
  collections::{BTreeMap, BTreeSet},
  fs::File,
};

pub(crate) struct Segment {
  pub position: Position,
  pub owner: u32,
  pub info: Option<Info>,
  pub state: FileState,
  pub handle: Option<File>,
  pub frame: Option<Box<Framer>>,
  pub issue: Option<IssueKind>,
  pub managed: bool,
}

impl Segment {
  fn new(
    target: Target,
    owner: u32,
    generation: Generation,
    file: Result<(File, Info), Failure>,
    managed: bool,
  ) -> Self {
    let position = Position {
      target,
      generation,
      line: 1,
      byte: 0,
    };
    let mut segment = Self {
      position,
      owner,
      info: None,
      state: FileState::Missing,
      handle: None,
      frame: None,
      issue: None,
      managed,
    };
    match file {
      Ok((file, info)) => {
        if managed {
          segment.handle = Some(file);
        }
        segment.info = Some(info);
        segment.state = if info.length == 0 {
          FileState::Empty
        } else {
          FileState::Ready
        };
      }
      Err(Failure::Unreadable) => {
        segment.state = FileState::Unreadable
      }
      Err(Failure::Missing) => {}
    }
    segment
  }

  pub fn remaining(&self) -> bool {
    self.info.is_some_and(|info| {
      self.consumed() < info.length
        || self.frame.as_ref().is_some_and(|f| f.deferred())
        || (self.position.generation != Generation::Active
          && self.pending())
    })
  }

  pub fn consumed(&self) -> u64 {
    self
      .frame
      .as_ref()
      .map_or(self.position.byte, |f| f.consumed)
  }

  pub fn pending(&self) -> bool {
    self.frame.as_ref().is_some_and(|f| f.pending())
  }

  pub fn open(
    &mut self,
    source: &Source,
    check: &impl Fn() -> Result<(), Error>,
  ) -> Result<File, Error> {
    if self.managed
      && let Some(file) = self.handle.take()
    {
      // The inventory verified the immutable file before the exchange.
      // Its FD can finish this bounded read even after unlink.
      return Ok(file);
    }
    let dir = files::directory(source)
      .map_err(|_| Error::Incomplete)?;
    let (file, info) = files::open_log(
      &dir,
      source,
      self.position.target.file,
      self.position.generation,
    )
    .map_err(|_| Error::Incomplete)?;
    let expected = self.info.ok_or(Error::Incomplete)?;
    if info.id != expected.id
      || info.length < expected.length
      || (self.managed
        && (info.length != expected.length
          || info.changed != expected.changed))
    {
      return Err(Error::Incomplete);
    }
    if info.changed != expected.changed
      && let Some(frame) = &self.frame
    {
      frame.verify(&file, info, check)?;
    }
    if let Some(handle) = self.handle.take() {
      let held = files::inspect(&handle, self.owner)
        .map_err(|_| Error::Incomplete)?;
      if held.id != info.id || held.length < expected.length {
        return Err(Error::Incomplete);
      }
      return Ok(handle);
    }
    Ok(file)
  }

  fn verify_previous(
    &self,
    old: &Segment,
    grant: &Grant,
    check: &impl Fn() -> Result<(), Error>,
  ) -> Result<(), Error> {
    let (Some(info), Some(before)) = (self.info, old.info)
    else {
      return Err(Error::Incomplete);
    };
    let generation = self.position.generation;
    if old.position.generation != Generation::Active
      && (old.position.generation != generation
        || before.length != info.length
        || before.changed != info.changed)
    {
      return Err(Error::Incomplete);
    }
    if info.length < before.length {
      return Err(Error::Incomplete);
    }
    if let Some(file) = &old.handle {
      let held = files::inspect(file, self.owner)
        .map_err(|_| Error::Incomplete)?;
      if held.id != info.id || held.length < info.length {
        return Err(Error::Incomplete);
      }
      if let Some(frame) = &old.frame
        && before.changed != info.changed
      {
        frame.verify(file, info, check)?;
      }
    } else if let Some(frame) = &old.frame
      && before.changed != info.changed
    {
      let source = grant
        .sources
        .iter()
        .find(|s| {
          s.targets().any(|t| t == self.position.target)
        })
        .ok_or(Error::Denied)?;
      let dir = files::directory(source)
        .map_err(|_| Error::Incomplete)?;
      let (file, reopened) = files::open_log(
        &dir,
        source,
        self.position.target.file,
        generation,
      )
      .map_err(|_| Error::Incomplete)?;
      if reopened.id != info.id || reopened.length < info.length
      {
        return Err(Error::Incomplete);
      }
      frame.verify(&file, info, check)?;
    }
    Ok(())
  }

  fn continue_from(&mut self, old: &mut Segment) {
    let generation = self.position.generation;
    if !self.managed {
      self.handle = old.handle.take();
    }
    self.position = Position {
      generation,
      ..old.position
    };
    self.frame = old.frame.take();
    if old.state == FileState::Damaged {
      self.state = FileState::Damaged;
    }
    if generation != Generation::Active {
      self.handle = None;
    }
    if !self.remaining() && generation != Generation::Active {
      self.frame = None;
    }
  }
}

/// 管理側の作成順を優先する。順序情報がないときは同日内の番号、
/// 日付をまたぐ場合は実体の作成時刻を使う。曖昧な場合は欠落を通知する。
fn sort_segments(
  segments: &mut [Segment],
  order: Option<Vec<Generation>>,
) -> Result<(), Error> {
  let count = segments.len() - 1;
  let supplied = order.is_some();
  let archived = &mut segments[..count];
  if let Some(order) = order {
    let rank: BTreeMap<_, _> =
      order.iter().enumerate().map(|(i, g)| (*g, i)).collect();
    if rank.len() != count
      || order.len() != count
      || archived
        .iter()
        .any(|s| !rank.contains_key(&s.position.generation))
    {
      return Err(Error::Incomplete);
    }
    archived.sort_by_key(|s| rank[&s.position.generation]);
  } else if archived
    .iter()
    .all(|s| s.info.and_then(|i| i.created).is_some())
  {
    archived.sort_by_key(|s| {
      (s.info.and_then(|i| i.created), s.position.generation)
    });
  }
  let mut last = BTreeMap::new();
  let mut previous: Option<(
    time::Date,
    Option<std::time::SystemTime>,
  )> = None;
  for segment in archived {
    let Generation::Dated { day, number } =
      segment.position.generation
    else {
      return Err(Error::Incomplete);
    };
    let prior = last.insert(day, number);
    if prior.is_some_and(|n| n + 1 != number) {
      segment.issue = Some(IssueKind::Gap);
    } else if !supplied
      && previous.is_some_and(|(d, t)| {
        d != day
          && (t.is_none()
            || t == segment.info.and_then(|i| i.created))
      })
    {
      segment.issue = Some(IssueKind::OrderUnknown);
    }
    previous =
      Some((day, segment.info.and_then(|i| i.created)));
  }
  Ok(())
}

pub(crate) fn inventory(
  source: &Source,
  target: Target,
  order: Option<Vec<Generation>>,
  publication: &Publication,
  pinned: Option<(File, Info)>,
  check: impl Fn() -> Result<(), Error>,
) -> Result<Vec<Segment>, Error> {
  check()?;
  if publication.missing(target) {
    return Ok(vec![Segment::new(
      target,
      source.owner,
      Generation::Active,
      Err(Failure::Missing),
      false,
    )]);
  }
  if let Some(file) = pinned {
    return Ok(vec![Segment::new(
      target,
      source.owner,
      Generation::Active,
      Ok(file),
      true,
    )]);
  }
  let dir = match files::directory(source) {
    Ok(dir) => dir,
    Err(reason) => {
      return Ok(vec![Segment::new(
        target,
        source.owner,
        Generation::Active,
        Err(reason),
        false,
      )]);
    }
  };
  let names = files::generations(&dir, target.file, &check)?;
  let mut segments = Vec::with_capacity(names.len());
  let mut seen = BTreeSet::new();
  for generation in names {
    check()?;
    let file =
      files::open_log(&dir, source, target.file, generation);
    if let Ok((_, info)) = &file
      && !seen.insert(info.id)
    {
      return Err(Error::Incomplete);
    }
    segments.push(Segment::new(
      target,
      source.owner,
      generation,
      file,
      false,
    ));
  }
  sort_segments(&mut segments, order)?;
  Ok(segments)
}

pub(crate) fn refresh(
  segments: &mut [Segment],
  previous: &mut [Segment],
  grant: &Grant,
  check: impl Fn() -> Result<(), Error>,
) -> Result<BTreeMap<Target, Generation>, Error> {
  let mut old: BTreeMap<(Target, Identity), usize> = previous
    .iter()
    .enumerate()
    .filter_map(|(i, s)| {
      Some(((s.position.target, s.info?.id), i))
    })
    .collect();
  let mut matches = Vec::new();
  for (index, segment) in segments.iter().enumerate() {
    check()?;
    if segment.managed
      && let Some(prior) = previous.iter().position(|s| {
        s.managed
          && s.position.target == segment.position.target
      })
    {
      // Publication::covers has established the prefix for every file.
      let info =
        previous[prior].info.ok_or(Error::Incomplete)?;
      old.remove(&(segment.position.target, info.id));
      matches.push((index, prior));
    } else if let Some(info) = segment.info
      && let Some(prior) =
        old.remove(&(segment.position.target, info.id))
    {
      segment.verify_previous(
        &previous[prior],
        grant,
        &check,
      )?;
      matches.push((index, prior));
    }
  }
  if !old.is_empty() {
    return Err(Error::Incomplete);
  }
  // 認可確認や中断で途中終了しても、検査済みの旧カーソルを失わない。
  let mut rotated = BTreeMap::new();
  for (index, prior) in matches {
    let position = segments[index].position;
    if previous[prior].position.generation == Generation::Active
      && position.generation != Generation::Active
    {
      rotated.insert(position.target, position.generation);
    }
    segments[index].continue_from(&mut previous[prior]);
  }
  Ok(rotated)
}
