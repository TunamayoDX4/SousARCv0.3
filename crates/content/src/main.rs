//! ブラウザ向けHTTPSと、固定の権威サーバーへのAPI中継。
mod auth_gateway;
mod external;
mod mcp;
mod search_cache;
mod search_dictionary;
use axum::{
  Router,
  body::{Body, HttpBody, to_bytes},
  extract::{Request, State},
  http::{
    HeaderName, HeaderValue, Method, StatusCode, Uri, header,
  },
  response::{IntoResponse, Redirect, Response},
  routing::get,
};
use axum_server::tls_rustls::RustlsConfig;
use clap::Parser;
use http_body_util::{BodyExt, LengthLimitError, Limited};
use search_cache::{Key, MAX_SNAPSHOT, SnapshotCache, Version};
use search_dictionary::DictionaryMirror;
use serde::Serialize;
use sousarc_config::{ContentFile as FileConfig, PublicUrl};
use sousarc_layout::{Layout, Role, ServerArgs};
#[cfg(test)]
use sousarc_model::external::default_max_relation_hops;
use sousarc_startup::{StartupError, bind_failure, io_cause};
use sousarc_transport::{
  TlsFile, client_tls, document_request_limit, relative,
  server_tls, startup_runtime,
};
#[cfg(test)]
use std::net::SocketAddr;
use std::{
  num::NonZeroU32,
  path::Path,
  process::ExitCode,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
  },
  time::Duration,
};
use tower_http::{
  services::{ServeDir, ServeFile},
  set_header::SetResponseHeaderLayer,
};

const IMAGE_COLLECTION: &str = "/api/v1/images";
const SMALL_REQUEST_LIMIT: usize = 128 * 1024;
const DOCUMENT_UPLOAD_LIMIT: usize = 512 * 1024 * 1024;
const DOCUMENT_PREVIEW_LIMIT: usize = 8 * 1024 * 1024;
const DOCUMENT_TRANSFER_TIMEOUT: Duration =
  Duration::from_secs(30 * 60);
const SECURITY_POLICY: &str = concat!(
  "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; ",
  "style-src 'self' 'unsafe-inline'; img-src 'self' blob:; object-src 'none'; ",
  "frame-ancestors 'none'; base-uri 'none'; form-action 'self'"
);

