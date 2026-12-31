use super::*;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
#[path = "external/tests.rs"]
mod external_tests;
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
pub(crate) struct MemoryStore {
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
    assert!(parts.headers[header::CACHE_CONTROL] == "no-store");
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
    assert_eq!(self.status, status);
  }

  fn error(&self, status: u16, expected: &str) {
    self.expect(status);
    assert!(self.json == json!({ "error": expected }));
    assert!(!self.headers.contains_key(header::SET_COOKIE));
  }

  fn field(&self, name: &str) -> &str {
    self.json[name].as_str().unwrap()
  }
}

struct Harness {
  auth: Auth,
  #[cfg(unix)]
  smtp_port: u16,
  store: Arc<MemoryStore>,
  inbox: mpsc::UnboundedReceiver<(String, String)>,
  smtp: tokio::task::JoinHandle<()>,
}

impl Harness {
  async fn start() -> Self {
    Self::start_at(None).await
  }

  async fn start_at(public_path: Option<&str>) -> Self {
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
    let mut settings = config(port);
    settings.public_path = public_path.map(str::to_owned);
    let auth =
      Auth::unmeasured_for_test(store.clone(), settings)
        .unwrap();
    assert!(
      auth.public_path() == public_path.unwrap_or_default()
    );
    Self {
      auth,
      #[cfg(unix)]
      smtp_port: port,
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

  fn browser_without_delivery(&self) -> Client {
    let auth = Auth::unmeasured_for_test(
      self.store.clone(),
      config_without_smtp(),
    )
    .unwrap();
    Client {
      app: auth.router(),
      ..self.browser()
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
    assert!(address == expected_address);
    let (headers, _) = message.split_once("\r\n\r\n").unwrap();
    assert!(headers.lines().any(|line| {
      line.eq_ignore_ascii_case(
        "Content-Type: text/plain; charset=utf-8",
      )
    }));
    let decoded =
      message.replace("=\r\n", "").replace("=3D", "=");
    let prefix = format!(
      "{ORIGIN}{}/#auth=email&flow_id={flow}&email_token=",
      self.auth.public_path()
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
    assert!(response.field("next_step") == "verify_email");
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

fn smtp_settings(port: u16) -> Value {
  json!({
    "public_origin": ORIGIN,
    "rp_id": "localhost",
    "email_delivery_enabled": true,
    "smtp_host": "127.0.0.1",
    "smtp_port": port,
    "smtp_tls": false,
    "mail_from": "sousarc@localhost.test",
  })
}

fn config(port: u16) -> AuthConfig {
  serde_json::from_value(smtp_settings(port)).unwrap()
}

fn config_without_smtp() -> AuthConfig {
  serde_json::from_value(json!({
    "public_origin": ORIGIN,
    "rp_id": "localhost",
  }))
  .unwrap()
}

fn batch_enabled_auth(store: SharedStore) -> Auth {
  Auth::with_issuer(
    store,
    config_without_smtp()
      .prepare()
      .unwrap()
      .with_batch_export(true),
    delegations::Issuer::new(None),
  )
}

// The fake SMTP peer only sends these constant protocol replies.
struct SmtpReply(&'static [u8]);

async fn smtp_reply(stream: &mut TcpStream, reply: SmtpReply) {
  stream.write_all(reply.0).await.unwrap();
}

async fn smtp_connection(
  socket: TcpStream,
  send: mpsc::UnboundedSender<(String, String)>,
) {
  let mut stream = BufReader::new(socket);
  smtp_reply(stream.get_mut(), SmtpReply(b"220 localhost\r\n"))
    .await;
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
      smtp_reply(
        stream.get_mut(),
        SmtpReply(b"354 end with dot\r\n"),
      )
      .await;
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
      smtp_reply(stream.get_mut(), SmtpReply(b"221 bye\r\n"))
        .await;
      break;
    } else {
      "500 unsupported\r\n"
    };
    smtp_reply(stream.get_mut(), SmtpReply(reply.as_bytes()))
      .await;
  }
}

#[tokio::test]
async fn verifier_protocols_follow_configured_order() {
  for (enabled, expected) in [
    (json!([]), json!([])),
    (json!(["http"]), json!(["http"])),
    (json!(["mcp"]), json!(["mcp"])),
    (json!(["mcp", "http", "mcp"]), json!(["mcp", "http"])),
  ] {
    let mut settings = smtp_settings(1025);
    settings["api_verifier"] = json!({ "enabled": enabled });
    let auth = Auth::unmeasured_for_test(
      Arc::new(MemoryStore::default()),
      serde_json::from_value(settings).unwrap(),
    )
    .unwrap();
    let client = Client {
      app: auth.router(),
      pre: None,
      session: None,
    };
    let result = client.call("/options", None).await;
    result.expect(200);
    assert!(result.json["api_verifier_protocols"] == expected);
  }
  let mut settings = smtp_settings(1025);
  settings["api_verifier"] = json!({ "enabled": ["smtp"] });
  assert!(
    serde_json::from_value::<AuthConfig>(settings).is_err()
  );
}

#[tokio::test]
async fn delivery_defaults_off_and_only_enabled_delivery_requires_smtp()
 {
  let store = Arc::new(MemoryStore::default());
  let enabled = smtp_settings(1025);
  let mut settings = enabled.clone();
  settings
    .as_object_mut()
    .unwrap()
    .remove("email_delivery_enabled");
  let mut wrong_type = settings.clone();
  wrong_type["smtp_port"] = json!("未設定");
  let mut explicit_off = settings.clone();
  explicit_off["email_delivery_enabled"] = json!(false);
  explicit_off["smtp_username_env"] =
    json!("SOUSARC_AUTH_TEST_USERNAME");
  let mut unused_invalid = explicit_off.clone();
  unused_invalid["smtp_port"] = json!(0);
  unused_invalid["smtp_host"] = json!("smtp.example.test");
  unused_invalid["mail_from"] = json!("bad-address");
  for (config, expected) in [
    (config_without_smtp(), false),
    (serde_json::from_value(settings).unwrap(), false),
    (
      serde_json::from_value(wrong_type.clone()).unwrap(),
      false,
    ),
    (serde_json::from_value(explicit_off).unwrap(), false),
    (serde_json::from_value(unused_invalid).unwrap(), false),
    (serde_json::from_value(enabled.clone()).unwrap(), true),
  ] {
    let client = Client {
      app: Auth::unmeasured_for_test(store.clone(), config)
        .unwrap()
        .router(),
      pre: None,
      session: None,
    };
    let result = client.call("/options", None).await;
    result.expect(200);
    assert!(
      result.json
        == json!({ "batch_export_enabled": false, "email_delivery_enabled": expected, "api_verifier_protocols": ["http", "mcp"] })
    );
    assert!(!result.headers.contains_key(header::SET_COOKIE));
  }

  wrong_type["email_delivery_enabled"] = json!(false);
  let config =
    serde_json::from_value(wrong_type.clone()).unwrap();
  assert!(
    Auth::unmeasured_for_test(store.clone(), config).is_ok()
  );
  wrong_type["email_delivery_enabled"] = json!(true);
  let diagnostic =
    serde_json::from_value::<AuthConfig>(wrong_type)
      .err()
      .expect("invalid enabled SMTP port");
  assert!(
    diagnostic.to_string() == "invalid setting auth.smtp_port"
  );
  for invalid in [json!("false"), json!(0), Value::Null] {
    let mut settings = enabled.clone();
    settings["email_delivery_enabled"] = invalid;
    assert!(
      serde_json::from_value::<AuthConfig>(settings).is_err()
    );
  }
  for field in
    ["smtp_host", "smtp_port", "smtp_tls", "mail_from"]
  {
    let mut settings = enabled.clone();
    settings.as_object_mut().unwrap().remove(field);
    let diagnostic =
      serde_json::from_value::<AuthConfig>(settings)
        .err()
        .expect("missing required SMTP setting");
    assert!(
      diagnostic.to_string()
        == format!("missing field `{field}`")
    );
  }
  for (field, invalid, setting, expected_cause) in [
    ("smtp_port", json!(0), "auth.smtp_port", "ポートがゼロ"),
    (
      "smtp_host",
      json!("smtp://private-host"),
      "auth.smtp_host",
      "ホストの形式",
    ),
    (
      "smtp_host",
      json!("smtp.example.test"),
      "auth.smtp_tls / auth.smtp_host",
      "ループバック",
    ),
    (
      "mail_from",
      json!("bad-address"),
      "auth.mail_from",
      "メールアドレスの形式",
    ),
    (
      "smtp_username_env",
      json!("SOUSARC_AUTH_TEST_USERNAME"),
      "auth.smtp_username_env / auth.smtp_password_env",
      "片方だけ指定",
    ),
  ] {
    let mut settings = enabled.clone();
    settings[field] = invalid.clone();
    let config = serde_json::from_value(settings).unwrap();
    let Err(diagnostic) =
      Auth::unmeasured_for_test(store.clone(), config)
    else {
      panic!("accepted invalid SMTP setting");
    };
    assert!(diagnostic.is::<sousarc_startup::StartupError>());
    assert!(
      diagnostic
        .to_string()
        .contains(&format!("設定項目　{setting}"))
    );
    assert!(diagnostic.to_string().contains(expected_cause));
    if let Some(value) = invalid.as_str() {
      assert!(!format!("{diagnostic:#}").contains(value));
    }
  }
}

#[test]
fn webauthn_startup_errors_identify_the_invalid_setting() {
  let store = Arc::new(MemoryStore::default());
  for (origin, rp_id, setting, cause) in [
    (
      "private-value",
      "localhost",
      "auth.public_origin",
      "正規形式の HTTPS",
    ),
    (
      "https://private.example.test/",
      "example.test",
      "auth.public_origin",
      "正規形式の HTTPS",
    ),
    (
      "https://192.0.2.1",
      "example.test",
      "auth.public_origin",
      "IP アドレス",
    ),
    (
      "https://private.example.test",
      "PRIVATE_ID",
      "auth.rp_id",
      "RP ID の形式",
    ),
    (
      "https://private.example.test",
      "wrong.test",
      "auth.rp_id / auth.public_origin",
      "ホスト名に対応",
    ),
  ] {
    let config = serde_json::from_value(json!({
      "public_origin": origin,
      "rp_id": rp_id,
    }))
    .unwrap();
    let Err(diagnostic) =
      Auth::unmeasured_for_test(store.clone(), config)
    else {
      panic!("invalid WebAuthn configuration");
    };
    assert!(diagnostic.is::<sousarc_startup::StartupError>());
    let diagnostic = format!("{diagnostic:#}");
    assert!(
      diagnostic.contains(&format!("設定項目　{setting}"))
    );
    assert!(diagnostic.contains(cause));
    for value in [origin, rp_id] {
      if value != "localhost" && value != "example.test" {
        assert!(!diagnostic.contains(value));
      }
    }
  }
}

#[tokio::test]
async fn enabled_smtp_failure_leaves_registration_unstarted() {
  let listener =
    TcpListener::bind("127.0.0.1:0").await.unwrap();
  let port = listener.local_addr().unwrap().port();
  let smtp = tokio::spawn(async move {
    let (mut socket, _) = listener.accept().await.unwrap();
    smtp_reply(
      &mut socket,
      SmtpReply(b"421 delivery unavailable\r\n"),
    )
    .await;
  });
  let store = Arc::new(MemoryStore::default());
  let client = Client {
    app: Auth::unmeasured_for_test(store.clone(), config(port))
      .unwrap()
      .router(),
    pre: None,
    session: None,
  };
  client
    .post(
      "/register/start",
      json!({
        "id": "smtp-failure", "display_name": "SMTP Failure",
        "email": "person@example.test",
      }),
    )
    .await
    .error(503, "unavailable");
  smtp.await.unwrap();
  assert!(store.scan("auth/flow/").await.unwrap().is_empty());
  assert!(store.scan("auth/pre/").await.unwrap().is_empty());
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
    assert!(start.field("purpose") == purpose);
    let id = start.field("challenge_id");
    let nonce = start.field("nonce");
    let message = format!(
      "SousARC/auth/v1\n{ORIGIN}\n{purpose}\n{id}\n{nonce}"
    );
    let mut signature = vec![0; 4627];
    assert!(
      self
        .pair
        .sign(message.as_bytes(), &mut signature)
        .unwrap()
        == signature.len()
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
  assert!(
    start.json["publicKey"]["pubKeyCredParams"]
      == json!([{"type":"public-key","alg":-7}])
  );
  assert!(
    start.json["publicKey"]["authenticatorSelection"]["userVerification"]
      == "required"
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
  assert!(
    start.json["publicKey"]["userVerification"] == "required"
  );
  sign_assertion(passkey, start)
}

fn sign_assertion(
  passkey: &mut WebauthnAuthenticator<SoftPasskey>,
  start: &Reply,
) -> Value {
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
async fn login_and_reauth_consume_assertions_without_uv() {
  let mut harness = Harness::start().await;
  let mut owner = harness.browser();
  let flow = harness
    .register(&mut owner, "mio", "mio@example.test")
    .await;
  let start = owner
    .post(
      "/credentials/start",
      json!({ "flow_id": flow, "method": "webauthn" }),
    )
    .await;
  let mut key =
    WebauthnAuthenticator::new(SoftPasskey::new(true));
  let registered = owner
    .post(
      "/credentials/finish",
      registration_proof(&mut key, &start),
    )
    .await;
  registered.expect(201);
  owner.accept_cookies(&registered);

  let mut guest = harness.browser();
  for (client, path, request) in [
    (
      &mut guest,
      "login",
      json!({ "method": "webauthn", "id": "mio" }),
    ),
    (&mut owner, "reauth", json!({ "method": "webauthn" })),
  ] {
    let mut start =
      client.post(&format!("/{path}/start"), request).await;
    start.expect(200);
    client.accept_cookies(&start);
    // Only change the test authenticator input, keeping the server's
    // original challenge and a valid signature covering UP without UV.
    let policy =
      &mut start.json["publicKey"]["userVerification"];
    assert_eq!(policy, "required");
    *policy = json!("discouraged");
    let proof = sign_assertion(&mut key, &start);
    let data = &proof["proof"]["credential"]["response"]["authenticatorData"];
    assert_eq!(
      decode(data.as_str().unwrap()).unwrap()[32] & 5,
      1
    );
    let finish = format!("/{path}/finish");
    client
      .post(&finish, proof.clone())
      .await
      .error(401, "invalid_proof");
    client
      .post(&finish, proof)
      .await
      .error(409, "invalid_flow");
  }
  guest
    .call("/me", None)
    .await
    .error(401, "unauthenticated");
  owner.call("/me", None).await.expect(200);
}

#[tokio::test]
async fn rejected_key_does_not_reserve_indexes_or_block_a_fresh_attempt()
 {
  let mut harness = Harness::start().await;
  let mut client = harness.browser();
  let flow = harness
    .register(&mut client, "key_test", "key@example.test")
    .await;
  let request =
    json!({ "flow_id": flow, "method": "webauthn" });
  let start =
    client.post("/credentials/start", request.clone()).await;
  let mut passkey =
    WebauthnAuthenticator::new(SoftPasskey::new(true));
  let mut proof = registration_proof(&mut passkey, &start);
  let reported = &mut proof["proof"]["credential"]["response"]
    ["publicKeyAlgorithm"];
  *reported = json!(-257);
  client
    .post("/credentials/finish", proof.clone())
    .await
    .error(401, "invalid_proof");
  for prefix in [
    "auth/account/",
    "auth/credential/",
    "auth/public-key/",
    "auth/session/",
  ] {
    assert!(
      harness.store.scan(prefix).await.unwrap().is_empty()
    );
  }
  proof["proof"]["credential"]["response"]["publicKeyAlgorithm"] =
    json!(-7);
  client
    .post("/credentials/finish", proof)
    .await
    .error(409, "invalid_flow");
  let fresh = client.post("/credentials/start", request).await;
  client
    .post(
      "/credentials/finish",
      registration_proof(&mut passkey, &fresh),
    )
    .await
    .expect(201);
}

#[tokio::test]
async fn passkey_registration_login_addition_and_recovery_replacement()
 {
  passkey_flow(Harness::start().await).await;
}

#[tokio::test]
async fn mounted_mail_links_preserve_passkey_and_signature_origin()
 {
  passkey_flow(Harness::start_at(Some("/sousarcv3")).await)
    .await;
}

async fn passkey_flow(mut harness: Harness) -> User {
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
  assert!(
    decode(
      start.json["publicKey"]["user"]["id"].as_str().unwrap()
    )
    .unwrap()
      == Uuid::parse_str(&user.key).unwrap().as_bytes()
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
  assert!(browser.call("/me", None).await.json == json!(user));
  let shared: SharedStore = harness.store.clone();
  assert!(
    lookup_user(&shared, "mio").await.unwrap()
      == Some(user.clone())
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
  assert!(browser.session != old_session.session);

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
  assert!(added.json == json!({ "user": user }));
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
  assert!(start.field("next_step") == "recovery_email");
  assert!(start.field("email_hint") == "Mio******@******.test");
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
  assert!(replaced.json["user"] == json!(user));
  assert!(
    replaced.json["recovery_codes"]
      != registered.json["recovery_codes"]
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
  assert!(recovery.call("/me", None).await.json == json!(user));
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
  user
}

#[tokio::test]
async fn code_only_registration_and_recovery_keep_their_policy_across_delivery_changes()
 {
  let harness = Harness::start().await;
  let mut client = harness.browser_without_delivery();
  let request =
    json!({ "id": "no-mail", "display_name": "No mail" });
  harness
    .browser()
    .post("/register/start", request.clone())
    .await
    .error(400, "invalid_request");
  for email in [json!("person@example.test"), Value::Null] {
    let mut request = request.clone();
    request["email"] = email;
    client
      .post("/register/start", request)
      .await
      .error(400, "invalid_request");
  }
  let registration =
    client.post("/register/start", request).await;
  registration.expect(202);
  assert!(
    registration.field("next_step") == "register_credential"
  );
  client.accept_cookies(&registration);
  client.app = harness.auth.router();
  let credentials = json!({
    "flow_id": registration.field("flow_id"),
    "method": "webauthn",
  });
  harness
    .browser()
    .post("/credentials/start", credentials.clone())
    .await
    .error(403, "forbidden");
  let start =
    client.post("/credentials/start", credentials).await;
  let mut passkey =
    WebauthnAuthenticator::new(SoftPasskey::new(true));
  let registered = client
    .post(
      "/credentials/finish",
      registration_proof(&mut passkey, &start),
    )
    .await;
  registered.expect(201);
  client.accept_cookies(&registered);
  assert!(
    client.call("/me", None).await.json
      == registered.json["user"]
  );
  let account_key = account_key("no-mail");
  let account_before =
    harness.store.get(&account_key).await.unwrap().unwrap();
  let account: Value =
    serde_json::from_slice(&account_before).unwrap();
  assert!(account.get("email") == Some(&Value::Null));
  let code =
    registered.json["recovery_codes"][0].as_str().unwrap();

  let enabled = harness.browser();
  for id in ["no-mail", "unknown"] {
    let mail = enabled
      .post("/recovery/start", json!({ "id": id }))
      .await;
    mail.expect(200);
    assert!(mail.field("next_step") == "recovery_email");
    assert!(
      mail.field("email_hint").contains("******@******.")
    );
    let mut browser = enabled.clone();
    browser.accept_cookies(&mail);
    browser.post("/recovery/email", json!({
      "flow_id": mail.field("flow_id"), "email": "person@example.test",
    })).await.expect(202);
  }
  assert!(harness.inbox.is_empty());
  let code_start = json!({ "id": "no-mail", "method": "code" });
  let mut first = harness.browser_without_delivery();
  let mut second = enabled;
  let first_flow = first
    .post("/recovery/start", json!({ "id": "no-mail" }))
    .await;
  let second_flow =
    second.post("/recovery/start", code_start).await;
  for (browser, flow) in
    [(&mut first, &first_flow), (&mut second, &second_flow)]
  {
    flow.expect(200);
    assert!(flow.field("next_step") == "recovery_code");
    assert!(flow.json.get("email_hint").is_none());
    browser.accept_cookies(flow);
  }
  first.app = harness.auth.router();
  let first_proof = json!({ "flow_id": first_flow.field("flow_id"), "recovery_code": code });
  let second_proof = json!({ "flow_id": second_flow.field("flow_id"), "recovery_code": code });
  second
    .post("/recovery/verify", first_proof.clone())
    .await
    .error(403, "forbidden");
  let first_key =
    records::flow_key(first_flow.field("flow_id"));
  let live_flow =
    harness.store.get(&first_key).await.unwrap().unwrap();
  let mut expired: records::Flow =
    serde_json::from_slice(&live_flow).unwrap();
  expired.expires = now() - 1;
  harness.store.rows.lock().await.insert(
    first_key.clone(),
    serde_json::to_vec(&expired).unwrap(),
  );
  first
    .post("/recovery/verify", first_proof.clone())
    .await
    .error(409, "invalid_flow");
  assert!(
    harness.store.get(&account_key).await.unwrap()
      == Some(account_before)
  );
  harness
    .store
    .rows
    .lock()
    .await
    .insert(first_key, live_flow);

  let (a, b) = tokio::join!(
    first.post("/recovery/verify", first_proof),
    second.post("/recovery/verify", second_proof),
  );
  let (ok, failed, mut winner, flow, loser, other_flow) =
    if a.status == 200 {
      (a, b, first, first_flow, second, second_flow)
    } else {
      (b, a, second, second_flow, first, first_flow)
    };
  ok.expect(200);
  failed.error(401, "invalid_proof");
  winner
    .call("/me", None)
    .await
    .error(401, "unauthenticated");
  let start = winner
    .post(
      "/credentials/start",
      json!({
        "flow_id": flow.field("flow_id"), "method": "webauthn",
      }),
    )
    .await;
  start.expect(200);
  loser.post("/credentials/start", json!({
    "flow_id": other_flow.field("flow_id"), "method": "webauthn",
  })).await.error(409, "invalid_flow");
  let updated: Value = serde_json::from_slice(
    &harness.store.get(&account_key).await.unwrap().unwrap(),
  )
  .unwrap();
  let mut expected = account;
  expected["recovery"][0] = Value::Null;
  assert!(updated == expected);

  let mut replacement =
    WebauthnAuthenticator::new(SoftPasskey::new(true));
  let replaced = winner
    .post(
      "/credentials/finish",
      registration_proof(&mut replacement, &start),
    )
    .await;
  replaced.expect(200);
  assert!(replaced.json["user"] == registered.json["user"]);
  let new_codes =
    replaced.json["recovery_codes"].as_array().unwrap();
  assert_eq!(new_codes.len(), 8);
  assert!(!new_codes.contains(&json!(code)));
  winner.accept_cookies(&replaced);
  assert!(
    winner.call("/me", None).await.json
      == replaced.json["user"]
  );
  client
    .call("/me", None)
    .await
    .error(401, "unauthenticated");
}

#[tokio::test]
async fn disabling_delivery_preserves_legacy_email_registration_and_recovery()
 {
  let mut harness = Harness::start().await;
  let mut client = harness.browser();
  let address = "legacy@example.test";
  let started = client.post("/register/start", json!({
    "id": "legacy", "display_name": "Legacy", "email": address,
  })).await;
  started.expect(202);
  assert!(started.field("next_step") == "verify_email");
  client.accept_cookies(&started);
  let flow_id = started.field("flow_id");
  let registration_token =
    harness.email_token(address, flow_id).await;
  let disabled = harness.browser_without_delivery();
  client.app = disabled.app.clone();
  let credentials =
    json!({ "flow_id": flow_id, "method": "webauthn" });
  client
    .post("/credentials/start", credentials.clone())
    .await
    .error(409, "invalid_flow");
  let proof = json!({ "flow_id": flow_id, "email_token": registration_token });
  disabled
    .post("/register/email", proof.clone())
    .await
    .error(403, "forbidden");
  client.post("/register/email", proof).await.expect(200);
  let start =
    client.post("/credentials/start", credentials).await;
  let mut passkey =
    WebauthnAuthenticator::new(SoftPasskey::new(true));
  let registered = client
    .post(
      "/credentials/finish",
      registration_proof(&mut passkey, &start),
    )
    .await;
  registered.expect(201);
  let code =
    registered.json["recovery_codes"][0].as_str().unwrap();
  let account_key = account_key("legacy");
  let original =
    harness.store.get(&account_key).await.unwrap().unwrap();
  let account: Value =
    serde_json::from_slice(&original).unwrap();
  assert!(account.get("email") == Some(&json!(address)));

  let mut legacy = harness.browser();
  let started = legacy
    .post(
      "/recovery/start",
      json!({ "id": "legacy", "method": "email_and_code" }),
    )
    .await;
  started.expect(200);
  assert!(started.field("next_step") == "recovery_email");
  assert!(
    started.field("email_hint") == "leg******@******.test"
  );
  legacy.accept_cookies(&started);
  let flow_id = started.field("flow_id");
  let delivery =
    json!({ "flow_id": flow_id, "email": address });
  legacy
    .post("/recovery/email", delivery.clone())
    .await
    .expect(202);
  let email_token = harness.email_token(address, flow_id).await;
  let flow_key = records::flow_key(flow_id);
  let live_flow =
    harness.store.get(&flow_key).await.unwrap().unwrap();
  let mut expired: Value =
    serde_json::from_slice(&live_flow).unwrap();
  assert!(
    expired["state"]
      == json!({ "Recovery": { "token": {
      "hash": hash(&email_token),
      "expires": expired["state"]["Recovery"]["token"]["expires"],
    } } })
  );
  legacy.app = disabled.app.clone();
  legacy
    .post("/recovery/email", delivery)
    .await
    .error(503, "unavailable");
  disabled
    .post(
      "/recovery/start",
      json!({
        "id": "legacy", "method": "email_and_code",
      }),
    )
    .await
    .error(503, "unavailable");
  let mut other = disabled;
  let started = other
    .post("/recovery/start", json!({ "id": "legacy" }))
    .await;
  started.expect(200);
  assert!(started.field("next_step") == "recovery_code");
  assert!(started.json.get("email_hint").is_none());
  other.accept_cookies(&started);
  other.post("/recovery/verify", json!({
    "flow_id": started.field("flow_id"), "recovery_code": code,
  })).await.error(401, "invalid_proof");

  let proof = json!({ "flow_id": flow_id, "email_token": email_token, "recovery_code": code });
  other
    .post("/recovery/verify", proof.clone())
    .await
    .error(403, "forbidden");
  legacy
    .post(
      "/recovery/verify",
      json!({
        "flow_id": flow_id, "recovery_code": code,
      }),
    )
    .await
    .error(400, "invalid_request");
  expired["state"]["Recovery"]["token"]["expires"] =
    json!(now() - 1);
  harness.store.rows.lock().await.insert(
    flow_key.clone(),
    serde_json::to_vec(&expired).unwrap(),
  );
  legacy
    .post("/recovery/verify", proof.clone())
    .await
    .error(401, "invalid_proof");
  assert!(
    harness.store.get(&account_key).await.unwrap()
      == Some(original)
  );
  harness
    .store
    .rows
    .lock()
    .await
    .insert(flow_key, live_flow);
  legacy.post("/recovery/verify", proof).await.expect(200);
  let updated: Value = serde_json::from_slice(
    &harness.store.get(&account_key).await.unwrap().unwrap(),
  )
  .unwrap();
  let mut expected = account;
  expected["recovery"][0] = Value::Null;
  assert!(updated == expected);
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
    _ = &mut request => panic!("completed with writer held"),
    () = tokio::time::sleep(remaining) => {}
  }
  drop(writer);
  request.await.error(409, "invalid_flow");
  assert!(
    harness
      .store
      .get(&records::flow_key(&flow))
      .await
      .unwrap()
      == old_flow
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
      email: Some("limit@example.test".into()),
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
async fn profile_rename_preserves_credentials_recovery_and_sessions()
 {
  let mut harness = Harness::start().await;
  let mut client = harness.browser();
  let id = "profile";
  let flow = harness
    .register(&mut client, id, "profile@example.test")
    .await;
  let start = client
    .post(
      "/credentials/start",
      json!({ "flow_id": flow, "method": "webauthn" }),
    )
    .await;
  let mut passkey =
    WebauthnAuthenticator::new(SoftPasskey::new(true));
  let registered = client
    .post(
      "/credentials/finish",
      registration_proof(&mut passkey, &start),
    )
    .await;
  registered.expect(201);
  client.accept_cookies(&registered);

  let start = client
    .post("/reauth/start", json!({ "method": "webauthn" }))
    .await;
  let reauth = client
    .post(
      "/reauth/finish",
      assertion_proof(&mut passkey, &start),
    )
    .await;
  reauth.expect(200);
  let start = client
    .post(
      "/credentials/start",
      json!({ "flow_id": reauth.field("flow_id"), "method": "webauthn" }),
    )
    .await;
  let mut added_passkey =
    WebauthnAuthenticator::new(SoftPasskey::new(true));
  let add = client.post(
    "/credentials/finish",
    registration_proof(&mut added_passkey, &start),
  );
  let display_name = "春".repeat(80);
  let rename = client
    .post("/profile", json!({ "display_name": display_name }));
  let before = harness.auth.account(id).await.unwrap().unwrap();
  let writer = harness.store.writer.lock().await;
  tokio::pin!(add, rename);
  // Queue both writes from the same account snapshot, with addition first.
  tokio::select! {
    biased;
    _ = &mut add => panic!("credential addition completed with writer held"),
    _ = &mut rename => panic!("rename completed with writer held"),
    () = std::future::ready(()) => {}
  }
  drop(writer);
  let (added, renamed) = tokio::join!(add, rename);
  added.expect(200);
  assert!(added.json == json!({ "user": before.user }));
  renamed.expect(200);
  let mut user = before.user.clone();
  user.display_name = display_name;
  assert!(renamed.json == json!({ "user": user }));
  assert!(!renamed.headers.contains_key(header::SET_COOKIE));
  assert!(client.call("/me", None).await.json == json!(user));
  let after = harness.auth.account(id).await.unwrap().unwrap();
  assert!(after.generation == before.generation);
  assert!(after.email == before.email);
  assert!(after.recovery == before.recovery);
  assert_eq!(after.credentials.len(), 2);

  client.post("/logout", json!({})).await.expect(200);
  let mut logged_in = harness.browser();
  let start = logged_in
    .post(
      "/login/start",
      json!({ "id": id, "method": "webauthn" }),
    )
    .await;
  logged_in.accept_cookies(&start);
  let login = logged_in
    .post(
      "/login/finish",
      assertion_proof(&mut added_passkey, &start),
    )
    .await;
  login.expect(200);
  assert!(login.json == renamed.json);
  logged_in.accept_cookies(&login);
  assert!(
    logged_in.call("/me", None).await.json == json!(user)
  );
}

#[tokio::test]
async fn profile_rejects_invalid_requests_and_a_concurrent_logout()
 {
  let harness = Harness::start().await;
  let mut client = harness.browser();
  let valid = json!({ "display_name": "Changed" });
  client
    .post("/profile", valid.clone())
    .await
    .error(401, "unauthenticated");
  let account = Account {
    user: User {
      id: "profile".into(),
      display_name: "Original".into(),
      key: Uuid::now_v7().to_string(),
    },
    email: None,
    generation: 1,
    credentials: vec![],
    recovery: vec![],
  };
  let account_key = account_key(&account.user.id);
  let session = crate::crypto::token::<32>().unwrap();
  let mut batch = Batch::default();
  records::insert(&mut batch, account_key.clone(), &account)
    .unwrap();
  records::insert(
    &mut batch,
    session_key(&hash(&session)),
    &Session {
      id: account.user.id,
      generation: account.generation,
      expires: now() + 60,
    },
  )
  .unwrap();
  assert!(harness.store.commit(batch).await.unwrap());
  client.session = Some(session.clone());
  let before = harness.store.get(&account_key).await.unwrap();

  for body in [
    json!({ "display_name": "" }),
    json!({ "display_name": "春".repeat(81) }),
    json!({ "display_name": "line\nbreak" }),
    json!({ "id": "other", "display_name": "Changed" }),
  ] {
    client
      .post("/profile", body)
      .await
      .error(400, "invalid_request");
  }
  for (origin, csrf) in
    [(ORIGIN, "0"), ("https://localhost:8444", "1")]
  {
    let request = Request::post("/profile")
      .header(header::ORIGIN, origin)
      .header("x-sousarc-csrf", csrf)
      .header(header::CONTENT_TYPE, "application/json")
      .header(
        header::COOKIE,
        format!("{SESSION_COOKIE}={session}"),
      )
      .body(Body::from(valid.to_string()))
      .unwrap();
    client.send(request).await.error(403, "forbidden");
  }

  let writer = harness.store.writer.lock().await;
  let logout = client.post("/logout", json!({}));
  let rename = client.post("/profile", valid);
  tokio::pin!(logout, rename);
  // Logout must commit after the profile reads the session but before it writes.
  tokio::select! {
    biased;
    _ = &mut logout => panic!("logout completed with writer held"),
    _ = &mut rename => panic!("rename completed with writer held"),
    () = std::future::ready(()) => {}
  }
  drop(writer);
  let (logged_out, renamed) = tokio::join!(logout, rename);
  logged_out.expect(200);
  renamed.error(401, "unauthenticated");
  assert!(
    harness.store.get(&account_key).await.unwrap() == before
  );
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

  let mut remote = smtp_settings(587);
  remote["smtp_host"] = json!("smtp.example.test");
  let plaintext =
    serde_json::from_value(remote.clone()).unwrap();
  assert!(
    Auth::unmeasured_for_test(harness.store.clone(), plaintext)
      .is_err()
  );
  remote["smtp_tls"] = json!(true);
  let remote = serde_json::from_value(remote).unwrap();
  assert!(
    Auth::unmeasured_for_test(harness.store.clone(), remote)
      .is_ok()
  );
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

#[tokio::test]
async fn search_delegation_revalidates_session_and_account_generation()
 {
  let store = Arc::new(MemoryStore::default());
  let auth = batch_enabled_auth(store.clone());
  let user = User {
    id: "reader".into(),
    key: Uuid::now_v7().to_string(),
    display_name: "Reader".into(),
  };
  let mut account = Account {
    user: user.clone(),
    email: None,
    generation: 1,
    credentials: Vec::new(),
    recovery: Vec::new(),
  };
  let cookie = encode([0; 32]);
  let key = session_key(&hash(&cookie));
  let mut session = Session {
    id: user.id.clone(),
    generation: account.generation,
    expires: now() + 60,
  };
  let mut batch = Batch::default();
  records::insert(&mut batch, account_key(&user.id), &account)
    .unwrap();
  records::insert(&mut batch, key.clone(), &session).unwrap();
  assert!(store.commit(batch).await.unwrap());

  let mut browser = HeaderMap::new();
  browser.insert(
    header::COOKIE,
    format!("{SESSION_COOKIE}={cookie}").parse().unwrap(),
  );
  browser.insert(header::ORIGIN, ORIGIN.parse().unwrap());
  browser.insert("x-sousarc-csrf", "1".parse().unwrap());
  let authenticated =
    auth.delegation_session(&browser).await.unwrap();
  assert!(authenticated.user() == &user);
  let book = Uuid::now_v7();
  let grant = auth
    .issue_search_delegation(authenticated, book)
    .await
    .unwrap();
  assert!(grant.expires_at == session.expires);
  assert!(!grant.token.contains(&cookie));
  assert!(!grant.token.contains(&hash(&cookie)));
  let integration =
    store.scan("auth/integrations/owner/").await.unwrap();
  let row: Value =
    serde_json::from_slice(&integration[0].1).unwrap();
  assert!(row["item"]["images"] == false);
  assert!(row["item"]["batch_export"] == false);

  let mut mcp = HeaderMap::new();
  mcp.insert(
    header::AUTHORIZATION,
    format!("Bearer {}", grant.token).parse().unwrap(),
  );
  let (access, delegated) =
    auth.delegated_search_user(&mcp).await.unwrap();
  assert!(access.user == user);
  assert_eq!(delegated, book);
  assert!(access.target.unwrap().key == book.to_string());
  assert!(access.expires_at == session.expires);
  assert!(access.read && !access.write && !access.images);
  assert!(!access.batch_export);
  assert_eq!(
    auth.delegated_search_user(&browser).await.unwrap_err(),
    StatusCode::UNAUTHORIZED
  );
  assert_eq!(
    auth.current_user(&mcp).await.unwrap_err(),
    StatusCode::UNAUTHORIZED
  );
  for resource in ["/api/v1/external", "/api/v1/mcp"] {
    assert!(
      auth.personal_access(&mcp, resource).await.is_err()
    );
    assert!(auth.oauth_access(&mcp, resource).await.is_err());
  }

  account.generation += 1;
  let write = |key, bytes| Batch {
    writes: vec![(key, Some(bytes))],
    ..Batch::default()
  };
  assert!(
    store
      .commit(write(
        account_key(&user.id),
        serde_json::to_vec(&account).unwrap()
      ))
      .await
      .unwrap()
  );
  assert_eq!(
    auth.delegated_search_user(&mcp).await.unwrap_err(),
    StatusCode::UNAUTHORIZED
  );

  account.generation -= 1;
  session.expires = now().saturating_sub(1);
  assert!(
    store
      .commit(Batch {
        writes: vec![
          (
            account_key(&user.id),
            Some(serde_json::to_vec(&account).unwrap())
          ),
          (key, Some(serde_json::to_vec(&session).unwrap())),
        ],
        ..Batch::default()
      })
      .await
      .unwrap()
  );
  assert_eq!(
    auth.delegated_search_user(&mcp).await.unwrap_err(),
    StatusCode::UNAUTHORIZED
  );
  assert!(matches!(
    auth.delegation_session(&browser).await,
    Err(StatusCode::UNAUTHORIZED)
  ));
}

#[test]
fn static_email_normalization_matches_runtime_address_parser() {
  use lettre::Address;
  for input in [
    "user@example.test",
    "USER@EXAMPLE.TEST",
    "user+tag@localhost",
    "user@[127.0.0.1]",
    "user@::1",
    "\"one@two\"@example.test",
    "user@foo_bar.example",
    "user@%65xample.test",
    "user@",
    "user",
    "user\n@example.test",
    "user@例.example",
    " user@example.test",
    "user@example.test ",
    "user@-example.test",
  ] {
    let expected = if input.is_ascii()
      && !input.bytes().any(|b| b.is_ascii_control())
    {
      input.rsplit_once('@').and_then(|(local, domain)| {
        let canonical =
          format!("{local}@{}", domain.to_ascii_lowercase());
        canonical.parse::<Address>().ok().map(|_| canonical)
      })
    } else {
      None
    };
    assert_eq!(
      sousarc_config::normalize_email(input),
      expected
    );
  }
}

#[cfg(unix)]
mod audited {
  use super::*;
  use crate::observation_tests::{
    AuditFixture, operation, verified,
  };
  use sousarc_logging::{Code, Operation, Outcome, Stage};
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  #[tokio::test]
  async fn auth_reads_are_not_component_startup_events() {
    use sousarc_logging::{Event, Level};

    let fixture = AuditFixture::new(
      Arc::new(MemoryStore::default()),
      config_without_smtp(),
    )
    .await;
    let client = Client {
      app: fixture.auth.router(),
      pre: None,
      session: None,
    };
    client.call("/options", None).await.expect(200);
    client.call("/me", None).await.expect(401);
    for (op, status) in [
      (Operation::AuthMe, StatusCode::SERVICE_UNAVAILABLE),
      (
        Operation::OauthDiscovery,
        StatusCode::TOO_MANY_REQUESTS,
      ),
    ] {
      let result = fixture
        .auth
        .access(op, async |_| Err::<(), _>(status))
        .await;
      assert_eq!(result, Err(status));
    }
    let rows = fixture.rows().await;
    let options = operation(&rows, Operation::AuthOptions);
    let session = operation(&rows, Operation::AuthMe);
    let discovery = operation(&rows, Operation::OauthDiscovery);
    assert_eq!(options.len(), 1);
    assert_eq!(session.len(), 2);
    assert_eq!(discovery.len(), 1);
    for row in options.iter().chain(&session).chain(&discovery)
    {
      assert_eq!(row.event, Event::ResourceOperation);
      assert!(row.actor_hash.is_none() && row.key_id.is_none());
    }
    assert_eq!(options[0].level, Level::Debug);
    assert_eq!(options[0].outcome, Some(Outcome::Success));
    assert_eq!(session[0].level, Level::Debug);
    assert_eq!(session[0].code, Some(Code::AuthDenied));
    assert_eq!(session[1].level, Level::Error);
    assert_eq!(session[1].code, Some(Code::AuthUnavailable));
    assert_eq!(discovery[0].level, Level::Warn);
    assert_eq!(discovery[0].code, Some(Code::RateLimited));
  }

  #[tokio::test]
  async fn registration_login_reauth_and_verified_recovery_share_the_account_only()
   {
    let mut harness = Harness::start().await;
    let fixture = AuditFixture::new(
      harness.store.clone(),
      config(harness.smtp_port),
    )
    .await;
    harness.auth = fixture.auth.clone();
    let user = passkey_flow(harness).await;
    let rows = fixture.rows().await;
    let actor =
      verified(&rows, Operation::AccountCreate).actor_hash;
    for op in [
      Operation::LoginFinish,
      Operation::ReauthFinish,
      Operation::CredentialAdd,
      Operation::RecoveryVerify,
      Operation::CredentialReplace,
    ] {
      let matches = operation(&rows, op);
      assert!(matches.iter().any(|r| r.actor_hash == actor
        && r.outcome == Some(Outcome::Success)));
      assert!(matches.iter().all(
        |r| r.actor_hash.is_none() || r.actor_hash == actor
      ));
    }
    assert!(
      operation(&rows, Operation::LoginFinish)
        .iter()
        .any(|r| r.outcome == Some(Outcome::Denied))
    );
    assert!(
      operation(&rows, Operation::RegisterStart)
        .iter()
        .all(|r| r.actor_hash.is_none())
    );
    assert_eq!(operation(&rows, Operation::Mail).len(), 1);
    for op in
      [Operation::RecoveryStart, Operation::RecoveryEmail]
    {
      let entries = operation(&rows, op);
      assert!(!entries.is_empty());
      for entry in entries {
        assert!(entry.outcome == Some(Outcome::Unknown));
        assert!(entry.stage == Some(Stage::Start));
        assert!(
          entry.actor_hash.is_none()
            && entry.duration_ms.is_none()
            && entry.refs.is_none()
        );
        assert_eq!(
          rows
            .iter()
            .filter(|r| r.trace_id == entry.trace_id)
            .count(),
          1
        );
      }
    }
    fixture.check_private(&[
      &user.key,
      "Mio@example.test",
      "Mio@EXAMPLE.test",
      PIN,
      "ml-dsa-87",
      "webauthn",
      "credential_id",
      "recovery_code",
    ]);
  }

  #[tokio::test]
  async fn recovery_smtp_failure_and_absence_have_identical_entry_observations()
   {
    let listener =
      TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let smtp = tokio::spawn(async move {
      let (mut socket, _) = listener.accept().await.unwrap();
      smtp_reply(
        &mut socket,
        SmtpReply(
          b"421 synthetic_private_smtp
",
        ),
      )
      .await;
    });
    let db = Arc::new(MemoryStore::default());
    let fixture =
      AuditFixture::new(db.clone(), config(port)).await;
    let account = records::Account {
      user: User {
        key: Uuid::now_v7().to_string(),
        id: "private_known".into(),
        display_name: "private_person".into(),
      },
      generation: 1,
      email: Some("known@example.test".into()),
      credentials: vec![],
      recovery: vec![],
    };
    let mut batch = Batch::default();
    records::insert(
      &mut batch,
      account_key(&account.user.id),
      &account,
    )
    .unwrap();
    assert!(db.commit(batch).await.unwrap());
    let mut client = Client {
      app: fixture.auth.router(),
      pre: None,
      session: None,
    };
    for (id, status) in
      [("private_missing", 202), ("private_known", 503)]
    {
      let start =
        client.post("/recovery/start", json!({"id":id})).await;
      start.expect(200);
      client.accept_cookies(&start);
      let entry = fixture
        .logger
        .recovery(Operation::RecoveryEmail)
        .await
        .unwrap();
      entry.scope(client.post("/recovery/email", json!({"flow_id":start.field("flow_id"),"email":"known@example.test"}))).await.expect(status);
    }
    smtp.await.unwrap();
    let rows = fixture.rows().await;
    assert_eq!(
      operation(&rows, Operation::RecoveryStart).len(),
      2
    );
    assert_eq!(
      operation(&rows, Operation::RecoveryEmail).len(),
      2
    );
    assert!(operation(&rows, Operation::Mail).is_empty());
    for r in rows.iter().filter(|r| {
      r.operation.is_some_and(Operation::is_recovery_entry)
    }) {
      assert!(r.outcome == Some(Outcome::Unknown));
      assert!(
        r.code.is_none()
          && r.duration_ms.is_none()
          && r.refs.is_none()
      );
      assert_eq!(
        rows
          .iter()
          .filter(|other| other.trace_id == r.trace_id)
          .count(),
        1
      );
    }
    fixture.logger.flush_recovery_failures();
    let rows = fixture.rows().await;
    let summary =
      operation(&rows, Operation::AuthRecoverySummary);
    assert_eq!(summary.len(), 1);
    assert!(summary[0].code == Some(Code::AuthUnavailable));
    fixture.check_private(&[
      "synthetic_private_smtp",
      "private_known",
      "private_missing",
      "known@example.test",
      &account.user.key,
    ]);
  }

  #[tokio::test]
  async fn early_rejection_and_empty_logout_do_not_claim_a_change()
   {
    let fixture = AuditFixture::new(
      Arc::new(MemoryStore::default()),
      config_without_smtp(),
    )
    .await;
    let client = Client {
      app: fixture.auth.router(),
      pre: None,
      session: None,
    };
    let request = Request::post("/login/finish")
      .body(Body::from("synthetic_private_proof"))
      .unwrap();
    client.send(request).await.error(403, "forbidden");
    client.post("/logout", json!({})).await.expect(200);
    let rows = fixture.rows().await;
    let denied = operation(&rows, Operation::LoginFinish);
    assert_eq!(denied.len(), 1);
    assert!(denied[0].outcome == Some(Outcome::Denied));
    let logout = operation(&rows, Operation::Logout);
    assert_eq!(logout.len(), 1);
    assert!(logout[0].stage == Some(Stage::Unchanged));
    assert!(logout[0].actor_hash.is_none());
    fixture.check_private(&["synthetic_private_proof"]);
  }
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn mismatched_authority_handles_cannot_register_an_issuer()
 {
  use crate::observation_tests::AuditFixture;
  let db: SharedStore = Arc::new(MemoryStore::default());
  let other: SharedStore = Arc::new(MemoryStore::default());
  let a =
    AuditFixture::new(db.clone(), config_without_smtp()).await;
  let b =
    AuditFixture::new(other.clone(), config_without_smtp())
      .await;
  for (store, logger) in
    [(db.clone(), b.logger), (other.clone(), a.logger)]
  {
    let before = store.scan("auth/").await.unwrap();
    let result = Auth::from_prepared_authority_observed(
      store.clone(),
      config_without_smtp().prepare().unwrap(),
      "invalid-issuer",
      logger,
      a.handle.clone(),
    )
    .await;
    assert!(result.is_err());
    assert!(store.scan("auth/").await.unwrap() == before);
  }
}
