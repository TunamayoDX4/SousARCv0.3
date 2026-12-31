use crate::{
  Access, Deployment, Error, Generation, MAX_BYTES, MAX_EVENTS,
  MAX_LINES, MAX_MEMORY, Query, Scope, Target,
  group::Group,
  inventory::{Inventory, Order},
  lines::{self, Frame},
  search::Filter,
};
use sousarc_log_schema::{
  Invalid, LogEventId, Projection, Record,
};
use std::{
  collections::{BTreeMap, BTreeSet},
  fs::File,
  ops::Range,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
  },
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
  Snapshot,
  Follow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stop {
  Complete,
  Waiting,
  Bytes,
  Lines,
  Events,
  Memory,
  Cancelled,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Position {
  pub target: Target,
  pub generation: Generation,
  /// 1 始まりの行番号。途中から読んだ場合は未確認。
  pub line: Option<u64>,
  /// 0 始まりの先頭バイト位置。
  pub byte: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IssueKind {
  Invalid(Invalid),
  Unfinished,
  OversizedUnfinished,
  Collision,
  Gap,
  OrderUnknown,
  Changed,
}

impl IssueKind {
  pub fn message(self) -> &'static str {
    match self {
      Self::Invalid(_) => "不正な行",
      Self::Unfinished => "未完",
      Self::OversizedUnfinished => "未完かつ行の上限超過",
      Self::Collision => "同一 ID の衝突",
      Self::Gap => "世代の欠落の可能性",
      Self::OrderUnknown => "世代の順序が未確認",
      Self::Changed => "実体の変更・欠落の可能性",
    }
  }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Issue {
  pub position: Position,
  pub reason: IssueKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileState {
  NotDeployed,
  Missing,
  Unreadable,
  Empty,
  Ready,
  Damaged,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Coverage {
  pub position: Position,
  pub state: FileState,
  /// 確定した走査範囲と未走査の範囲。保留行はまだ確定していない。
  pub scanned: Range<u64>,
  /// 直近走査で飛ばした先頭。未走査の保存世代では全体を示す。
  pub skipped: Option<Range<u64>>,
  pub remaining: Option<Range<u64>>,
  pub pending: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Progress {
  pub stop: Stop,
  pub files: Vec<Coverage>,
  pub issues: Vec<Issue>,
  pub issue_count: u64,
  /// 選択した期間内の有効行数。要約・再配送を含む。
  pub lines: u64,
  pub matches: usize,
  pub cursor: Option<Position>,
  pub evicted: u64,
  pub selection_lost: bool,
}

impl Progress {
  /// 全対象を検査できた空の結果か。未作成・破損・未走査を区別する。
  pub fn no_matches(&self) -> bool {
    self.matches == 0
      && self.stop == Stop::Complete
      && self.issue_count == 0
      && self.evicted == 0
      && self.files.iter().all(|f| {
        matches!(f.state, FileState::Ready | FileState::Empty)
          && f.skipped.is_none()
          && !f.pending
      })
  }
}

/// この区間の論理イベント。record は表示用に任意項目を除去した
/// 読取型であり、再シリアライズ用の原本には使えない。
pub struct Entry {
  pub record: Record,
  pub locations: Vec<Position>,
  pub incomplete: bool,
}

pub struct Page<'a> {
  pub rows: Vec<&'a Entry>,
  pub total: usize,
  pub selected: Option<LogEventId>,
}

#[derive(Clone, Copy)]
pub struct Limits {
  pub bytes: u64,
  pub lines: u64,
  pub events: usize,
  pub memory: usize,
}

impl Default for Limits {
  fn default() -> Self {
    Self {
      bytes: MAX_BYTES,
      lines: MAX_LINES,
      events: MAX_EVENTS,
      memory: MAX_MEMORY,
    }
  }
}

#[derive(Clone, Default)]
pub struct Interrupt(Arc<AtomicBool>);

impl Interrupt {
  pub fn cancel(&self) {
    self.0.store(true, Ordering::Relaxed);
  }

  pub(crate) fn check(&self) -> Result<(), Error> {
    if self.0.load(Ordering::Relaxed) {
      Err(Error::Cancelled)
    } else {
      Ok(())
    }
  }
}

#[derive(Default)]
struct Stored {
  group: Group,
  entry: Option<Entry>,
}

/// 表示項目、参照、索引、ページ用の参照、各行の位置の確保を保守的に見積もる。
/// 固定上限の区画一覧・診断・保留領域には別枠を確保する。
const EVENT_COST: usize = 4096;
const LOCATION_COST: usize = 128;
const RESERVED: usize = 16 << 20;

#[derive(Default)]
pub(crate) struct Window {
  rows: BTreeMap<LogEventId, Stored>,
  by_time:
    BTreeSet<(sousarc_log_schema::Timestamp, LogEventId)>,
  locations: usize,
  pub selected: Option<LogEventId>,
  pub history: Vec<LogEventId>,
  pub lost: bool,
  pub evicted: u64,
}

impl Window {
  pub fn entries(&self) -> impl Iterator<Item = &Entry> {
    self.rows.values().filter_map(|s| s.entry.as_ref())
  }

  pub fn get(&self, id: LogEventId) -> Option<&Entry> {
    self.rows.get(&id)?.entry.as_ref()
  }

  fn remove_selection(&mut self, id: LogEventId) {
    if self.selected == Some(id) {
      self.selected = None;
      self.lost = true;
    }
    self.history.retain(|&v| v != id);
  }

  fn evict(&mut self, incoming: &Record) -> bool {
    let Some(&(timestamp, id)) = self.by_time.first() else {
      return false;
    };
    if (incoming.timestamp, incoming.log_event_id)
      < (timestamp, id)
    {
      self.evicted += 1;
      return false;
    }
    if let Some(entry) =
      self.rows.remove(&id).and_then(|s| s.entry)
    {
      self.by_time.remove(&(timestamp, id));
      self.locations -= entry.locations.len();
      self.evicted += 1;
      self.remove_selection(id);
    }
    true
  }

  fn memory(&self) -> usize {
    RESERVED
      + self.rows.len() * EVENT_COST
      + self.locations * LOCATION_COST
  }

  fn add(
    &mut self,
    row: Record,
    position: Position,
  ) -> Result<bool, Error> {
    let id = row.log_event_id;
    let stored = self.rows.entry(id).or_default();
    if stored.group.conflict {
      return Ok(false);
    }
    stored.group.add(&row)?;
    if stored.group.conflict {
      if let Some(entry) = stored.entry.take() {
        self.by_time.remove(&(entry.record.timestamp, id));
        self.locations -= entry.locations.len();
      }
      self.remove_selection(id);
      return Ok(true);
    }
    let row = row.without_actor();
    let incomplete = stored.group.incomplete();
    self.by_time.insert((row.timestamp, id));
    let entry = stored.entry.get_or_insert_with(|| Entry {
      record: row.clone(),
      locations: Vec::new(),
      incomplete,
    });
    if row.projection == Projection::Full {
      entry.record = row;
    }
    entry.incomplete = incomplete;
    entry.locations.push(position);
    self.locations += 1;
    Ok(false)
  }
}

#[derive(Default)]
struct State {
  inventory: Inventory,
  recent: bool,
  navigation: Option<(LogEventId, Vec<LogEventId>)>,
  pub window: Window,
  issues: Vec<Issue>,
  issue_count: u64,
  lines: u64,
  stop: Option<Stop>,
}

impl State {
  fn restore(&mut self) {
    let Some((id, mut history)) = self.navigation.take() else {
      return;
    };
    let window = &mut self.window;
    if window.get(id).is_some() {
      window.selected = Some(id);
      history.retain(|&id| window.get(id).is_some());
      window.history = history;
    } else if self.stop == Some(Stop::Cancelled) {
      self.navigation = Some((id, history));
    } else {
      window.lost = true;
    }
  }

  fn rename(&mut self, rotated: &BTreeMap<Target, Generation>) {
    if rotated.is_empty() {
      return;
    }
    let update = |position: &mut Position| {
      if position.generation == Generation::Active
        && let Some(generation) = rotated.get(&position.target)
      {
        position.generation = *generation;
      }
    };
    for issue in &mut self.issues {
      update(&mut issue.position);
    }
    for stored in self.window.rows.values_mut() {
      if let Some(entry) = &mut stored.entry {
        for position in &mut entry.locations {
          update(position);
        }
      }
    }
  }

  fn issue(&mut self, position: Position, reason: IssueKind) {
    self.issue_count += 1;
    if self.issues.len() < MAX_EVENTS {
      self.issues.push(Issue { position, reason });
    }
  }
}

pub struct Reader {
  deployment: Deployment,
  access: Access,
  filter: Filter,
  order: Option<Box<Order>>,
  mode: Mode,
  limits: Limits,
  interrupt: Interrupt,
  state: State,
}

impl Reader {
  pub fn open(
    deployment: Deployment,
    query: Query,
    mode: Mode,
  ) -> Result<Self, Error> {
    let filter = Filter::new(query, &deployment)?;
    let inventory = Inventory::collect(
      &deployment,
      &filter.query,
      filter.query.scope,
      None,
      &|| Ok(()),
    )?;
    let access = Access::capture(&deployment, &inventory, None);
    Ok(Self {
      deployment,
      access,
      filter,
      order: None,
      mode,
      limits: Limits::default(),
      interrupt: Interrupt::default(),
      state: State::default(),
    })
  }

  /// 管理側の確定済み順序を渡す。固定名は含めず、対象の全保存世代を
  /// 古い順に列挙する。取得できないときは None を返す。
  pub fn with_order(
    mut self,
    order: impl Fn(Target) -> Option<Vec<Generation>>
    + Send
    + 'static,
  ) -> Self {
    self.order = Some(Box::new(order));
    self
  }

  /// 上限を下げる。最低1件分の索引と固定領域は必要。
  pub fn with_limits(
    mut self,
    limits: Limits,
  ) -> Result<Self, Error> {
    if limits.bytes == 0
      || limits.bytes > MAX_BYTES
      || limits.lines == 0
      || limits.lines > MAX_LINES
      || limits.events == 0
      || limits.events > MAX_EVENTS
      || limits.memory < RESERVED + EVENT_COST + LOCATION_COST
      || limits.memory > MAX_MEMORY
    {
      return Err(Error::Limit);
    }
    self.limits = limits;
    Ok(self)
  }

  pub fn interrupt(&self) -> Interrupt {
    self.interrupt.clone()
  }

  pub fn targets(&mut self) -> Result<Vec<Target>, Error> {
    self.check()?;
    Ok(self.deployment.targets().collect())
  }

  /// 画面に渡した値と一緒に保持して、再表示の直前に確認する。
  pub fn access(&self) -> Access {
    self.access.clone()
  }

  pub fn check(&mut self) -> Result<(), Error> {
    if !self.access.current() {
      self.access.revoke();
      self.state = State::default();
      return Err(Error::Incomplete);
    }
    Ok(())
  }

  /// 追従の開始・終了は新しい境界で走査し直す。残っている選択は ID で復元する。
  pub fn set_mode(
    &mut self,
    mode: Mode,
  ) -> Result<Progress, Error> {
    self.check()?;
    if self.mode == mode {
      return self.progress();
    }
    self.mode = mode;
    let window = &mut self.state.window;
    let navigation = window
      .selected
      .map(|id| (id, std::mem::take(&mut window.history)));
    self.state = State {
      navigation,
      ..State::default()
    };
    self.run(true)
  }

  /// 不正な検索式なら前回の結果と選択を維持する。
  pub fn search(
    &mut self,
    query: Query,
  ) -> Result<Progress, Error> {
    self.check()?;
    let filter = Filter::new(query, &self.deployment)?;
    let previous = &self.filter.query;
    let same = previous.sources == filter.query.sources
      && previous.services == filter.query.services
      && previous.files == filter.query.files
      && previous.period == filter.query.period
      && previous.scope == filter.query.scope;
    self.filter = filter;
    if same && self.state.stop.is_some() {
      self.progress()
    } else {
      self.scan()
    }
  }

  pub fn scan(&mut self) -> Result<Progress, Error> {
    if !self.state.inventory.segments.is_empty()
      && !self.access.current()
    {
      self.access.revoke();
    }
    self.state = State::default();
    self.run(true)
  }

  pub fn resume(&mut self) -> Result<Progress, Error> {
    self.interrupt.0.store(false, Ordering::Relaxed);
    if self.mode == Mode::Follow
      && self.state.stop == Some(Stop::Waiting)
    {
      return self.poll();
    }
    if self.state.inventory.segments.is_empty()
      || !self.access.current()
    {
      return self.scan();
    }
    // In follow mode an interval full of conflicted IDs has no visible
    // event to evict. Resume in a fresh interval and keep the deferred row.
    if matches!(
      self.state.stop,
      Some(Stop::Events | Stop::Memory)
    ) {
      let old = &self.state.window;
      self.state.window = Window {
        evicted: old.evicted + old.entries().count() as u64,
        lost: old.selected.is_some(),
        ..Window::default()
      };
    }
    self.run(false)
  }

  pub fn poll(&mut self) -> Result<Progress, Error> {
    if self.mode != Mode::Follow {
      return Err(Error::InvalidQuery);
    }
    if self.access.lost() {
      return self.scan();
    }
    self.run(
      self.state.stop == Some(Stop::Waiting)
        || self.state.inventory.segments.is_empty(),
    )
  }

  fn run(&mut self, refresh: bool) -> Result<Progress, Error> {
    let continuing = !self.state.inventory.segments.is_empty();
    let result = self.read(refresh);
    match result {
      Err(Error::Cancelled) => {
        self.state.stop = Some(Stop::Cancelled)
      }
      Err(error) => {
        self.access.revoke();
        self.state = State::default();
        return Err(error);
      }
      Ok(stop) => self.state.stop = Some(stop),
    }
    self.state.restore();
    if !self.state.inventory.segments.is_empty() {
      self.access = Access::capture(
        &self.deployment,
        &self.state.inventory,
        continuing.then_some(&self.access),
      );
    }
    self.report()
  }

  fn read(&mut self, refresh: bool) -> Result<Stop, Error> {
    let query = &self.filter.query;
    let check = || self.interrupt.check();
    let state = &mut self.state;
    if refresh {
      let scope = if state.inventory.segments.is_empty() {
        query.scope
      } else {
        Scope::All
      };
      let mut next = Inventory::collect(
        &self.deployment,
        query,
        scope,
        self.order.as_deref(),
        &check,
      )?;
      if !state.inventory.segments.is_empty()
        && (self.access.lost()
          || next.changed_access(&state.inventory))
      {
        self.access.revoke();
        *state = State::default();
        next = Inventory::collect(
          &self.deployment,
          query,
          query.scope,
          self.order.as_deref(),
          &check,
        )?;
        self.access =
          Access::capture(&self.deployment, &next, None);
      }
      if state.inventory.segments.is_empty() {
        state.recent = query.scope == Scope::Recent;
      } else {
        let rotated = next.refresh(
          &mut state.inventory,
          &self.deployment,
          &check,
        )?;
        state.rename(&rotated);
      }
      let known: BTreeSet<_> = state
        .inventory
        .segments
        .iter()
        .filter(|s| s.issue.is_some())
        .map(|s| (s.position.target, s.position.generation))
        .collect();
      for segment in &next.segments {
        if let Some(reason) = segment.issue
          && !known.contains(&(
            segment.position.target,
            segment.position.generation,
          ))
        {
          state.issue(segment.position, reason);
        }
      }
      state.inventory = next;
    }
    let options = ReadOptions {
      deployment: &self.deployment,
      query,
      mode: self.mode,
      limits: self.limits,
      interrupt: &self.interrupt,
    };
    if state.recent {
      let stop = read_recent(state, &options)?;
      if self.mode == Mode::Snapshot {
        return Ok(stop);
      }
      state.recent = false;
      for s in &mut state.inventory.segments {
        if s.position.generation != Generation::Active {
          s.tail = None;
        } else if s
          .tail
          .as_mut()
          .is_some_and(|tail| tail.freeze())
        {
          // 行の境界に届かなかった末尾を追記と結合してはならない。
          let mut partial = lines::Framer::at(s.position.byte);
          partial.discard_partial();
          s.frame = Some(Box::new(partial));
        }
      }
      return Ok(Stop::Waiting);
    }
    let mut budget = Budget::new(self.limits);
    for i in 0..state.inventory.segments.len() {
      check()?;
      if let Some(stop) =
        read_segment(state, i, &options, &mut budget)?
      {
        return Ok(stop);
      }
    }
    Ok(if self.mode == Mode::Follow {
      Stop::Waiting
    } else {
      Stop::Complete
    })
  }

  pub fn progress(&mut self) -> Result<Progress, Error> {
    self.check()?;
    self.report()
  }

  fn report(&mut self) -> Result<Progress, Error> {
    let filter = &self.filter;
    let mut files = Vec::new();
    let mut cursor = if self.state.recent {
      self
        .state
        .inventory
        .segments
        .iter()
        .rev()
        .find(|s| s.start > 0)
        .map(|s| Position {
          byte: s.start,
          line: None,
          ..s.position
        })
    } else {
      None
    };
    for segment in &self.state.inventory.segments {
      let position = segment.position;
      let end = segment.info.map_or(0, |i| i.length);
      if cursor.is_none() && segment.remaining() {
        cursor = Some(position);
      }
      files.push(Coverage {
        position,
        state: segment.state,
        scanned: segment.start..position.byte,
        skipped: (segment.start > 0)
          .then_some(0..segment.start),
        remaining: (position.byte < end)
          .then_some(position.byte..end),
        pending: segment.pending(),
      });
    }
    let result = Progress {
      stop: self.state.stop.unwrap_or(Stop::Cancelled),
      files,
      issues: self.state.issues.clone(),
      issue_count: self.state.issue_count,
      lines: self.state.lines,
      matches: self
        .state
        .window
        .entries()
        .filter(|e| filter.matches(&e.record))
        .count(),
      cursor,
      evicted: self.state.window.evicted,
      selection_lost: self.state.window.lost,
    };
    self.check()?;
    Ok(result)
  }

  pub fn page(
    &mut self,
    offset: usize,
    count: usize,
  ) -> Result<Page<'_>, Error> {
    self.check()?;
    let filter = &self.filter;
    let mut rows: Vec<_> = self
      .state
      .window
      .entries()
      .filter(|e| filter.matches(&e.record))
      .collect();
    rows.sort_by_key(|e| {
      (
        std::cmp::Reverse(e.record.timestamp),
        e.record.service,
        e.record.log_event_id,
      )
    });
    let total = rows.len();
    let ids: Vec<_> = rows
      .into_iter()
      .skip(offset)
      .take(count)
      .map(|e| e.record.log_event_id)
      .collect();
    self.check()?;
    let rows = ids
      .into_iter()
      .filter_map(|id| self.state.window.get(id))
      .collect();
    Ok(Page {
      rows,
      total,
      selected: self.state.window.selected,
    })
  }

  pub(crate) fn window(&self) -> &Window {
    &self.state.window
  }

  pub(crate) fn window_mut(&mut self) -> &mut Window {
    &mut self.state.window
  }

  pub(crate) fn checkpoint(&mut self) -> Result<(), Error> {
    self.check()?;
    self.interrupt.check()
  }
}

struct Budget {
  bytes: u64,
  lines: u64,
}

impl Budget {
  fn new(limits: Limits) -> Self {
    Self {
      bytes: limits.bytes,
      lines: limits.lines,
    }
  }

  fn check(&self) -> Option<Stop> {
    if self.bytes == 0 {
      Some(Stop::Bytes)
    } else if self.lines == 0 {
      Some(Stop::Lines)
    } else {
      None
    }
  }
}

struct ReadOptions<'a> {
  deployment: &'a Deployment,
  query: &'a Query,
  mode: Mode,
  limits: Limits,
  interrupt: &'a Interrupt,
}

impl ReadOptions<'_> {
  fn open(
    &self,
    inventory: &Inventory,
    index: usize,
  ) -> Result<(crate::files::Directory, File), Error> {
    let segment = &inventory.segments[index];
    let dir = inventory.directory(
      self.deployment,
      segment.position.target.service,
    )?;
    let file = segment.open(&dir)?;
    Ok((dir, file))
  }

  fn check(
    &self,
    dir: &crate::files::Directory,
    file: &File,
  ) -> Result<(), Error> {
    self.interrupt.check()?;
    if sousarc_log_access::Policy::from_dir(&dir.fd).ok()
      != Some(dir.policy)
    {
      return Err(Error::Incomplete);
    }
    dir
      .policy
      .check_file(file)
      .map_err(|_| Error::Incomplete)?;
    Ok(())
  }
}

impl State {
  fn accept(
    &mut self,
    index: usize,
    position: Position,
    value: Frame,
    options: &ReadOptions<'_>,
  ) -> Result<Option<(Stop, Box<Record>)>, Error> {
    let reason = match value {
      Frame::Row(row) => {
        if let Err(reason) = row.check_source(
          position.target.service,
          position.target.file.name(),
        ) {
          Some(IssueKind::Invalid(reason))
        } else if options.query.includes(&row) {
          let window = &mut self.window;
          let new =
            !window.rows.contains_key(&row.log_event_id);
          let cost =
            LOCATION_COST + if new { EVENT_COST } else { 0 };
          loop {
            let stop = if new
              && window.rows.len() >= options.limits.events
            {
              Stop::Events
            } else if window.memory() + cost
              > options.limits.memory
            {
              Stop::Memory
            } else {
              break;
            };
            if self.recent
              || options.mode == Mode::Snapshot
              || window.by_time.is_empty()
            {
              return Ok(Some((stop, row)));
            }
            if !window.evict(&row) {
              self.lines += 1;
              return Ok(None);
            }
          }
          self.lines += 1;
          window
            .add(*row, position)?
            .then_some(IssueKind::Collision)
        } else {
          None
        }
      }
      Frame::Bad(reason) => Some(reason),
      Frame::Pending | Frame::Partial(_) => {
        return Err(Error::Incomplete);
      }
    };
    if let Some(reason) = reason {
      self.inventory.segments[index].state = FileState::Damaged;
      self.issue(position, reason);
    }
    Ok(None)
  }
}

/// 各対象に枠を配り、短い対象の余りは次の周回で再配分する。
fn read_recent(
  state: &mut State,
  options: &ReadOptions<'_>,
) -> Result<Stop, Error> {
  let mut ranges: Vec<Range<usize>> = Vec::new();
  for (i, segment) in
    state.inventory.segments.iter().enumerate()
  {
    if i == 0
      || state.inventory.segments[i - 1].position.target
        != segment.position.target
    {
      ranges.push(i..i + 1);
    } else if let Some(range) = ranges.last_mut() {
      range.end += 1;
    }
  }
  let mut budget = Budget::new(options.limits);
  loop {
    ranges.retain(|r| {
      state.inventory.segments[r.clone()]
        .iter()
        .any(|s| s.start > 0)
    });
    if ranges.is_empty() {
      return Ok(Stop::Complete);
    }
    let count = ranges.len();
    for (n, range) in ranges.iter().enumerate() {
      options.interrupt.check()?;
      let remaining = count - n;
      let events =
        options.limits.events - state.window.rows.len();
      if events == 0 {
        return Ok(Stop::Events);
      }
      if let Some(stop) = budget.check() {
        return Ok(stop);
      }
      let limit =
        state.window.rows.len() + events.div_ceil(remaining);
      let mut share = Budget {
        bytes: budget.bytes.div_ceil(remaining as u64),
        lines: budget.lines.div_ceil(remaining as u64),
      };
      let before = (share.bytes, share.lines);
      for index in range.clone().rev() {
        if share.check().is_some()
          || state.window.rows.len() >= limit
        {
          break;
        }
        if state.inventory.segments[index].start == 0 {
          continue;
        }
        if let Some(stop) =
          read_tail(state, index, options, &mut share, limit)?
        {
          return Ok(stop);
        }
      }
      budget.bytes -= before.0 - share.bytes;
      budget.lines -= before.1 - share.lines;
    }
  }
}

fn read_tail(
  state: &mut State,
  index: usize,
  options: &ReadOptions<'_>,
  budget: &mut Budget,
  limit: usize,
) -> Result<Option<Stop>, Error> {
  let (dir, file) = options.open(&state.inventory, index)?;
  let check = || options.check(&dir, &file);
  let segment = &mut state.inventory.segments[index];
  let live = options.mode == Mode::Follow
    && segment.position.generation == Generation::Active;
  let mut tail = segment.tail.take().unwrap_or_else(|| {
    Box::new(lines::Tail::new(segment.start))
  });
  let mut block = [0; lines::BUFFER];
  let mut buffered = 0;
  let result = (|| {
    while tail.start > 0
      && budget.check().is_none()
      && state.window.rows.len() < limit
    {
      options.interrupt.check()?;
      let offset = tail.offset;
      let value = tail.next(
        &file,
        &mut block,
        &mut buffered,
        budget.bytes,
        &check,
        live,
      )?;
      budget.bytes -= offset - tail.offset;
      match value {
        Frame::Pending => break,
        Frame::Partial(frame) => {
          let segment = &mut state.inventory.segments[index];
          segment.frame = Some(frame);
          segment.position.byte = tail.offset;
        }
        value => {
          let position = Position {
            byte: tail.offset,
            line: (tail.offset == 0).then_some(1),
            ..state.inventory.segments[index].position
          };
          if let Some((stop, row)) =
            state.accept(index, position, value, options)?
          {
            tail.defer(row);
            return Ok(Some(stop));
          }
          budget.lines -= 1;
        }
      }
      tail.start = tail.offset;
      state.inventory.segments[index].start = tail.start;
    }
    Ok(None)
  })();
  if live || tail.start > 0 {
    state.inventory.segments[index].tail = Some(tail);
  }
  result
}

fn read_segment(
  state: &mut State,
  index: usize,
  options: &ReadOptions<'_>,
  budget: &mut Budget,
) -> Result<Option<Stop>, Error> {
  let segment = &state.inventory.segments[index];
  let Some(info) = segment.info else {
    return Ok(None);
  };
  let live = options.mode == Mode::Follow
    && segment.position.generation == Generation::Active;
  if !segment.remaining() && (live || !segment.pending()) {
    return Ok(None);
  }
  if let Some(stop) = budget.check() {
    return Ok(Some(stop));
  }
  let (dir, file) = options.open(&state.inventory, index)?;
  let byte = segment.position.byte;
  let mut frame = state.inventory.segments[index]
    .frame
    .take()
    .unwrap_or_else(|| Box::new(lines::Framer::at(byte)));
  let result = (|| {
    let end = info
      .length
      .min(frame.consumed.saturating_add(budget.bytes));
    let mut input = lines::buffer(&file, frame.consumed, end)
      .map_err(|_| Error::Incomplete)?;
    while frame.consumed < info.length
      || frame.deferred()
      || (!live && frame.pending())
    {
      if let Some(stop) = budget.check() {
        return Ok(Some(stop));
      }
      let position = state.inventory.segments[index].position;
      let start = frame.consumed;
      options.interrupt.check()?;
      let mut value =
        frame.next(&mut input, budget.bytes, &|| {
          options.check(&dir, &file)
        })?;
      budget.bytes -= frame.consumed - start;
      if matches!(value, Frame::Pending) {
        if frame.consumed < info.length {
          if budget.bytes == 0 {
            return Ok(Some(Stop::Bytes));
          }
          return Err(Error::Incomplete);
        }
        if live {
          break;
        }
        value = frame.finish(false);
      }
      if let Some((stop, row)) =
        state.accept(index, position, value, options)?
      {
        frame.defer(row);
        return Ok(Some(stop));
      }
      let segment = &mut state.inventory.segments[index];
      segment.position.line = position.line.map(|n| n + 1);
      segment.position.byte = frame.consumed;
      budget.lines -= 1;
    }
    Ok(None)
  })();
  if live || frame.consumed < info.length || frame.pending() {
    state.inventory.segments[index].frame = Some(frame);
  }
  result
}