#[derive(Parser)]
struct Args {
  #[command(flatten)]
  server: ServerArgs,
}
#[derive(Clone)]
struct Upstream {
  origin: String,
  public_path: Arc<str>,
  client: reqwest::Client,
  document_limit: usize,
  image_request_limit: usize,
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

#[derive(PartialEq, Eq)]
enum DocumentTransferRoute {
  Upload,
  Preview,
  Download,
  Control,
}

fn document_transfer_route(
  method: &Method,
  path: &str,
) -> Option<DocumentTransferRoute> {
  use DocumentTransferRoute::*;

  let mut segments = path.strip_prefix("/api/v1/")?.split('/');
  let collection = segments.next()?;
  let id = segments.next();
  let action = segments.next();
  if id == Some("") || segments.next().is_some() {
    return None;
  }
  match (method, collection, id, action) {
    (&Method::POST, "document-uploads", None, None) => {
      Some(Upload)
    }
    (
      &Method::POST,
      "document-uploads",
      Some(_),
      Some("preview"),
    ) => Some(Preview),
    (
      &Method::GET | &Method::HEAD,
      "document-downloads",
      Some(_),
      None,
    ) => Some(Download),
    (&Method::POST, "document-downloads", None, None)
    | (
      &Method::POST,
      "document-uploads",
      Some(_),
      Some("apply" | "cancel"),
    ) => Some(Control),
    _ => None,
  }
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
  let image_upload = parts.method == Method::POST
    && parts.uri.path() == IMAGE_COLLECTION;
  let transfer =
    document_transfer_route(&parts.method, parts.uri.path());
  let stream_limit = if image_upload {
    Some(up.image_request_limit)
  } else if transfer == Some(DocumentTransferRoute::Upload) {
    Some(DOCUMENT_UPLOAD_LIMIT)
  } else {
    None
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
  // Record overflow before reqwest translates the body failure to a send error.
  let limit_exceeded =
    stream_limit.map(|_| Arc::new(AtomicBool::new(false)));
  let body = if let (Some(limit), Some(exceeded)) =
    (stream_limit, &limit_exceeded)
  {
    let declared_length = parts
      .headers
      .get(header::CONTENT_LENGTH)
      .and_then(|value| value.to_str().ok())
      .and_then(|value| value.parse::<u64>().ok());
    if body.size_hint().lower() > limit as u64
      || declared_length
        .is_some_and(|length| length > limit as u64)
    {
      return api_error(
        StatusCode::PAYLOAD_TOO_LARGE,
        "too_large",
      );
    }
    let exceeded = Arc::clone(exceeded);
    let stream = Limited::new(body, limit)
      .map_err(move |error| {
        if error.is::<LengthLimitError>() {
          exceeded.store(true, Ordering::Relaxed);
        }
        error
      })
      .into_data_stream();
    reqwest::Body::wrap_stream(stream)
  } else {
    let limit = match (&parts.method, parts.uri.path()) {
      (&Method::POST, "/api/v1/library/command") => {
        document_request_limit(0)
      }
      (&Method::POST, path) if is_editor_path(path) => {
        up.document_limit
      }
      _ if transfer == Some(DocumentTransferRoute::Preview) => {
        DOCUMENT_PREVIEW_LIMIT
      }
      _ => SMALL_REQUEST_LIMIT,
    };
    match to_bytes(body, limit).await {
      Ok(bytes) => reqwest::Body::from(bytes),
      Err(_) => {
        return api_error(
          StatusCode::PAYLOAD_TOO_LARGE,
          "invalid_request",
        );
      }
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
  let mut outgoing =
    up.client.request(parts.method.clone(), target);
  if transfer.is_some() {
    outgoing = outgoing.timeout(DOCUMENT_TRANSFER_TIMEOUT);
  }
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
  let response = outgoing.body(body).send().await;
  if limit_exceeded
    .is_some_and(|exceeded| exceeded.load(Ordering::Relaxed))
  {
    return api_error(
      StatusCode::PAYLOAD_TOO_LARGE,
      "too_large",
    );
  }
  let response = match response {
    Ok(response) => response,
    Err(error) => {
      let mut failure =
        api_error(StatusCode::BAD_GATEWAY, "unavailable");
      if parts.uri.path().starts_with("/api/v1/auth/") {
        auth_gateway::diagnose(&mut failure, &error);
      }
      return failure;
    }
  };
  let mut builder = upstream_response(&response);
  // HEAD has no body from which to infer the size of the GET response.
  // Downloads also stream unchanged, with a length fixed at preparation.
  if (parts.method == Method::HEAD
    || transfer == Some(DocumentTransferRoute::Download))
    && let Some(size) =
      response.headers().get(header::CONTENT_LENGTH)
  {
    builder = builder.header(header::CONTENT_LENGTH, size);
  }
  if parts.uri.path() == "/api/v1/document-exports"
    && parts.method == Method::QUERY
    && let Some(count) =
      response.headers().get("x-sousarc-diagnostics")
  {
    builder = builder.header("x-sousarc-diagnostics", count);
  }
  if transfer == Some(DocumentTransferRoute::Download) {
    for value in
      response.headers().get_all(header::CONTENT_DISPOSITION)
    {
      builder =
        builder.header(header::CONTENT_DISPOSITION, value);
    }
  }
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

fn main() -> ExitCode {
  let args = Args::parse();
  let layout = match args.server.initialize(
    Role::Content,
    option_env!("SOUSARC_BUILD_INFO_CONTENT"),
  ) {
    Ok(Some(layout)) => layout,
    Ok(None) => return ExitCode::SUCCESS,
    Err(error) => return error.report(Role::Content.binary()),
  };
  let runtime = match startup_runtime() {
    Ok(runtime) => runtime,
    Err(error) => return error.report(Role::Content.binary()),
  };
  match runtime.block_on(run(&layout)) {
    Ok(()) => ExitCode::SUCCESS,
    Err(error) => error.report(Role::Content.binary()),
  }
}

async fn run(layout: &Layout) -> Result<(), StartupError> {
  let file = &layout.config();
  let (config, inspection) =
    FileConfig::read_with_inspection(file)?;
  let document_limit =
    document_request_limit(config.authority.max_document_bytes);
  let cfg = config.content;
  let path = |p: &Path| relative(file, p);
  let origin = inspection
    .authority_url
    .expect("Content always validates its authority URL");
  let public_url = inspection.public_url.as_ref();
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
  let dir = layout.frontend();
  let index = dir.join("index.html");
  let ui_failure = |cause| {
    StartupError::new(
      "Web UI の確認",
      cause,
      "cargo xtask verify --dest DIR で Web UI の配置を検査し、起動ユーザーのアクセス権限を確認してください。",
    )
    .with_config(file)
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
  let dictionary = DictionaryMirror::from_layout(
    layout,
    cfg.search_dictionary.as_deref(),
  )?;
  let handles = open_handles(layout)?;
  let app = router(
    layout,
    Upstream {
      origin: origin.origin().ascii_serialization(),
      public_path: public_url
        .map_or("", PublicUrl::path)
        .into(),
      client,
      document_limit,
      image_request_limit: config.images.request_limit(),
      max_relation_hops: config.authority.max_relation_hops,
      snapshots: SnapshotCache::default(),
      handles,
      dictionary,
    },
  );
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
  eprintln!("SousARC Web 待受 https://{address}");
  if let Some(url) = public_url {
    eprintln!("SousARC Web 公開 URL {}/", url.base());
  } else {
    eprintln!("SousARC Web 公開パス /");
  }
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

fn open_handles(
  layout: &Layout,
) -> Result<external::HandleStore, StartupError> {
  let handle_path = layout.db();
  external::HandleStore::open(&handle_path)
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
        .with_config(&layout.config())
    })
}

fn with_query(mut path: String, uri: &Uri) -> String {
  if let Some(query) = uri.query() {
    path.push('?');
    path.push_str(query);
  }
  path
}

async fn redirect_to_index(
  State(up): State<Upstream>,
  uri: Uri,
) -> Redirect {
  Redirect::permanent(&with_query(
    format!("{}/", up.public_path),
    &uri,
  ))
}

// Discovery inserts the mount between the well-known name and
// the resource path. Only these exact paths reach the authority.
fn root_routes(path: &str) -> Router<Upstream> {
  const SERVER: &str =
    "/.well-known/oauth-authorization-server";
  const RESOURCE: &str =
    "/.well-known/oauth-protected-resource";
  let mut root = if path.is_empty() {
    Router::new().route(RESOURCE, get(proxy))
  } else {
    Router::new().route(path, get(redirect_to_index))
  };
  for (name, resource) in [
    (SERVER, ""),
    (RESOURCE, "/api/v1/external"),
    (RESOURCE, "/api/v1/mcp"),
  ] {
    let internal = format!("{name}{resource}");
    root = root.route(
      &format!("{name}{path}{resource}"),
      get(move |up, mut req: Request| async move {
        let Ok(uri) = with_query(internal, req.uri()).parse()
        else {
          return api_error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
          );
        };
        *req.uri_mut() = uri;
        proxy(up, req).await
      }),
    );
  }
  root
}

fn api_routes(up: &Upstream) -> Router<Upstream> {
  Router::new()
    // Mount the entire external service, including its JSON fallback.
    // Otherwise the broader /api/v1/{*path} proxy wins for unknown paths.
    .nest_service(
      "/api/v1/external",
      external::routes().with_state(up.clone()),
    )
    .route(
      "/api/v1/mcp",
      axum::routing::post(mcp::rpc).layer(
        axum::extract::DefaultBodyLimit::max(
          sousarc_mcp::MAX_REQUEST_BYTES,
        ),
      ),
    )
    .route(
      "/api/v1/document-exports",
      sousarc_transport::query::json_query(proxy),
    )
    .route(
      "/api/v1/reference-sources",
      sousarc_transport::query::json_query(proxy),
    )
    .route(
      "/api/v1/reference-health",
      sousarc_transport::query::json_query(proxy),
    )
    .route(
      "/api/v1/reference-usages",
      sousarc_transport::query::json_query(proxy),
    )
    .route(
      "/api/v1/search",
      sousarc_transport::query::get_and_json_query(
        proxy,
        external::browser_search,
      ),
    )
    .route("/oauth/{*path}", get(proxy).post(proxy))
    .route(
      "/api/v1/auth/api-tokens/{id}",
      axum::routing::delete(proxy).patch(proxy),
    )
    .route(
      "/api/v1/auth/oauth-grants/{id}",
      axum::routing::delete(proxy),
    )
    .route("/api/v1/{*path}", get(proxy).post(proxy))
}

fn router(layout: &Layout, up: Upstream) -> Router {
  let dir = layout.frontend();
  let no_store = SetResponseHeaderLayer::overriding(
    header::CACHE_CONTROL,
    HeaderValue::from_static("no-store"),
  );
  let app = api_routes(&up)
    .layer(no_store.clone())
    .route_service("/", ServeFile::new(dir.join("index.html")))
    .nest_service(
      "/assets",
      // A directory redirect would use the stripped URI.
      ServeDir::new(dir.join("assets"))
        .append_index_html_on_directories(false),
    );
  let path = &up.public_path;
  let root = root_routes(path).layer(no_store);
  let public = if path.is_empty() {
    root.merge(app)
  } else {
    // The trailing slash mounts the inner "/" at P/, leaving
    // P itself to the GET/HEAD redirect.
    root.nest(&format!("{path}/"), app)
  };
  public
    .with_state(up)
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
      HeaderValue::from_static(SECURITY_POLICY),
    ))
}

#[cfg(test)]
mod public_routes_tests;

#[cfg(test)]
mod startup_tests;

#[cfg(test)]
mod tests {
  use super::*;
  use axum::body::Bytes;
  use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::Notify,
    time::timeout,
  };
  use tokio_util::io::ReaderStream;

  pub(crate) fn test_upstream(
    addr: SocketAddr,
  ) -> State<Upstream> {
    State(Upstream {
      origin: format!("http://{addr}"),
      public_path: Default::default(),
      client: reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap(),
      document_limit: document_request_limit(100),
      image_request_limit: SMALL_REQUEST_LIMIT + 4096,
      max_relation_hops: default_max_relation_hops(),
      snapshots: SnapshotCache::default(),
      dictionary: None,
      handles: external::HandleStore::temporary(),
    })
  }

  #[tokio::test]
  async fn document_exports_forward_browser_query_only() {
    forwards_query_only(
      "/api/v1/document-exports",
      r#"{"keys":[]}"#,
    )
    .await;
  }

  #[tokio::test]
  async fn reference_sources_forwards_browser_query_only() {
    forwards_query_only(
      "/api/v1/reference-sources",
      r#"{"keys":[],"check":{}}"#,
    )
    .await;
  }

  #[tokio::test]
  async fn reference_health_forwards_browser_query_only() {
    forwards_query_only(
      "/api/v1/reference-health",
      r#"{"book":"01900123-4567-7000-8000-000000000001"}"#,
    )
    .await;
  }

  #[tokio::test]
  async fn reference_usages_forwards_browser_query_only() {
    forwards_query_only(
      "/api/v1/reference-usages",
      r#"{"document":"01900123-4567-7000-8000-000000000001"}"#,
    )
    .await;
  }

  async fn forwards_query_only(
    path: &'static str,
    data: &'static str,
  ) {
    use tower::ServiceExt;
    let listener =
      tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let up = test_upstream(listener.local_addr().unwrap()).0;
    let server = tokio::spawn(async move {
      let app = Router::new().fallback(
        move |req: Request| async move {
          assert_eq!(req.method(), Method::QUERY);
          assert_eq!(req.uri().path(), path);
          assert_eq!(
            req.headers()[header::COOKIE],
            "session=test"
          );
          assert_eq!(
            req.headers()[header::ORIGIN],
            "https://example.test"
          );
          assert_eq!(req.headers()["x-sousarc-csrf"], "1");
          assert_eq!(
            req.headers()[header::CONTENT_TYPE],
            "application/json"
          );
          assert!(
            !req.headers().contains_key(header::AUTHORIZATION)
          );
          assert_eq!(
            to_bytes(req.into_body(), 1024).await.unwrap(),
            data
          );
          (
            StatusCode::CONFLICT,
            axum::Json(serde_json::json!({})),
          )
        },
      );
      axum::serve(listener, app).await.unwrap();
    });
    let dir = tempfile::tempdir().unwrap();
    let app =
      router(&Layout::new(dir.path(), Role::Content), up);
    for (method, status) in [
      (Method::GET, StatusCode::METHOD_NOT_ALLOWED),
      (Method::POST, StatusCode::METHOD_NOT_ALLOWED),
      (Method::OPTIONS, StatusCode::NO_CONTENT),
      (Method::QUERY, StatusCode::CONFLICT),
    ] {
      let req = Request::builder()
        .uri(path)
        .method(method)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, "session=test")
        .header(header::ORIGIN, "https://example.test")
        .header("x-sousarc-csrf", "1")
        .header(header::AUTHORIZATION, "Bearer unused")
        .body(Body::from(data))
        .unwrap();
      let response = app.clone().oneshot(req).await.unwrap();
      assert_eq!(response.status(), status);
      assert_eq!(
        response.headers()[header::CACHE_CONTROL],
        "no-store"
      );
      if status == StatusCode::CONFLICT {
        assert_eq!(
          response.headers()[header::CONTENT_TYPE],
          "application/json"
        );
        assert_eq!(
          to_bytes(response.into_body(), 1024).await.unwrap(),
          "{}"
        );
      } else {
        assert_eq!(
          response.headers()[header::ALLOW],
          "QUERY, OPTIONS"
        );
      }
    }
    server.abort();
  }

