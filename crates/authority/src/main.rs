//! ユーザーと文書を管理する権威プロセスと、同じ保存契約を使う管理CLI。
mod config;
mod external;
mod mcp;
mod search_dictionary;
use anyhow::{Context, Result};
use axum::{
  Router,
  extract::{Request, State},
  http::{HeaderValue, StatusCode, header},
  middleware::{self, Next},
  response::Response,
};
use axum_server::tls_rustls::RustlsConfig;
use clap::{
  CommandFactory, Parser, Subcommand, error::ErrorKind,
};
use config::PreparedConfig;
use sousarc_auth::Auth;
use sousarc_layout::{Layout, Role, ServerArgs};
use sousarc_startup::{StartupError, bind_failure, io_cause};
use sousarc_transport::{
  TlsFile, document_request_limit, relative, server_tls,
  startup_runtime,
};
use std::{
  io, net::SocketAddr, path::Path, process::ExitCode, sync::Arc,
};
use tower_http::set_header::SetResponseHeaderLayer;

#[derive(Parser)]
struct Args {
  #[command(flatten)]
  server: ServerArgs,
  #[command(subcommand)]
  command: Option<Command>,
}
#[derive(Subcommand)]
enum Command {
  /// 権威APIを起動する。
  Serve,
  /// 登録済みの所有者にスプライトのサンプルを一括投入する。
  SeedSprites {
    #[arg(long)]
    owner: String,
    /// Book と Page の UUID を新規発行する。
    #[arg(long)]
    fresh_keys: bool,
  },
  /// 所有者の文書から前方一致索引を再生成する。
  Reindex {
    #[arg(long)]
    owner: String,
  },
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
      return Err(StatusCode::FORBIDDEN);
    }
    user
  };
  request.extensions_mut().insert(user);
  Ok(next.run(request).await)
}
fn main() -> ExitCode {
  let args = Args::parse();
  if args.command.is_none() && !args.server.build_info {
    Args::command()
      .error(
        ErrorKind::MissingSubcommand,
        "サブコマンドを指定してください。",
      )
      .exit();
  }
  let layout = match args.server.initialize(
    Role::Authority,
    option_env!("SOUSARC_BUILD_INFO_AUTHORITY"),
  ) {
    Ok(Some(layout)) => layout,
    Ok(None) => return ExitCode::SUCCESS,
    Err(error) => {
      return error.report(Role::Authority.binary());
    }
  };
  let runtime = match startup_runtime() {
    Ok(runtime) => runtime,
    Err(error) => {
      return error.report(Role::Authority.binary());
    }
  };
  match runtime.block_on(run(
    args.command.expect("subcommand required"),
    layout,
  )) {
    Ok(()) => ExitCode::SUCCESS,
    Err(error) => {
      if let Some(error) = error.downcast_ref::<StartupError>()
      {
        return error.report(Role::Authority.binary());
      }
      eprintln!("Error: {error:?}");
      ExitCode::FAILURE
    }
  }
}

async fn run(command: Command, layout: Layout) -> Result<()> {
  let file = layout.config();
  let PreparedConfig {
    authority: cfg,
    storage,
    auth: auth_config,
    images,
    dictionary,
    session_limits,
  } = PreparedConfig::load(&layout, &command)?;
  let max_bytes = cfg.max_document_bytes;
  match command {
    Command::Serve => {
      let auth_config = auth_config
        .prepare()
        .map_err(|error| error.with_config(&file))?
        .with_batch_export(cfg.batch_export_enabled);
      let tls = server_tls(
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
      let server = axum_server::from_tcp_rustls(
        listener,
        RustlsConfig::from_config(Arc::new(tls)),
      )
      .map_err(|error| {
        listener_failure(
          &file,
          address,
          "待受ソケットを HTTPS サーバーに渡せません。",
          &error,
        )
      })?;
      let store = storage.open(&file).await?;
      let auth = Auth::from_prepared_authority(
        store.clone(),
        auth_config,
        &issuer,
      )
      .await
      .map_err(|error| {
        error.downcast::<StartupError>().unwrap_or_else(|_| {
          StartupError::new(
            "認証の初期化",
            "認証処理を開始できません。",
            "認証設定と保存先へのアクセスを確認してください。",
          )
        }).with_config(&file)
      })?;
      let hooks =
        sousarc_documents::hooks::DocumentHooks::standard();
      let _dispatcher = hooks.spawn(store.clone());
      let _session_cleanup =
        sousarc_documents::start_browse_session_cleanup(
          store.clone(),
        )
        .await
        .map_err(|_| StartupError::new(
          "閲覧セッションの初回整理",
          "期限切れセッションを読み取りまたは削除できません。",
          "保存先の稼働状態、読み書き権限、保存データの形式を確認してください。",
        ).with_config(&file))?;
      let read = sousarc_documents::router_with_dictionary(
        store.clone(),
        max_bytes,
        dictionary.clone(),
      );
      let mcp = mcp::router(auth.clone(), read.clone());
      // Browser and delegated reads share storage, limits and one recovery loop.
      let images = images.start(store.clone());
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
          auth.public_origin().to_owned(),
        ))
        .merge(search_dictionary::router(dictionary))
        .merge(sousarc_documents::editor_router(
          store,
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
      eprintln!("SousARC 権威 https://{address}");
      server.serve(app.into_make_service()).await.map_err(
        |error| {
          listener_failure(
            &file,
            address,
            "HTTPS サーバーの処理が終了しました。",
            &error,
          )
        },
      )?;
    }
    Command::SeedSprites { owner, fresh_keys } => {
      let store = storage.open(&file).await?;
      let user = sousarc_auth::lookup_user(&store, &owner)
        .await?
        .context("登録済みユーザーを指定してください")?;
      sousarc_documents::seed_sprites_with_fresh_keys(
        &store, &user, max_bytes, fresh_keys,
      )
      .await?;
      println!(
        "所有者 {} のスプライト文書を確認しました",
        user.id
      );
    }
    Command::Reindex { owner } => {
      let store = storage.open(&file).await?;
      let user = sousarc_auth::lookup_user(&store, &owner)
        .await?
        .context("登録済みユーザーを指定してください")?;
      sousarc_documents::reindex(&store, &user, max_bytes)
        .await?;
      println!("所有者 {} の検索索引を更新しました", user.id);
    }
  }
  Ok(())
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

#[cfg(test)]
mod startup_tests;

#[cfg(test)]
mod reference_sources_tests {
  use super::*;
  use axum::{body::Body, http::Method};
  use serde_json::json;
  use sousarc_store::Batch;
  use tower::ServiceExt;

  #[tokio::test]
  async fn browser_query_requires_cookie_origin_and_csrf() {
    const ORIGIN: &str = "https://localhost:8443";
    const COOKIE: &str = "__Host-sousarc-session=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    const SESSION: &str = "auth/session/DwBzhbb51LfusnSGBa_hqYSgo7-j8BTQnip4TOnlzRo";
    let dir = tempfile::tempdir().unwrap();
    let store =
      sousarc_fjall::open(&dir.path().join("db")).unwrap();
    let auth = Auth::for_authority(
      store.clone(),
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
    let app = sousarc_documents::router(store, 1024)
      .route_layer(middleware::from_fn_with_state(
        auth, authorize,
      ));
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
        .uri("/reference-sources")
        .header(header::COOKIE, cookie)
        .header(header::ORIGIN, origin)
        .header("x-sousarc-csrf", csrf)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"keys":[]}"#))
        .unwrap();
      assert_eq!(
        app.clone().oneshot(req).await.unwrap().status(),
        status
      );
    }
  }
}
