//! ユーザーと文書を管理する権威プロセスと、同じ保存契約を使う管理CLI。
mod external;
mod mcp;
mod search_dictionary;
use anyhow::{Context, Result, ensure};
use axum::{
  Router,
  extract::{Request, State},
  http::{HeaderValue, StatusCode, header},
  middleware::{self, Next},
  response::Response,
};
use axum_server::tls_rustls::RustlsConfig;
use clap::{Parser, Subcommand};
use serde::Deserialize;
use sousarc_auth::{Auth, AuthConfig};
use sousarc_model::external::default_max_relation_hops;
use sousarc_store::SharedStore;
use sousarc_transport::{
  TlsFile, default_document_limit, document_request_limit,
  relative, server_tls, settings,
};
use std::num::NonZeroU32;
use std::{
  env,
  net::SocketAddr,
  path::{Path, PathBuf},
  sync::Arc,
};
use tower_http::set_header::SetResponseHeaderLayer;

#[derive(Parser)]
struct Args {
  #[command(subcommand)]
  command: Command,
  #[arg(
    long,
    global = true,
    default_value = "examples/local.toml"
  )]
  config: PathBuf,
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
#[derive(Deserialize)]
struct Config {
  authority: Authority,
  storage: Storage,
  auth: AuthConfig,
}
#[derive(Deserialize)]
struct Authority {
  listen: SocketAddr,
  cert: PathBuf,
  key: PathBuf,
  client_ca: PathBuf,
  #[serde(default = "default_document_limit")]
  max_document_bytes: usize,
  #[serde(default = "default_max_relation_hops")]
  max_relation_hops: NonZeroU32,
  #[serde(flatten)]
  session_limits: sousarc_documents::BrowseSessionLimits,
  search_dictionary: Option<PathBuf>,
}
#[derive(Deserialize)]
#[serde(tag = "driver", rename_all = "lowercase")]
enum Storage {
  Postgresql {
    #[serde(default = "database_env")]
    url_env: String,
  },
  Fjall {
    path: PathBuf,
  },
}
fn database_env() -> String {
  "SOUSARC_DATABASE_URL".to_owned()
}
impl Storage {
  async fn open(&self, file: &Path) -> Result<SharedStore> {
    match self {
      Self::Postgresql { url_env } => {
        sousarc_postgres::open(
          &env::var(url_env).with_context(|| {
            format!("DB接続用の環境変数 {url_env} が必要です")
          })?,
        )
        .await
      }
      Self::Fjall { path } => {
        sousarc_fjall::open(&relative(file, path))
      }
    }
  }
}
async fn authorize(
  State(auth): State<Auth>,
  mut request: Request,
  next: Next,
) -> Result<Response, StatusCode> {
  let user = auth.current_user(request.headers()).await?;
  if matches!(
    *request.method(),
    axum::http::Method::POST | axum::http::Method::QUERY
  ) && !auth.is_same_origin_write(request.headers())
  {
    return Err(StatusCode::FORBIDDEN);
  }
  request.extensions_mut().insert(user);
  Ok(next.run(request).await)
}
#[tokio::main]
async fn main() -> Result<()> {
  let args = Args::parse();
  let config: Config = settings(&args.config)?;
  let max_bytes = config.authority.max_document_bytes;
  ensure!(
    max_bytes > 0,
    "文書の展開上限には正の値を指定してください"
  );
  let store = config.storage.open(&args.config).await?;
  match args.command {
    Command::Serve => {
      let cfg = config.authority;
      let tls = server_tls(
        TlsFile {
          setting: "authority.cert",
          path: &relative(&args.config, &cfg.cert),
        },
        TlsFile {
          setting: "authority.key",
          path: &relative(&args.config, &cfg.key),
        },
        Some(TlsFile {
          setting: "authority.client_ca",
          path: &relative(&args.config, &cfg.client_ca),
        }),
      )
      .map_err(|error| error.with_config(&args.config))?;
      let listener = tokio::net::TcpListener::bind(cfg.listen)
        .await?
        .into_std()?;
      let address = listener.local_addr()?;
      let hostname = whoami::fallible::hostname()?;
      let issuer = format!("{hostname}/{address}");
      let server = axum_server::from_tcp_rustls(
        listener,
        RustlsConfig::from_config(Arc::new(tls)),
      )?;
      let auth = Auth::for_authority(
        store.clone(),
        config.auth,
        &issuer,
      )
      .await?;
      let hooks =
        sousarc_documents::hooks::DocumentHooks::standard();
      let _dispatcher = hooks.spawn(store.clone());
      let _session_cleanup =
        sousarc_documents::start_browse_session_cleanup(
          store.clone(),
        )
        .await?;
      let dictionary = cfg
        .search_dictionary
        .as_deref()
        .map(|dir| {
          sousarc_lindera::DictionaryAnalyzer::load(&relative(
            &args.config,
            dir,
          ))
        })
        .transpose()
        .context("load configured search dictionary")?
        .map(Arc::new);
      let read = sousarc_documents::router_with_dictionary(
        store.clone(),
        max_bytes,
        dictionary.clone(),
      );
      let mcp = mcp::router(auth.clone(), read.clone());
      let external = external::router(
        auth.clone(),
        store.clone(),
        sousarc_documents::external_read_router_with_limits(
          store.clone(),
          max_bytes,
          dictionary.clone(),
          cfg.max_relation_hops,
          cfg.session_limits,
        ),
        sousarc_documents::external_write_router(
          store.clone(),
          max_bytes,
          document_request_limit(max_bytes),
          hooks.clone(),
        ),
      );
      let docs = read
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
      server.serve(app.into_make_service()).await?;
    }
    Command::SeedSprites { owner, fresh_keys } => {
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