  #[test]
  fn image_limit_defaults_for_existing_configs() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let example = include_str!("../../../examples/local.toml");
    let (legacy, _) =
      example.split_once("\n[images]\n").unwrap();
    for (input, expected) in [
      (legacy.to_owned(), 33_554_432),
      (format!("{legacy}\n[images]\n"), 33_554_432),
      (example.to_owned(), 33_554_432),
      (
        format!(
          "{legacy}\n[images]\nmax_upload_bytes = 4096\n"
        ),
        4096,
      ),
    ] {
      std::fs::write(file.path(), input).unwrap();
      let config = FileConfig::read(file.path()).unwrap();
      assert_eq!(
        config.images.request_limit(),
        expected + 128 * 1024
      );
    }
  }

  #[test]
  fn blob_preview_is_allowed_only_for_images() {
    let blob_directives: Vec<_> = SECURITY_POLICY
      .split(';')
      .map(str::trim)
      .filter(|directive| directive.contains("blob:"))
      .collect();
    assert_eq!(blob_directives, ["img-src 'self' blob:"]);
    assert!(SECURITY_POLICY.starts_with("default-src 'self';"));
  }

  #[tokio::test]
  async fn image_upload_and_authority_response_are_streamed() {
    assert_upload_and_response_are_streamed(
      IMAGE_COLLECTION,
      "multipart/form-data; boundary=example",
    )
    .await;
  }

  #[tokio::test]
  async fn document_upload_and_authority_response_are_streamed()
  {
    assert_upload_and_response_are_streamed(
      "/api/v1/document-uploads",
      "application/octet-stream",
    )
    .await;
  }

  async fn assert_upload_and_response_are_streamed(
    path: &'static str,
    content_type: &'static str,
  ) {
    let listener =
      tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let state = test_upstream(listener.local_addr().unwrap());
    let request_started = Arc::new(Notify::new());
    let response_continue = Arc::new(Notify::new());
    let app = Router::new().fallback({
      let request_started = Arc::clone(&request_started);
      let response_continue = Arc::clone(&response_continue);
      move |req: Request| async move {
        assert_eq!(req.method(), Method::POST);
        assert_eq!(req.uri().path(), path);
        assert_eq!(req.uri().query(), Some("example=1"));
        assert_eq!(
          req.headers()[header::CONTENT_TYPE],
          content_type
        );
        assert_eq!(
          req.headers()[header::COOKIE],
          "session=example"
        );
        assert_eq!(
          req.headers()[header::ORIGIN],
          "https://example.test"
        );
        assert_eq!(req.headers()["x-sousarc-csrf"], "token");
        let mut body = req.into_body();
        let first = body.frame().await.unwrap().unwrap();
        assert_eq!(first.into_data().unwrap(), "first");
        request_started.notify_one();
        assert_eq!(to_bytes(body, 32).await.unwrap(), "rest");

        let (mut writer, reader) = tokio::io::duplex(64);
        writer.write_all(b"reply").await.unwrap();
        tokio::spawn(async move {
          response_continue.notified().await;
          writer.write_all(b" remainder").await.unwrap();
        });
        (
          StatusCode::CREATED,
          [(header::CONTENT_TYPE, "application/json")],
          Body::from_stream(ReaderStream::new(reader)),
        )
      }
    });
    let server = tokio::spawn(async move {
      axum::serve(listener, app).await.unwrap();
    });
    let (mut writer, reader) = tokio::io::duplex(64);
    let request = Request::builder()
      .method(Method::POST)
      .uri(format!("{path}?example=1"))
      .header(header::CONTENT_TYPE, content_type)
      .header(header::COOKIE, "session=example")
      .header(header::ORIGIN, "https://example.test")
      .header("x-sousarc-csrf", "token")
      .body(Body::from_stream(ReaderStream::new(reader)))
      .unwrap();
    let relay = tokio::spawn(proxy(state, request));
    writer.write_all(b"first").await.unwrap();
    let deadline = Duration::from_secs(5);
    timeout(deadline, request_started.notified())
      .await
      .expect(
        "the authority receives data before the upload ends",
      );
    writer.write_all(b"rest").await.unwrap();
    writer.shutdown().await.unwrap();

    let response =
      timeout(deadline, relay).await.unwrap().unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    assert_eq!(
      response.headers()[header::CONTENT_TYPE],
      "application/json"
    );
    let mut body = response.into_body();
    let first = timeout(deadline, body.frame())
      .await
      .expect(
        "the caller receives data before the response ends",
      )
      .unwrap()
      .unwrap();
    assert_eq!(first.into_data().unwrap(), "reply");
    response_continue.notify_one();
    assert_eq!(to_bytes(body, 32).await.unwrap(), " remainder");
    server.abort();
  }

  #[tokio::test]
  async fn image_upload_rejects_declared_and_streamed_overflow()
  {
    assert_upload_limit(
      IMAGE_COLLECTION,
      SMALL_REQUEST_LIMIT + 4096,
    )
    .await;
  }

  #[tokio::test]
  async fn document_upload_rejects_declared_and_streamed_overflow()
   {
    assert_upload_limit(
      "/api/v1/document-uploads",
      DOCUMENT_UPLOAD_LIMIT,
    )
    .await;
  }

  async fn assert_upload_limit(path: &str, limit: usize) {
    let listener =
      tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let state = test_upstream(listener.local_addr().unwrap());
    let app =
      Router::new().fallback(move |req: Request| async move {
        let mut body = req.into_body();
        let mut count = 0;
        while let Some(frame) = body.frame().await {
          match frame {
            Ok(frame) => {
              count += frame.data_ref().map_or(0, Bytes::len)
            }
            Err(_) => {
              return StatusCode::BAD_REQUEST.into_response();
            }
          }
          assert!(count <= limit);
        }
        count.to_string().into_response()
      });
    let server = tokio::spawn(async move {
      axum::serve(listener, app).await.unwrap();
    });

    let declared = Request::builder()
      .method(Method::POST)
      .uri(path)
      .header(header::CONTENT_LENGTH, limit + 1)
      .body(Body::empty())
      .unwrap();
    let response = proxy(state.clone(), declared).await;
    assert_eq!(
      response.status(),
      StatusCode::PAYLOAD_TOO_LARGE
    );
    assert_eq!(
      to_bytes(response.into_body(), 64).await.unwrap(),
      r#"{"error":"too_large"}"#
    );

    for size in [limit, limit + 1] {
      let stream = ReaderStream::with_capacity(
        tokio::io::repeat(0).take(size as u64),
        64 * 1024,
      );
      let request = Request::builder()
        .method(Method::POST)
        .uri(path)
        .body(Body::from_stream(stream))
        .unwrap();
      let response = timeout(
        Duration::from_secs(60),
        proxy(state.clone(), request),
      )
      .await
      .unwrap();
      let status = response.status();
      let body =
        to_bytes(response.into_body(), 64).await.unwrap();
      if size == limit {
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, Bytes::from(limit.to_string()));
      } else {
        assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(body, r#"{"error":"too_large"}"#);
      }
    }
    server.abort();
  }

  #[tokio::test]
  async fn proxy_applies_buffer_limits_to_other_routes() {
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
    let state = test_upstream(target);
    let large = SMALL_REQUEST_LIMIT + 1;
    for (path, method, size, expected) in [
      (
        "/api/v1/document-uploads/key/preview",
        "POST",
        DOCUMENT_PREVIEW_LIMIT,
        StatusCode::NO_CONTENT,
      ),
      (
        "/api/v1/document-uploads/key/preview?example=1",
        "POST",
        DOCUMENT_PREVIEW_LIMIT + 1,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/document-uploads/key/preview",
        "GET",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/document-uploads//preview",
        "POST",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/document-uploads/key/extra/preview",
        "POST",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/document-uploads/key/preview/",
        "POST",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/document-uploads/key/apply",
        "POST",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/document-uploads/key/cancel",
        "POST",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/document-uploads/key",
        "POST",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/document-uploads/",
        "POST",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/document-uploads",
        "GET",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/document-downloads",
        "POST",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/document-downloads/key",
        "GET",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        IMAGE_COLLECTION,
        "GET",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/images/key/metadata",
        "POST",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/images/key/delete",
        "POST",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
      (
        "/api/v1/images/",
        "POST",
        large,
        StatusCode::PAYLOAD_TOO_LARGE,
      ),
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

  #[tokio::test]
  async fn content_disposition_is_forwarded_only_for_document_downloads()
   {
    const ATTACHMENT: &str =
      "attachment; filename*=UTF-8''%E6%9C%AC.sarcbook";
    let listener =
      tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let state = test_upstream(listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
      let app = Router::new().fallback(|| async {
        ([(header::CONTENT_DISPOSITION, ATTACHMENT)], "file")
      });
      axum::serve(listener, app).await.unwrap();
    });
    for (method, path, forwarded) in [
      ("GET", "/api/v1/document-downloads/key?example=1", true),
      ("GET", "/api/v1/document-downloads", false),
      ("GET", "/api/v1/document-downloads/", false),
      ("GET", "/api/v1/document-downloads/key/extra", false),
      ("POST", "/api/v1/document-downloads/key", false),
      ("POST", "/api/v1/document-downloads", false),
      ("POST", "/api/v1/document-uploads", false),
      ("POST", "/api/v1/document-uploads/key/preview", false),
      ("GET", "/api/v1/images/key", false),
      ("GET", "/api/v1/documents/key", false),
    ] {
      let request = Request::builder()
        .method(method)
        .uri(path)
        .body(Body::empty())
        .unwrap();
      let response = proxy(state.clone(), request).await;
      assert_eq!(
        response.status(),
        StatusCode::OK,
        "{method} {path}"
      );
      assert_eq!(
        response
          .headers()
          .get(header::CONTENT_DISPOSITION)
          .map(|value| value.to_str().unwrap()),
        forwarded.then_some(ATTACHMENT),
        "{method} {path}"
      );
      assert_eq!(
        to_bytes(response.into_body(), 32).await.unwrap(),
        "file"
      );
    }
    server.abort();
  }

  #[tokio::test]
  async fn only_document_transfer_routes_override_the_client_timeout()
   {
    let listener =
      tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let State(mut up) =
      test_upstream(listener.local_addr().unwrap());
    up.client = reqwest::Client::builder()
      .no_proxy()
      .timeout(Duration::from_millis(100))
      .build()
      .unwrap();
    let server = tokio::spawn(async move {
      let app = Router::new().fallback(|| async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        StatusCode::NO_CONTENT
      });
      axum::serve(listener, app).await.unwrap();
    });
    for (method, path, extended) in [
      ("POST", "/api/v1/document-uploads", true),
      ("POST", "/api/v1/document-uploads/key/preview", true),
      ("POST", "/api/v1/document-uploads/key/apply", true),
      ("POST", "/api/v1/document-uploads/key/cancel", true),
      ("POST", "/api/v1/document-downloads", true),
      ("GET", "/api/v1/document-downloads/key?example=1", true),
      ("HEAD", "/api/v1/document-downloads/key", true),
      ("GET", "/api/v1/document-uploads", false),
      (
        "POST",
        "/api/v1/document-uploads/key/preview/extra",
        false,
      ),
      ("GET", "/api/v1/document-downloads/key/", false),
      ("POST", "/api/v1/images", false),
      ("POST", "/api/v1/documents/key/edit", false),
      ("GET", "/api/v1/documents/key", false),
    ] {
      let request = Request::builder()
        .method(method)
        .uri(path)
        .body(Body::empty())
        .unwrap();
      let response = timeout(
        Duration::from_secs(5),
        proxy(State(up.clone()), request),
      )
      .await
      .unwrap();
      assert_eq!(
        response.status(),
        if extended {
          StatusCode::NO_CONTENT
        } else {
          StatusCode::BAD_GATEWAY
        },
        "{method} {path}"
      );
    }
    server.abort();
  }
}
