//! TLS observation ends at the connection boundary. Each HTTP request
//! gets the connection identity, but creates its own request context.
use crate::{TlsFile, server_tls};
use axum::http::Request;
use axum_server::{
  Server,
  accept::Accept,
  tls::TlsService,
  tls_rustls::{RustlsAcceptor, RustlsConfig},
};
use sousarc_logging::{
  Code, Connection, Event, Level, LogContext, LogWrapper,
  LogWrapperDiagnostic, Logger, Operation, Outcome, Service,
  Stage, diagnose,
};
use sousarc_startup::StartupError;
use std::{
  future::Future,
  io,
  net::SocketAddr,
  pin::Pin,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
  },
  task::{Context, Poll},
  time::Instant,
};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_rustls::server::TlsStream;

/// Created only after the configured handshake has succeeded.
/// Only the Authority's mandatory client verifier can produce a trusted peer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TlsPeer(Service);

impl TlsPeer {
  #[cfg(test)]
  pub(crate) fn for_test(service: Service) -> Self {
    Self(service)
  }

  /// True only on a verified internal connection to Authority.
  pub fn is_verified_content(self) -> bool {
    self.0 == Service::Authority
  }
}

#[derive(Clone)]
pub struct ObservedTls {
  inner: RustlsAcceptor,
  logger: Logger,
}

impl ObservedTls {
  /// Keep the verifier and listener role together. A caller cannot attach
  /// the trusted peer marker to a server using an arbitrary verifier.
  pub fn new(
    logger: Logger,
    cert: TlsFile<'_>,
    key: TlsFile<'_>,
    client_ca: Option<TlsFile<'_>>,
  ) -> Result<Self, StartupError> {
    if client_ca.is_some()
      != (logger.service() == Service::Authority)
    {
      return Err(StartupError::new(
        "TLS の構成",
        "役割とクライアント証明書の検証設定が一致しません。",
        "Authority にはクライアント CA を指定し、Content の公開側では省略してください。",
      ));
    }
    let tls = server_tls(cert, key, client_ca)?;
    let inner = RustlsAcceptor::new(RustlsConfig::from_config(
      Arc::new(tls),
    ));
    Ok(Self { inner, logger })
  }

  /// Call with the server returned by axum_server::from_tcp.
  pub fn wrap(
    self,
    server: Server<SocketAddr>,
  ) -> Server<SocketAddr, Self> {
    let logger = self.logger.clone();
    server.map(|_| self).accept_error_handler(
      move |_, error| {
        accept_failure(&logger, error);
      },
    )
  }
}

struct Observation {
  ctx: LogContext,
  connection: Connection,
  start: Instant,
  http_started: AtomicBool,
}

fn event(
  ctx: &LogContext,
  level: Level,
  stage: Stage,
) -> LogWrapper {
  let (event, operation) = match ctx.service() {
    Service::Authority => (
      if stage == Stage::Close {
        Event::ConnectionClose
      } else {
        Event::ConnectionTls
      },
      Operation::PeerTls,
    ),
    Service::Content => {
      (Event::ClientTls, Operation::PublicTls)
    }
  };
  ctx
    .event(event, level)
    .operation(operation)
    .stage(stage)
}

impl Observation {
  fn start(logger: &Logger) -> Option<Arc<Self>> {
    let start = Instant::now();
    let (ctx, connection) =
      match logger.root().and_then(|ctx| {
        Connection::new().map(|connection| (ctx, connection))
      }) {
        Ok(pair) => pair,
        Err(error) => {
          diagnose(
            LogWrapperDiagnostic::new(error.code())
              .service(logger.service()),
          );
          return None;
        }
      };
    let observation = Arc::new(Self {
      ctx,
      connection,
      start,
      http_started: AtomicBool::new(false),
    });
    let _ = observation
      .event(Level::Trace, Stage::Tcp)
      .outcome(Outcome::Success)
      .emit();
    Some(observation)
  }

  fn event(&self, level: Level, stage: Stage) -> LogWrapper {
    event(&self.ctx, level, stage)
      .connection(self.connection)
      .duration(self.start.elapsed())
  }

