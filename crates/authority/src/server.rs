use super::{
  Failure, STOP_BUDGET, WRITER_BUDGET, authorize,
  config::PreparedConfig, external, mcp, search_dictionary,
};
use axum::{
  Router,
  http::{HeaderValue, header},
  middleware,
};
use axum_server::Handle;
use sousarc_auth::Auth;
use sousarc_config::AuthorityFile;
use sousarc_layout::Layout;
use sousarc_logging::{
  Code, Event, EventRef, Level, LogContext, Operation, Outcome,
  Relation, Stage, audit::AuditHandle,
};
use sousarc_startup::{StartupError, bind_failure, io_cause};
use sousarc_transport::{
  ObservedTls, TlsFile, document_request_limit, observation,
  relative,
};
use std::{
  io, net::SocketAddr, path::Path, sync::Arc, time::Duration,
};
use tokio::{
  sync::watch,
  task::JoinHandle,
  time::{Instant, timeout_at},
};
use tower_http::set_header::SetResponseHeaderLayer;

fn ready(
  ctx: &LogContext,
  op: Operation,
  related: Option<EventRef>,
) {
  let mut row = ctx
    .event(Event::ComponentReady, Level::Info)
    .operation(op)
    .stage(Stage::Ready)
    .outcome(Outcome::Success);
  if let Some(event) = related {
    row = row.reference(Relation::RelatedTo, event);
  }
  let _ = row.emit();
}

pub(crate) async fn serve(
  layout: &Layout,
  config: AuthorityFile,
  ctx: &LogContext,
  deadline: &mut Option<Instant>,
) -> Result<(), Failure> {
  let _ = ctx
    .event(Event::ServiceStart, Level::Info)
    .operation(Operation::Startup)
    .stage(Stage::Start)
    .emit();
  ready(ctx, Operation::Config, None);
  let mut op = Operation::Config;
  let result =
    start(layout, config, ctx, deadline, &mut op).await;
  let event = if deadline.is_some() {
    Event::ServiceStop
  } else {
    Event::ServiceStart
  };
  let stage = match (event, op) {
    (Event::ServiceStop, _) => Stage::Stop,
    (_, Operation::Config) => Stage::Config,
    (_, Operation::Tls) => Stage::Tls,
    (_, Operation::Listener) => Stage::Listen,
    (_, Operation::Db) => Stage::Open,
    _ => Stage::Prepare,
  };
  match &result {
    Err(error) => {
      let code = error.code();
      let outcome = if code == Code::DbResultUnknown {
        Outcome::Unknown
      } else {
        Outcome::Failure
      };
      let _ = ctx
        .event(event, Level::Error)
        .operation(op)
        .stage(stage)
        .outcome(outcome)
        .code(code)
        .emit();
    }
    Ok(()) => {
      let _ = ctx
        .event(Event::ServiceStop, Level::Info)
        .operation(Operation::Startup)
        .stage(Stage::Stop)
        .outcome(Outcome::Success)
        .emit();
    }
  }
  result
}

