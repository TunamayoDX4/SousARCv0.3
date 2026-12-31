use crate::{Error, ImageReadError};
use sousarc_logging::{
  Code, Event, Level, LogContext, Logger, Operation, Outcome,
  Stage,
};
use std::{future::Future, time::Instant};

// Tokio does not inherit task-local context on a blocking worker. The
// scoped future runs the synchronous closure to completion on its first poll.
pub(crate) fn spawn_blocking<T: Send + 'static>(
  work: impl FnOnce() -> T + Send + 'static,
) -> tokio::task::JoinHandle<T> {
  let child = LogContext::current()
    .map(|ctx| ctx.child().unwrap_or_else(|_| ctx.restrict()));
  tokio::task::spawn_blocking(move || match child {
    Some(ctx) => tokio::runtime::Handle::current()
      .block_on(ctx.scope(async move { work() })),
    None => work(),
  })
}

pub(super) async fn job<T>(work: impl Future<Output = T>) -> T {
  match Logger::global().and_then(|logger| logger.root().ok()) {
    Some(ctx) => ctx.scope(work).await,
    None => work.await,
  }
}

pub(super) fn resource(
  op: Operation,
  stage: Stage,
  level: Level,
  outcome: Outcome,
  code: Option<Code>,
) {
  let Some(ctx) = LogContext::current() else {
    return;
  };
  let mut event = ctx
    .event(Event::ResourceOperation, level)
    .operation(op)
    .stage(stage)
    .outcome(outcome);
  if let Some(code) = code {
    event = event.code(code);
  }
  let _ = event.emit();
}

pub(super) fn success(op: Operation, stage: Stage) {
  resource(op, stage, Level::Info, Outcome::Success, None);
}

pub(super) fn rejected(
  op: Operation,
  stage: Stage,
  error: &Error,
) {
  let (level, outcome, code) = match error {
    Error::Invalid | Error::Image => {
      (Level::Info, Outcome::Denied, Code::Http4xx)
    }
    Error::TooLarge | Error::Quota => {
      (Level::Info, Outcome::Denied, Code::LimitExceeded)
    }
    Error::Duplicate | Error::Conflict => {
      (Level::Info, Outcome::Denied, Code::ResourceConflict)
    }
    Error::NotFound => {
      (Level::Info, Outcome::Denied, Code::AssetNotFound)
    }
    Error::Internal(_) => {
      (Level::Error, Outcome::Failure, Code::UnknownFailure)
    }
  };
  resource(op, stage, level, outcome, Some(code));
}

pub(super) fn read_error(
  error: &ImageReadError,
) -> (Outcome, Code) {
  match error {
    ImageReadError::NotFound => {
      (Outcome::Denied, Code::AssetNotFound)
    }
    ImageReadError::TooLarge => {
      (Outcome::Denied, Code::LimitExceeded)
    }
    ImageReadError::Conversion => {
      (Outcome::Failure, Code::InvalidResponse)
    }
    ImageReadError::Unavailable(_) => {
      (Outcome::Failure, Code::StorageFailed)
    }
  }
}

pub(super) fn cleanup(
  stage: Stage,
  outcome: Outcome,
  code: Option<Code>,
) {
  let Some(ctx) = LogContext::current() else {
    return;
  };
  let level = match outcome {
    Outcome::Failure | Outcome::Unknown => Level::Warn,
    Outcome::Denied => Level::Debug,
    Outcome::Success => Level::Info,
  };
  let mut event = ctx
    .event(Event::JobRun, level)
    .operation(Operation::ImagesCleanup)
    .stage(stage)
    .outcome(outcome);
  if let Some(code) = code {
    event = event.code(code);
  }
  let _ = event.emit();
}

pub(super) fn recovery(
  start: Instant,
  completed: u32,
  partial: bool,
  failed: bool,
) {
  let Some(ctx) = LogContext::current() else {
    return;
  };
  let (stage, level, outcome, code) = if failed {
    (
      Stage::Read,
      Level::Warn,
      Outcome::Failure,
      Some(Code::JobFailed),
    )
  } else if partial {
    (
      Stage::Incomplete,
      Level::Warn,
      Outcome::Failure,
      Some(Code::PartialResult),
    )
  } else if completed == 0 {
    (Stage::Unchanged, Level::Debug, Outcome::Success, None)
  } else {
    (Stage::Recover, Level::Info, Outcome::Success, None)
  };
  let mut event = ctx
    .event(Event::JobRun, level)
    .operation(Operation::ImagesRecover)
    .stage(stage)
    .outcome(outcome)
    .duration(start.elapsed())
    .count(completed);
  if let Some(code) = code {
    event = event.code(code);
  }
  let _ = event.emit();
}