  fn failure(&self, error: &io::Error) {
    let (stage, code) = classify(error);
    let level = match self.ctx.service() {
      Service::Authority => Level::Error,
      Service::Content => Level::Info,
    };
    let _ = self
      .event(level, stage)
      .outcome(Outcome::Failure)
      .code(code)
      .emit();
  }
}

fn classify(error: &io::Error) -> (Stage, Code) {
  use rustls::{CertificateError as Cert, Error as Tls};
  let tls = error
    .get_ref()
    .and_then(|cause| cause.downcast_ref::<Tls>());
  let code = match tls {
    Some(Tls::InvalidCertificate(cert)) => match cert {
      Cert::Expired | Cert::ExpiredContext { .. } => {
        Code::TlsExpired
      }
      Cert::NotValidYet | Cert::NotValidYetContext { .. } => {
        Code::TlsNotYetValid
      }
      Cert::InvalidPurpose
      | Cert::InvalidPurposeContext { .. } => {
        Code::TlsWrongUsage
      }
      Cert::UnknownIssuer => Code::TlsUnknownIssuer,
      _ => Code::TlsClientCertificate,
    },
    Some(Tls::NoCertificatesPresented) => {
      Code::TlsClientCertificate
    }
    Some(Tls::AlertReceived(_)) => {
      return (Stage::Tls, Code::TlsRejected);
    }
    _ => {
      return (
        Stage::Tls,
        match error.kind() {
          io::ErrorKind::TimedOut => Code::ConnectTimeout,
          io::ErrorKind::UnexpectedEof
          | io::ErrorKind::ConnectionReset
          | io::ErrorKind::ConnectionAborted
          | io::ErrorKind::BrokenPipe => {
            Code::ClientDisconnected
          }
          _ => Code::TlsError,
        },
      );
    }
  };
  (Stage::ClientCertificate, code)
}

/// axum-server calls the handler for both acceptor failures and errors
/// outside the acceptor. Keep only the error kind and a private marker.
#[derive(Debug)]
struct Reported;

impl std::fmt::Display for Reported {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.write_str("TLS_ERROR")
  }
}

impl std::error::Error for Reported {}

fn accept_failure(logger: &Logger, error: &io::Error) {
  if error
    .get_ref()
    .is_some_and(|cause| cause.is::<Reported>())
  {
    return;
  }
  match logger.root() {
    Ok(ctx) => {
      let _ = event(&ctx, Level::Error, Stage::Unknown)
        .outcome(Outcome::Failure)
        .code(Code::ConnectFailed)
        .emit();
    }
    Err(error) => diagnose(
      LogWrapperDiagnostic::new(error.code())
        .service(logger.service()),
    ),
  }
}

struct Pending(Option<Arc<Observation>>);

impl Drop for Pending {
  fn drop(&mut self) {
    if let Some(obs) = &self.0 {
      let _ = obs
        .event(Level::Debug, Stage::Cancelled)
        .outcome(Outcome::Unknown)
        .emit();
    }
  }
}

impl<I, S> Accept<I, S> for ObservedTls
where
  I: AsyncRead + AsyncWrite + Unpin + Send + 'static,
  S: Send + 'static,
{
  type Stream = ObservedStream<I>;
  type Service = ObservedService<TlsService<S>>;
  type Future = Pin<
    Box<
      dyn Future<
          Output = io::Result<(Self::Stream, Self::Service)>,
        > + Send,
    >,
  >;

  fn accept(&self, stream: I, service: S) -> Self::Future {
    let mut pending = Pending(Observation::start(&self.logger));
    let handshake = self.inner.accept(stream, service);
    let role = self.logger.service();
    Box::pin(async move {
      let result = handshake.await;
      let observation = pending.0.take();
      let (stream, inner) = result.map_err(|error| {
        if let Some(obs) = &observation {
          obs.failure(&error);
        }
        io::Error::new(error.kind(), Reported)
      })?;
      if role == Service::Authority
        && !stream
          .get_ref()
          .1
          .peer_certificates()
          .is_some_and(|chain| !chain.is_empty())
      {
        let error = io::Error::new(
          io::ErrorKind::PermissionDenied,
          rustls::Error::NoCertificatesPresented,
        );
        if let Some(obs) = &observation {
          obs.failure(&error);
        }
        return Err(io::Error::new(error.kind(), Reported));
      }
      if let Some(obs) = &observation {
        let _ = obs
          .event(
            if role == Service::Authority {
              Level::Info
            } else {
              Level::Debug
            },
            Stage::Tls,
          )
          .outcome(Outcome::Success)
          .emit();
      }
      Ok((
        ObservedStream {
          stream,
          observation: observation.clone(),
        },
        ObservedService {
          inner,
          peer: TlsPeer(role),
          observation,
        },
      ))
    })
  }
}

