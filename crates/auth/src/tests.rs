use super::*;
use crate::{
  crypto::{decode, encode, hash, hash_secret, is_token},
  records::{Challenge, Rate, challenge_key, now},
  router::{PRE_COOKIE, SESSION_COOKIE},
};
use async_trait::async_trait;
use aws_lc_rs::{
  encoding::AsDer,
  signature::{KeyPair, ML_DSA_87_SIGNING, PqdsaKeyPair},
};
use axum::{
  body::{Body, to_bytes},
  http::{Request, header},
};
use serde_json::{Value, json};
use sousarc_store::{Batch, Record, Store, deadline_expired};
use std::{
  collections::{BTreeMap, HashSet},
  time::Duration,
};
use tokio::{
  io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
  net::{TcpListener, TcpStream},
  sync::{Mutex, mpsc},
};
use tower::ServiceExt;
use url::Url;
use uuid::Uuid;
use webauthn_authenticator_rs::{
  WebauthnAuthenticator, softpasskey::SoftPasskey,
};
use webauthn_rs::prelude::{
  CreationChallengeResponse, RequestChallengeResponse,
};

const ORIGIN: &str = "https://localhost:8443";
const PIN: &str = "00001234";

#[derive(Default)]
struct MemoryStore {
  rows: Mutex<BTreeMap<String, Vec<u8>>>,
  writer: Mutex<()>,
}

#[async_trait]
impl Store for MemoryStore {
  async fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
    Ok(self.rows.lock().await.get(key).cloned())
  }

  async fn scan(&self, prefix: &str) -> Result<Vec<Record>> {
    Ok(
      self
        .rows
        .lock()
        .await
        .iter()
        .filter(|(key, _)| key.starts_with(prefix))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect(),
    )
  }

  async fn commit_before(
    &self,
    batch: Batch,
    expires_at: Option<u64>,
  ) -> Result<bool> {
    let _writer = self.writer.lock().await;
    let mut store = self.rows.lock().await;
    if !batch.checks.iter().all(|(key, expected)| {
      store.get(key) == expected.as_ref()
    }) {
      return Ok(false);
    }
    if deadline_expired(expires_at) {
      return Ok(false);
    }
    for (key, value) in batch.writes {
      if let Some(value) = value {
        store.insert(key, value);
      } else {
        store.remove(&key);
      }
    }
    Ok(true)
  }
}

#[derive(Clone)]
struct Client {
  app: Router,
  pre: Option<String>,
  session: Option<String>,
}

impl Client {
  async fn call(
    &self,
    path: &str,
    body: Option<Value>,
  ) -> Reply {
    let mut request = Request::builder().uri(path);
    let body = if let Some(body) = body {
      request = request
        .method("POST")
        .header(header::ORIGIN, ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-sousarc-csrf", "1");
      Body::from(body.to_string())
    } else {
      Body::empty()
    };
    for (name, value) in
      [(PRE_COOKIE, &self.pre), (SESSION_COOKIE, &self.session)]
    {
      if let Some(value) = value {
        request = request
          .header(header::COOKIE, format!("{name}={value}"));
      }
    }
    self.send(request.body(body).unwrap()).await
  }

  fn post(
    &self,
    path: &str,
    body: Value,
  ) -> impl Future<Output = Reply> {
    self.call(path, Some(body))
  }

  async fn send(&self, request: Request<Body>) -> Reply {
    let response =
      self.app.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    assert_eq!(
      parts.headers[header::CACHE_CONTROL],
      "no-store"
    );
    let bytes = to_bytes(body, 128 * 1024).await.unwrap();
    Reply {
      status: parts.status.as_u16(),
      json: serde_json::from_slice(&bytes).unwrap(),
      headers: parts.headers,
    }
  }

  fn accept_cookies(&mut self, reply: &Reply) {
    for value in reply.headers.get_all(header::SET_COOKIE) {
      let value = value.to_str().unwrap();
      let (cookie, attrs) = value.split_once("; ").unwrap();
      let (name, value) = cookie.split_once('=').unwrap();
      let age = attrs
        .strip_prefix(
          "Secure; HttpOnly; SameSite=Strict; Path=/; Max-Age=",
        )
        .unwrap()
        .parse::<u64>()
        .unwrap();
      let (slot, ttl) = match name {
        PRE_COOKIE => (&mut self.pre, records::PRE_TTL),
        SESSION_COOKIE => {
          (&mut self.session, records::SESSION_TTL)
        }
        _ => panic!("unknown cookie name"),
      };
      assert!(age <= ttl);
      if age == 0 {
        assert!(value.is_empty());
        *slot = None;
      } else {
        assert!(is_token::<32>(value));
        *slot = Some(value.to_owned());
      }
    }
  }
}

struct Reply {
  status: u16,
  json: Value,
  headers: HeaderMap,
}

impl Reply {
  fn expect(&self, status: u16) {
    assert_eq!(
      self.status,
      status,
      "API error: {:?}",
      self.json.get("error")
    );
  }

