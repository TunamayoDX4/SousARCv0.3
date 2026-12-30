//! HTTP observation on the *outside* of the completed router.
//! The only request data selected for logging are enums,
//! status, elapsed time and server-issued identifiers.
mod body;
mod routes;

use axum::{
  Router,
  extract::{Request, State},
  http::{HeaderMap, StatusCode, header},
  middleware::{Next, from_fn_with_state},
  response::{IntoResponse, Response},
};
use sousarc_logging::*;
use std::{cell::RefCell, sync::Arc, time::Instant};

pub use routes::{classify, method};

#[derive(Clone)]
struct Boundary {
  logger: Logger,
  mount: Arc<str>,
}

/// Mount is the validated public path without a trailing slash,
/// or the empty string for Authority / root deployments.
pub fn wrap(
  app: Router,
  logger: Logger,
  mount: &str,
) -> Router {
  let state = Boundary {
    logger,
    mount: mount.into(),
  };
  Router::new()
    .fallback_service(app)
    .layer(from_fn_with_state(state, observe_request))
}

tokio::task_local! {
  static CAUSES:RefCell<RefSet>;
}

/// Attach an explicitly identified cause to this request's
/// generated HTTP result. Never use a global last-event ID.
pub fn caused_by(cause: EventRef) {
  let _ = CAUSES.try_with(|set| {
    set.borrow_mut().add(Relation::CausedBy, cause)
  });
}

pub fn causes() -> RefSet {
  CAUSES
    .try_with(|set| set.borrow().clone())
    .unwrap_or_default()
}

#[derive(Clone)]
struct RequestInfo {
  ctx: LogContext,
  method: Method,
  route: Route,
  connection: Option<Connection>,
  started: Instant,
}

impl RequestInfo {
  fn event(&self, event: Event, level: Level) -> LogWrapper {
    let mut row = self
      .ctx
      .event(event, level)
      .method(self.method)
      .route(self.route)
      .duration(self.started.elapsed());
    if let Some(conn) = self.connection {
      row = row.connection(conn);
    }
    row
  }

  fn response(&self, status: StatusCode) -> Option<EventRef> {
    let (level, outcome, code) = if status.is_server_error() {
      (Level::Error, Outcome::Failure, Some(Code::Http5xx))
    } else if status == StatusCode::TOO_MANY_REQUESTS {
      (Level::Warn, Outcome::Denied, Some(Code::RateLimited))
    } else if status.is_client_error() {
      (Level::Info, Outcome::Denied, Some(Code::Http4xx))
    } else {
      // Healthy HTTP and body observations are opt-in. Never
      // infer successful business operations from a status.
      (Level::Debug, Outcome::Success, None)
    };
    let mut row = self
      .event(Event::HttpResponse, level)
      .status(status)
      .outcome(outcome)
      .refs(causes());
    if let Some(c) = code {
      row = row.code(c)
    }
    row.emit().ok()
  }
}

fn no_store(headers: &HeaderMap) -> bool {
  headers.get_all(header::CACHE_CONTROL).iter().any(|h| {
    h.to_str().is_ok_and(|v| {
      v.split(',')
        .any(|d| d.trim().eq_ignore_ascii_case("no-store"))
    })
  })
}

struct Pending<'a>(Option<&'a RequestInfo>);
impl Drop for Pending<'_> {
  fn drop(&mut self) {
    if let Some(info) = self.0.take() {
      let _ = info
        .event(Event::HttpBody, Level::Warn)
        .stage(Stage::Cancelled)
        .code(Code::ClientDisconnected)
        .outcome(Outcome::Unknown)
        .emit();
    }
  }
}

async fn observe_request(
  State(state): State<Boundary>,
  mut req: Request,
  next: Next,
) -> Response {
  let started = Instant::now();
  let path = req.uri().path();
  let relative = routes::relative(path, &state.mount);
  let connection =
    req.extensions().get::<Connection>().copied();
  let recovery = match relative {
    Some("/api/v1/auth/recovery/start") => {
      Some(Operation::RecoveryStart)
    }
    Some("/api/v1/auth/recovery/email") => {
      Some(Operation::RecoveryEmail)
    }
    _ => None,
  };
  let logger = &state.logger;
  let context = if let Some(op) = recovery {
    logger.recovery(op).await
  } else if logger.service() == Service::Authority
    && req
      .extensions()
      .get::<crate::TlsPeer>()
      .is_some_and(|peer| peer.is_verified_content())
  {
    logger.from_verified_peer(req.headers())
  } else {
    logger.root()
  };
  let Ok(mut ctx) = context else {
    diagnose(
      LogWrapperDiagnostic::new(Code::RngFailure)
        .service(logger.service()),
    );
    return StatusCode::SERVICE_UNAVAILABLE.into_response();
  };
  let api = relative.is_some_and(|p| {
    p.starts_with("/api/v1/") || p.starts_with("/oauth/")
  });
  let route = routes::mounted(path, &state.mount);
  if routes::conceal_lookups(route) {
    ctx = ctx.quiet_db();
  }
  let info = RequestInfo {
    ctx: ctx.clone(),
    method: method(req.method()),
    route,
    connection,
    started,
  };
  strip_trace_headers(req.headers_mut());
  req.extensions_mut().insert(ctx.clone());

  ctx
    .clone()
    .scope(CAUSES.scope(RefCell::default(), async move {
      if ctx.is_restricted() {
        let mut reply = next.run(req).await;
        if reply.status().is_server_error() {
          ctx.recovery_failed()
        }
        strip_trace_headers(reply.headers_mut());
        // Also suppress observations from lazily polled bodies.
        return reply
          .map(|b| body::watch(b, info, Stage::Send, None));
      }
      let req = req.map(|b| {
        body::watch(b, info.clone(), Stage::Receive, None)
      });
      let mut pending = Pending(Some(&info));
      let mut reply = next.run(req).await;
      pending.0 = None;
      drop(pending);
      let status = reply.status();
      let parent = info.response(status);
      strip_trace_headers(reply.headers_mut());
      if api
        && !status.is_redirection()
        && no_store(reply.headers())
      {
        ctx.inquiry_header(reply.headers_mut());
      }
      if info.method == Method::Head
        || status == StatusCode::NO_CONTENT
        || status == StatusCode::NOT_MODIFIED
      {
        return reply;
      }
      reply.map(|b| body::watch(b, info, Stage::Send, parent))
    }))
    .await
}

#[cfg(test)]
mod tests;
