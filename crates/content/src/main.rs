//! ブラウザ向けHTTPSと、固定の権威サーバーへのAPI中継。
mod external;
mod mcp;
mod search_cache;
mod search_dictionary;
use anyhow::{Context, Result, ensure};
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
use sousarc_transport::{
  TlsFile, client_tls, default_document_limit,
  document_request_limit, relative, server_tls, settings,
};
use std::num::NonZeroU32;
use std::{
  net::SocketAddr, path::PathBuf, sync::Arc, time::Duration,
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

#[tokio::main]
async fn main() -> Result<()> {
  let file = Args::parse().config;
  let config = settings::<FileConfig>(&file)?;
  let document_limit =
    document_request_limit(config.authority.max_document_bytes);
  let cfg = config.content;
  let path = |p: &PathBuf| relative(&file, p);
  let origin = reqwest::Url::parse(&cfg.authority_url)?;
  ensure!(
    origin.scheme() == "https"
      && origin.path() == "/"
      && origin.query().is_none()
      && origin.fragment().is_none()
      && origin.username().is_empty()
      && origin.password().is_none(),
    "authority_url はHTTPSオリジンを指定してください"
  );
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
      .map_err(|error| error.with_config(&file))?,
    )
    .redirect(reqwest::redirect::Policy::none())
    .connect_timeout(Duration::from_secs(8))
    .timeout(Duration::from_secs(90))
    .build()?;
  let dir = path(&cfg.ui_dir);
  ensure!(
    dir.join("index.html").is_file(),
    "UIがありません: {}",
    dir.display()
  );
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
  .map_err(|error| error.with_config(&file))?;
  let dictionary =
    cfg.search_dictionary.as_deref().and_then(|dir| {
      let dir = relative(&file, dir);
      match DictionaryMirror::load(&dir) {
        Ok(dictionary) => Some(dictionary),
        Err(error) => {
          eprintln!(
            "辞書ミラーを開けません: {}: {error:#}",
            dir.display()
          );
          None
        }
      }
    });
  let security_policy = concat!(
    "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; ",
    "style-src 'self' 'unsafe-inline'; object-src 'none'; ",
    "frame-ancestors 'none'; base-uri 'none'; form-action 'self'"
  );
  let handle_path =
    cfg.handle_store.as_deref().unwrap_or_else(|| {
      std::path::Path::new("content-data/handles")
    });
  let handles =
    external::HandleStore::open(&relative(&file, handle_path))?;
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
    .route_service("/", ServeFile::new(dir.join("index.html")))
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
  eprintln!("SousARC Web https://{}", cfg.listen);
  axum_server::bind_rustls(
    cfg.listen,
    RustlsConfig::from_config(Arc::new(tls)),
  )
  .serve(app.into_make_service())
  .await
  .context("HTTPS配信に失敗しました")?;
  Ok(())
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