  fn error(&self, status: u16, error: &str) {
    self.expect(status);
    assert_eq!(self.json, json!({ "error": error }));
    assert!(!self.headers.contains_key(header::SET_COOKIE));
  }

  fn field(&self, name: &str) -> &str {
    self.json[name].as_str().unwrap()
  }
}

struct Harness {
  auth: Auth,
  store: Arc<MemoryStore>,
  inbox: mpsc::UnboundedReceiver<(String, String)>,
  smtp: tokio::task::JoinHandle<()>,
}

impl Harness {
  async fn start() -> Self {
    let listener =
      TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (send, inbox) = mpsc::unbounded_channel();
    let smtp = tokio::spawn(async move {
      while let Ok((socket, _)) = listener.accept().await {
        tokio::spawn(smtp_connection(socket, send.clone()));
      }
    });
    let store = Arc::new(MemoryStore::default());
    let auth = Auth::new(store.clone(), config(port)).unwrap();
    Self {
      auth,
      store,
      inbox,
      smtp,
    }
  }

  fn browser(&self) -> Client {
    Client {
      app: self.auth.router(),
      pre: None,
      session: None,
    }
  }

  async fn email_token(
    &mut self,
    expected_address: &str,
    flow: &str,
  ) -> String {
    let (address, message) = tokio::time::timeout(
      Duration::from_secs(1),
      self.inbox.recv(),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(address, expected_address);
    let (headers, _) = message.split_once("\r\n\r\n").unwrap();
    assert!(headers.lines().any(|line| {
      line.eq_ignore_ascii_case(
        "Content-Type: text/plain; charset=utf-8",
      )
    }));
    let decoded =
      message.replace("=\r\n", "").replace("=3D", "=");
    let prefix = format!(
      "{ORIGIN}/#auth=email&flow_id={flow}&email_token="
    );
    let token = decoded
      .split_once(&prefix)
      .expect("email contains a confirmation link")
      .1
      .split_ascii_whitespace()
      .next()
      .unwrap();
    assert!(is_token::<32>(token));
    token.to_owned()
  }

  async fn register(
    &mut self,
    client: &mut Client,
    id: &str,
    email: &str,
  ) -> String {
    let response = client
      .post(
        "/register/start",
        json!({
          "id": id, "display_name": "文字", "email": email,
        }),
      )
      .await;
    response.expect(202);
    client.accept_cookies(&response);
    let flow = response.field("flow_id").to_owned();
    let address =
      crate::config::normalize_email(email).unwrap();
    let token = self.email_token(&address, &flow).await;
    client
      .post(
        "/credentials/start",
        json!({ "flow_id": flow, "method": "ml-dsa-87" }),
      )
      .await
      .error(409, "invalid_flow");
    self
      .browser()
      .post(
        "/register/email",
        json!({ "flow_id": flow, "email_token": token }),
      )
      .await
      .error(403, "forbidden");
    client
      .post(
        "/register/email",
        json!({ "flow_id": flow, "email_token": token }),
      )
      .await
      .expect(200);
    client
      .post(
        "/register/email",
        json!({ "flow_id": flow, "email_token": token }),
      )
      .await
      .error(409, "invalid_flow");
    flow
  }

  async fn expire_rate(&self, key: &str) {
    let mut store = self.store.rows.lock().await;
    store.insert(
      key.to_owned(),
      serde_json::to_vec(&Rate {
        expires: now() - 1,
        count: 5,
      })
      .unwrap(),
    );
  }
}

impl Drop for Harness {
  fn drop(&mut self) {
    self.smtp.abort();
  }
}

fn config(port: u16) -> AuthConfig {
  AuthConfig {
    public_origin: ORIGIN.to_owned(),
    rp_id: "localhost".to_owned(),
    smtp_host: "127.0.0.1".to_owned(),
    smtp_port: port,
    smtp_tls: false,
    mail_from: "sousarc@localhost.test".to_owned(),
    smtp_username_env: None,
    smtp_password_env: None,
  }
}

async fn smtp_connection(
  socket: TcpStream,
  send: mpsc::UnboundedSender<(String, String)>,
) {
  let mut stream = BufReader::new(socket);
  stream.write_all(b"220 localhost\r\n").await.unwrap();
  let mut address = String::new();
  let mut line = String::new();
  loop {
    line.clear();
    if stream.read_line(&mut line).await.unwrap() == 0 {
      break;
    }
    let reply = if line.starts_with("EHLO ") {
      "250-localhost\r\n250 8BITMIME\r\n"
    } else if line.starts_with("MAIL FROM:") {
      "250 ok\r\n"
    } else if let Some(recipient) =
      line.strip_prefix("RCPT TO:<")
    {
      address = recipient.split_once('>').unwrap().0.to_owned();
      "250 ok\r\n"
    } else if line == "DATA\r\n" {
      stream.write_all(b"354 end with dot\r\n").await.unwrap();
      let mut message = String::new();
      loop {
        line.clear();
        if stream.read_line(&mut line).await.unwrap() == 0 {
          return;
        }
        if line == ".\r\n" {
          break;
        }
        message.push_str(&line);
      }
      send.send((address.clone(), message)).unwrap();
      "250 delivered\r\n"
    } else if line == "QUIT\r\n" {
      stream.write_all(b"221 bye\r\n").await.unwrap();
      break;
    } else {
      "500 unsupported\r\n"
    };
    stream.write_all(reply.as_bytes()).await.unwrap();
  }
}

struct MlKey {
  pair: PqdsaKeyPair,
  spki: String,
  id: String,
}

impl MlKey {
  fn new() -> Self {
    let pair =
      PqdsaKeyPair::generate(&ML_DSA_87_SIGNING).unwrap();
    let der = pair.public_key().as_der().unwrap();
    let spki = encode(der.as_ref());
    let id = hash(der.as_ref());
    Self { pair, spki, id }
  }

