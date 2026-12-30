use crate::{
  Error, Generation, Grant, MAX_BYTES, MAX_EVENTS, MAX_LINES,
  MAX_MEMORY, Publication, Query, Target,
  group::Group,
  inventory::{self, Segment},
  lines::{self, Frame},
  search::{Filter, visible},
};
use sousarc_log_schema::{
  Invalid, LogEventId, Projection, Record,
};
use std::{
  collections::{BTreeMap, BTreeSet},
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
  /// 1 始まりの行番号と 0 始まりの先頭バイト位置。
  pub line: u64,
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
  pub remaining: Option<Range<u64>>,
  pub pending: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Progress {
  pub stop: Stop,
  pub files: Vec<Coverage>,
  pub issues: Vec<Issue>,
  pub issue_count: u64,
  /// 許可範囲内の有効行数。要約・再配送を含む。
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

/// 表示項目、参照、索引、ページ用の参照、複写位置の確保を保守的に見積もる。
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
    grant: &Grant,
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
    let row = visible(row, grant.fields.as_ref());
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
  segments: Vec<Segment>,
  publication: Publication,
  navigation: Option<(LogEventId, Vec<LogEventId>)>,
  pub window: Window,
  issues: Vec<Issue>,
  issue_count: u64,
  lines: u64,
  stop: Option<Stop>,
}

impl State {
  fn reset(&mut self) {
    let navigation = self.navigation.take().or_else(|| {
      self.window.selected.map(|id| {
        (id, std::mem::take(&mut self.window.history))
      })
    });
    *self = Self {
      navigation,
      ..Self::default()
    };
  }

  fn restore(&mut self) {
    let Some((id, mut history)) = self.navigation.take() else {
      return;
    };
    let window = &mut self.window;
    if window.get(id).is_some() {
      window.selected = Some(id);
      history.retain(|&id| window.get(id).is_some());
      window.history = history;
    } else if self
      .segments
      .iter()
      .any(|s| s.state == FileState::Missing)
      || self.stop == Some(Stop::Cancelled)
    {
      // 公開撤去から次の公開まで、選択候補の ID だけを保持する。
      // 再度読めた行だけを選択・履歴に戻す。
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

type Order = dyn Fn(Target) -> Option<Vec<Generation>> + Send;

pub struct Reader {
  authorize: Box<dyn Fn() -> Option<Grant> + Send>,
  grant: Option<Grant>,
  filter: Option<Filter>,
  order: Option<Box<Order>>,
  mode: Mode,
  limits: Limits,
  interrupt: Interrupt,
  state: State,
}

impl Reader {
  /// 読取前に管理者の許可を確認する。実際の開閉は scan 時に行う。
  pub fn open(
    authorize: impl Fn() -> Option<Grant> + Send + 'static,
    query: Query,
    mode: Mode,
  ) -> Result<Self, Error> {
    let grant = authorize().ok_or(Error::Denied)?;
    grant.validate()?;
    let filter = Filter::new(query, &grant)?;
    Ok(Self {
      authorize: Box::new(authorize),
      grant: Some(grant),
      filter: Some(filter),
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
    Ok(self.grant()?.targets().collect())
  }

  /// 追従の開始・終了は新しい境界で走査し直す。残っている選択は ID で復元する。
  pub fn set_mode(
    &mut self,
    mode: Mode,
  ) -> Result<Progress, Error> {
    self.authorize()?;
    if self.mode == mode {
      return self.progress();
    }
    self.mode = mode;
    self.state.reset();
    self.run(true)
  }

  pub(crate) fn grant(&self) -> Result<&Grant, Error> {
    self.grant.as_ref().ok_or(Error::Revoked)
  }

  fn filter(&self) -> Result<&Filter, Error> {
    self.filter.as_ref().ok_or(Error::Revoked)
  }

  fn revoke(&mut self) {
    self.state = State::default();
    self.grant = None;
    self.filter = None;
    self.order = None;
  }

  pub fn check(&mut self) -> Result<(), Error> {
    self.authorize()?;
    if !self.state.publication.current() {
      self.advance(true)?;
    }
    Ok(())
  }

  /// 表示用に複製した行・詳細・経過を再検証するための公開範囲。
  pub fn publication(&self) -> Publication {
    self.state.publication.clone()
  }

  fn authorize(&mut self) -> Result<(), Error> {
    if self
      .grant()?
      .verify((self.authorize)().as_ref())
      .is_err()
    {
      self.revoke();
      return Err(Error::Revoked);
    }
    Ok(())
  }

  /// 不正な検索式なら前回の結果と選択を維持する。
  /// 入力や期間を変えた場合だけ走査し直す。
  pub fn search(
    &mut self,
    query: Query,
  ) -> Result<Progress, Error> {
    self.authorize()?;
    let filter = Filter::new(query, self.grant()?)?;
    let previous = &self.filter()?.query;
    let same = previous.sources == filter.query.sources
      && previous.services == filter.query.services
      && previous.files == filter.query.files
      && previous.period == filter.query.period;
    self.filter = Some(filter);
    if same && self.state.stop.is_some() {
      self.progress()
    } else {
      self.scan()
    }
  }

  pub fn scan(&mut self) -> Result<Progress, Error> {
    self.authorize()?;
    self.state = State::default();
    self.run(true)
  }

  pub fn resume(&mut self) -> Result<Progress, Error> {
    self.authorize()?;
    self.interrupt.0.store(false, Ordering::Relaxed);
    if matches!(
      self.state.stop,
      Some(Stop::Events | Stop::Memory)
    ) && self.mode == Mode::Snapshot
    {
      let old = &self.state.window;
      self.state.window = Window {
        evicted: old.evicted + old.entries().count() as u64,
        lost: old.selected.is_some(),
        ..Window::default()
      };
    }
    let refresh = self.state.segments.is_empty()
      || self.state.segments.iter().any(|s| s.managed)
      || (self.mode == Mode::Follow
        && self.state.stop == Some(Stop::Cancelled)
        && !self.state.segments.iter().any(Segment::remaining));
    self.run(refresh)
  }

  pub fn poll(&mut self) -> Result<Progress, Error> {
    self.authorize()?;
    if self.mode != Mode::Follow {
      return Err(Error::InvalidQuery);
    }
    self.run(
      self.state.stop == Some(Stop::Waiting)
        || self.state.segments.is_empty()
        || self.state.segments.iter().any(|s| s.managed),
    )
  }

  fn run(&mut self, refresh: bool) -> Result<Progress, Error> {
    self.advance(refresh)?;
    self.report()
  }

  fn advance(&mut self, refresh: bool) -> Result<(), Error> {
    let refresh = refresh || !self.state.publication.current();
    let result = self.read(refresh);
    match result {
      Err(Error::Revoked) => {
        self.revoke();
        return Err(Error::Revoked);
      }
      Err(Error::Cancelled) => {
        self.state.stop = Some(Stop::Cancelled)
      }
      Err(Error::Incomplete) => {
        // 実体が変わったら保留を別の実体に連結せず、古い索引も破棄する。
        let position = self
          .state
          .segments
          .iter()
          .find(|s| s.remaining())
          .or_else(|| self.state.segments.first())
          .map(|s| s.position);
        self.state.reset();
        if let Some(position) = position {
          self.state.issue(position, IssueKind::Changed);
        }
        return Err(Error::Incomplete);
      }
      Err(error) => {
        self.state.reset();
        return Err(error);
      }
      Ok(stop) => self.state.stop = Some(stop),
    }
    self.state.restore();
    self.validate()
  }

  fn validate(&mut self) -> Result<(), Error> {
    self.authorize()?;
    if !self.state.publication.current() {
      self.state.reset();
      return Err(Error::Incomplete);
    }
    Ok(())
  }

  fn read(&mut self, refresh: bool) -> Result<Stop, Error> {
    let grant = self.grant.as_ref().ok_or(Error::Revoked)?;
    let query =
      &self.filter.as_ref().ok_or(Error::Revoked)?.query;
    let check = || {
      grant.verify((self.authorize)().as_ref())?;
      self.interrupt.check()
    };
    let state = &mut self.state;
    if refresh {
      let (publication, mut pinned) =
        Publication::capture(grant, query)?;
      if !publication.covers(&state.publication) {
        state.reset();
      }
      let mut segments = Vec::new();
      let mut identities = BTreeSet::new();
      for source in &grant.sources {
        for target in
          source.targets().filter(|&t| query.selects(t))
        {
          check()?;
          let order =
            self.order.as_ref().and_then(|f| f(target));
          let next = inventory::inventory(
            source,
            target,
            order,
            &publication,
            pinned.remove(&target),
            check,
          )?;
          if segments.len() + next.len() > 16_384 {
            return Err(Error::Limit);
          }
          if next
            .iter()
            .filter_map(|s| s.info)
            .any(|info| !identities.insert(info.id))
          {
            return Err(Error::Incomplete);
          }
          segments.extend(next);
        }
      }
      if !state.segments.is_empty() {
        let rotated = inventory::refresh(
          &mut segments,
          &mut state.segments,
          grant,
          check,
        )?;
        state.rename(&rotated);
      }
      let known: BTreeSet<_> = state
        .segments
        .iter()
        .filter(|s| s.issue.is_some())
        .map(|s| (s.position.target, s.position.generation))
        .collect();
      for segment in &segments {
        if let Some(reason) = segment.issue
          && !known.contains(&(
            segment.position.target,
            segment.position.generation,
          ))
        {
          state.issue(segment.position, reason);
        }
      }
      state.publication = publication;
      state.segments = segments;
    }
    let mut budget = Budget {
      bytes: self.limits.bytes,
      lines: self.limits.lines,
      pinned: state
        .segments
        .iter()
        .filter(|s| s.handle.is_some())
        .count(),
    };
    let options = ReadOptions {
      grant,
      query,
      mode: self.mode,
      limits: self.limits,
      check: &check,
    };
    for i in 0..state.segments.len() {
      check()?;
      let target = state.segments[i].position.target;
      let source = grant
        .sources
        .iter()
        .find(|s| s.targets().any(|t| t == target))
        .ok_or(Error::Denied)?;
      if let Some(stop) =
        read_segment(state, i, source, &options, &mut budget)?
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
    let filter = self.filter()?;
    let mut files = Vec::new();
    let mut cursor = None;
    for segment in &self.state.segments {
      let position = segment.position;
      let end = segment.info.map_or(0, |i| i.length);
      if cursor.is_none() && segment.remaining() {
        cursor = Some(position);
      }
      files.push(Coverage {
        position,
        state: segment.state,
        scanned: 0..position.byte,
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
    self.validate()?;
    Ok(result)
  }

  pub fn page(
    &mut self,
    offset: usize,
    count: usize,
  ) -> Result<Page<'_>, Error> {
    self.check()?;
    let filter = self.filter()?;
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
    self.validate()?;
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
    self.validate()?;
    self.interrupt.check()
  }
}

struct Budget {
  bytes: u64,
  lines: u64,
  pinned: usize,
}

impl Budget {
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
  grant: &'a Grant,
  query: &'a Query,
  mode: Mode,
  limits: Limits,
  check: &'a dyn Fn() -> Result<(), Error>,
}

fn read_segment(
  state: &mut State,
  i: usize,
  source: &crate::Source,
  options: &ReadOptions<'_>,
  budget: &mut Budget,
) -> Result<Option<Stop>, Error> {
  let ReadOptions {
    grant,
    query,
    mode,
    limits,
    check,
  } = *options;
  // 再オープン用の枠を一つ残す。64本目の追従も区画の識別と
  // 読取済みプレフィックスの照合は必要なので、次回の走査で開き直す。
  let segment = &mut state.segments[i];
  let pin = !segment.managed
    && (budget.pinned < crate::MAX_FILES - 1
      || segment.handle.is_some());
  let Some(info) = segment.info else {
    return Ok(None);
  };
  let live = mode == Mode::Follow
    && segment.position.generation == Generation::Active;
  if !segment.remaining() && (live || !segment.pending()) {
    if !live || segment.managed {
      segment.handle = None;
    }
    return Ok(None);
  }
  if segment.handle.is_some() {
    budget.pinned -= 1;
  }
  let mut file = segment.open(source, &check)?;
  let offset = segment.consumed();
  let frame =
    segment.frame.get_or_insert_with(Default::default);
  let end =
    info.length.min(offset.saturating_add(budget.bytes));
  let mut input = lines::buffer(&mut file, offset, end)
    .map_err(|_| Error::Incomplete)?;
  while frame.consumed < info.length
    || frame.deferred()
    || (!live && frame.pending())
  {
    if let Some(stop) = budget.check() {
      return Ok(Some(stop));
    }
    let position = segment.position;
    let start = frame.consumed;
    let mut value =
      frame.next(&mut input, budget.bytes, check)?;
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
    let reason = match value {
      Frame::Row(row) => {
        if source.publication.is_some()
          && (row.actor_hash.is_some() || row.key_id.is_some())
        {
          return Err(Error::Revoked);
        }
        if let Err(reason) = row.check_source(
          position.target.service,
          position.target.file.name(),
        ) {
          Some(IssueKind::Invalid(reason))
        } else if query.includes(grant, &row) {
          let window = &mut state.window;
          let cost =
            if window.rows.contains_key(&row.log_event_id) {
              LOCATION_COST
            } else {
              EVENT_COST + LOCATION_COST
            };
          loop {
            let stop = if window.rows.len() >= limits.events
              && !window.rows.contains_key(&row.log_event_id)
            {
              Stop::Events
            } else if window.memory() + cost > limits.memory {
              Stop::Memory
            } else {
              break;
            };
            if mode == Mode::Snapshot
              || window.by_time.is_empty()
            {
              frame.defer(row);
              return Ok(Some(stop));
            }
            if !window.evict(&row) {
              break;
            }
          }
          state.lines += 1;
          if window.memory() + cost > limits.memory
            || (window.rows.len() >= limits.events
              && !window.rows.contains_key(&row.log_event_id))
          {
            None
          } else {
            window
              .add(*row, position, grant)?
              .then_some(IssueKind::Collision)
          }
        } else {
          None
        }
      }
      Frame::Bad(reason) => Some(reason),
      Frame::Pending => return Err(Error::Incomplete),
    };
    if let Some(reason) = reason {
      segment.state = FileState::Damaged;
      state.issue_count += 1;
      if state.issues.len() < MAX_EVENTS {
        state.issues.push(Issue { position, reason });
      }
    }
    segment.position.line += 1;
    segment.position.byte = frame.consumed;
    budget.lines -= 1;
  }
  drop(input);
  if live && pin {
    segment.handle = Some(file);
    budget.pinned += 1;
  } else if !live {
    segment.frame = None;
  }
  Ok(None)
}
