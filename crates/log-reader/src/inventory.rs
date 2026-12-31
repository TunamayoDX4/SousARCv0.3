use crate::{
  Deployment, Error, Generation, MAX_SEGMENTS, Query, Scope,
  Target,
  files::{self, Directory, Failure, Identity, Info, Role},
  lines::{Framer, Tail},
  reader::{FileState, IssueKind, Position},
};
use sousarc_log_schema::Service;
use std::{
  collections::{BTreeMap, BTreeSet},
  fs::File,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
  },
};

pub(crate) struct Segment {
  pub position: Position,
  pub info: Option<Info>,
  pub state: FileState,
  pub frame: Option<Box<Framer>>,
  pub tail: Option<Box<Tail>>,
  pub start: u64,
  pub issue: Option<IssueKind>,
}

impl Segment {
  fn new(
    target: Target,
    generation: Generation,
    file: Result<(File, Info), Failure>,
    scope: Scope,
  ) -> Self {
    let (state, info) = match file {
      Ok((_, info)) => (
        if info.length == 0 {
          FileState::Empty
        } else {
          FileState::Ready
        },
        Some(info),
      ),
      Err(Failure::Unreadable) => (FileState::Unreadable, None),
      Err(Failure::Missing) => (FileState::Missing, None),
    };
    let start = if scope == Scope::Recent {
      info.map_or(0, |i| i.length)
    } else {
      0
    };
    let position = Position {
      target,
      generation,
      line: (start == 0).then_some(1),
      byte: start,
    };
    Self {
      position,
      info,
      state,
      frame: None,
      tail: None,
      start,
      issue: None,
    }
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
      || self.tail.as_ref().is_some_and(|t| t.pending())
  }

  pub fn open(&self, dir: &Directory) -> Result<File, Error> {
    let (file, current) = dir
      .open_log(
        self.position.target.file,
        self.position.generation,
      )
      .map_err(|_| Error::Incomplete)?;
    let expected = self.info.ok_or(Error::Incomplete)?;
    if !expected.same_access(current)
      || !(expected.unchanged(current)
        || self.position.generation == Generation::Active
          && current.length > expected.length)
    {
      return Err(Error::Incomplete);
    }
    Ok(file)
  }

  fn verify_previous(
    &self,
    old: &Self,
    dir: &Directory,
    check: &impl Fn() -> Result<(), Error>,
  ) -> Result<(), Error> {
    let (Some(info), Some(before)) = (self.info, old.info)
    else {
      return Err(Error::Incomplete);
    };
    if info.length < before.length
      || (old.position.generation != Generation::Active
        && (old.position.generation
          != self.position.generation
          || !before.unchanged(info)))
      || (old.position.generation == self.position.generation
        && before.length == info.length
        && before.changed != info.changed)
    {
      return Err(Error::Incomplete);
    }
    if !before.unchanged(info)
      && (old.frame.is_some() || old.tail.is_some())
    {
      let file = self.open(dir)?;
      if let Some(tail) = &old.tail {
        tail.verify(&file, check)?;
      }
      if let Some(frame) = &old.frame {
        frame.verify(&file, check)?;
      }
    }
    Ok(())
  }

