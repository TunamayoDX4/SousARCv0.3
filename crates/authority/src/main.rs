//! ユーザーと文書を管理する権威プロセスと、同じ保存契約を使う管理CLI。
mod admin;
mod cli;
mod config;
mod external;
mod maintenance;
mod mcp;
mod search_dictionary;
mod server;

use axum::{
  extract::{Request, State},
  http::StatusCode,
  middleware::Next,
  response::Response,
};
use cli::{Args, Command};
use sousarc_auth::Auth;
use sousarc_config::AuthorityFile;
use sousarc_layout::{Layout, Role};
use sousarc_logging::{
  Code, Event, Level, LogContext, LogWrapperDiagnostic,
  Operation, Outcome, Service, Stage, diagnose,
  writer::{Writer, transfer::serve_view},
};
use sousarc_startup::StartupError;
use std::{process::ExitCode, time::Duration};
use tokio::time::Instant;

const STOP_BUDGET: Duration = Duration::from_secs(30);
const WRITER_BUDGET: Duration = Duration::from_secs(5);

#[derive(Debug)]
enum Failure {
  Startup(StartupError),
  Code(Code),
  // The writer or audit drain emitted its own fixed diagnostic.
  ReportedTimeout,
}

impl From<StartupError> for Failure {
  fn from(error: StartupError) -> Self {
    Self::Startup(error)
  }
}

impl From<Code> for Failure {
  fn from(code: Code) -> Self {
    Self::Code(code)
  }
}

impl Failure {
  fn code(&self) -> Code {
    match self {
      Self::Startup(error) => error.code(),
      Self::Code(code) => *code,
      Self::ReportedTimeout => Code::StopTimeout,
    }
  }

  fn report(self) -> ExitCode {
    match self {
      Self::Startup(error) => {
        error.report(Role::Authority.binary())
      }
      Self::ReportedTimeout => ExitCode::FAILURE,
      Self::Code(code) => {
        notify(code);
        ExitCode::FAILURE
      }
    }
  }
}

fn notify(code: Code) {
  diagnose(
    LogWrapperDiagnostic::new(code).service(Service::Authority),
  );
}

async fn decision(
  op: Operation,
  stage: Stage,
  error: Option<Code>,
) {
  let Some(ctx) = LogContext::current() else {
    return;
  };
  let (level, outcome) = match error {
    Some(
      Code::AuthRejected
      | Code::AuthDenied
      | Code::AuditLookupDenied,
    ) => (Level::Info, Outcome::Denied),
    Some(Code::RateLimited) => (Level::Warn, Outcome::Denied),
    Some(_) => (Level::Error, Outcome::Failure),
    None => (Level::Info, Outcome::Success),
  };
  let mut row = ctx
    .event(Event::SecurityOperation, level)
    .operation(op)
    .stage(stage)
    .outcome(outcome);
  if let Some(code) = error {
    row = row.code(code);
  }
  if let Ok(reference) = row.observe().await {
    sousarc_transport::observation::caused_by(reference);
  }
}

async fn authorize(
  State(auth): State<Auth>,
  mut request: Request,
  next: Next,
) -> Result<Response, StatusCode> {
  let user = if request.method() == axum::http::Method::QUERY {
    // Keep the session and account comparisons for stable_read's
    // final generation check. This also checks Origin and CSRF.
    let session =
      auth.external_session(request.headers()).await?;
    let user = session.user.clone();
    request.extensions_mut().insert(session);
    user
  } else {
    let user = auth.current_user(request.headers()).await?;
    if request.method() == axum::http::Method::POST
      && !auth.is_same_origin_write(request.headers())
    {
      decision(
        Operation::AccessCheck,
        Stage::Verify,
        Some(Code::AuthRejected),
      )
      .await;
      return Err(StatusCode::FORBIDDEN);
    }
    user
  };
  request.extensions_mut().insert(user);
  Ok(next.run(request).await)
}