async fn start(
  layout: &Layout,
  config: AuthorityFile,
  ctx: &LogContext,
  deadline: &mut Option<Instant>,
  op: &mut Operation,
) -> Result<(), Failure> {
  let file = layout.config();
  let PreparedConfig {
    authority: cfg,
    storage,
    auth: auth_config,
    images,
    dictionary,
    session_limits,
  } = PreparedConfig::prepare(layout, config)?;
  let max_bytes = cfg.max_document_bytes;
  if dictionary.is_some() {
    ready(ctx, Operation::Dictionary, None);
  }
  *op = Operation::Auth;
  let auth_config = auth_config
    .prepare()
    .map_err(|error| error.with_config(&file))?
    .with_batch_export(cfg.batch_export_enabled);
  let _ = ctx
    .event(Event::ComponentReady, Level::Info)
    .operation(Operation::Auth)
    .stage(Stage::Prepare)
    .outcome(Outcome::Success)
    .emit();
  *op = Operation::Tls;
  let tls = ObservedTls::new(
    ctx.logger().clone(),
    TlsFile {
      setting: "authority.cert",
      path: &relative(&file, &cfg.cert),
    },
    TlsFile {
      setting: "authority.key",
      path: &relative(&file, &cfg.key),
    },
    Some(TlsFile {
      setting: "authority.client_ca",
      path: &relative(&file, &cfg.client_ca),
    }),
  )
  .map_err(|error| error.with_config(&file))?;
  ready(ctx, Operation::Tls, None);
  *op = Operation::Listener;
  let listener = tokio::net::TcpListener::bind(cfg.listen)
    .await
    .map_err(|error| {
      bind_failure(
        &file,
        "authority.listen",
        cfg.listen,
        &error,
      )
    })?
    .into_std()
    .map_err(|error| {
      listener_failure(
        &file,
        cfg.listen,
        "待受ソケットを変換できません。",
        &error,
      )
    })?;
  let address = listener.local_addr().map_err(|error| {
    listener_failure(
      &file,
      cfg.listen,
      "待受ソケットのローカルアドレスを取得できません。",
      &error,
    )
  })?;
  let hostname = whoami::fallible::hostname().map_err(|error| {
        StartupError::new(
          "認証の発行元の識別",
          format!("システムのホスト名を取得できません。{}", io_cause(&error)),
          "実行環境のホスト名が設定され、起動ユーザーが取得できることを確認してください。",
        ).with_config(&file)
      })?;
  let issuer = format!("{hostname}/{address}");
  let server =
    axum_server::from_tcp(listener).map_err(|error| {
      listener_failure(
        &file,
        address,
        "待受ソケットを HTTPS サーバーに渡せません。",
        &error,
      )
    })?;

  *op = Operation::Runtime;
  let mut signals = Signals::new().map_err(|error| {
    sousarc_startup::runtime_failure(&error)
  })?;
  let handle = Handle::new();
  let server = tls.wrap(server.handle(handle.clone()));
  *op = Operation::Db;
  let opened =
    storage.open_observed(&file, ctx.logger()).await?;
  ready(ctx, Operation::Db, opened.event);
  let store = opened.store;
  let result = async {
    *op = Operation::AuditDelivery;
    let audit = AuditHandle::open(store.clone(), ctx.logger().clone(), &layout.data()).await?;
    // The handle can deliberately start in revoke-only mode.
    if audit.destination().is_some() && audit.maintain().await.is_ok() {
      ready(ctx, Operation::AuditDelivery, None);
    }
    *op = Operation::Auth;
    let auth = Auth::from_prepared_authority_observed(
      store.clone(), auth_config, &issuer, ctx.logger().clone(), audit.clone(),
    ).await.map_err(|error| {
      error.downcast::<StartupError>().unwrap_or_else(|_| StartupError::new(
        "認証の初期化", "認証処理を開始できません。",
        "認証設定と保存先へのアクセスを確認してください。",
      )).with_config(&file)
    })?;
    ready(ctx, Operation::Auth, opened.event);
    *op = Operation::ExternalCleanup;
    let cleanup = sousarc_documents::start_browse_session_cleanup(store.clone()).await
      .map_err(|_| StartupError::new(
        "閲覧セッションの初回整理",
        "期限切れセッションを読み取りまたは削除できません。",
        "保存先の稼働状態、読み書き権限、保存データの形式を確認してください。",
      ).with_config(&file))?;
    ready(ctx, Operation::ExternalCleanup, None);
    let hooks = sousarc_documents::hooks::DocumentHooks::standard();
    let dispatcher = hooks.spawn(store.clone());
    ready(ctx, Operation::HookDelivery, None);
    let images = images.start(store.clone());
    let recovery = Arc::downgrade(&images);
    ready(ctx, Operation::ImagesRecover, None);

      let read = sousarc_documents::router_with_dictionary(
        store.clone(),
        max_bytes,
        dictionary.clone(),
      );
      let mcp = mcp::router(auth.clone(), read.clone());
      // Browser and delegated reads share storage, limits and one recovery loop.

      let external = external::router(
        auth.clone(),
        store.clone(),
        sousarc_documents::external_read_router_with_limits(
          store.clone(),
          max_bytes,
          dictionary.clone(),
          cfg.max_relation_hops,
          session_limits,
        )
        .layer(axum::Extension(images.clone())),
        sousarc_documents::external_write_router(
          store.clone(),
          max_bytes,
          document_request_limit(max_bytes),
          hooks.clone(),
        ),
      );
      let docs = read
        .merge(images.router())
        .merge(sousarc_documents::transfer_router(
          store.clone(),
          max_bytes,
          images.clone(),
          hooks.clone(),
          auth.public_base().to_owned(),
        ))
        .merge(search_dictionary::router(dictionary))
        .merge(sousarc_documents::editor_router(
          store.clone(),
          max_bytes,
          document_request_limit(max_bytes),
          hooks,
        ))
        .route_layer(middleware::from_fn_with_state(
          auth.clone(),
          authorize,
        ));
      let app = Router::new()
        .merge(external)
        .merge(auth.oauth_router())
        .nest("/api/v1/auth", auth.router())
        .nest("/api/v1", docs.merge(mcp))
        .layer(SetResponseHeaderLayer::overriding(
          header::CACHE_CONTROL,
          HeaderValue::from_static("no-store"),
        ));
    let app = observation::wrap(app, ctx.logger().clone(), "");
    let (stop, signal) = watch::channel(false);
    let worker = audit.clone();
    let mut delivery = tokio::spawn(async move { worker.run(signal).await });
    *op = Operation::Listener;
    let _ = ctx.event(Event::ServiceStart, Level::Info)
      .operation(Operation::Listener).stage(Stage::Ready).outcome(Outcome::Success).emit();

    let mut serving = Box::pin(server.serve(app.into_make_service()));
    let mut periodic = tokio::time::interval(Duration::from_secs(60));
    let mut job_failed = false;
    let mut result = loop {
      tokio::select! {
        result = &mut serving => break Some(result),
        _ = signals.wait() => break None,
        _ = periodic.tick() => {
          ctx.logger().flush_recovery_failures();
          if cleanup.is_finished() || dispatcher.is_finished() || delivery.is_finished() {
            job_failed = true;
            break None;
          }
        },
      }
    };
    let until = Instant::now() + STOP_BUDGET;
    *deadline = Some(until);
    let drain_by = until - WRITER_BUDGET;
    cleanup.abort();
    dispatcher.abort();
    handle.graceful_shutdown(None);
    if result.is_none() {
      result = timeout_at(drain_by, &mut serving).await.ok();
    }
    drop(serving);
    let served = match result {
      Some(Ok(())) => Ok(()),
      Some(Err(error)) => Err(Failure::from(listener_failure(
        &file, address, "HTTPS サーバーの処理が終了しました。", &error,
      ))),
      None => {
        handle.shutdown();
        Err(Failure::from(Code::StopTimeout))
      }
    };
    drop(images);
    let quiet = timeout_at(drain_by, async {
      let (cleaned, dispatched) = tokio::join!(stop_job(cleanup), stop_job(dispatcher));
      while recovery.strong_count() > 0 {
        tokio::time::sleep(Duration::from_millis(10)).await;
      }
      auth.wait_for_commits().await;
      cleaned.and(dispatched)
    }).await.unwrap_or(Err(Code::StopTimeout));
    ctx.logger().flush_recovery_failures();
    stop.send_replace(true);
    let drained = match timeout_at(drain_by, &mut delivery).await {
      Ok(Ok(())) => audit.drain_until(drain_by).await.map_err(|code| {
        if code == Code::StopTimeout { Failure::ReportedTimeout } else { Failure::from(code) }
      }),
      Ok(Err(_)) => Err(Failure::from(Code::InternalError)),
      Err(_) => {
        delivery.abort();
        Err(Failure::from(Code::StopTimeout))
      }
    };
    let stopped = served.and(quiet.map_err(Failure::from));
    if matches!(drained, Err(Failure::ReportedTimeout)) &&
      stopped.as_ref().is_err_and(|error| error.code() == Code::StopTimeout) {
      return drained;
    }
    stopped.and(drained)?;
    if job_failed { return Err(Failure::from(Code::JobFailed)); }
    Ok(())
  }.await;
  drop(store);
  let budget = deadline.map_or(WRITER_BUDGET, |until| {
    (until - WRITER_BUDGET)
      .saturating_duration_since(Instant::now())
  });
  let closed =
    opened.shutdown.close(budget).await.map_err(|error| {
      Failure::from(
        error
          .downcast_ref::<sousarc_logging::storage::DbFailure>()
          .map_or(Code::DbUnavailable, |db| db.code),
      )
    });
  result.and(closed.map(|_| ()))
}

