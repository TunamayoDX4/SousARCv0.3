//! The connector observes new connections. A send observes one request,
//! and the returned body retains the same child context through its last poll.
use crate::auth_gateway;
use axum::{
  body::{Body, Bytes},
  http::StatusCode,
};
use http_body::{Body as HttpBody, Frame, SizeHint};
use sousarc_logging::{
  Code, Connection, Event, EventRef, Level, LogContext,
  LogWrapper, Method, Operation, Outcome, Relation, Route,
  Stage, strip_trace_headers,
};
use sousarc_transport::observation;
use std::{
  future::Future,
  pin::Pin,
  sync::atomic::{AtomicBool, Ordering},
  task::{Context, Poll},
  time::Instant,
};
use tower::{Layer, Service};

#[derive(Clone, Copy)]
pub(super) struct ObserveConnection;

impl<S> Layer<S> for ObserveConnection {
  type Service = Connector<S>;
  fn layer(&self, inner: S) -> Self::Service {
    Connector(inner)
  }
}

#[derive(Clone)]
pub(super) struct Connector<S>(S);

impl<S, T> Service<T> for Connector<S>
where
  S: Service<T, Error = axum::BoxError>,
  S::Future: Send + 'static,
{
  type Response = S::Response;
  type Error = S::Error;
  type Future = Pin<
    Box<
      dyn Future<Output = Result<Self::Response, Self::Error>>
        + Send,
    >,
  >;
  fn poll_ready(
    &mut self,
    cx: &mut Context<'_>,
  ) -> Poll<Result<(), Self::Error>> {
    self.0.poll_ready(cx)
  }

  fn call(&mut self, target: T) -> Self::Future {
    let mut attempt = LogContext::current()
      .filter(|ctx| !ctx.is_restricted())
      .and_then(|ctx| {
        let ctx = ctx.logger().root().ok()?;
        let connection = Connection::new().ok()?;
        let row = ctx
          .event(Event::ConnectionTls, Level::Trace)
          .operation(Operation::PeerTls)
          .connection(connection);
        let _ = row.stage(Stage::Attempt).emit();
        Some(Connect {
          ctx,
          connection,
          start: Instant::now(),
          done: false,
        })
      });
    let future = self.0.call(target);
    Box::pin(async move {
      let result = future.await;
      if let Some(mut attempt) = attempt.take() {
        attempt.done = true;
        let row = match &result {
          Ok(_) => attempt
            .row(Level::Info, Stage::Tls)
            .outcome(Outcome::Success),
          Err(error) => {
            let failure =
              auth_gateway::classify(error.as_ref(), true);
            attempt
              .row(Level::Error, failure.stage)
              .outcome(Outcome::Failure)
              .code(failure.code)
          }
        };
        let _ = row.emit();
      }
      result
    })
  }
}

struct Connect {
  ctx: LogContext,
  connection: Connection,
  start: Instant,
  done: bool,
}

impl Connect {
  fn row(&self, level: Level, stage: Stage) -> LogWrapper {
    self
      .ctx
      .event(Event::ConnectionTls, level)
      .connection(self.connection)
      .operation(Operation::PeerTls)
      .stage(stage)
      .duration(self.start.elapsed())
  }
}

impl Drop for Connect {
  fn drop(&mut self) {
    if self.done {
      return;
    }
    let _ = self
      .row(Level::Debug, Stage::Cancelled)
      .outcome(Outcome::Unknown)
      .emit();
  }
}

struct Request {
  ctx: LogContext,
  operation: Operation,
  method: Method,
  route: Route,
  start: Instant,
}

impl Request {
  fn row(
    &self,
    event: Event,
    level: Level,
    stage: Stage,
  ) -> LogWrapper {
    self
      .ctx
      .event(event, level)
      .operation(self.operation)
      .method(self.method)
      .route(self.route)
      .stage(stage)
      .duration(self.start.elapsed())
  }

  fn failed(&self, error: &reqwest::Error) {
    let failure = auth_gateway::request_failure(error);
    let row = self
      .row(Event::UpstreamRequest, Level::Error, failure.stage)
      .outcome(Outcome::Failure)
      .code(failure.code);
    if let Ok(id) = row.emit() {
      observation::caused_by(id);
    }
  }
}

struct Pending(Option<Request>);

impl Drop for Pending {
  fn drop(&mut self) {
    if let Some(request) = self.0.take() {
      let _ = request
        .row(
          Event::UpstreamRequest,
          Level::Warn,
          Stage::Cancelled,
        )
        .outcome(Outcome::Unknown)
        .code(Code::UpstreamTransport)
        .emit();
    }
  }
}

