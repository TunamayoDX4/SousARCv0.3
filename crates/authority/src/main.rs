//! ユーザーと文書を管理する権威プロセスと、同じ保存契約を使う管理CLI。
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
use clap::{Parser, Subcommand};
use serde::Deserialize;
use sousarc_auth::{Auth, AuthConfig};
use sousarc_documents::BrowseSessionLimits;
use sousarc_model::external::default_max_relation_hops;
use sousarc_startup::{
  StartupError, bind_failure, io_cause, runtime_failure,
};
use sousarc_store::SharedStore;
use sousarc_transport::{
  TlsFile, default_document_limit, document_request_limit,
  relative, server_tls, settings,
};
use std::{
  env, io,
  net::SocketAddr,
  num::{NonZeroU32, NonZeroU64, NonZeroUsize},
  panic,
  path::{Path, PathBuf},
  process::ExitCode,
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
  session_idle_seconds: Option<NonZeroU64>,
  session_max_idle_seconds: Option<NonZeroU64>,
  search_dictionary: Option<PathBuf>,
}

impl Authority {
  fn session_limits(
    &self,
    file: &Path,
  ) -> Result<BrowseSessionLimits, StartupError> {
    BrowseSessionLimits::from_seconds(
      self.session_idle_seconds,
      self.session_max_idle_seconds,
    )
    .map_err(|_| {
      StartupError::new(
        "閲覧セッション期限の設定",
        "無操作期限が上限を超えています。",
        "無操作期限が上限以下になるように秒単位で指定してください。例 session_idle_seconds = 86400、session_max_idle_seconds = 604800。",
      )
      .with_config(file)
      .with_setting("authority.session_idle_seconds / authority.session_max_idle_seconds")
    })
  }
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
        let url = database_url(file, url_env)?;
        sousarc_postgres::open(&url)
        .await
        .map_err(|error| {
          error.downcast::<StartupError>().unwrap_or_else(|_| {
            StartupError::new(
              "PostgreSQL の初期化",
              "PostgreSQL の保存先を開けません。",
              "接続先の稼働状態とデータベースの利用権限を確認してください。",
            )
          })
          .with_config(file)
          .with_setting("storage.url_env")
          .into()
        })
      }
      Self::Fjall { path } => {
        let path = relative(file, path);
        sousarc_fjall::open(&path).map_err(|error| {
          error.downcast::<StartupError>().unwrap_or_else(|_| {
            StartupError::new(
              "Fjall の初期化",
              "Fjall の保存先を開けません。",
              "データディレクトリの場所と起動ユーザーの読み書き権限を確認してください。",
            ).with_target(path.display())
          })
          .with_config(file)
          .with_setting("storage.path")
          .into()
        })
      }
    }
  }
}

