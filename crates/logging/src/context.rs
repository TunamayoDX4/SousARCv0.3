use crate::*;
use http::{HeaderMap, HeaderValue};
use std::{future::Future, str::FromStr};

pub const TRACE_HEADER: &str = "x-sousarc-trace-id";
pub const PARENT_HEADER: &str = "x-sousarc-parent-span-id";
pub const REQUEST_HEADER: &str = "x-request-id";

/// Strip the whole multimap entry before a trust boundary.
pub fn strip_trace_headers(headers: &mut HeaderMap) {
  for name in [
    TRACE_HEADER,
    PARENT_HEADER,
    REQUEST_HEADER,
    "traceparent",
    "tracestate",
    "baggage",
  ] {
    headers.remove(name);
  }
}

fn single<T: FromStr>(
  headers: &HeaderMap,
  key: &'static str,
) -> Option<T> {
  let mut values = headers.get_all(key).iter();
  let value = values.next()?;
  if values.next().is_some() {
    return None;
  }
  value.to_str().ok()?.parse().ok()
}

pub(crate) fn random_id<const N: usize, T: FromStr>()
-> Result<T, EmitFailure> {
  const HEX: &[u8; 16] = b"0123456789abcdef";
  let mut bytes = [0u8; N];
  getrandom::fill(&mut bytes)
    .map_err(|_| EmitFailure::Random)?;
  let mut hex = String::with_capacity(2 * N);
  for b in bytes {
    hex.push(HEX[usize::from(b >> 4)] as char);
    hex.push(HEX[usize::from(b & 15)] as char);
  }
  hex.parse().map_err(|_| EmitFailure::Random)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Connection(ConnectionId);
impl Connection {
  pub fn new() -> Result<Self, EmitFailure> {
    random_id::<16, _>().map(Self)
  }
  pub fn id(self) -> ConnectionId {
    self.0
  }
}

tokio::task_local! {
  static CURRENT:LogContext;
}

/// A request/job-local context. No mutable current identity,
/// history of preceding events, or untrusted request values.
#[derive(Clone)]
pub struct LogContext {
  pub(crate) logger: Logger,
  pub(crate) trace: TraceId,
  pub(crate) span: SpanId,
  pub(crate) parent: Option<SpanId>,
  // A local child also has a parent. Only the HTTP boundary can vouch
  // for a trace received from Content over a verified connection.
  from_content: bool,
  restricted: bool,
  quiet_db: bool,
}

impl Logger {
  pub fn root(&self) -> Result<LogContext, EmitFailure> {
    Ok(LogContext {
      logger: self.clone(),
      trace: random_id::<16, _>()?,
      span: random_id::<8, _>()?,
      parent: None,
      from_content: false,
      restricted: false,
      quiet_db: false,
    })
  }

  /// Only after Content's peer certificate was verified.
  /// Bad/duplicate IDs discard the *pair*, not the request.
  pub fn from_verified_peer(
    &self,
    headers: &HeaderMap,
  ) -> Result<LogContext, EmitFailure> {
    let mut ctx = self.root()?;
    if self.service() == Service::Authority
      && let (Some(trace), Some(span)) = (
        single(headers, TRACE_HEADER),
        single(headers, PARENT_HEADER),
      )
      && ctx.span != span
    {
      ctx.trace = trace;
      ctx.parent = Some(span);
      ctx.from_content = true;
    }
    Ok(ctx)
  }

  /// Use before extracting any request data. Recovery never
  /// inherits the sender's identifiers and emits just one row.
  pub async fn recovery(
    &self,
    op: Operation,
  ) -> Result<LogContext, EmitFailure> {
    if !op.is_recovery_entry() {
      return Err(EmitFailure::Invalid);
    }
    let ctx = self.root()?;
    let _ = observe(
      ctx
        .event(Event::SecurityOperation, Level::Info)
        .operation(op)
        .stage(Stage::Start)
        .outcome(Outcome::Unknown),
    )
    .await;
    Ok(ctx.restrict())
  }
}

impl LogContext {
  pub fn logger(&self) -> &Logger {
    &self.logger
  }
  pub fn service(&self) -> Service {
    self.logger.service()
  }
  pub fn trace_id(&self) -> TraceId {
    self.trace
  }
  /// A public error page may show the same ID as Content's response
  /// header. Never show a fallback trace created by Authority.
  pub fn inquiry_id(&self) -> Option<TraceId> {
    (!self.restricted
      && !CURRENT
        .try_with(Self::is_restricted)
        .unwrap_or_default()
      && (self.service() == Service::Content
        || self.from_content))
      .then_some(self.trace)
  }
  pub fn span_id(&self) -> SpanId {
    self.span
  }
  pub fn parent_span_id(&self) -> Option<SpanId> {
    self.parent
  }
  pub fn is_restricted(&self) -> bool {
    self.restricted
  }
  pub fn suppresses_db(&self) -> bool {
    self.restricted || self.quiet_db
  }
  pub fn restrict(mut self) -> Self {
    self.restricted = true;
    self
  }
  pub fn quiet_db(mut self) -> Self {
    self.quiet_db = true;
    self
  }

  pub fn recovery_failed(&self) {
    if self.restricted {
      self
        .logger
        .0
        .recovery_failed
        .store(true, std::sync::atomic::Ordering::Relaxed);
    }
  }

  /// No implicit generation. An uninstrumented library or
  /// background job must not accidentally acquire a user scope.
  pub fn current() -> Option<Self> {
    CURRENT.try_with(Clone::clone).ok()
  }

  pub fn current_or_root() -> Option<Self> {
    Self::current().or_else(|| Logger::global()?.root().ok())
  }

  pub fn child(&self) -> Result<Self, EmitFailure> {
    Ok(Self {
      span: random_id::<8, _>()?,
      parent: Some(self.span),
      ..self.clone()
    })
  }

  /// Scope the synchronous poll of a response body. The
  /// request future may already have completed.
  pub fn sync_scope<T>(&self, f: impl FnOnce() -> T) -> T {
    let mut ctx = self.clone();
    ctx.inherit_privacy();
    CURRENT.sync_scope(ctx, f)
  }

  fn inherit_privacy(&mut self) {
    let _ = CURRENT.try_with(|parent| {
      self.restricted |= parent.restricted;
      self.quiet_db |= parent.quiet_db;
    });
  }

  #[tracing::instrument(target = "sousarc::scope", skip_all)]
  pub async fn scope<F: Future>(
    mut self,
    future: F,
  ) -> F::Output {
    self.inherit_privacy();
    CURRENT.scope(self, future).await
  }

  /// Wrap the future *before* tokio::spawn. A task-local does
  /// not automatically travel with a spawned future.
  pub fn bind<F: Future>(
    future: F,
  ) -> impl Future<Output = F::Output> {
    let ctx = Self::current()
      .map(|c| c.child().unwrap_or_else(|_| c.restrict()));
    async move {
      match ctx {
        Some(ctx) => ctx.scope(future).await,
        None => future.await,
      }
    }
  }

  /// Inject only on the internal HTTPS request, after the
  /// forwardable headers have been selected.
  pub fn inject(&self, headers: &mut HeaderMap) {
    strip_trace_headers(headers);
    if self.service() == Service::Content
      && !self.is_restricted()
      && !CURRENT
        .try_with(Self::is_restricted)
        .unwrap_or_default()
      && let (Ok(trace), Ok(span)) = (
        HeaderValue::from_str(self.trace.as_str()),
        HeaderValue::from_str(self.span.as_str()),
      )
    {
      headers.insert(TRACE_HEADER, trace);
      headers.insert(PARENT_HEADER, span);
    }
  }

  /// Only for non-cacheable, non-redirect API responses.
  pub fn inquiry_header(&self, headers: &mut HeaderMap) {
    strip_trace_headers(headers);
    if self.service() == Service::Content
      && let Some(trace) = self.inquiry_id()
      && let Ok(id) = HeaderValue::from_str(trace.as_str())
    {
      headers.insert(REQUEST_HEADER, id);
    }
  }
}
