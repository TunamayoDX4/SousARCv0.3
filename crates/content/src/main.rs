//! ブラウザ向けHTTPSと、固定の権威サーバーへのAPI中継。
mod external;
mod mcp;
mod search_cache;
mod search_dictionary;
use axum::{
  Router,
  body::{Body, to_bytes},
  extract::{Request, State},
  http::{HeaderName, HeaderValue, Method, StatusCode, header},
  response::{IntoResponse, Response},
  routing::get,
};
use axum_server::tls_rustls::RustlsConfig;
use clap::Parser;
use search_cache::{Key, MAX_SNAPSHOT, SnapshotCache, Version};
use search_dictionary::DictionaryMirror;
use serde::{Deserialize, Serialize};
use sousarc_model::external::default_max_relation_hops;
use sousarc_startup::{
  StartupError, bind_failure, io_cause, runtime_failure,
};
use sousarc_transport::{
  TlsFile, client_tls, default_document_limit,
  document_request_limit, relative, server_tls, settings,
};
use std::{
  env, io,
  net::SocketAddr,
  num::{NonZeroU32, NonZeroUsize},
  path::{Path, PathBuf},
  process::ExitCode,
  sync::Arc,
  time::Duration,
};
use tower_http::{
  services::{ServeDir, ServeFile},
  set_header::SetResponseHeaderLayer,
};

#[derive(Parser)]
struct Args {
  #[arg(long)]
  config: PathBuf,
}
#[derive(Deserialize)]
struct FileConfig {
  content: Config,
  #[serde(default)]
  authority: DocumentLimits,
}

#[derive(Deserialize)]
struct DocumentLimits {
  #[serde(default = "default_document_limit")]
  max_document_bytes: usize,
  #[serde(default = "default_max_relation_hops")]
  max_relation_hops: NonZeroU32,
}

impl Default for DocumentLimits {
  fn default() -> Self {
    Self {
      max_document_bytes: default_document_limit(),
      max_relation_hops: default_max_relation_hops(),
    }
  }
}
#[derive(Deserialize)]
struct Config {
  listen: SocketAddr,
  cert: PathBuf,
  key: PathBuf,
  authority_url: String,
  authority_ca: PathBuf,
  client_cert: PathBuf,
  client_key: PathBuf,
  ui_dir: PathBuf,
  handle_store: Option<PathBuf>,
  search_dictionary: Option<PathBuf>,
}
#[derive(Clone)]
struct Upstream {
  origin: String,
  client: reqwest::Client,
  document_limit: usize,
  max_relation_hops: NonZeroU32,
  snapshots: SnapshotCache,
  handles: external::HandleStore,
  dictionary: Option<DictionaryMirror>,
}

#[derive(Serialize)]
struct ApiError {
  error: &'static str,
}

fn api_error(
  status: StatusCode,
  error: &'static str,
) -> Response {
  (status, axum::Json(ApiError { error })).into_response()
}

fn upstream_response(
  response: &reqwest::Response,
) -> axum::http::response::Builder {
  let mut builder =
    Response::builder().status(response.status());
  for name in [
    "content-type",
    "set-cookie",
    "retry-after",
    "www-authenticate",
    "allow",
  ] {
    for value in response.headers().get_all(name) {
      builder = builder.header(name, value);
    }
  }
  builder
}

// The private upstream uses its own TLS name. Carry the original public
// authority as Host only on the legacy MCP route for the SDK host check.
fn mcp_host(
  uri: &axum::http::Uri,
  headers: &axum::http::HeaderMap,
) -> Option<header::HeaderValue> {
  let mut hosts = headers.get_all(header::HOST).iter();
  let host = match hosts.next() {
    Some(raw) => Some(raw.to_str().ok()?),
    None => None,
  };
  if hosts.next().is_some() {
    return None;
  }
  let authority = uri.authority().map(|a| a.as_str());
  if let (Some(h), Some(a)) = (host, authority)
    && !a.eq_ignore_ascii_case(h)
  {
    return None;
  }
  let value = host.or(authority)?;
  let parsed =
    value.parse::<axum::http::uri::Authority>().ok()?;
  if parsed.host().is_empty() || value.contains('@') {
    return None;
  }
  header::HeaderValue::from_str(value).ok()
}

