use crate::*;
use std::{num::NonZeroU16, time::Duration};

/// For a second pass only. The caller must have validated every
/// original and must verify equality of the bytes across both
/// passes. A link's ID is never a substitute for the outer ID.
#[cfg(any(
  feature = "authority-audit",
  all(feature = "log-view", target_os = "linux")
))]
pub(crate) fn reread_event_id(
  line: &[u8],
) -> Result<LogEventId, Code> {
  #[derive(serde::Deserialize)]
  struct IdentityOnly {
    log_event_id: LogEventId,
  }
  serde_json::from_slice::<IdentityOnly>(line)
    .map(|row| row.log_event_id)
    .map_err(|_| Code::LogInvalid)
}

/// A reference is minted only after a sink or transactional
/// reservation has accepted the event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EventRef(LogEventId);

impl EventRef {
  pub fn id(self) -> LogEventId {
    self.0
  }
}

#[derive(Default, Clone)]
pub struct RefSet(Vec<Link>);

impl RefSet {
  /// Stable priority order. Keep the highest priority eight.
  pub fn add(&mut self, relation: Relation, event: EventRef) {
    let link = Link {
      relation,
      log_event_id: event.0,
    };
    if !self.0.contains(&link) {
      let index =
        self.0.partition_point(|l| l.relation <= relation);
      if index < MAX_REFS {
        self.0.insert(index, link);
        self.0.truncate(MAX_REFS);
      }
    }
  }

  pub fn links(&self) -> &[Link] {
    &self.0
  }
}

/// Only fixed vocabulary and typed measurements. No generic
/// formatting, raw IDs or serde input from callers.
#[must_use]
pub struct LogWrapper {
  ctx: LogContext,
  event: Event,
  level: Level,
  stage: Option<Stage>,
  code: Option<Code>,
  outcome: Option<Outcome>,
  operation: Option<Operation>,
  connection: Option<Connection>,
  driver: Option<Driver>,
  method: Option<Method>,
  route: Option<Route>,
  status: Option<http::StatusCode>,
  duration: Option<Duration>,
  count: Option<u32>,
  attempt: Option<NonZeroU16>,
  refs: RefSet,
}

impl LogContext {
  pub fn event(
    &self,
    event: Event,
    level: Level,
  ) -> LogWrapper {
    LogWrapper {
      ctx: self.clone(),
      event,
      level,
      stage: None,
      code: None,
      outcome: None,
      operation: None,
      connection: None,
      driver: None,
      method: None,
      route: None,
      status: None,
      duration: None,
      count: None,
      attempt: None,
      refs: RefSet::default(),
    }
  }
}

macro_rules! setters {
  ($($field:ident:$ty:ty,)+) => {
    $(
      pub fn $field(mut self,value:$ty)->Self{
        self.$field=Some(value);
        self
      }
    )+
  };
}

impl LogWrapper {
  setters! {
    stage:Stage,code:Code,outcome:Outcome,operation:Operation,
    connection:Connection,driver:Driver,method:Method,
    route:Route,status:http::StatusCode,duration:Duration,
    count:u32,attempt:NonZeroU16,
  }

  pub fn reference(
    mut self,
    relation: Relation,
    event: EventRef,
  ) -> Self {
    self.refs.add(relation, event);
    self
  }

  pub fn refs(mut self, refs: RefSet) -> Self {
    self.refs = refs;
    self
  }

  pub fn emit(self) -> Result<EventRef, EmitFailure> {
    emit(self)
  }

  pub async fn observe(self) -> Result<EventRef, EmitFailure> {
    observe(self).await
  }

  // A maintenance run must have both boundaries even when the
  // application threshold suppresses ordinary INFO events.
  fn required_maintenance_boundary(&self) -> bool {
    self.ctx.service() == Service::Authority
      && self.event == Event::JobRun
      && self.level == Level::Info
      && matches!(
        self.operation,
        Some(Operation::AdminSeed | Operation::AdminReindex)
      )
      && matches!(
        (self.stage, self.outcome),
        (Some(Stage::Start), None)
          | (Some(Stage::Stop), Some(Outcome::Success))
      )
  }

  /// Fill the fixed, privileged columns only inside this crate.
  /// Validate again before encoding or durable reservation.
  pub(crate) fn build(self) -> Result<Record, EmitFailure> {
    let ctx = &self.ctx;
    let category = self.event.category(ctx.service());
    if ctx.is_restricted()
      || (category == Category::Db && ctx.suppresses_db())
      || current_restricted(category)
    {
      return Err(EmitFailure::Restricted);
    }
    if !ctx.logger.settings().enabled(category, self.level)
      && !self.required_maintenance_boundary()
    {
      return Err(EmitFailure::Disabled);
    }
    let mut row = Record::new(
      Timestamp::now().map_err(|_| EmitFailure::Invalid)?,
      ctx.service(),
      self.level,
      self.event,
      random_id::<16, _>()?,
      ctx.trace,
      ctx.span,
    );
    row.parent_span_id = ctx.parent;
    row.connection_id = self.connection.map(Connection::id);
    row.stage = self.stage;
    row.code = self.code;
    row.outcome = self.outcome;
    row.operation = self.operation;
    row.method = self.method;
    row.route = self.route;
    row.status = self.status.map(|s| s.as_u16());
    row.duration_ms = self.duration.map(|d| {
      d.as_millis().min(u128::from(MAX_DURATION_MS)) as u64
    });
    row.driver = self.driver;
    row.count = self.count;
    row.attempt = self.attempt.map(NonZeroU16::get);
    row.refs = (!self.refs.0.is_empty()).then_some(self.refs.0);
    Ok(row)
  }

