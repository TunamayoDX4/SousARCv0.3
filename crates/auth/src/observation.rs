//! Authentication decisions and the Authority transaction boundary.
use crate::{
  Auth, User,
  router::{Error, Result},
};
use axum::{
  extract::{FromRequestParts, Request, State},
  http::{StatusCode, request::Parts},
  middleware::{Next, from_fn_with_state},
  response::{IntoResponse, Response},
  routing::MethodRouter,
};
use sousarc_logging::{
  Code, Event, Level, LogContext, Logger, Operation, Outcome,
  RefSet, Relation, Service, Stage,
  audit::{AuditHandle, Change, Commit, VerifiedUser},
};
use sousarc_store::Batch;
use std::{
  convert::Infallible,
  future::Future,
  sync::{Arc, Mutex},
  time::Instant,
};
use tokio::sync::Semaphore;

// The shutdown barrier acquires every permit after request intake stops.
const COMMIT_SLOTS: u32 = 1 << 20;

pub(crate) enum Audit {
  Unavailable,
  #[cfg(test)]
  UnmeasuredTest,
  Enabled {
    logger: Logger,
    handle: AuditHandle,
    pending: Arc<Semaphore>,
  },
}

impl Audit {
  pub fn new(
    store: &sousarc_store::SharedStore,
    logger: Logger,
    handle: AuditHandle,
  ) -> anyhow::Result<Self> {
    anyhow::ensure!(
      logger.service() == Service::Authority
        && handle.belongs_to(store, &logger),
      "inconsistent audit service"
    );
    Ok(Self::Enabled {
      logger,
      handle,
      pending: Arc::new(Semaphore::new(COMMIT_SLOTS as usize)),
    })
  }
}

#[derive(Clone, Copy)]
struct Decision {
  level: Level,
  outcome: Outcome,
  code: Option<Code>,
}

impl Decision {
  const SUCCESS: Self = Self {
    level: Level::Info,
    outcome: Outcome::Success,
    code: None,
  };

  fn denied(code: Code) -> Self {
    Self {
      level: if code == Code::RateLimited {
        Level::Warn
      } else {
        Level::Info
      },
      outcome: Outcome::Denied,
      code: Some(code),
    }
  }

  fn failed(code: Code) -> Self {
    Self {
      level: Level::Error,
      outcome: Outcome::Failure,
      code: Some(code),
    }
  }

  fn unknown(code: Code) -> Self {
    Self {
      level: Level::Error,
      outcome: Outcome::Unknown,
      code: Some(code),
    }
  }

  fn auth(error: Error) -> Self {
    match error {
      Error::RateLimited(_) => Self::denied(Code::RateLimited),
      Error::Unavailable => Self::failed(Code::AuthUnavailable),
      Error::Unknown => Self::unknown(Code::DbResultUnknown),
      Error::InvalidProof | Error::Unauthenticated => {
        Self::denied(Code::AuthDenied)
      }
      _ => Self::denied(Code::AuthRejected),
    }
  }

  fn oauth(error: crate::oauth::Error) -> Self {
    match error {
      crate::oauth::Error::RedirectMismatch => {
        Self::denied(Code::OauthRedirectMismatch)
      }
      crate::oauth::Error::ClientAuth(reason) => {
        Self::denied(reason.code())
      }
      crate::oauth::Error::Busy => {
        Self::denied(Code::RateLimited)
      }
      crate::oauth::Error::Service => {
        Self::failed(Code::AuthUnavailable)
      }
      crate::oauth::Error::Unknown => {
        Self::unknown(Code::DbResultUnknown)
      }
      crate::oauth::Error::Grant
      | crate::oauth::Error::Login => {
        Self::denied(Code::AuthDenied)
      }
      _ => Self::denied(Code::AuthRejected),
    }
  }

  fn access(status: StatusCode) -> Self {
    match status {
      StatusCode::TOO_MANY_REQUESTS => {
        Self::denied(Code::RateLimited)
      }
      StatusCode::UNAUTHORIZED => {
        Self::denied(Code::AuthDenied)
      }
      s if s.is_server_error() => {
        Self::failed(Code::AuthUnavailable)
      }
      _ => Self::denied(Code::AuthRejected),
    }
  }
}