async fn proxy(
  State(up): State<Upstream>,
  req: Request,
) -> Response {
  let (parts, body) = req.into_parts();
  let path = parts
    .uri
    .path_and_query()
    .map(|p| p.as_str())
    .unwrap_or("/");
  let Ok(target) =
    reqwest::Url::parse(&format!("{}{path}", up.origin))
  else {
    return api_error(
      StatusCode::BAD_REQUEST,
      "invalid_request",
    );
  };
  if target.path() != parts.uri.path()
    || parts.uri.path().contains('\\')
  {
    return api_error(
      StatusCode::BAD_REQUEST,
      "invalid_request",
    );
  }
  let oauth = parts.uri.path().starts_with("/oauth/");
  let limit = match (&parts.method, parts.uri.path()) {
    (&axum::http::Method::POST, "/api/v1/library/command") => {
      document_request_limit(0)
    }
    (&axum::http::Method::POST, path)
      if is_editor_path(path) =>
    {
      up.document_limit
    }
    _ => 128 * 1024,
  };
  let cache_key = (parts.method == axum::http::Method::GET)
    .then(|| Key::for_snapshot(path, &parts.headers))
    .flatten();
  if let Some(key) = &cache_key
    && let Some(cached) = up.snapshots.lookup(key)
  {
    let uri = format!(
      "{}/api/v1/search/books/{}/revision",
      up.origin, key.book
    );
    let mut check = up.client.get(uri);
    for cookie in parts.headers.get_all(header::COOKIE) {
      check = check.header(header::COOKIE, cookie);
    }
    let Ok(reply) = check.send().await else {
      return api_error(StatusCode::BAD_GATEWAY, "unavailable");
    };
    if !reply.status().is_success() {
      up.snapshots.remove(key);
      return Response::builder()
        .status(reply.status())
        .body(Body::empty())
        .unwrap();
    }
    if let Ok(bytes) = reply.bytes().await
      && let Ok(current) =
        serde_json::from_slice::<Version>(&bytes)
      && current.revision == cached.revision
    {
      return Response::builder()
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(cached.bytes))
        .unwrap();
    }
    up.snapshots.remove(key);
  }
  let bytes = match to_bytes(body, limit).await {
    Ok(b) => b,
    Err(_) => {
      return api_error(
        StatusCode::PAYLOAD_TOO_LARGE,
        "invalid_request",
      );
    }
  };
  if parts.method == Method::GET
    && let Some(dictionary) = &up.dictionary
    && let Some(response) = dictionary
      .response(&up, &parts.uri, &parts.headers)
      .await
  {
    return response;
  }
  let mut outgoing = up.client.request(parts.method, target);
  for name in [
    "accept",
    "content-type",
    "cookie",
    "origin",
    "x-sousarc-csrf",
  ] {
    for value in parts.headers.get_all(name) {
      outgoing = outgoing.header(name, value);
    }
  }
  if matches!(
    parts.uri.path(),
    "/api/v1/mcp" | "/oauth/token" | "/oauth/revoke"
  ) {
    for value in parts.headers.get_all(header::AUTHORIZATION) {
      outgoing = outgoing.header(header::AUTHORIZATION, value);
    }
  }
  if parts.uri.path() == "/api/v1/mcp" {
    let Some(host) = mcp_host(&parts.uri, &parts.headers)
    else {
      return api_error(
        StatusCode::BAD_REQUEST,
        "invalid_host",
      );
    };
    outgoing = outgoing
      .version(reqwest::Version::HTTP_11)
      .header(header::HOST, host);
    for value in parts.headers.get_all("mcp-protocol-version") {
      outgoing = outgoing.header("mcp-protocol-version", value);
    }
  }
  let Ok(response) = outgoing.body(bytes).send().await else {
    return api_error(StatusCode::BAD_GATEWAY, "unavailable");
  };
  let mut builder = upstream_response(&response);
  if oauth {
    for name in [
      header::LOCATION,
      header::CONTENT_SECURITY_POLICY,
      header::PRAGMA,
    ] {
      if let Some(value) = response.headers().get(&name) {
        builder = builder.header(name, value);
      }
    }
  }
  if let Some(key) = cache_key
    && response.status() == StatusCode::OK
    && response
      .content_length()
      .is_some_and(|size| size <= MAX_SNAPSHOT)
  {
    let Ok(bytes) = response.bytes().await else {
      return api_error(StatusCode::BAD_GATEWAY, "unavailable");
    };
    up.snapshots.insert(key, bytes.clone());
    return builder
      .body(Body::from(bytes))
      .expect("valid snapshot headers");
  }
  builder
    .body(Body::from_stream(response.bytes_stream()))
    .expect("検証済みHTTPヘッダー")
}