fn database_url(
  file: &Path,
  name: &str,
) -> Result<String, StartupError> {
  let cause = if name.is_empty() || name.contains(['=', '\0']) {
    "接続 URL を格納する環境変数の名前が無効です。"
  } else {
    match env::var(name) {
      Ok(url) if url.trim().is_empty() => {
        "接続 URL を格納する環境変数が空です。"
      }
      Ok(url) => return Ok(url),
      Err(env::VarError::NotPresent) => {
        "接続 URL を格納する環境変数が設定されていません。"
      }
      Err(env::VarError::NotUnicode(_)) => {
        "接続 URL を格納する環境変数の値が有効な Unicode 文字列ではありません。"
      }
    }
  };
  Err(StartupError::new(
    "PostgreSQL の接続設定",
    cause,
    "storage.url_env に環境変数名を指定し、起動プロセスの環境で有効な接続 URL を設定してください。変数名の例は SOUSARC_DATABASE_URL です。",
  )
  .with_config(file)
  .with_setting("storage.url_env"))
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
fn main() -> ExitCode {
  let args = Args::parse();
  let runtime = match runtime() {
    Ok(runtime) => runtime,
    Err(error) => {
      return error.report("SousARC Authority");
    }
  };
  match runtime.block_on(run(args)) {
    Ok(()) => ExitCode::SUCCESS,
    Err(error) => {
      if let Some(error) = error.downcast_ref::<StartupError>()
      {
        return error.report("SousARC Authority");
      }
      eprintln!("Error: {error:?}");
      ExitCode::FAILURE
    }
  }
}

fn runtime() -> Result<tokio::runtime::Runtime, StartupError> {
  const WORKER_THREADS: &str = "TOKIO_WORKER_THREADS";
  let cause = match env::var(WORKER_THREADS) {
    Ok(value) if value.parse::<NonZeroUsize>().is_err() => {
      Some(
        "Tokio のワーカースレッド数が正の整数ではありません。",
      )
    }
    Err(env::VarError::NotUnicode(_)) => Some(
      "Tokio のワーカースレッド数が有効な Unicode 文字列ではありません。",
    ),
    _ => None,
  };
  if let Some(cause) = cause {
    return Err(StartupError::new(
      "実行環境の初期化",
      cause,
      "環境変数 TOKIO_WORKER_THREADS に正の整数を指定するか、設定を外して既定のスレッド数を使ってください。",
    )
    .with_setting(WORKER_THREADS));
  }

  // Tokio はワーカーを起動できない場合にパニックすることがある。
  let previous_hook = panic::take_hook();
  panic::set_hook(Box::new(|_| {}));
  let runtime =
    panic::catch_unwind(tokio::runtime::Runtime::new);
  panic::set_hook(previous_hook);
  match runtime {
    Ok(result) => {
      result.map_err(|error| runtime_failure(&error))
    }
    Err(_) => Err(StartupError::new(
      "実行環境の初期化",
      "非同期ランタイムを開始できません。",
      "ワーカースレッド数、実行ユーザーのスレッド上限、システムの空きメモリーを確認してください。",
    )),
  }
}

async fn run(args: Args) -> Result<()> {
  let config: Config = settings(&args.config)?;
  let max_bytes = config.authority.max_document_bytes;
  if max_bytes == 0 {
    return Err(StartupError::new(
      "文書サイズ上限の設定",
      "文書の展開上限がゼロです。",
      "バイト数を正の整数で指定してください。例 max_document_bytes = 134217728。",
    )
    .with_config(&args.config)
    .with_setting("authority.max_document_bytes")
    .into());
  }
  let session_limits =
    config.authority.session_limits(&args.config)?;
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
        .await
        .map_err(|error| {
          bind_failure(
            &args.config,
            "authority.listen",
            cfg.listen,
            &error,
          )
        })?
        .into_std()
        .map_err(|error| {
          listener_failure(
            &args.config,
            cfg.listen,
            "待受ソケットを変換できません。",
            &error,
          )
        })?;
      let address = listener.local_addr().map_err(|error| {
        listener_failure(
          &args.config,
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
        ).with_config(&args.config)
      })?;
      let issuer = format!("{hostname}/{address}");
      let server = axum_server::from_tcp_rustls(
        listener,
        RustlsConfig::from_config(Arc::new(tls)),
      )
      .map_err(|error| {
        listener_failure(
          &args.config,
          address,
          "待受ソケットを HTTPS サーバーに渡せません。",
          &error,
        )
      })?;
      let auth = Auth::for_authority(
        store.clone(),
        config.auth,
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
        }).with_config(&args.config)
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
        ).with_config(&args.config))?;
      let dictionary = cfg
        .search_dictionary
        .as_deref()
        .map(|dir| {
          let path = relative(&args.config, dir);
          sousarc_lindera::DictionaryAnalyzer::load(&path)
            .map_err(|error| {
              dictionary_failure(&args.config, &path, &error)
            })
        })
        .transpose()?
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
          session_limits,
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
      server.serve(app.into_make_service()).await.map_err(
        |error| {
          listener_failure(
            &args.config,
            address,
            "HTTPS サーバーの処理が終了しました。",
            &error,
          )
        },
      )?;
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

fn dictionary_failure(
  file: &Path,
  path: &Path,
  error: &anyhow::Error,
) -> StartupError {
  let cause = match error
    .chain()
    .find_map(|cause| cause.downcast_ref::<io::Error>())
  {
    Some(error) => {
      format!("辞書を読めません。{}", io_cause(error))
    }
    None
      if error
        .chain()
        .any(|cause| cause.is::<serde_json::Error>()) =>
    {
      "辞書の metadata.json を読み取れません。".to_owned()
    }
    None => {
      "辞書のメタデータまたは構成ファイルを読み込めません。"
        .to_owned()
    }
  };
  StartupError::new(
    "Lindera 辞書の初期化",
    cause,
    "対応する Lindera の IPADIC または IPADIC-NEologd の展開済みディレクトリを指定し、メタデータと必要なファイルを確認してください。",
  )
  .with_config(file)
  .with_setting("authority.search_dictionary")
  .with_target(path.display())
}