fn main() -> ExitCode {
  sousarc_startup::install_panic_hook();
  match execute() {
    Ok(()) => ExitCode::SUCCESS,
    Err(exit) => exit,
  }
}

fn execute() -> Result<(), ExitCode> {
  let args = Args::parse_safe()?;
  let Some(layout) = args
    .server
    .initialize(
      Role::Authority,
      option_env!("SOUSARC_BUILD_INFO_AUTHORITY"),
    )
    .map_err(|error| Failure::from(error).report())?
  else {
    return Ok(());
  };
  let runtime = sousarc_transport::startup_runtime()
    .map_err(|error| Failure::from(error).report())?;
  sousarc_logging::subscriber::install()
    .map_err(|error| Failure::from(error.code()).report())?;
  let command = args.command.ok_or(ExitCode::from(2))?;
  let result = runtime.block_on(run(command, layout));
  runtime.shutdown_timeout(WRITER_BUDGET);
  result.map_err(Failure::report)
}

async fn run(
  command: Command,
  layout: Layout,
) -> Result<(), Failure> {
  let config = match command {
    Command::Serve | Command::ViewLogs { .. } => {
      AuthorityFile::read(&layout)?
    }
    _ => AuthorityFile::read_for_maintenance(&layout)?,
  };
  let log = layout.log();
  let data = layout.data();
  match command {
    Command::ViewLogs { view_root } => {
      serve_view(
        Service::Authority,
        config.logging,
        &log,
        &data,
        &view_root,
      )
      .await?;
      return Ok(());
    }
    Command::Reindex { .. } | Command::SeedSprites { .. } => {
      return maintenance::run(command, &layout, config).await;
    }
    _ => {}
  }
  let writer = Writer::open(
    Service::Authority,
    config.logging,
    &log,
    &data,
  )
  .map_err(|error| error.code())?;
  let logger = writer.logger();
  let mut deadline = None;
  let result = async {
    #[cfg(not(test))]
    logger.install().map_err(|error| error.code())?;
    let ctx = logger.root().map_err(|error| error.code())?;
    ctx
      .clone()
      .scope(async {
        match command {
          Command::Serve => {
            server::serve(&layout, config, &ctx, &mut deadline)
              .await
          }
          Command::AuditLookup | Command::AuditKeys => {
            admin::run(command, &layout, config, &ctx, &writer)
              .await
          }
          _ => unreachable!(),
        }
      })
      .await
  }
  .await;
  let budget =
    deadline.map_or(WRITER_BUDGET, |until: Instant| {
      until.saturating_duration_since(Instant::now())
    });
  let closed = writer.shutdown(budget).await.map_err(|error| {
    if error.code() == Code::StopTimeout {
      Failure::ReportedTimeout
    } else {
      Failure::from(error.code())
    }
  });
  if matches!(closed, Err(Failure::ReportedTimeout))
    && result
      .as_ref()
      .is_err_and(|error| error.code() == Code::StopTimeout)
  {
    return closed;
  }
  result.and(closed)
}

#[cfg(test)]
mod startup_tests;
#[cfg(test)]
mod test_support;

#[cfg(test)]
mod reference_sources_tests {
  use super::*;
  use axum::{
    Router,
    body::Body,
    http::{Method, header},
    middleware,
  };
  use serde_json::json;
  use sousarc_store::Batch;
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;
  use std::sync::Arc;
  use tower::ServiceExt;

  const ORIGIN: &str = "https://localhost:8443";
  const COOKIE: &str = "__Host-sousarc-session=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