  fn proof(
    &self,
    start: &Reply,
    purpose: &str,
    pin: &str,
  ) -> Value {
    start.expect(200);
    assert_eq!(start.field("purpose"), purpose);
    let id = start.field("challenge_id");
    let nonce = start.field("nonce");
    let message = format!(
      "SousARC/auth/v1\n{ORIGIN}\n{purpose}\n{id}\n{nonce}"
    );
    let mut signature = vec![0; 4627];
    assert_eq!(
      self
        .pair
        .sign(message.as_bytes(), &mut signature)
        .unwrap(),
      signature.len()
    );
    let mut proof = json!({ "method": "ml-dsa-87", "signature": encode(signature), "pin": pin });
    if matches!(purpose, "login" | "reauth") {
      proof["credential_id"] = json!(self.id);
    } else {
      proof["public_key"] = json!(self.spki);
    }
    json!({ "challenge_id": id, "proof": proof })
  }
}

fn registration_proof(
  passkey: &mut WebauthnAuthenticator<SoftPasskey>,
  start: &Reply,
) -> Value {
  start.expect(200);
  assert_eq!(
    start.json["publicKey"]["authenticatorSelection"]["userVerification"],
    "required"
  );
  let options: CreationChallengeResponse =
    serde_json::from_value(start.json.clone()).unwrap();
  let proof = passkey
    .do_registration(Url::parse(ORIGIN).unwrap(), options)
    .unwrap();
  let mut proof = serde_json::to_value(proof).unwrap();
  let extensions = proof
    .as_object_mut()
    .unwrap()
    .remove("extensions")
    .unwrap();
  proof["clientExtensionResults"] = extensions;
  // The soft authenticator supplies these values through attestationObject.
  proof["response"]["authenticatorData"] = json!("AA");
  proof["response"]["publicKeyAlgorithm"] = json!(-7);
  if proof["response"]["transports"].is_null() {
    proof["response"]["transports"] = json!([]);
  }
  json!({ "challenge_id": start.field("challenge_id"), "proof": { "method": "webauthn", "credential": proof } })
}

fn assertion_proof(
  passkey: &mut WebauthnAuthenticator<SoftPasskey>,
  start: &Reply,
) -> Value {
  start.expect(200);
  assert_eq!(
    start.json["publicKey"]["userVerification"],
    "required"
  );
  let options: RequestChallengeResponse =
    serde_json::from_value(start.json.clone()).unwrap();
  let proof = passkey
    .do_authentication(Url::parse(ORIGIN).unwrap(), options)
    .unwrap();
  let mut proof = serde_json::to_value(proof).unwrap();
  let extensions = proof
    .as_object_mut()
    .unwrap()
    .remove("extensions")
    .unwrap();
  proof["clientExtensionResults"] = extensions;
  json!({ "challenge_id": start.field("challenge_id"), "proof": { "method": "webauthn", "credential": proof } })
}

#[tokio::test]
async fn passkey_registration_login_addition_and_recovery_replacement()
 {
  let mut harness = Harness::start().await;
  let mut browser = harness.browser();
  let flow = harness
    .register(&mut browser, "mio", "Mio@EXAMPLE.test")
    .await;
  let start = browser
    .post(
      "/credentials/start",
      json!({ "flow_id": flow, "method": "webauthn" }),
    )
    .await;
  let mut passkey =
    WebauthnAuthenticator::new(SoftPasskey::new(true));
  let proof = registration_proof(&mut passkey, &start);
  let stale = browser.clone();
  let registered =
    browser.post("/credentials/finish", proof.clone()).await;
  registered.expect(201);
  let user: User =
    serde_json::from_value(registered.json["user"].clone())
      .unwrap();
  assert_eq!(
    Uuid::parse_str(&user.key).unwrap().get_version_num(),
    7
  );
  assert_eq!(
    decode(
      start.json["publicKey"]["user"]["id"].as_str().unwrap()
    )
    .unwrap(),
    Uuid::parse_str(&user.key).unwrap().as_bytes()
  );
  let codes =
    registered.json["recovery_codes"].as_array().unwrap();
  assert_eq!(codes.iter().collect::<HashSet<_>>().len(), 8);
  assert!(
    codes
      .iter()
      .all(|code| is_token::<24>(code.as_str().unwrap()))
  );
  browser.accept_cookies(&registered);
  assert!(browser.pre.is_none());
  assert_eq!(browser.call("/me", None).await.json, json!(user));
  let shared: SharedStore = harness.store.clone();
  assert_eq!(
    lookup_user(&shared, "mio").await.unwrap(),
    Some(user.clone())
  );
  stale
    .post("/credentials/finish", proof)
    .await
    .error(409, "invalid_flow");

  browser
    .post("/recovery/start", json!({ "id": "mio" }))
    .await
    .error(409, "invalid_flow");
  let old_session = browser.clone();
  let logout = browser.post("/logout", json!({})).await;
  logout.expect(200);
  browser.accept_cookies(&logout);
  old_session
    .call("/me", None)
    .await
    .error(401, "unauthenticated");
  old_session.post("/logout", json!({})).await.expect(200);

  let start = browser
    .post(
      "/login/start",
      json!({ "id": "mio", "method": "webauthn" }),
    )
    .await;
  browser.accept_cookies(&start);
  let login = assertion_proof(&mut passkey, &start);
  harness
    .browser()
    .post("/login/finish", login.clone())
    .await
    .error(403, "forbidden");
  let (a, b) = tokio::join!(
    browser.post("/login/finish", login.clone()),
    browser.post("/login/finish", login)
  );
  let (logged_in, replay) =
    if a.status == 200 { (a, b) } else { (b, a) };
  logged_in.expect(200);
  replay.error(409, "invalid_flow");
  browser.accept_cookies(&logged_in);
  assert_ne!(browser.session, old_session.session);

  let start = browser
    .post("/reauth/start", json!({ "method": "webauthn" }))
    .await;
  let authorization = browser
    .post(
      "/reauth/finish",
      assertion_proof(&mut passkey, &start),
    )
    .await;
  authorization.expect(200);
  let add = json!({ "flow_id": authorization.field("flow_id"), "method": "ml-dsa-87" });
  harness
    .browser()
    .post("/credentials/start", add.clone())
    .await
    .error(403, "forbidden");
  let previous =
    browser.post("/credentials/start", add.clone()).await;
  let start = browser.post("/credentials/start", add).await;
  let key = MlKey::new();
  browser
    .post(
      "/credentials/finish",
      key.proof(&previous, "add", PIN),
    )
    .await
    .error(409, "invalid_flow");
  let added = browser
    .post("/credentials/finish", key.proof(&start, "add", PIN))
    .await;
  added.expect(200);
  assert_eq!(added.json, json!({ "user": user }));
  assert!(!added.headers.contains_key(header::SET_COOKIE));

  let mut second_session = harness.browser();
  let start = second_session
    .post(
      "/login/start",
      json!({ "id": "mio", "method": "ml-dsa-87" }),
    )
    .await;
  second_session.accept_cookies(&start);
  let logged_in = second_session
    .post("/login/finish", key.proof(&start, "login", PIN))
    .await;
  logged_in.expect(200);
  second_session.accept_cookies(&logged_in);

  let mut recovery = harness.browser();
  let start = recovery
    .post("/recovery/start", json!({ "id": "mio" }))
    .await;
  start.expect(200);
  assert_eq!(
    start.field("email_hint"),
    "Mio******@******.test"
  );
  recovery.accept_cookies(&start);
  let flow = start.field("flow_id");
  let delivery =
    json!({ "flow_id": flow, "email": "Mio@example.TEST" });
  recovery
    .post("/recovery/email", delivery.clone())
    .await
    .expect(202);
  let first =
    harness.email_token("Mio@example.test", flow).await;
  recovery
    .post("/recovery/email", delivery)
    .await
    .expect(202);
  let last =
    harness.email_token("Mio@example.test", flow).await;
  let code = codes[0].as_str().unwrap();
  recovery.post("/recovery/verify", json!({ "flow_id": flow, "email_token": first, "recovery_code": code }))
    .await.error(401, "invalid_proof");
  harness.expire_rate("auth/rate/email/mio").await;
  let confirmation = json!({ "flow_id": flow, "email_token": last, "recovery_code": code });
  let (a, b) = tokio::join!(
    recovery.post("/recovery/verify", confirmation.clone()),
    recovery.post("/recovery/verify", confirmation)
  );
  let (ok, replay) =
    if a.status == 200 { (a, b) } else { (b, a) };
  ok.expect(200);
  replay.error(409, "invalid_flow");
  recovery
    .call("/me", None)
    .await
    .error(401, "unauthenticated");

  let start = recovery
    .post(
      "/credentials/start",
      json!({ "flow_id": flow, "method": "ml-dsa-87" }),
    )
    .await;
  recovery
    .post(
      "/credentials/finish",
      key.proof(&start, "replace", PIN),
    )
    .await
    .error(409, "already_registered");
  let start = recovery
    .post(
      "/credentials/start",
      json!({ "flow_id": flow, "method": "ml-dsa-87" }),
    )
    .await;
  let replacement = MlKey::new();
  let replaced = recovery
    .post(
      "/credentials/finish",
      replacement.proof(&start, "replace", PIN),
    )
    .await;
  replaced.expect(200);
  assert_eq!(replaced.json["user"], json!(user));
  assert_ne!(
    replaced.json["recovery_codes"],
    registered.json["recovery_codes"]
  );
  recovery.accept_cookies(&replaced);
  browser
    .call("/me", None)
    .await
    .error(401, "unauthenticated");
  second_session
    .call("/me", None)
    .await
    .error(401, "unauthenticated");
  assert_eq!(
    recovery.call("/me", None).await.json,
    json!(user)
  );
  harness
    .browser()
    .post(
      "/login/start",
      json!({ "id": "mio", "method": "webauthn" }),
    )
    .await
    .error(401, "invalid_proof");

  let account =
    harness.auth.account("mio").await.unwrap().unwrap();
  assert_eq!(account.generation, 2);
  assert_eq!(account.credentials.len(), 1);
  let records = harness.store.scan("auth/").await.unwrap();
  for (_, data) in records {
    let data = String::from_utf8_lossy(&data);
    assert!(!data.contains(&last));
    assert!(!data.contains(code));
  }
}

#[tokio::test]
async fn pre_expiring_in_writer_queue_cannot_issue_challenge() {
  use std::time::{SystemTime, UNIX_EPOCH};

  let mut harness = Harness::start().await;
  let mut client = harness.browser();
  let flow = harness
    .register(&mut client, "expiry", "expiry@example.test")
    .await;
  let key =
    records::pre_key(&hash(client.pre.as_ref().unwrap()));
  let expires = now() + 2;
  harness.store.rows.lock().await.insert(
    key,
    serde_json::to_vec(&records::Pre { expires }).unwrap(),
  );
  let writer = harness.store.writer.lock().await;
  let old_flow = harness
    .store
    .get(&records::flow_key(&flow))
    .await
    .unwrap();
  let request = client.post(
    "/credentials/start",
    json!({ "flow_id": flow, "method": "ml-dsa-87" }),
  );
  tokio::pin!(request);
  // 最初にリクエストをポーリングし、読み取りと期限検査を通して writer 待ちにする。
  let remaining = (UNIX_EPOCH + Duration::from_secs(expires))
    .duration_since(SystemTime::now())
    .unwrap();
  tokio::select! {
    biased;
    response = &mut request => panic!("completed with writer held: {}", response.status),
    () = tokio::time::sleep(remaining) => {}
  }
  drop(writer);
  request.await.error(409, "invalid_flow");
  assert_eq!(
    harness
      .store
      .get(&records::flow_key(&flow))
      .await
      .unwrap(),
    old_flow
  );
  assert!(
    harness
      .store
      .scan("auth/challenge/")
      .await
      .unwrap()
      .is_empty()
  );
}

#[tokio::test]
async fn csrf_media_limits_and_expiry_are_applied_before_verification()
 {
  let harness = Harness::start().await;
  let mut client = harness.browser();
  for (origin, csrf, media, status, code) in [
    (
      None,
      Some("1"),
      Some("application/json"),
      403,
      "forbidden",
    ),
    (
      Some("null"),
      Some("1"),
      Some("application/json"),
      403,
      "forbidden",
    ),
    (
      Some("https://localhost:8444"),
      Some("1"),
      Some("application/json"),
      403,
      "forbidden",
    ),
    (
      Some(ORIGIN),
      None,
      Some("application/json"),
      403,
      "forbidden",
    ),
    (
      Some(ORIGIN),
      Some("1"),
      Some("text/plain"),
      415,
      "unsupported_media_type",
    ),
  ] {
    let mut request = Request::post("/logout");
    for (name, value) in [
      ("origin", origin),
      ("x-sousarc-csrf", csrf),
      ("content-type", media),
    ] {
      if let Some(value) = value {
        request = request.header(name, value);
      }
    }
    client
      .send(request.body(Body::from("{}")).unwrap())
      .await
      .error(status, code);
  }
  client
    .post("/logout", json!({ "extra": true }))
    .await
    .error(400, "invalid_request");

  let key = MlKey::new();
  let pin_hash =
    tokio::task::spawn_blocking(|| hash_secret(PIN).unwrap())
      .await
      .unwrap();
  assert!(
    pin_hash.starts_with("$argon2id$v=19$m=65536,t=3,p=4$")
  );
  let user = User {
    id: "limit".into(),
    display_name: "Limit".into(),
    key: Uuid::now_v7().to_string(),
  };
  let session = crate::crypto::token::<32>().unwrap();
  let mut batch = Batch::default();
  records::insert(
    &mut batch,
    account_key(&user.id),
    &Account {
      user: user.clone(),
      email: "limit@example.test".into(),
      generation: 1,
      credentials: vec![records::Credential::MlDsa {
        id: key.id.clone(),
        spki: key.spki.clone(),
        pin_hash,
      }],
      recovery: vec![],
    },
  )
  .unwrap();
  records::insert(
    &mut batch,
    session_key(&hash(&session)),
    &Session {
      id: user.id,
      generation: 1,
      expires: now() + 60,
    },
  )
  .unwrap();
  assert!(harness.store.commit(batch).await.unwrap());

  let start = client
    .post(
      "/login/start",
      json!({ "id": "limit", "method": "ml-dsa-87" }),
    )
    .await;
  client.accept_cookies(&start);
  let path = challenge_key(start.field("challenge_id"));
  let stored = harness.store.get(&path).await.unwrap().unwrap();
  let mut challenge: Challenge =
    serde_json::from_slice(&stored).unwrap();
  challenge.expires = now() - 1;
  harness
    .store
    .rows
    .lock()
    .await
    .insert(path, serde_json::to_vec(&challenge).unwrap());
  client
    .post("/login/finish", key.proof(&start, "login", PIN))
    .await
    .error(409, "invalid_flow");

  let mut signed_in = harness.browser();
  signed_in.session = Some(session);
  for attempt in 0..5 {
    // Send invalid proofs through both assertion routes and two binding types.
    if attempt % 2 == 0 {
      let start = client
        .post(
          "/login/start",
          json!({ "id": "limit", "method": "ml-dsa-87" }),
        )
        .await;
      client.accept_cookies(&start);
      let proof = key.proof(&start, "login", "00000000");
      client
        .post("/login/finish", proof.clone())
        .await
        .error(401, "invalid_proof");
      client
        .post("/login/finish", proof)
        .await
        .error(409, "invalid_flow");
    } else {
      let start = signed_in
        .post("/reauth/start", json!({ "method": "ml-dsa-87" }))
        .await;
      signed_in
        .post(
          "/reauth/finish",
          key.proof(&start, "reauth", "00000000"),
        )
        .await
        .error(401, "invalid_proof");
    }
  }
  let start = signed_in
    .post("/reauth/start", json!({ "method": "ml-dsa-87" }))
    .await;
  let limited = signed_in
    .post("/reauth/finish", key.proof(&start, "reauth", PIN))
    .await;
  limited.error(429, "rate_limited");
  assert!(
    (1..=600).contains(
      &limited.headers[header::RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap()
    )
  );
  harness.expire_rate("auth/rate/assertion/limit").await;
  let start = signed_in
    .post("/reauth/start", json!({ "method": "ml-dsa-87" }))
    .await;
  signed_in
    .post("/reauth/finish", key.proof(&start, "reauth", PIN))
    .await
    .expect(200);
}

#[tokio::test]
async fn registration_rejects_uv_absence_and_email_send_budget_survives_new_flows()
 {
  let mut harness = Harness::start().await;
  let address = "uv@example.test";
  let mut client = harness.browser();
  let flow = harness.register(&mut client, "uv", address).await;
  let start = client
    .post(
      "/credentials/start",
      json!({ "flow_id": flow, "method": "webauthn" }),
    )
    .await;
  let mut passkey =
    WebauthnAuthenticator::new(SoftPasskey::new(false));
  let mut client_start = start;
  client_start.json["publicKey"]["authenticatorSelection"]["userVerification"] =
    json!("discouraged");
  let proof = passkey
    .do_registration(
      Url::parse(ORIGIN).unwrap(),
      serde_json::from_value(client_start.json.clone())
        .unwrap(),
    )
    .unwrap();
  let mut payload = serde_json::to_value(proof).unwrap();
  let extensions = payload
    .as_object_mut()
    .unwrap()
    .remove("extensions")
    .unwrap();
  payload["clientExtensionResults"] = extensions;
  payload["response"]["authenticatorData"] = json!("AA");
  payload["response"]["publicKeyAlgorithm"] = json!(-7);
  payload["response"]["transports"] = json!([]);
  let proof = json!({ "challenge_id": client_start.field("challenge_id"), "proof": { "method": "webauthn", "credential": payload } });
  client
    .post("/credentials/finish", proof)
    .await
    .error(401, "invalid_proof");
  for id in ["duplicate", "new"] {
    let response = client.post("/register/start", json!({ "id": id, "display_name": "UV", "email": address })).await;
    response.expect(202);
    client.accept_cookies(&response);
    harness
      .email_token(address, response.field("flow_id"))
      .await;
  }
  let fourth = client.post("/register/start", json!({ "id": "other", "display_name": "UV", "email": address })).await;
  fourth.error(429, "rate_limited");
  assert!(harness.inbox.try_recv().is_err());

  let mut remote = config(587);
  remote.smtp_host = "smtp.example.test".into();
  assert!(
    Auth::new(harness.store.clone(), remote.clone()).is_err()
  );
  remote.smtp_tls = true;
  assert!(Auth::new(harness.store.clone(), remote).is_ok());
}

#[tokio::test]
async fn concurrent_registration_reserves_the_key_and_keeps_the_user_id_unique()
 {
  let mut harness = Harness::start().await;
  let mut first = harness.browser();
  let mut second = harness.browser();
  let first_flow = harness
    .register(&mut first, "first", "first@example.test")
    .await;
  let second_flow = harness
    .register(&mut second, "second", "second@example.test")
    .await;
  let first_challenge = first
    .post(
      "/credentials/start",
      json!({ "flow_id": first_flow, "method": "ml-dsa-87" }),
    )
    .await;
  let second_challenge = second
    .post(
      "/credentials/start",
      json!({ "flow_id": second_flow, "method": "ml-dsa-87" }),
    )
    .await;
  let key = MlKey::new();
  let (a, b) = tokio::join!(
    first.post(
      "/credentials/finish",
      key.proof(&first_challenge, "register", PIN)
    ),
    second.post(
      "/credentials/finish",
      key.proof(&second_challenge, "register", PIN)
    ),
  );
  let (registered, duplicate) =
    if a.status == 201 { (a, b) } else { (b, a) };
  registered.expect(201);
  duplicate.error(409, "already_registered");
  assert_eq!(
    harness.store.scan("auth/account/").await.unwrap().len(),
    1
  );
  assert_eq!(
    harness
      .store
      .scan("auth/credential/")
      .await
      .unwrap()
      .len(),
    1
  );
  assert_eq!(
    harness
      .store
      .scan("auth/public-key/")
      .await
      .unwrap()
      .len(),
    1
  );
  let id = registered.json["user"]["id"].as_str().unwrap();

  let mut retry = harness.browser();
  let flow = harness
    .register(&mut retry, id, "retry@example.test")
    .await;
  let start = retry
    .post(
      "/credentials/start",
      json!({ "flow_id": flow, "method": "ml-dsa-87" }),
    )
    .await;
  retry
    .post(
      "/credentials/finish",
      MlKey::new().proof(&start, "register", PIN),
    )
    .await
    .error(409, "already_registered");
  assert_eq!(
    harness.store.scan("auth/session/").await.unwrap().len(),
    1
  );
}