// Only fixed operation labels and accepted event references travel
// with the request. No identity, proof, token or response is retained.
struct StateOfCall {
  operation: Operation,
  stage: Option<Stage>,
  refs: RefSet,
  fixed: Option<Decision>,
  complete: bool,
}

struct Call {
  ctx: LogContext,
  state: Mutex<StateOfCall>,
}

#[derive(Clone)]
pub(crate) struct Attempt(Arc<Call>);

impl Call {
  fn update<T>(
    &self,
    f: impl FnOnce(&mut StateOfCall) -> T,
  ) -> T {
    f(&mut self.state.lock().unwrap_or_else(|e| e.into_inner()))
  }

  fn finish(
    &self,
    decision: Decision,
  ) -> Option<sousarc_logging::LogWrapper> {
    self.update(|state| {
      if state.complete {
        return None;
      }
      state.complete = true;
      let decision = match (state.fixed, decision.outcome) {
        (Some(fixed), Outcome::Success | Outcome::Denied) => {
          fixed
        }
        (Some(fixed), _)
          if fixed.outcome == Outcome::Failure =>
        {
          fixed
        }
        _ => decision,
      };
      if self.ctx.is_restricted() {
        if decision.outcome == Outcome::Failure
          || decision.outcome == Outcome::Unknown
        {
          self.ctx.recovery_failed();
        }
        return None;
      }
      let op = state.operation;
      let event = if op.is_account() {
        Event::AccountOperation
      } else if op.is_security() {
        Event::SecurityOperation
      } else {
        // Public settings, session checks and OAuth metadata are reads,
        // including when invoked outside the authentication router.
        Event::ResourceOperation
      };
      // A signed-out browser routinely checks its session. The HTTP
      // boundary already records the 401. Keep the detailed decision
      // opt-in, without hiding a rate limit or a failed store read.
      let level = if event == Event::ResourceOperation
        && (decision.outcome == Outcome::Success
          || (op == Operation::AuthMe
            && decision.code == Some(Code::AuthDenied)))
      {
        Level::Debug
      } else {
        decision.level
      };
      let mut row = self
        .ctx
        .event(event, level)
        .operation(op)
        .outcome(decision.outcome)
        .refs(std::mem::take(&mut state.refs));
      if let Some(stage) = state.stage {
        row = row.stage(stage);
      }
      if let Some(code) = decision.code {
        row = row.code(code);
      }
      Some(row)
    })
  }
}

impl Drop for Call {
  fn drop(&mut self) {
    // A submitted write owns another reference until its result is known.
    // Cancellation before submission is a separate, unconfirmed decision.
    if let Some(row) =
      self.finish(Decision::unknown(Code::ClientDisconnected))
      && let Ok(runtime) = tokio::runtime::Handle::try_current()
    {
      runtime.spawn(LogContext::bind(async move {
        let _ = row.observe().await;
      }));
    }
  }
}

impl Attempt {
  fn new(ctx: LogContext, operation: Operation) -> Self {
    Self(Arc::new(Call {
      ctx,
      state: Mutex::new(StateOfCall {
        operation,
        stage: None,
        refs: RefSet::default(),
        fixed: None,
        complete: false,
      }),
    }))
  }

  async fn finish(&self, decision: Decision) {
    if let Some(row) = self.0.finish(decision) {
      let _ = row.observe().await;
    }
  }

  fn committed(
    &self,
    op: Operation,
    reference: Option<sousarc_logging::EventRef>,
  ) {
    self.0.update(|state| {
      if op == Operation::OauthReuse {
        state.fixed =
          Some(Decision::denied(Code::ReplayDetected));
        if let Some(reference) = reference {
          state.refs.add(Relation::CausedBy, reference);
        }
      } else {
        state.complete = true;
      }
    });
  }
}

