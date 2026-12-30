//! Local-only, disposable RP. No account, cookies, mail or
//! SousARC database. See doc/research/fido2/preflight.md.
#[cfg(test)]
#[path = "preflight/tests.rs"]
mod tests;

use axum::{
  Json, Router,
  extract::{DefaultBodyLimit, Request, State},
  http::{HeaderMap, Method, StatusCode as Status, header},
  middleware::{self, Next},
  response::{IntoResponse, Response},
  routing::post,
};
use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sousarc_webauthn as policy;
use std::{
  collections::HashMap,
  io::Write,
  path::Path,
  process::ExitCode,
  sync::{Arc, Mutex},
  time::{Duration, Instant},
};
use tower_http::services::ServeDir;
use webauthn_rs::prelude::*;

const LIFETIME: Duration = Duration::from_secs(15 * 60);
const ATTEMPT: Duration = Duration::from_secs(5 * 60);
const MAX_TABS: usize = 32;

struct Lab {
  host: String,
  origin: String,
  rp: Webauthn,
  tabs: Mutex<HashMap<String, Tab>>,
}

struct Tab {
  expires: Instant,
  user: Uuid,
  key: Option<Passkey>,
  pending: Option<Pending>,
}

struct Pending {
  id: Uuid,
  expires: Instant,
  state: Ceremony,
}

