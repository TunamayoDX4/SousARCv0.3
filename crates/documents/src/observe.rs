//! Fixed business classifications for the document handlers.
use axum::{
  extract::{Request, State},
  http::StatusCode,
  middleware::Next,
  response::Response,
};
use sousarc_logging::{
  Code, Event, Level, LogContext, Logger, Operation, Outcome,
  Stage,
};
use std::{future::Future, time::Instant};

#[cfg(test)]
pub(crate) mod tests;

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

pub(crate) async fn independent<T>(
  work: impl Future<Output = T>,
) -> T {
  match Logger::global().and_then(|logger| logger.root().ok()) {
    Some(ctx) => ctx.scope(work).await,
    None => work.await,
  }
}

pub(crate) fn resource(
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

pub(crate) fn success(op: Operation, stage: Stage) {
  resource(op, stage, Level::Info, Outcome::Success, None);
}

pub(crate) fn retry(op: Operation) {
  resource(
    op,
    Stage::Retry,
    Level::Debug,
    Outcome::Denied,
    Some(Code::DbNotApplied),
  );
}

pub(crate) async fn access(outcome: Outcome) {
  let Some(ctx) = LogContext::current() else {
    return;
  };
  let (level, code) = match outcome {
    Outcome::Success => (Level::Info, None),
    Outcome::Denied => (Level::Info, Some(Code::AuthRejected)),
    Outcome::Failure | Outcome::Unknown => {
      (Level::Error, Some(Code::AuthUnavailable))
    }
  };
  let mut event = ctx
    .event(Event::SecurityOperation, level)
    .operation(Operation::AccessCheck)
    .stage(Stage::Verify)
    .outcome(outcome);
  if let Some(code) = code {
    event = event.code(code);
  }
  let _ = event.observe().await;
}

pub(crate) async fn rejected(
  op: Operation,
  stage: Stage,
  status: StatusCode,
) {
  let (level, outcome, code) = match status {
    StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
      return access(Outcome::Denied).await;
    }
    StatusCode::CONFLICT => {
      (Level::Info, Outcome::Denied, Code::ResourceConflict)
    }
    StatusCode::PAYLOAD_TOO_LARGE
    | StatusCode::TOO_MANY_REQUESTS => {
      (Level::Info, Outcome::Denied, Code::LimitExceeded)
    }
    StatusCode::GATEWAY_TIMEOUT => {
      (Level::Warn, Outcome::Failure, Code::ClientTimeout)
    }
    status if status.is_client_error() => {
      (Level::Info, Outcome::Denied, Code::Http4xx)
    }
    _ => (Level::Error, Outcome::Failure, Code::UnknownFailure),
  };
  resource(op, stage, level, outcome, Some(code));
}

// Only read projections and validation failures are classified here. Mutations
// report their successes at the actual commit, including detached tasks.
#[derive(Clone, Copy)]
pub(crate) struct Read(pub Operation, pub Stage);

#[derive(Clone)]
pub(crate) struct Partial;

pub(crate) async fn read(
  State(Read(op, stage)): State<Read>,
  request: Request,
  next: Next,
) -> Response {
  let response = next.run(request).await;
  let status = response.status();
  if status.is_success() {
    let (level, stage, code) =
      if response.extensions().get::<Partial>().is_some() {
        (
          Level::Warn,
          Stage::Incomplete,
          Some(Code::PartialResult),
        )
      } else if op == Operation::DocumentExport {
        (Level::Info, stage, None)
      } else {
        (Level::Debug, stage, None)
      };
    resource(op, stage, level, Outcome::Success, code);
  } else if status != StatusCode::METHOD_NOT_ALLOWED {
    rejected(op, stage, status).await;
  }
  response
}

pub(crate) async fn mutation(
  State(op): State<Operation>,
  request: Request,
  next: Next,
) -> Response {
  let response = next.run(request).await;
  let status = response.status();
  if !status.is_success()
    && status != StatusCode::METHOD_NOT_ALLOWED
  {
    rejected(op, Stage::Verify, status).await;
  }
  response
}

pub(crate) fn job(
  op: Operation,
  stage: Stage,
  level: Level,
  outcome: Outcome,
  code: Option<Code>,
  start: Instant,
  count: u32,
) {
  let Some(ctx) = LogContext::current() else {
    return;
  };
  let mut event = ctx
    .event(Event::JobRun, level)
    .operation(op)
    .stage(stage)
    .outcome(outcome)
    .duration(start.elapsed())
    .count(count);
  if let Some(code) = code {
    event = event.code(code);
  }
  let _ = event.emit();
}
