//! The service owns the listener, background job, DB and writer in that order.
use crate::{
  DictionaryMirror, FileConfig, Layout, PublicUrl, Role,
  Upstream, cli::Command, external::HandleStore, relay, router,
};
use sousarc_logging::{
  Code, EmitFailure, Event, EventRef, Level, LogContext,
  LogWrapperDiagnostic, Logger, Operation, Outcome, Relation,
  Service, Stage, diagnose,
  storage::{DbFailure, Opened},
  subscriber,
  writer::Writer,
};
use sousarc_startup::{StartupError, bind_failure, io_cause};
use sousarc_transport::{
  ObservedTls, TlsFile, client_tls, document_request_limit,
  observation, relative,
};
use std::{
  future::Future, net::SocketAddr, path::Path,
  process::ExitCode, time::Duration,
};
use tokio::{
  net::TcpListener,
  sync::oneshot,
  time::{Instant, timeout_at},
};

const DRAIN: Duration = Duration::from_secs(25);
const FLUSH: Duration = Duration::from_secs(5);

pub(super) async fn run(
  layout: &Layout,
  command: Option<Command>,
) -> ExitCode {
  let (config, inspection) =
    match FileConfig::read_with_inspection(&layout.config()) {
      Ok(parsed) => parsed,
      Err(error) => {
        return error.report(Role::Content.binary());
      }
    };
  if let Some(Command::ViewLogs { view_root }) = command {
    return match view_logs(
      Service::Content,
      config.logging,
      &layout.log(),
      &layout.data(),
      &view_root,
    )
    .await
    {
      Ok(()) => ExitCode::SUCCESS,
      Err(code) => report(code),
    };
  }

  let writer = match Writer::open(
    Service::Content,
    config.logging,
    &layout.log(),
    &layout.data(),
  ) {
    Ok(writer) => writer,
    Err(error) => return report(error.code()),
  };
  let logger = writer.logger();
  let result = match subscriber::install()
    .and_then(|()| logger.install())
  {
    Ok(()) => {
      serve(layout, config, inspection, &logger, signals())
        .await
    }
    Err(error) => {
      if let Ok(ctx) = logger.root() {
        let _ = ctx
          .event(Event::ServiceStart, Level::Error)
          .operation(Operation::Runtime)
          .stage(Stage::Runtime)
          .outcome(Outcome::Failure)
          .code(error.code())
          .emit();
      }
      Err(error.code())
    }
  };
  match writer.shutdown(FLUSH).await {
    Ok(()) => match result {
      Ok(()) => ExitCode::SUCCESS,
      Err(code) => report(code),
    },
    // Writer already issued the fixed timeout diagnostic.
    Err(EmitFailure::Timeout) => ExitCode::FAILURE,
    Err(error) => report(error.code()),
  }
}

fn report(code: Code) -> ExitCode {
  diagnose(
    LogWrapperDiagnostic::new(code).service(Service::Content),
  );
  ExitCode::FAILURE
}

// K00view replaces this function with writer::transfer::serve_view.
async fn view_logs(
  _service: Service,
  _settings: sousarc_logging::LoggingSettings,
  _log: &Path,
  _data: &Path,
  _view: &Path,
) -> Result<(), Code> {
  Err(Code::LogInvalid)
}

struct Startup {
  ctx: LogContext,
  started: Instant,
}

impl Startup {
  fn ready(
    &self,
    operation: Operation,
    stage: Stage,
    related: Option<EventRef>,
  ) {
    let mut row = self
      .ctx
      .event(Event::ComponentReady, Level::Info)
      .operation(operation)
      .stage(stage)
      .outcome(Outcome::Success);
    if let Some(id) = related {
      row = row.reference(Relation::RelatedTo, id);
    }
    let _ = row.emit();
  }

  fn failed(
    &self,
    operation: Operation,
    stage: Stage,
    code: Code,
    cause: Option<EventRef>,
  ) -> Code {
    let mut row = self
      .ctx
      .event(Event::ServiceStart, Level::Error)
      .operation(operation)
      .stage(stage)
      .duration(self.started.elapsed())
      .outcome(Outcome::Failure)
      .code(code);
    if let Some(id) = cause {
      row = row.reference(Relation::CausedBy, id);
    }
    let _ = row.emit();
    code
  }

  fn prepare<T>(
    &self,
    operation: Operation,
    stage: Stage,
    result: Result<T, StartupError>,
  ) -> Result<T, Code> {
    let value = result.map_err(|error| {
      self.failed(operation, stage, error.code(), None)
    })?;
    self.ready(operation, stage, None);
    Ok(value)
  }
}