impl Auth {
  fn context(&self) -> Result<Option<LogContext>> {
    let Audit::Enabled { logger, .. } = &self.0.audit else {
      return Ok(None);
    };
    if let Some(ctx) = LogContext::current() {
      return Ok(Some(ctx));
    }
    logger.root().map(Some).map_err(|_| Error::Unavailable)
  }

  pub(crate) fn classify(&self, op: Operation) {
    if let Some(attempt) = &self.1 {
      attempt.0.update(|state| state.operation = op);
    }
  }

  pub(crate) fn stage(&self, stage: Stage) {
    if let Some(attempt) = &self.1 {
      attempt.0.update(|state| state.stage = Some(stage));
    }
  }

  pub(crate) fn denied(&self) {
    if let Some(attempt) = &self.1 {
      attempt.0.update(|state| {
        state.fixed = Some(Decision::denied(Code::AuthRejected))
      });
    }
  }

  pub(crate) fn replay(&self) {
    if let Some(attempt) = &self.1 {
      attempt.0.update(|state| {
        state.fixed =
          Some(Decision::denied(Code::ReplayDetected))
      });
    }
  }

  pub(crate) fn retry(&self) {
    if let Some(attempt) = &self.1 {
      attempt.0.update(|state| {
        state.stage = None;
        let row: sousarc_logging::LogWrapper = attempt
          .0
          .ctx
          .event(Event::JobRun, Level::Debug)
          .operation(Operation::Auth)
          .stage(Stage::Retry)
          .code(Code::DbNotApplied)
          .outcome(Outcome::Failure);
        if let Ok(reference) = sousarc_logging::emit(row) {
          state.refs.add(Relation::RetryOf, reference);
        }
      });
    }
  }

  // Public authorization helpers can also run outside the auth routers.
  pub(crate) async fn access<T>(
    &self,
    op: Operation,
    check: impl AsyncFnOnce(
      &Auth,
    )
      -> std::result::Result<T, StatusCode>,
  ) -> std::result::Result<T, StatusCode> {
    let ctx = self
      .context()
      .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let Some(ctx) = ctx else {
      return check(self).await;
    };
    let attempt = Attempt::new(ctx.clone(), op);
    let scoped = Self(self.0.clone(), Some(attempt.clone()));
    let result = ctx.scope(check(&scoped)).await;
    let decision = match &result {
      Ok(_) => Decision::SUCCESS,
      Err(status) => Decision::access(*status),
    };
    attempt.finish(decision).await;
    result
  }

  /// Wait after the server stops accepting requests and before
  /// draining the audit queue and shutting down the store.
  pub async fn wait_for_commits(&self) {
    if let Audit::Enabled { pending, .. } = &self.0.audit {
      let _guard = pending.acquire_many(COMMIT_SLOTS).await;
    }
  }
}

/// Install on each method before extracting headers, forms or JSON.
pub(crate) fn route<S: Clone + Send + Sync + 'static>(
  auth: &Auth,
  op: Operation,
  method: MethodRouter<S>,
) -> MethodRouter<S> {
  method.route_layer(from_fn_with_state(
    (auth.clone(), op),
    observe,
  ))
}

async fn observe(
  State((auth, op)): State<(Auth, Operation)>,
  mut request: Request,
  next: Next,
) -> Response {
  let Audit::Enabled { logger, .. } = &auth.0.audit else {
    return next.run(request).await;
  };
  let ctx = match LogContext::current() {
    Some(ctx)
      if !op.is_recovery_entry() || ctx.is_restricted() =>
    {
      ctx
    }
    _ if op.is_recovery_entry() => {
      match logger.recovery(op).await {
        Ok(ctx) => ctx,
        Err(_) => return Error::Unavailable.into_response(),
      }
    }
    _ => match logger.root() {
      Ok(ctx) => ctx,
      Err(_) => return Error::Unavailable.into_response(),
    },
  };
  let attempt = Attempt::new(ctx.clone(), op);
  request.extensions_mut().insert(attempt.clone());
  let mut response = ctx.scope(next.run(request)).await;
  let decision = if let Some(error) =
    response.extensions_mut().remove::<Error>()
  {
    Decision::auth(error)
  } else if let Some(error) = response
    .extensions_mut()
    .remove::<crate::oauth::Error>()
  {
    Decision::oauth(error)
  } else if response.status().is_client_error()
    || response.status().is_server_error()
  {
    // Extractor rejections, missing targets and stale cursors.
    Decision::access(response.status())
  } else {
    Decision::SUCCESS
  };
  attempt.finish(decision).await;
  response
}