#[derive(Clone)]
pub struct ObservedService<S> {
  inner: S,
  peer: TlsPeer,
  observation: Option<Arc<Observation>>,
}

impl<S, B> tower::Service<Request<B>> for ObservedService<S>
where
  S: tower::Service<Request<B>>,
{
  type Response = S::Response;
  type Error = S::Error;
  type Future = S::Future;

  fn poll_ready(
    &mut self,
    cx: &mut Context<'_>,
  ) -> Poll<Result<(), Self::Error>> {
    self.inner.poll_ready(cx)
  }

  fn call(&mut self, mut request: Request<B>) -> Self::Future {
    request.extensions_mut().insert(self.peer);
    if let Some(obs) = &self.observation {
      request.extensions_mut().insert(obs.connection);
      if !obs.http_started.swap(true, Ordering::Relaxed) {
        let _ = obs
          .event(Level::Trace, Stage::Http)
          .outcome(Outcome::Success)
          .emit();
      }
    }
    self.inner.call(request)
  }
}

pub struct ObservedStream<I> {
  stream: TlsStream<I>,
  observation: Option<Arc<Observation>>,
}

impl<I> Drop for ObservedStream<I> {
  fn drop(&mut self) {
    if let Some(obs) = &self.observation {
      // The local lifetime is known. The peer's reason for closing is not.
      let _ = obs
        .event(Level::Debug, Stage::Close)
        .outcome(Outcome::Unknown)
        .emit();
    }
  }
}

impl<I: AsyncRead + AsyncWrite + Unpin> AsyncRead
  for ObservedStream<I>
{
  fn poll_read(
    mut self: Pin<&mut Self>,
    cx: &mut Context<'_>,
    buf: &mut ReadBuf<'_>,
  ) -> Poll<io::Result<()>> {
    Pin::new(&mut self.stream).poll_read(cx, buf)
  }
}

impl<I: AsyncRead + AsyncWrite + Unpin> AsyncWrite
  for ObservedStream<I>
{
  fn poll_write(
    mut self: Pin<&mut Self>,
    cx: &mut Context<'_>,
    buf: &[u8],
  ) -> Poll<io::Result<usize>> {
    Pin::new(&mut self.stream).poll_write(cx, buf)
  }
  fn poll_write_vectored(
    mut self: Pin<&mut Self>,
    cx: &mut Context<'_>,
    bufs: &[io::IoSlice<'_>],
  ) -> Poll<io::Result<usize>> {
    Pin::new(&mut self.stream).poll_write_vectored(cx, bufs)
  }
  fn is_write_vectored(&self) -> bool {
    self.stream.is_write_vectored()
  }
  fn poll_flush(
    mut self: Pin<&mut Self>,
    cx: &mut Context<'_>,
  ) -> Poll<io::Result<()>> {
    Pin::new(&mut self.stream).poll_flush(cx)
  }
  fn poll_shutdown(
    mut self: Pin<&mut Self>,
    cx: &mut Context<'_>,
  ) -> Poll<io::Result<()>> {
    Pin::new(&mut self.stream).poll_shutdown(cx)
  }
}

#[cfg(test)]
mod tests;