pub(super) fn client(
  layout: &Layout,
  config: &FileConfig,
) -> Result<reqwest::Client, StartupError> {
  let file = layout.config();
  let cfg = &config.content;
  let tls = client_tls(
    TlsFile {
      setting: "content.authority_ca",
      path: &relative(&file, &cfg.authority_ca),
    },
    TlsFile {
      setting: "content.client_cert",
      path: &relative(&file, &cfg.client_cert),
    },
    TlsFile {
      setting: "content.client_key",
      path: &relative(&file, &cfg.client_key),
    },
  )
  .map_err(|error| error.with_config(&file))?;
  reqwest::Client::builder()
    .no_proxy()
    .https_only(true)
    .use_preconfigured_tls(tls)
    .connector_layer(relay::ObserveConnection)
    .redirect(reqwest::redirect::Policy::none())
    .connect_timeout(Duration::from_secs(8))
    .timeout(Duration::from_secs(90))
    .build()
    .map_err(|_| StartupError::new(
      "権威サーバーとの TLS 通信の構成",
      "HTTPS クライアントを初期化できません。",
      "content.authority_ca、content.client_cert、content.client_key の設定と実行環境の TLS 構成を確認してください。",
    ).with_config(&file))
}

fn web(layout: &Layout) -> Result<(), StartupError> {
  let index = layout.frontend().join("index.html");
  let failure = |cause| {
    StartupError::new(
    "Web UI の確認", cause,
    "cargo xtask verify --dest DIR で Web UI の配置を検査し、起動ユーザーのアクセス権限を確認してください。",
  ).with_config(&layout.config()).with_target(index.display())
  };
  match index.metadata() {
    Ok(metadata) if metadata.is_file() => Ok(()),
    Ok(_) => Err(failure(
      "index.html が通常のファイルではありません。".to_owned(),
    )),
    Err(error) => Err(failure(io_cause(&error))),
  }
}

async fn bind(
  layout: &Layout,
  address: SocketAddr,
) -> Result<axum_server::Server<SocketAddr>, StartupError> {
  let file = layout.config();
  let listener =
    TcpListener::bind(address).await.map_err(|error| {
      bind_failure(&file, "content.listen", address, &error)
    })?;
  listener.into_std().and_then(axum_server::from_tcp).map_err(|error| {
    StartupError::new("HTTPS 待受", io_cause(&error),
      "待受のアドレスとポート、起動ユーザーの権限を確認し、再起動してください。")
      .with_config(&file).with_setting("content.listen")
  })
}