pub(crate) struct RequestAuth(pub Auth);

impl FromRequestParts<Auth> for RequestAuth {
  type Rejection = Infallible;
  async fn from_request_parts(
    parts: &mut Parts,
    auth: &Auth,
  ) -> std::result::Result<Self, Infallible> {
    Ok(Self(Auth(
      auth.0.clone(),
      parts.extensions.get::<Attempt>().cloned(),
    )))
  }
}

pub(crate) async fn job<E>(
  op: Operation,
  work: impl Future<Output = std::result::Result<Stage, E>>,
) -> std::result::Result<(), E> {
  let child =
    LogContext::current().and_then(|ctx| ctx.child().ok());
  let run = async {
    let mut job = Work::start(op, Stage::Read);
    match work.await {
      Ok(stage) => {
        job.stage(stage);
        if stage == Stage::Retry {
          job.denied(Code::DbNotApplied);
        } else {
          job.success();
        }
        Ok(())
      }
      Err(error) => {
        job.failed(Code::JobFailed);
        Err(error)
      }
    }
  };
  match child {
    Some(ctx) => ctx.scope(run).await,
    None => run.await,
  }
}

pub(crate) async fn quiet<T>(
  work: impl Future<Output = T>,
) -> T {
  match LogContext::current() {
    Some(ctx) => ctx.quiet_db().scope(work).await,
    None => work.await,
  }
}

fn verified(user: &User) -> Result<VerifiedUser> {
  let key = uuid::Uuid::parse_str(&user.key)
    .map_err(|_| Error::Unavailable)?;
  VerifiedUser::new(key).map_err(|_| Error::Unavailable)
}

enum Mutation {
  Register(VerifiedUser, String),
  Grant(Operation, VerifiedUser),
  Revoke(Operation, Option<VerifiedUser>),
  Token(Operation),
}

impl Mutation {
  fn change(&self) -> (Operation, Change<'_>) {
    match self {
      Self::Register(user, login) => (
        Operation::AccountCreate,
        Change::Register(*user, login),
      ),
      Self::Grant(op, user) => (*op, Change::Grant(*op, *user)),
      Self::Revoke(op, user) => {
        (*op, Change::Revoke(*op, *user))
      }
      Self::Token(op) => (*op, Change::Token(*op)),
    }
  }
}

impl Auth {
  pub(crate) async fn grant(
    &self,
    batch: Batch,
    expires: u64,
    op: Operation,
    user: &User,
  ) -> Result<bool> {
    self
      .commit_audited(
        batch,
        Some(expires),
        Mutation::Grant(op, verified(user)?),
        None,
      )
      .await
  }

  pub(crate) async fn register(
    &self,
    batch: Batch,
    expires: u64,
    user: &User,
  ) -> Result<bool> {
    self
      .commit_audited(
        batch,
        Some(expires),
        Mutation::Register(verified(user)?, user.id.clone()),
        None,
      )
      .await
  }

  pub(crate) async fn revoke(
    &self,
    batch: Batch,
    expires: Option<u64>,
    op: Operation,
    user: Option<&User>,
    count: Option<u32>,
  ) -> Result<bool> {
    // A damaged UUID must not prevent removal of a live capability.
    let actor = user.and_then(|user| verified(user).ok());
    self
      .commit_audited(
        batch,
        expires,
        Mutation::Revoke(op, actor),
        count,
      )
      .await
  }

  pub(crate) async fn token_change(
    &self,
    batch: Batch,
    expires: u64,
    op: Operation,
  ) -> Result<bool> {
    self
      .commit_audited(
        batch,
        Some(expires),
        Mutation::Token(op),
        None,
      )
      .await
  }