fn is_editor_path(path: &str) -> bool {
  path == "/api/v1/pages"
    || [
      ("/api/v1/documents/", "/edit"),
      ("/api/v1/workshops/", "/tree/move-entries"),
    ]
    .into_iter()
    .any(|(prefix, suffix)| {
      path
        .strip_prefix(prefix)
        .and_then(|tail| tail.strip_suffix(suffix))
        .is_some_and(|key| {
          !key.is_empty() && !key.contains('/')
        })
    })
}

const PROGRAM: &str = "sousarc-content";

fn main() -> ExitCode {
  let runtime = match build_runtime() {
    Ok(runtime) => runtime,
    Err(error) => return error.report(PROGRAM),
  };
  match runtime.block_on(async {
    let file = Args::parse().config;
    run(&file).await
  }) {
    Ok(()) => ExitCode::SUCCESS,
    Err(error) => error.report(PROGRAM),
  }
}

fn build_runtime()
-> Result<tokio::runtime::Runtime, StartupError> {
  const WORKER_THREADS: &str = "TOKIO_WORKER_THREADS";
  let mut builder = tokio::runtime::Builder::new_multi_thread();
  match env::var(WORKER_THREADS) {
    Err(env::VarError::NotPresent) => {}
    value => {
      // Tokio は不正な環境変数の値を含むメッセージでパニックする。
      let threads = value
        .ok()
        .and_then(|value| value.parse::<NonZeroUsize>().ok())
        .ok_or_else(|| {
          StartupError::new(
            "実行環境の初期化",
            "ワーカースレッド数を正の整数として読み取れません。",
            "1 以上の整数（例 4）を指定するか、この環境変数を削除してください。",
          )
          .with_setting(WORKER_THREADS)
        })?;
      builder.worker_threads(threads.get());
    }
  }
  builder
    .enable_all()
    .build()
    .map_err(|error| runtime_failure(&error))
}