  async fn browser_app() -> (tempfile::TempDir, Router) {
    const SESSION: &str = "auth/session/DwBzhbb51LfusnSGBa_hqYSgo7-j8BTQnip4TOnlzRo";
    let dir = tempfile::tempdir().unwrap();
    let store =
      sousarc_fjall::open(&dir.path().join("db")).unwrap();
    let auth = test_support::auth(
      store.clone(),
      dir.path(),
      serde_json::from_value(
        json!({"public_origin": ORIGIN, "rp_id":"localhost"}),
      )
      .unwrap(),
      "test",
    )
    .await
    .unwrap();
    let mut batch = Batch::default();
    batch.writes.extend([
      ("auth/account/alice".into(), Some(json!({
        "user":{"id":"alice","key":uuid::Uuid::now_v7(),"display_name":"Alice"},
        "email":null,"generation":0,"credentials":[],"recovery":[]
      }).to_string().into_bytes())),
      (SESSION.into(), Some(json!({"id":"alice","generation":0,"expires":4_000_000_000u64}).to_string().into_bytes())),
    ]);
    assert!(store.commit(batch).await.unwrap());
    let docs =
      sousarc_documents::router(store, 1024).route_layer(
        middleware::from_fn_with_state(auth.clone(), authorize),
      );
    let app = Router::new()
      .nest("/api/v1/auth", auth.router())
      .nest("/api/v1", docs);
    (dir, app)
  }

  #[tokio::test]
  async fn protected_session_denial_is_distinct_from_public_session_check()
   {
    let (_dir, app) = browser_app().await;
    let capture = Arc::new(test_support::Capture::default());
    let logger = test_support::logger(capture.clone());
    let app =
      sousarc_transport::observation::wrap(app, logger, "");
    for (path, cookie, status, denied) in [
      ("/api/v1/workshops", "", StatusCode::UNAUTHORIZED, true),
      ("/api/v1/workshops", COOKIE, StatusCode::OK, false),
      ("/api/v1/auth/me", "", StatusCode::UNAUTHORIZED, false),
    ] {
      capture.0.lock().unwrap().clear();
      let req = Request::get(path)
        .header(header::COOKIE, cookie)
        .body(Body::empty())
        .unwrap();
      let reply = app.clone().oneshot(req).await.unwrap();
      assert_eq!(reply.status(), status);
      let items = capture.0.lock().unwrap();
      let mut rows = items.iter().map(|item| item.record());
      assert!(
        !rows
          .clone()
          .any(|row| row.operation == Some(Operation::AuthMe))
      );
      let mut checks = rows.clone().filter(|row| {
        row.operation == Some(Operation::AccessCheck)
      });
      let check = checks.next();
      assert_eq!(check.is_some(), denied);
      assert!(checks.next().is_none());
      if let Some(check) = check {
        assert_eq!(check.event, Event::SecurityOperation);
        assert_eq!(check.stage, Some(Stage::Verify));
        assert_eq!(check.level, Level::Info);
        assert_eq!(check.outcome, Some(Outcome::Denied));
        assert_eq!(check.code, Some(Code::AuthDenied));
        assert!(
          check.actor_hash.is_none() && check.key_id.is_none()
        );
      }
      if status == StatusCode::UNAUTHORIZED {
        assert!(
          rows.any(|row| row.event == Event::HttpResponse
            && row.status == Some(401))
        );
      }
    }
  }

  #[tokio::test]
  async fn browser_query_requires_cookie_origin_and_csrf() {
    let (_dir, app) = browser_app().await;
    for (cookie, origin, csrf, status) in [
      ("", ORIGIN, "1", StatusCode::UNAUTHORIZED),
      (
        COOKIE,
        "https://elsewhere.test",
        "1",
        StatusCode::FORBIDDEN,
      ),
      (COOKIE, ORIGIN, "", StatusCode::FORBIDDEN),
      (COOKIE, ORIGIN, "1", StatusCode::OK),
    ] {
      let req = Request::builder()
        .method(Method::QUERY)
        .uri("/api/v1/reference-sources")
        .header(header::COOKIE, cookie)
        .header(header::ORIGIN, origin)
        .header("x-sousarc-csrf", csrf)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"keys":[]}"#))
        .unwrap();
      assert!(
        app.clone().oneshot(req).await.unwrap().status()
          == status
      );
    }
  }
}