  fn continue_from(&mut self, old: &mut Self) {
    self.position = Position {
      generation: self.position.generation,
      ..old.position
    };
    self.start = old.start;
    self.tail = old.tail.take();
    self.frame = old.frame.take();
    if old.state == FileState::Damaged {
      self.state = FileState::Damaged;
    }
    if self.position.generation != Generation::Active
      && !self.remaining()
    {
      self.frame = None;
      self.tail = None;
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

pub(crate) type Order =
  dyn Fn(Target) -> Option<Vec<Generation>> + Send;

#[derive(Default)]
pub(crate) struct Inventory {
  pub roles: BTreeMap<Service, Role>,
  pub segments: Vec<Segment>,
}

impl Inventory {
  pub fn collect(
    deployment: &Deployment,
    query: &Query,
    scope: Scope,
    order: Option<&Order>,
    check: &impl Fn() -> Result<(), Error>,
  ) -> Result<Self, Error> {
    let parent = deployment.parent()?;
    let mut inventory = Self::default();
    let mut dirs = BTreeMap::new();
    let mut identities = BTreeSet::new();
    let mut stamps = BTreeMap::new();
    for target in
      deployment.targets().filter(|&t| query.selects(t))
    {
      check()?;
      // Each target needs one slot even if its role is inaccessible or
      // the active log has not been created yet.
      let archive_limit = MAX_SEGMENTS
        .checked_sub(inventory.segments.len() + 1)
        .ok_or(Error::Limit)?;
      let dir =
        dirs.entry(target.service).or_insert_with(|| {
          let (role, dir) =
            Deployment::directory(&parent, target.service);
          inventory.roles.insert(target.service, role);
          dir
        });
      let Some(dir) = dir else {
        let mut segment = Segment::new(
          target,
          Generation::Active,
          Err(Failure::Unreadable),
          scope,
        );
        segment.state =
          inventory.roles[&target.service].state();
        inventory.segments.push(segment);
        continue;
      };
      if let std::collections::btree_map::Entry::Vacant(entry) =
        stamps.entry(target.service)
      {
        entry.insert(dir.stamp()?);
      }
      let names = files::generations(
        &dir.fd,
        target.file,
        archive_limit,
        check,
      )?;
      let start = inventory.segments.len();
      for generation in names {
        check()?;
        let file = dir.open_log(target.file, generation);
        if generation != Generation::Active
          && matches!(file, Err(Failure::Missing))
        {
          return Err(Error::Incomplete);
        }
        if let Ok((_, info)) = &file
          && !identities.insert(info.id)
        {
          return Err(Error::Incomplete);
        }
        inventory
          .segments
          .push(Segment::new(target, generation, file, scope));
      }
      sort_segments(
        &mut inventory.segments[start..],
        order.and_then(|f| f(target)),
      )?;
    }
    // 列挙と固定名の取得の間に改名・削除があれば、混在した一覧を使わない。
    for (service, stamp) in stamps {
      let dir =
        dirs[&service].as_ref().ok_or(Error::Incomplete)?;
      if dir.stamp()? != stamp {
        return Err(Error::Incomplete);
      }
    }
    if !inventory.segments.iter().any(|s| {
      !matches!(
        s.state,
        FileState::NotDeployed | FileState::Unreadable
      )
    }) {
      return Err(
        if inventory.roles.values().all(|r| *r == Role::Missing)
        {
          Error::NotDeployed
        } else {
          Error::Denied
        },
      );
    }
    Ok(inventory)
  }

  pub fn directory(
    &self,
    deployment: &Deployment,
    service: Service,
  ) -> Result<Directory, Error> {
    let parent = deployment.parent()?;
    let (role, dir) = Deployment::directory(&parent, service);
    if self.roles.get(&service) != Some(&role) {
      return Err(Error::Incomplete);
    }
    dir.ok_or(Error::Incomplete)
  }

  /// 読取権や役割の実体が変わったときは、旧索引を引き継がない。
  pub fn changed_access(&self, previous: &Self) -> bool {
    if self.roles != previous.roles {
      return true;
    }
    let names: BTreeMap<_, _> = previous
      .segments
      .iter()
      .map(|s| ((s.position.target, s.position.generation), s))
      .collect();
    let old: BTreeMap<_, _> = previous
      .segments
      .iter()
      .filter_map(|s| Some((s.info?.id, s.info?)))
      .collect();
    self.segments.iter().any(|s| {
      let prior =
        names.get(&(s.position.target, s.position.generation));
      let denied = s.state == FileState::Unreadable;
      prior.is_some_and(|p| {
        (p.state == FileState::Unreadable) != denied
      }) || s.info.is_some_and(|i| {
        old.get(&i.id).is_some_and(|p| !p.same_access(i))
      })
    })
  }

  pub fn refresh(
    &mut self,
    previous: &mut Self,
    deployment: &Deployment,
    check: &impl Fn() -> Result<(), Error>,
  ) -> Result<BTreeMap<Target, Generation>, Error> {
    let mut old: BTreeMap<(Target, Identity), usize> = previous
      .segments
      .iter()
      .enumerate()
      .filter_map(|(i, s)| {
        Some(((s.position.target, s.info?.id), i))
      })
      .collect();
    let mut matches = Vec::new();
    for (index, segment) in self.segments.iter().enumerate() {
      check()?;
      if let Some(info) = segment.info
        && let Some(prior) =
          old.remove(&(segment.position.target, info.id))
      {
        let previous = &previous.segments[prior];
        if !info
          .unchanged(previous.info.ok_or(Error::Incomplete)?)
          || segment.position.generation
            != previous.position.generation
        {
          let dir = self.directory(
            deployment,
            segment.position.target.service,
          )?;
          segment.verify_previous(previous, &dir, check)?;
        }
        matches.push((index, prior));
      }
    }
    if !old.is_empty() {
      return Err(Error::Incomplete);
    }
    // 中断しても検査済みの旧カーソルを失わない。
    let mut rotated = BTreeMap::new();
    for (index, prior) in matches {
      let position = self.segments[index].position;
      let old = &mut previous.segments[prior];
      if old.position.generation == Generation::Active
        && position.generation != Generation::Active
      {
        rotated.insert(position.target, position.generation);
      }
      self.segments[index].continue_from(old);
    }
    Ok(rotated)
  }
}

/// 画面・通知・履歴を作った時点の読取対象。再確認では原本の内容を読まない。
#[derive(Clone)]
pub struct Access(Arc<Snapshot>);

struct Snapshot {
  deployment: Deployment,
  roles: BTreeMap<Service, Role>,
  files: Vec<(Target, Generation, Info)>,
  revoked: AtomicBool,
  lost: Arc<AtomicBool>,
}

impl Access {
  pub(crate) fn capture(
    deployment: &Deployment,
    inventory: &Inventory,
    previous: Option<&Self>,
  ) -> Self {
    let files = inventory
      .segments
      .iter()
      .filter_map(|s| {
        let info = s.info?;
        (s.start < s.position.byte
          || s.pending()
          || s.position.generation == Generation::Active)
          .then_some((
            s.position.target,
            s.position.generation,
            info,
          ))
      })
      .collect();
    Self(Arc::new(Snapshot {
      deployment: deployment.clone(),
      roles: inventory.roles.clone(),
      files,
      revoked: AtomicBool::new(false),
      lost: previous.map_or_else(
        || Arc::new(AtomicBool::new(false)),
        |a| a.0.lost.clone(),
      ),
    }))
  }

  pub(crate) fn lost(&self) -> bool {
    self.0.lost.load(Ordering::Acquire)
  }

  pub(crate) fn revoke(&self) {
    self.0.lost.store(true, Ordering::Release);
  }

  /// 失効を検出した値は、権限が戻っても再使用できない。
  pub fn current(&self) -> bool {
    if self.lost() || self.0.revoked.load(Ordering::Acquire) {
      return false;
    }
    if !self.0.current() {
      self.0.revoked.store(true, Ordering::Release);
    }
    !self.lost() && !self.0.revoked.load(Ordering::Acquire)
  }
}

impl Snapshot {
  fn current(&self) -> bool {
    let Ok(parent) = self.deployment.parent() else {
      self.lost.store(true, Ordering::Release);
      return false;
    };
    let mut dirs = BTreeMap::new();
    for (&service, &expected) in &self.roles {
      let (role, dir) = Deployment::directory(&parent, service);
      if role != expected {
        self.lost.store(true, Ordering::Release);
        return false;
      }
      if let Some(dir) = dir {
        dirs.insert(service, dir);
      }
    }
    self
      .files
      .iter()
      .all(|&(target, generation, expected)| {
        match dirs[&target.service]
          .open_log(target.file, generation)
        {
          Err(Failure::Unreadable) => {
            self.lost.store(true, Ordering::Release);
            false
          }
          Err(Failure::Missing) => false,
          Ok((_, info)) => {
            if expected.id == info.id
              && !expected.same_access(info)
            {
              self.lost.store(true, Ordering::Release);
            }
            expected.same_access(info)
              && (expected.unchanged(info)
                || generation == Generation::Active
                  && info.length > expected.length)
          }
        }
      })
  }
}
