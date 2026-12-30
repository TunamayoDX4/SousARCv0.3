//! Typed event emission. Application data, preformatted
//! messages and records obtained by reading a log cannot be
//! converted to a LogWrapper.
//!
//! ```compile_fail,E0308
//! sousarc_logging::emit("private");
//! ```
//! ```compile_fail,E0308
//! struct User { key: String }
//! fn log(user: User) { sousarc_logging::emit(user); }
//! ```
//! ```compile_fail,E0308
//! fn log(row: sousarc_logging::Record) {
//!   sousarc_logging::emit(row);
//! }
//! ```
//! ```compile_fail,E0308
//! sousarc_logging::diagnose(std::io::Error::other("private"));
//! ```
//! ```compile_fail
//! let _ = sousarc_logging::LogWrapper {};
//! ```

#[cfg(feature = "authority-audit")]
pub mod audit;
mod context;
mod diagnostic;
mod record;
pub mod storage;
pub mod subscriber;
pub mod writer;

pub use context::*;
pub use diagnostic::*;
pub use record::*;
pub use sousarc_log_schema::*;

use std::sync::{Arc, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmitFailure {
  Disabled,
  Restricted,
  Random,
  Invalid,
  Full,
  Closed,
  Io,
  Timeout,
}

impl EmitFailure {
  pub const fn code(self) -> Code {
    match self {
      Self::Random => Code::RngFailure,
      Self::Full => Code::LogQueueFull,
      Self::Io | Self::Closed => Code::LogIo,
      Self::Timeout => Code::StopTimeout,
      Self::Invalid | Self::Disabled | Self::Restricted => {
        Code::LogInvalid
      }
    }
  }
}

impl std::fmt::Display for EmitFailure {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.write_str(self.code().as_str())
  }
}
impl std::error::Error for EmitFailure {}

/// Implemented by the single writer and by test captures.
/// Submission and durable acknowledgement are distinct.
#[async_trait::async_trait]
pub trait Sink: Send + Sync + 'static {
  fn try_submit(
    &self,
    item: Prepared,
  ) -> Result<(), EmitFailure>;

  /// Non-reserved audit observations may wait at most 100 ms.
  async fn submit_audit(
    &self,
    item: Prepared,
  ) -> Result<(), EmitFailure> {
    self.try_submit(item)
  }

  /// Must confirm *both* destinations with sync_all.
  async fn deliver(
    &self,
    _item: Prepared,
  ) -> Result<(), EmitFailure> {
    Err(EmitFailure::Closed)
  }
}

#[derive(Clone)]
pub struct Logger(Arc<Inner>);
struct Inner {
  service: Service,
  settings: LoggingSettings,
  sink: Arc<dyn Sink>,
  recovery_failed: std::sync::atomic::AtomicBool,
}

static GLOBAL: OnceLock<Logger> = OnceLock::new();

impl Logger {
  pub fn new(
    service: Service,
    settings: LoggingSettings,
    sink: Arc<dyn Sink>,
  ) -> Result<Self, EmitFailure> {
    settings
      .validate(service)
      .map_err(|_| EmitFailure::Invalid)?;
    Ok(Self(Arc::new(Inner {
      service,
      settings,
      sink,
      recovery_failed: false.into(),
    })))
  }

  /// Installed by the binary once. Use explicit scopes in tests.
  pub fn install(&self) -> Result<(), EmitFailure> {
    GLOBAL
      .set(self.clone())
      .map_err(|_| EmitFailure::Invalid)
  }
  pub fn global() -> Option<Self> {
    GLOBAL.get().cloned()
  }
  pub fn service(&self) -> Service {
    self.0.service
  }
  pub fn settings(&self) -> &LoggingSettings {
    &self.0.settings
  }

  /// Release only a coarse indicator from an unrelated
  /// periodic job, never a per-request error or count.
  pub fn flush_recovery_failures(&self) {
    use std::sync::atomic::Ordering::Relaxed;
    if self.0.recovery_failed.swap(false, Relaxed)
      && self
        .root()
        .and_then(|ctx| {
          emit(
            ctx
              .event(Event::JobRun, Level::Warn)
              .operation(Operation::AuthRecoverySummary)
              .outcome(Outcome::Failure)
              .code(Code::AuthUnavailable),
          )
        })
        .is_err()
    {
      self.0.recovery_failed.store(true, Relaxed);
    }
  }

  #[cfg(feature = "authority-audit")]
  pub(crate) async fn deliver(
    &self,
    item: Prepared,
  ) -> Result<(), EmitFailure> {
    if self.service() != Service::Authority
      || item.record().service != Service::Authority
      || !item.record().category.is_audit()
    {
      return Err(EmitFailure::Invalid);
    }
    self.0.sink.deliver(item).await
  }
}
