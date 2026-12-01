//! ブラウザ向けHTTPSと、固定の権威サーバーへのAPI中継。
use anyhow::{Context, Result, ensure};
use axum::{
  Router,
  body::{Body, to_bytes},
  extract::{Request, State},
  http::{HeaderName, HeaderValue, StatusCode, header},
  response::{IntoResponse, Response},
  routing::get,
};
use axum_server::tls_rustls::RustlsConfig;
use clap::Parser;
use serde::{Deserialize, Serialize};
use sousarc_transport::{
  client_tls, relative, server_tls, settings,
};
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
}
#[derive(Clone)]
struct Upstream {
  origin: String,
  client: reqwest::Client,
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
  let mut outgoing = up
    .client
    .request(parts.method, format!("{}{path}", up.origin));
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
  let bytes = match to_bytes(body, 128 * 1024).await {
    Ok(b) => b,
    Err(_) => {
      return api_error(
        StatusCode::PAYLOAD_TOO_LARGE,
        "invalid_request",
      );
    }
  };
  let Ok(response) = outgoing.body(bytes).send().await else {
    return api_error(StatusCode::BAD_GATEWAY, "unavailable");
  };
  let mut builder =
    Response::builder().status(response.status());
  for name in ["content-type", "set-cookie", "retry-after"] {
    for value in response.headers().get_all(name) {
      builder = builder.header(name, value);
    }
  }
  builder
    .body(Body::from_stream(response.bytes_stream()))
    .expect("検証済みHTTPヘッダー")
}

#[tokio::main]
async fn main() -> Result<()> {
  let file = Args::parse().config;
  let cfg = settings::<FileConfig>(&file)?.content;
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
    .use_preconfigured_tls(client_tls(
      &path(&cfg.authority_ca),
      &path(&cfg.client_cert),
      &path(&cfg.client_key),
    )?)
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
  let tls =
    server_tls(&path(&cfg.cert), &path(&cfg.key), None)?;
  let security_policy = concat!(
    "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; ",
    "style-src 'self' 'unsafe-inline'; object-src 'none'; ",
    "frame-ancestors 'none'; base-uri 'none'; form-action 'self'"
  );
  let app = Router::new()
    .route("/api/v1/{*path}", get(proxy).post(proxy))
    .with_state(Upstream {
      origin: origin.origin().ascii_serialization(),
      client,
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
    .layer(SetResponseHeaderLayer::overriding(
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