pub(super) async fn serve(
  layout: &Layout,
  config: FileConfig,
  inspection: sousarc_config::Inspection,
  logger: &Logger,
  stop: std::io::Result<impl Future<Output = ()>>,
) -> Result<(), Code> {
  let startup = Startup {
    ctx: logger.root().map_err(EmitFailure::code)?,
    started: Instant::now(),
  };
  let ctx = &startup.ctx;
  let _ = ctx
    .event(Event::ServiceStart, Level::Info)
    .operation(Operation::Startup)
    .stage(Stage::Start)
    .emit();
  startup.ready(Operation::Config, Stage::Config, None);
  let origin = inspection.authority_url.ok_or_else(|| {
    startup.failed(
      Operation::Config,
      Stage::Config,
      Code::StartupConfig,
      None,
    )
  })?;
  let client = startup.prepare(
    Operation::PeerTls,
    Stage::Prepare,
    client(layout, &config),
  )?;
  startup.prepare(
    Operation::Web,
    Stage::Verify,
    web(layout),
  )?;
  let file = layout.config();
  let cfg = &config.content;
  let tls = startup.prepare(
    Operation::PublicTls,
    Stage::Prepare,
    ObservedTls::new(
      logger.clone(),
      TlsFile {
        setting: "content.cert",
        path: &relative(&file, &cfg.cert),
      },
      TlsFile {
        setting: "content.key",
        path: &relative(&file, &cfg.key),
      },
      None,
    )
    .map_err(|error| error.with_config(&file)),
  )?;
  let dictionary = ctx
    .sync_scope(|| {
      DictionaryMirror::from_layout(
        layout,
        cfg.search_dictionary.as_deref(),
      )
    })
    .map_err(|error| {
      startup.failed(
        Operation::Dictionary,
        Stage::Read,
        error.code(),
        None,
      )
    })?;
  if dictionary.is_some() {
    startup.ready(Operation::Dictionary, Stage::Ready, None);
  }
  let stop = stop.map_err(|_| {
    startup.failed(
      Operation::Runtime,
      Stage::Runtime,
      Code::StartupRuntime,
      None,
    )
  })?;
  let Opened {
    store,
    shutdown,
    event,
  } = ctx
    .clone()
    .scope(sousarc_fjall::open_observed(&layout.db(), logger))
    .await
    .map_err(|error| {
      let cause = error
        .downcast_ref::<DbFailure>()
        .and_then(|db| db.event);
      startup.failed(
        Operation::Db,
        Stage::Open,
        Code::StartupStorage,
        cause,
      )
    })?;
  startup.ready(Operation::Db, Stage::Ready, event);
  let handles = HandleStore::new(store);
  let up = Upstream {
    origin: origin.origin().ascii_serialization(),
    public_path: inspection
      .public_url
      .as_ref()
      .map_or("", PublicUrl::path)
      .into(),
    client,
    document_limit: document_request_limit(
      config.authority.max_document_bytes,
    ),
    image_request_limit: config.images.request_limit(),
    max_relation_hops: config.authority.max_relation_hops,
    snapshots: Default::default(),
    handles: handles.clone(),
    dictionary,
  };
  let app = observation::wrap(
    router(layout, up.clone()),
    logger.clone(),
    &up.public_path,
  );
  drop(up);
  let server = match startup.prepare(
    Operation::Listener,
    Stage::Listen,
    bind(layout, cfg.listen).await,
  ) {
    Ok(server) => server,
    Err(code) => {
      drop(app);
      drop(handles);
      let _ = ctx.clone().scope(shutdown.close(DRAIN)).await;
      return Err(code);
    }
  };
  let handle = axum_server::Handle::new();
  let server = tls.wrap(server.handle(handle.clone()));
  let _ = ctx
    .event(Event::ServiceStart, Level::Info)
    .operation(Operation::Startup)
    .stage(Stage::Ready)
    .duration(startup.started.elapsed())
    .outcome(Outcome::Success)
    .emit();
  let (end, cleanup) = oneshot::channel();
  let job_logger = logger.clone();
  let job = tokio::spawn(async move {
    handles.cleanup(&job_logger, cleanup).await
  });
  let (mut result, deadline) = drain(
    server.serve(app.into_make_service()),
    handle,
    stop,
    end,
    job,
  )
  .await;
  logger.flush_recovery_failures();
  let remaining =
    deadline.saturating_duration_since(Instant::now());
  let close =
    ctx.clone().scope(shutdown.close(remaining)).await;
  let close_ok = close.is_ok();
  let cause = match close {
    Ok(event) => event,
    Err(error) => {
      let db = error.downcast_ref::<DbFailure>();
      let code =
        db.map_or(Code::DbUnavailable, |info| info.code);
      if result.is_ok() {
        result = Err(code);
      }
      db.and_then(|info| info.event)
    }
  };
  let mut row = match result {
    Ok(()) => ctx
      .event(Event::ServiceStop, Level::Info)
      .outcome(Outcome::Success),
    Err(code) => ctx
      .event(Event::ServiceStop, Level::Error)
      .outcome(Outcome::Failure)
      .code(code),
  }
  .operation(Operation::LogDrain)
  .stage(Stage::Stop);
  if let Some(id) = cause {
    row = row.reference(
      if close_ok {
        Relation::RelatedTo
      } else {
        Relation::CausedBy
      },
      id,
    );
  }
  let _ = row.emit();
  result
}

#[cfg(unix)]
pub(super) fn signals()
-> std::io::Result<impl Future<Output = ()>> {
  use tokio::signal::unix::{SignalKind, signal};
  let mut interrupt = signal(SignalKind::interrupt())?;
  let mut terminate = signal(SignalKind::terminate())?;
  Ok(async move {
    tokio::select! {
      _ = interrupt.recv() => {}
      _ = terminate.recv() => {}
    }
  })
}

#[cfg(not(unix))]
pub(super) fn signals()
-> std::io::Result<impl Future<Output = ()>> {
  Ok(async {
    let _ = tokio::signal::ctrl_c().await;
  })
}

async fn drain(
  server: impl Future<Output = std::io::Result<()>>,
  handle: axum_server::Handle<SocketAddr>,
  stop: impl Future<Output = ()>,
  end: oneshot::Sender<()>,
  mut job: tokio::task::JoinHandle<()>,
) -> (Result<(), Code>, Instant) {
  tokio::pin!(server);
  let result = tokio::select! {
    biased;
    _ = stop => None,
    result = &mut server => Some(result),
  };
  let deadline = Instant::now() + DRAIN;
  handle.graceful_shutdown(None);
  let _ = end.send(());
  let drained = timeout_at(deadline, async {
    let result = match result {
      Some(result) => result,
      None => server.await,
    };
    let job_result = (&mut job).await;
    result.map_err(|_| Code::InternalError)?;
    job_result.map_err(|_| Code::JobFailed)
  })
  .await;
  match drained {
    Ok(result) => (result, deadline),
    Err(_) => {
      handle.shutdown();
      job.abort();
      (Err(Code::StopTimeout), deadline)
    }
  }
}