  async fn commit_audited(
    &self,
    batch: Batch,
    expires: Option<u64>,
    mutation: Mutation,
    count: Option<u32>,
  ) -> Result<bool> {
    let Audit::Enabled {
      handle, pending, ..
    } = &self.0.audit
    else {
      if matches!(mutation, Mutation::Revoke(..)) {
        return Ok(
          self.0.store.commit_before(batch, expires).await?,
        );
      }
      #[cfg(test)]
      if matches!(self.0.audit, Audit::UnmeasuredTest) {
        return Ok(
          self.0.store.commit_before(batch, expires).await?,
        );
      }
      return Err(Error::Unavailable);
    };
    let ctx = self.context()?.ok_or(Error::Unavailable)?;
    let attempt = self.1.clone().ok_or(Error::Unavailable)?;
    let handle = handle.clone();
    let guard = pending
      .clone()
      .acquire_owned()
      .await
      .map_err(|_| Error::Unavailable)?;
    let refs = attempt.0.update(|state| state.refs.clone());
    let task = tokio::spawn(LogContext::bind(async move {
      let _guard = guard;
      let (op, change) = mutation.change();
      match handle
        .commit_with(&ctx, batch, expires, change, refs, count)
        .await
      {
        Ok(Commit::Applied(reference)) => {
          attempt.committed(op, Some(reference));
          Ok(true)
        }
        Ok(Commit::AppliedWithGap) => {
          attempt.committed(op, None);
          Ok(true)
        }
        Ok(Commit::NotApplied) => Ok(false),
        Ok(Commit::Unknown) => {
          // AuditHandle already emitted the distinct unknown observation.
          if op != Operation::OauthReuse {
            attempt.0.update(|state| state.complete = true);
          }
          Err(Error::Unknown)
        }
        Err(code) => {
          attempt.0.update(|state| {
            state.fixed = Some(Decision::failed(code))
          });
          Err(Error::Unavailable)
        }
      }
    }));
    task.await.map_err(|_| Error::Unknown)?
  }
}

// External services and housekeeping have their own application
// events. Suppression also applies when the future is cancelled.
pub(crate) struct Work {
  ctx: Option<LogContext>,
  operation: Operation,
  start: Instant,
  stage: Stage,
  code: Option<Code>,
}

impl Work {
  pub(crate) fn start(
    operation: Operation,
    stage: Stage,
  ) -> Self {
    Self {
      ctx: LogContext::current(),
      operation,
      start: Instant::now(),
      stage,
      code: None,
    }
  }

  pub(crate) fn stage(&mut self, stage: Stage) {
    self.stage = stage;
  }

  pub(crate) fn code(&mut self, code: Code) {
    self.code = Some(code);
  }

  fn end(&mut self, decision: Decision) {
    let Some(ctx) = self.ctx.take() else {
      return;
    };
    if ctx.is_restricted() {
      if matches!(
        decision.outcome,
        Outcome::Failure | Outcome::Unknown
      ) {
        ctx.recovery_failed();
      }
      return;
    }
    let level = if decision.outcome == Outcome::Success {
      Level::Debug
    } else {
      decision.level
    };
    let mut row: sousarc_logging::LogWrapper = ctx
      .event(Event::JobRun, level)
      .operation(self.operation)
      .stage(self.stage)
      .outcome(decision.outcome)
      .duration(self.start.elapsed());
    if let Some(code) = self.code.or(decision.code) {
      row = row.code(code);
    }
    let _ = sousarc_logging::emit(row);
  }

  pub(crate) fn success(mut self) {
    self.end(Decision::SUCCESS);
  }

  pub(crate) fn failed(mut self, code: Code) {
    self.end(Decision::failed(code));
  }

  pub(crate) fn denied(mut self, code: Code) {
    self.end(Decision::denied(code));
  }

  pub(crate) fn unknown(mut self, code: Code) {
    self.end(Decision::unknown(code));
  }
}

impl Drop for Work {
  fn drop(&mut self) {
    self.end(Decision::unknown(Code::ClientDisconnected));
  }
}