  fn prepare(self) -> Result<(Logger, Prepared), EmitFailure> {
    let logger = self.ctx.logger.clone();
    let item = self
      .build()
      .and_then(Prepared::from_record)
      .inspect_err(|e| {
        if !matches!(
          e,
          EmitFailure::Disabled | EmitFailure::Restricted
        ) {
          diagnose(
            LogWrapperDiagnostic::new(e.code())
              .service(logger.service()),
          );
        }
      })?;
    Ok((logger, item))
  }
}

// Re-check at the point of emission even if a wrapper was
// prepared before entering a protected task-local scope.
fn current_restricted(category: Category) -> bool {
  LogContext::current().is_some_and(|c| {
    c.is_restricted()
      || (category == Category::Db && c.suppresses_db())
  })
}

#[derive(Clone)]
pub struct Prepared(Arc<Encoded>, Option<Timestamp>);

struct Encoded {
  row: Record,
  full: Vec<u8>,
  summary: Option<Vec<u8>>,
}

/// The last write boundary accepts only an encoded projection of a
/// validated record. Keep the file classification and bytes inseparable.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[derive(Clone, Copy)]
pub(crate) struct LogLine<'a> {
  destination: crate::writer::Destination,
  bytes: &'a [u8],
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl<'a> LogLine<'a> {
  pub(crate) fn destination(
    self,
  ) -> crate::writer::Destination {
    self.destination
  }

  pub(crate) fn bytes(self) -> &'a [u8] {
    self.bytes
  }

  #[cfg(all(test, unix))]
  pub(crate) fn fixture(
    destination: crate::writer::Destination,
    bytes: &'a [u8],
  ) -> Self {
    Self { destination, bytes }
  }
}

impl Prepared {
  #[cfg(any(
    target_os = "linux",
    target_os = "macos",
    windows
  ))]
  pub(crate) fn lines(
    &self,
  ) -> impl Iterator<Item = LogLine<'_>> {
    use crate::writer::Destination;
    std::iter::once(LogLine {
      destination: Destination::Full(self.record().category),
      bytes: self.full(),
    })
    .chain(self.summary().map(|bytes| LogLine {
      destination: Destination::Error,
      bytes,
    }))
  }

  pub(crate) fn from_record(
    row: Record,
  ) -> Result<Self, EmitFailure> {
    if row.projection != Projection::Full {
      return Err(EmitFailure::Invalid);
    }
    let full =
      row.to_line().map_err(|_| EmitFailure::Invalid)?;
    let summary = row
      .summary()
      .map(|r| r.to_line())
      .transpose()
      .map_err(|_| EmitFailure::Invalid)?;
    Ok(Self(Arc::new(Encoded { row, full, summary }), None))
  }

  // A reservation can predate a reduction in audit_days. The writer
  // must honor that earlier deadline without changing the JSONL bytes.
  #[cfg(feature = "authority-audit")]
  pub(crate) fn retain_until(
    mut self,
    deadline: Timestamp,
  ) -> Self {
    self.1 = Some(deadline);
    self
  }

  pub(crate) fn audit_deadline(&self) -> Option<Timestamp> {
    self.1
  }

  pub fn record(&self) -> &Record {
    &self.0.row
  }
  pub fn full(&self) -> &[u8] {
    &self.0.full
  }
  pub fn summary(&self) -> Option<&[u8]> {
    self.0.summary.as_deref()
  }
  pub fn encoded_len(&self) -> usize {
    self.full().len() + self.summary().map_or(0, <[u8]>::len)
  }
  pub(crate) fn event_ref(&self) -> EventRef {
    EventRef(self.0.row.log_event_id)
  }
}

pub fn emit(
  wrapper: LogWrapper,
) -> Result<EventRef, EmitFailure> {
  let (logger, item) = wrapper.prepare()?;
  let reference = item.event_ref();
  logger.0.sink.try_submit(item)?;
  Ok(reference)
}

pub async fn observe(
  wrapper: LogWrapper,
) -> Result<EventRef, EmitFailure> {
  let (logger, item) = wrapper.prepare()?;
  let reference = item.event_ref();
  if item.record().category.is_audit() {
    logger.0.sink.submit_audit(item).await?;
  } else {
    logger.0.sink.try_submit(item)?;
  }
  Ok(reference)
}