async fn run(file: &Path) -> Result<(), StartupError> {
  let config = settings::<FileConfig>(file)?;
  let document_limit =
    document_request_limit(config.authority.max_document_bytes);
  let cfg = config.content;
  let path = |p: &Path| relative(file, p);
  let authority_url_error = |cause| {
    StartupError::new(
      "権威サーバーの接続先確認",
      cause,
      "https://authority.example:8443 のように、HTTPS のホストと必要に応じてポートを指定してください。",
    )
    .with_config(file)
    .with_setting("content.authority_url")
  };
  let origin = reqwest::Url::parse(&cfg.authority_url)
    .map_err(|_| {
      authority_url_error("URL の形式が正しくありません。")
    })?;
  if origin.scheme() != "https"
    || origin.path() != "/"
    || origin.query().is_some()
    || origin.fragment().is_some()
    || !origin.username().is_empty()
    || origin.password().is_some()
  {
    return Err(authority_url_error(
      "パス、クエリ、フラグメント、資格情報のない HTTPS オリジンが必要です。",
    ));
  }
  let client = reqwest::Client::builder()
    .no_proxy()
    .https_only(true)
    .use_preconfigured_tls(
      client_tls(
        TlsFile {
          setting: "content.authority_ca",
          path: &path(&cfg.authority_ca),
        },
        TlsFile {
          setting: "content.client_cert",
          path: &path(&cfg.client_cert),
        },
        TlsFile {
          setting: "content.client_key",
          path: &path(&cfg.client_key),
        },
      )
      .map_err(|error| error.with_config(file))?,
    )
    .redirect(reqwest::redirect::Policy::none())
    .connect_timeout(Duration::from_secs(8))
    .timeout(Duration::from_secs(90))
    .build()
    .map_err(|_| {
      StartupError::new(
        "権威サーバーとの TLS 通信の構成",
        "HTTPS クライアントを初期化できません。",
        "content.authority_ca、content.client_cert、content.client_key の設定と実行環境の TLS 構成を確認してください。",
      )
      .with_config(file)
    })?;
  let dir = path(&cfg.ui_dir);
  let index = dir.join("index.html");
  let ui_failure = |cause| {
    StartupError::new(
      "Web UI の確認",
      cause,
      "ビルド済みの Web UI の index.html があるディレクトリを指定し、起動ユーザーのアクセス権限を確認してください。",
    )
    .with_config(file)
    .with_setting("content.ui_dir")
    .with_target(index.display())
  };
  match index.metadata() {
    Ok(metadata) if metadata.is_file() => {}
    Ok(_) => {
      return Err(ui_failure(
        "index.html が通常のファイルではありません。"
          .to_owned(),
      ));
    }
    Err(error) => return Err(ui_failure(io_cause(&error))),
  }
  let tls = server_tls(
    TlsFile {
      setting: "content.cert",
      path: &path(&cfg.cert),
    },
    TlsFile {
      setting: "content.key",
      path: &path(&cfg.key),
    },
    None,
  )
  .map_err(|error| error.with_config(file))?;
  let dictionary =
    cfg.search_dictionary.as_deref().and_then(|dir| {
      let dir = path(dir);
      match DictionaryMirror::load(&dir) {
        Ok(dictionary) => Some(dictionary),
        Err(error) => {
          let cause = error.downcast_ref::<io::Error>().map_or_else(
            || "辞書のメタデータまたは形式が正しくありません。".to_owned(),
            io_cause,
          );
          StartupError::new(
            "検索辞書ミラーの確認",
            cause,
            "権威サーバーと同じ IPADIC 一式があるディレクトリを指定するか、この項目を省略してください。",
          )
          .with_config(file)
          .with_setting("content.search_dictionary")
          .with_target(dir.display())
          .with_note("辞書配信は権威サーバーに中継します。")
          .warn(PROGRAM);
          None
        }
      }
    });
  let security_policy = concat!(
    "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; ",
    "style-src 'self' 'unsafe-inline'; object-src 'none'; ",
    "frame-ancestors 'none'; base-uri 'none'; form-action 'self'"
  );
  let handle_path = path(
    cfg
      .handle_store
      .as_deref()
      .unwrap_or_else(|| Path::new("content-data/handles")),
  );
  let handles = external::HandleStore::open(&handle_path)
    .map_err(|error| {
      error
        .downcast::<StartupError>()
        .unwrap_or_else(|_| {
          StartupError::new(
            "ハンドルストアの初期化",
            "ハンドルの保存領域を開けません。",
            "保存先の場所と起動ユーザーの読み書き権限を確認してください。",
          )
          .with_target(handle_path.display())
        })
        .with_config(file)
        .with_setting("content.handle_store")
    })?;
  let app = Router::new()
    .nest("/api/v1/external", external::routes())
    .route(
      "/api/v1/mcp",
      axum::routing::post(mcp::rpc).layer(
        axum::extract::DefaultBodyLimit::max(
          sousarc_mcp::MAX_REQUEST_BYTES,
        ),
      ),
    )
    .route(
      "/api/v1/search",
      sousarc_transport::query::get_and_json_query(
        proxy,
        external::browser_search,
      ),
    )
    .route(
      "/.well-known/oauth-authorization-server",
      get(proxy),
    )
    .route("/.well-known/oauth-protected-resource", get(proxy))
    .route(
      "/.well-known/oauth-protected-resource/api/v1/external",
      get(proxy),
    )
    .route(
      "/.well-known/oauth-protected-resource/api/v1/mcp",
      get(proxy),
    )
    .route("/oauth/{*path}", get(proxy).post(proxy))
    .route(
      "/api/v1/auth/api-tokens/{id}",
      axum::routing::delete(proxy),
    )
    .route(
      "/api/v1/auth/oauth-grants/{id}",
      axum::routing::delete(proxy),
    )
    .route("/api/v1/{*path}", get(proxy).post(proxy))
    .with_state(Upstream {
      origin: origin.origin().ascii_serialization(),
      client,
      document_limit,
      max_relation_hops: config.authority.max_relation_hops,
      snapshots: SnapshotCache::default(),
      handles,
      dictionary,
    })
    .layer(SetResponseHeaderLayer::overriding(
      header::CACHE_CONTROL,
      HeaderValue::from_static("no-store"),
    ))
    .route_service("/", ServeFile::new(index))
    .nest_service("/assets", ServeDir::new(dir.join("assets")))
    .layer(SetResponseHeaderLayer::overriding(
      header::X_CONTENT_TYPE_OPTIONS,
      HeaderValue::from_static("nosniff"),
    ))
    .layer(SetResponseHeaderLayer::overriding(
      header::REFERRER_POLICY,
      HeaderValue::from_static("no-referrer"),
    ))
    .layer(SetResponseHeaderLayer::if_not_present(
      HeaderName::from_static("content-security-policy"),
      HeaderValue::from_static(security_policy),
    ));
  let listener = tokio::net::TcpListener::bind(cfg.listen)
    .await
    .map_err(|error| {
      bind_failure(file, "content.listen", cfg.listen, &error)
    })?;
  let listener_failure = |address, cause| {
    StartupError::new(
      "HTTPS 待受",
      cause,
      "待受のアドレスとポート、起動ユーザーの権限を確認し、再起動してください。",
    )
    .with_config(file)
    .with_setting("content.listen")
    .with_target(address)
  };
  let address = listener.local_addr().map_err(|error| {
    listener_failure(
      cfg.listen,
      format!(
        "実際の待受アドレスを取得できません。{}",
        io_cause(&error)
      ),
    )
  })?;
  let conversion_failure = |error| {
    listener_failure(
      address,
      format!(
        "待受リスナーを構成できません。{}",
        io_cause(&error)
      ),
    )
  };
  let listener =
    listener.into_std().map_err(conversion_failure)?;
  let server = axum_server::from_tcp_rustls(
    listener,
    RustlsConfig::from_config(Arc::new(tls)),
  )
  .map_err(conversion_failure)?;
  eprintln!("SousARC Web https://{address}");
  server.serve(app.into_make_service()).await.map_err(|error| {
    StartupError::new(
      "HTTPS 配信",
      io_cause(&error),
      "起動ユーザーの権限と実行環境のリソース上限を確認し、再起動してください。",
    )
    .with_config(file)
    .with_setting("content.listen")
    .with_target(address)
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[tokio::test]
  async fn proxy_applies_the_larger_limit_only_to_document_writes()
   {
    let listener =
      tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let target = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
      let app = Router::new()
        .fallback(|| async { StatusCode::NO_CONTENT });
      axum::serve(listener, app).await.unwrap();
    });
    let state = State(Upstream {
      origin: format!("http://{target}"),
      client: reqwest::Client::builder()
        .no_proxy()
        .build()
        .unwrap(),
      document_limit: document_request_limit(100),
      max_relation_hops:
        sousarc_model::external::default_max_relation_hops(),
      snapshots: SnapshotCache::default(),
      dictionary: None,
      handles: crate::external::HandleStore::temporary(),
    });
    let large = 128 * 1024 + 1;
    for (path, method, size, expected) in [
      ("/api/v1/pages", "POST", large, StatusCode::NO_CONTENT),
      (
        "/api/v1/library/command",
        "POST",
        large,
        StatusCode::NO_CONTENT,
      ),
      (
        "/api/v1/library/command",
        "POST",
        document_request_limit(0) + 1,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/documents/key/edit",
        "POST",
        large,
        StatusCode::NO_CONTENT,
      ),
      (
        "/api/v1/workshops/key/tree/move-entries",
        "POST",
        large,
        StatusCode::NO_CONTENT,
      ),
      (
        "/api/v1/workshops/key/tree/move-entries",
        "POST",
        state.document_limit + 1,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/workshops/key/tree/move-page",
        "POST",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/pages",
        "POST",
        state.document_limit + 1,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/pages",
        "GET",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/auth/login/start",
        "POST",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/documents/key/extra/edit",
        "POST",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/workshops/key/tree/reorder",
        "POST",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
    ] {
      let request = Request::builder()
        .method(method)
        .uri(path)
        .body(Body::from(vec![0; size]))
        .unwrap();
      assert_eq!(
        proxy(state.clone(), request).await.status(),
        expected
      );
    }
    server.abort();
  }
}