pub(super) async fn send(
  builder: reqwest::RequestBuilder,
  operation: Operation,
  exceeded: Option<&AtomicBool>,
) -> Result<Reply, reqwest::Error> {
  let (client, built) = builder.build_split();
  let mut request = built.inspect_err(|_| {
    if let Some(ctx) = LogContext::current() {
      let row = ctx
        .event(Event::UpstreamRequest, Level::Error)
        .operation(operation)
        .stage(Stage::Prepare)
        .outcome(Outcome::Failure)
        .code(Code::InvalidResponse);
      if let Ok(id) = row.emit() {
        observation::caused_by(id);
      }
      ctx.recovery_failed();
    }
  })?;
  let method = observation::method(request.method());
  let route = observation::classify(request.url().path());
  let child = LogContext::current()
    .map(|ctx| ctx.child().unwrap_or_else(|_| ctx.restrict()));
  strip_trace_headers(request.headers_mut());
  let mut pending = Pending(
    child.clone().filter(|ctx| !ctx.is_restricted()).map(
      |ctx| {
        ctx.inject(request.headers_mut());
        Request {
          ctx,
          operation,
          method,
          route,
          start: Instant::now(),
        }
      },
    ),
  );
  let future = async { client.execute(request).await };
  let result = match child {
    Some(ctx) => ctx.scope(future).await,
    None => future.await,
  };
  let observed = pending.0.take();
  if let Some(ctx) = LogContext::current()
    && result
      .as_ref()
      .map_or(true, |resp| resp.status().is_server_error())
  {
    ctx.recovery_failed();
  }
  if exceeded.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
    if let Some(info) = observed {
      let _ = info
        .row(Event::UpstreamRequest, Level::Info, Stage::Send)
        .outcome(Outcome::Denied)
        .code(Code::LimitExceeded)
        .emit();
    }
    return result.map(|response| Reply {
      response,
      body: None,
    });
  }
  let response = result.inspect_err(|error| {
    if let Some(info) = &observed {
      info.failed(error);
    }
  })?;
  let status = response.status();
  let body = observed.and_then(|info| {
    let level = if status.is_server_error() {
      Level::Warn
    } else {
      Level::Debug
    };
    let mut row = info
      .row(Event::UpstreamRequest, level, Stage::Headers)
      .status(status)
      .outcome(Outcome::Success);
    if status.is_server_error() {
      row = row.code(Code::UpstreamStatus);
    }
    let parent = row.emit().ok();
    if status.is_server_error()
      && let Some(id) = parent
    {
      observation::caused_by(id);
    }
    if method == Method::Head
      || status == StatusCode::NO_CONTENT
      || status == StatusCode::NOT_MODIFIED
      || response.content_length() == Some(0)
    {
      return None;
    }
    Some(BodyObservation {
      info,
      status,
      parent,
      done: false,
    })
  });
  Ok(Reply { response, body })
}

pub(super) struct Reply {
  pub response: reqwest::Response,
  body: Option<BodyObservation>,
}

impl Reply {
  // Return whether the cause was accepted. A zero-length body
  // has no observation, so the caller still owns the diagnosis.
  pub fn reject(&mut self, stage: Stage, code: Code) -> bool {
    self.body.take().is_some_and(|mut body| {
      body.finish(
        Level::Error,
        stage,
        Outcome::Failure,
        Some(code),
      )
    })
  }

  pub fn discard(mut self) {
    if let Some(mut body) = self.body.take() {
      body.finish(
        Level::Debug,
        Stage::Released,
        Outcome::Denied,
        None,
      );
    }
  }

  pub async fn chunk(
    &mut self,
  ) -> Result<Option<Bytes>, reqwest::Error> {
    let result = self.response.chunk().await;
    if let Some(body) = &mut self.body {
      match &result {
        Ok(None) => body.complete(),
        Err(_) => body.failed(),
        Ok(Some(_)) => {}
      }
    }
    result
  }

  pub async fn bytes(
    mut self,
  ) -> Result<Bytes, reqwest::Error> {
    let result = self.response.bytes().await;
    if let Some(body) = &mut self.body {
      if result.is_ok() {
        body.complete();
      } else {
        body.failed();
      }
    }
    result
  }

  pub fn stream(self) -> Body {
    let inner = Body::from_stream(self.response.bytes_stream());
    match self.body {
      Some(body) => Body::new(Stream { inner, body }),
      None => inner,
    }
  }
}

struct BodyObservation {
  info: Request,
  status: StatusCode,
  parent: Option<EventRef>,
  done: bool,
}

impl BodyObservation {
  fn finish(
    &mut self,
    level: Level,
    stage: Stage,
    outcome: Outcome,
    code: Option<Code>,
  ) -> bool {
    if self.done {
      return false;
    }
    self.done = true;
    let mut row = self
      .info
      .row(Event::UpstreamBody, level, stage)
      .status(self.status)
      .outcome(outcome);
    if let Some(parent) = self.parent {
      row = row.reference(Relation::RelatedTo, parent);
    }
    if let Some(code) = code {
      row = row.code(code);
    }
    let accepted = row.emit();
    if outcome == Outcome::Failure {
      if let Ok(id) = accepted {
        observation::caused_by(id);
      }
      self.info.ctx.recovery_failed();
    }
    accepted.is_ok()
  }

  fn complete(&mut self) {
    self.finish(
      Level::Trace,
      Stage::Receive,
      Outcome::Success,
      None,
    );
  }

  fn failed(&mut self) {
    self.finish(
      Level::Error,
      Stage::Read,
      Outcome::Failure,
      Some(Code::UpstreamBody),
    );
  }
}

impl Drop for BodyObservation {
  fn drop(&mut self) {
    self.finish(
      Level::Warn,
      Stage::Cancelled,
      Outcome::Unknown,
      Some(Code::BodyInterrupted),
    );
  }
}

struct Stream {
  inner: Body,
  body: BodyObservation,
}

impl HttpBody for Stream {
  type Data = Bytes;
  type Error = axum::Error;
  fn poll_frame(
    self: Pin<&mut Self>,
    cx: &mut Context<'_>,
  ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
    let this = self.get_mut();
    let frame = Pin::new(&mut this.inner).poll_frame(cx);
    match &frame {
      Poll::Ready(None) => this.body.complete(),
      Poll::Ready(Some(Err(_))) => this.body.failed(),
      Poll::Ready(Some(Ok(_)))
        if this.inner.is_end_stream() =>
      {
        this.body.complete()
      }
      _ => {}
    }
    frame
  }
  fn size_hint(&self) -> SizeHint {
    self.inner.size_hint()
  }
  fn is_end_stream(&self) -> bool {
    self.inner.is_end_stream()
  }
}