enum Ceremony {
  Register(PasskeyRegistration),
  Login(PasskeyAuthentication),
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Action {
  Register,
  Login,
  Clear,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Begin {
  action: Action,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Finish {
  challenge_id: Uuid,
  credential: Value,
}

struct Failure(Status, &'static str);
type Reply = Result<Json<Value>, Failure>;

impl IntoResponse for Failure {
  fn into_response(self) -> Response {
    (self.0, Json(json!({"error": self.1}))).into_response()
  }
}

impl From<policy::Rejection> for Failure {
  fn from(rejection: policy::Rejection) -> Self {
    use policy::Rejection::*;
    let code = match rejection {
      Format => "format",
      Context => "context",
      Challenge => "challenge",
      UserVerification => "verification",
      KeyPolicy | ExcludedOrAlgorithm => "algorithm",
      Credential => "credential",
      Proof => "proof",
      Counter => "counter",
      Unavailable => "unavailable",
    };
    Failure(Status::UNPROCESSABLE_ENTITY, code)
  }
}

fn tab_id(headers: &HeaderMap) -> Result<&str, Failure> {
  headers
    .get("x-sousarc-lab")
    .and_then(|v| v.to_str().ok())
    .filter(|s| {
      s.len() == 43
        && URL_SAFE_NO_PAD
          .decode(s)
          .is_ok_and(|id| id.len() == 32)
    })
    .ok_or(Failure(Status::FORBIDDEN, "tab"))
}

fn expired() -> Failure {
  Failure(Status::CONFLICT, "expired")
}

fn unavailable() -> Failure {
  Failure(Status::SERVICE_UNAVAILABLE, "unavailable")
}

async fn begin(
  State(lab): State<Arc<Lab>>,
  headers: HeaderMap,
  Json(body): Json<Begin>,
) -> Reply {
  let id = tab_id(&headers)?;
  let mut tabs = lab.tabs.lock().map_err(|_| unavailable())?;
  let now = Instant::now();
  tabs.retain(|_, tab| tab.expires > now);
  if matches!(body.action, Action::Clear) {
    tabs.remove(id);
    return Ok(Json(json!({"cleared":true})));
  }
  if !tabs.contains_key(id) {
    if matches!(body.action, Action::Login) {
      return Err(expired());
    }
    if tabs.len() >= MAX_TABS {
      return Err(unavailable());
    }
    tabs.insert(
      id.to_owned(),
      Tab {
        user: Uuid::now_v7(),
        expires: now + LIFETIME,
        key: None,
        pending: None,
      },
    );
  }
  let tab = tabs.get_mut(id).ok_or_else(expired)?;
  let (state, public_key) = match (&tab.key, body.action) {
    (None, Action::Register) => {
      let (options, state) = policy::start_registration(
        &lab.rp,
        tab.user,
        "sousarc-test",
        "SousARC 動作確認",
        None,
      )?;
      (Ceremony::Register(state), json!(options.public_key))
    }
    (Some(key), Action::Login) => {
      let (options, state) = policy::start_authentication(
        &lab.rp,
        std::iter::once(key),
      )?;
      (Ceremony::Login(state), json!(options.public_key))
    }
    _ => return Err(Failure(Status::CONFLICT, "sequence")),
  };
  let challenge_id = Uuid::now_v7();
  tab.expires = now + LIFETIME;
  tab.pending = Some(Pending {
    id: challenge_id,
    expires: now + ATTEMPT,
    state,
  });
  Ok(Json(json!({
    "method": "webauthn",
    "challenge_id": challenge_id,
    "publicKey": public_key,
  })))
}

async fn finish(
  State(lab): State<Arc<Lab>>,
  headers: HeaderMap,
  Json(body): Json<Finish>,
) -> Reply {
  let id = tab_id(&headers)?;
  let mut tabs = lab.tabs.lock().map_err(|_| unavailable())?;
  let now = Instant::now();
  let tab = tabs
    .get_mut(id)
    .filter(|t| t.expires > now)
    .ok_or_else(expired)?;
  // A late reply must not consume the next operation's challenge.
  let pending = tab
    .pending
    .take_if(|attempt| attempt.id == body.challenge_id)
    .filter(|attempt| attempt.expires > now)
    .ok_or_else(expired)?;
  let result = match pending.state {
    Ceremony::Register(state) => {
      tab.key = Some(policy::finish_registration(
        &lab.rp,
        &state,
        body.credential,
      )?);
      "registered"
    }
    Ceremony::Login(state) => {
      let key = tab.key.as_mut().ok_or_else(expired)?;
      let assertion = policy::finish_authentication(
        &lab.rp,
        &state,
        body.credential,
        tab.user,
        std::iter::once(&*key),
      )?;
      policy::update(key, &assertion)?;
      "verified"
    }
  };
  tab.expires = now + LIFETIME;
  Ok(Json(json!({"result":result})))
}

async fn local_only(
  State(lab): State<Arc<Lab>>,
  req: Request,
  next: Next,
) -> Response {
  let headers = req.headers();
  if headers
    .get(header::HOST)
    .is_none_or(|v| v != lab.host.as_str())
    || (req.method() == Method::POST
      && headers
        .get(header::ORIGIN)
        .is_none_or(|v| v != lab.origin.as_str()))
  {
    return Failure(Status::FORBIDDEN, "context")
      .into_response();
  }
  let mut response = next.run(req).await;
  let headers = response.headers_mut();
  headers
    .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
  headers.insert(
    header::X_CONTENT_TYPE_OPTIONS,
    "nosniff".parse().unwrap(),
  );
  headers.insert(
    header::REFERRER_POLICY,
    "no-referrer".parse().unwrap(),
  );
  headers.insert(header::CONTENT_SECURITY_POLICY, concat!(
    "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; ",
    "frame-ancestors 'none'; base-uri 'none'; object-src 'none'; form-action 'none'",
  ).parse().unwrap());
  response
}

fn laboratory(
  port: u16,
) -> Result<Arc<Lab>, Box<dyn std::error::Error>> {
  let host = format!("localhost:{port}");
  let origin = format!("http://{host}");
  let rp =
    WebauthnBuilder::new("localhost", &Url::parse(&origin)?)?
      .rp_name("SousARC 動作確認")
      .build()?;
  Ok(Arc::new(Lab {
    host,
    origin,
    rp,
    tabs: Mutex::new(HashMap::new()),
  }))
}

fn router(lab: Arc<Lab>, dist: &Path) -> Router {
  Router::new()
    .route("/lab/start", post(begin))
    .route("/lab/finish", post(finish))
    .fallback_service(ServeDir::new(dist))
    .layer(DefaultBodyLimit::max(128 * 1024))
    .layer(middleware::from_fn_with_state(
      lab.clone(),
      local_only,
    ))
    .with_state(lab)
}

// The parent reads precisely this readiness message from a pipe.
// Only the bound loopback port is variable.
struct LabAddress(u16);

#[expect(
  clippy::disallowed_methods,
  reason = "Fixed readiness message with the bound loopback port"
)]
fn ready(address: LabAddress) -> std::io::Result<()> {
  let line = format!(
    "SousARC FIDO2 事前検証  http://localhost:{}/\n",
    address.0
  );
  std::io::stdout().write_all(line.as_bytes())
}

fn main() -> ExitCode {
  sousarc_startup::install_panic_hook();
  match tokio::runtime::Builder::new_multi_thread()
    .enable_all()
    .build()
  {
    Ok(runtime) if runtime.block_on(run()).is_ok() => {
      ExitCode::SUCCESS
    }
    _ => ExitCode::FAILURE,
  }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
  let dist = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../web/fido2/dist");
  if !dist.join("index.html").is_file() {
    return Err("先に npm --prefix web run fido2:build を実行してください。".into());
  }
  let port = std::env::var("SOUSARC_FIDO2_PORT")
    .unwrap_or_else(|_| "43172".into())
    .parse::<u16>()?;
  let tcp = tokio::net::TcpListener::bind((
    std::net::Ipv4Addr::LOCALHOST,
    port,
  ))
  .await?;
  let port = tcp.local_addr()?.port();
  let lab = laboratory(port)?;
  ready(LabAddress(port))?;
  let app = router(lab.clone(), &dist);
  tokio::spawn(async move {
    let mut tick =
      tokio::time::interval(Duration::from_secs(30));
    loop {
      tick.tick().await;
      if let Ok(mut tabs) = lab.tabs.lock() {
        let now = Instant::now();
        tabs.retain(|_, tab| tab.expires > now);
        for tab in tabs.values_mut() {
          tab.pending.take_if(|p| p.expires <= now);
        }
      }
    }
  });
  axum::serve(tcp, app).await?;
  Ok(())
}