async fn stop_job(job: JoinHandle<()>) -> Result<(), Code> {
  match job.await {
    Err(error) if error.is_cancelled() => Ok(()),
    _ => Err(Code::InternalError),
  }
}

#[cfg(unix)]
struct Signals {
  terminate: tokio::signal::unix::Signal,
  interrupt: tokio::signal::unix::Signal,
}

#[cfg(unix)]
impl Signals {
  fn new() -> io::Result<Self> {
    use tokio::signal::unix::{SignalKind, signal};
    Ok(Self {
      terminate: signal(SignalKind::terminate())?,
      interrupt: signal(SignalKind::interrupt())?,
    })
  }

  async fn wait(&mut self) {
    tokio::select! {
      _ = self.terminate.recv() => (),
      _ = self.interrupt.recv() => (),
    }
  }
}

#[cfg(not(unix))]
struct Signals;

#[cfg(not(unix))]
impl Signals {
  fn new() -> io::Result<Self> {
    Ok(Self)
  }
  async fn wait(&mut self) {
    let _ = tokio::signal::ctrl_c().await;
  }
}

fn listener_failure(
  file: &Path,
  address: SocketAddr,
  cause: &str,
  error: &io::Error,
) -> StartupError {
  StartupError::new(
    "HTTPS 待受",
    format!("{cause}{}", io_cause(error)),
    "listen の IP アドレスとポート、起動ユーザーの権限を確認してください。",
  )
  .with_config(file)
  .with_setting("authority.listen")
  .with_target(address)
}
