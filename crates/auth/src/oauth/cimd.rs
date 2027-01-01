//! Fetch a public client's metadata through public PKI. DNS is consulted
//! once, before building a transport restricted to the approved addresses.
use super::{ClientAuthError, Error, Result, Scopes};
use crate::observation::Work;
use reqwest::{
  dns::{Addrs, Name, Resolve, Resolving},
  header,
};
use serde::{Deserialize, Deserializer, de::IgnoredAny};
use serde_path_to_error::Segment;
use sousarc_logging::{Code, Operation, Stage};
use std::{
  collections::HashMap,
  net::{IpAddr, SocketAddr},
  sync::{Arc, Mutex},
  time::{Duration, Instant, SystemTime},
};
use tokio::{net::lookup_host, sync::Semaphore};
use url::{Host, Url};

const MAX_BYTES: usize = 16 * 1024;
const MAX_CACHE: usize = 256;
const MAX_AGE: u64 = 300;
const DEADLINE: Duration = Duration::from_secs(5);

pub(super) struct Clients {
  cache: Mutex<HashMap<String, (Instant, Arc<Client>)>>,
  fetch_slots: Semaphore,
}
impl Default for Clients {
  fn default() -> Self {
    Self {
      cache: Default::default(),
      fetch_slots: Semaphore::new(8),
    }
  }
}

#[derive(Deserialize)]
pub(super) struct Client {
  client_id: String,
  pub(super) client_name: String,
  redirect_uris: Vec<String>,
  #[serde(default, deserialize_with = "present")]
  token_endpoint_auth_method: Option<String>,
  #[serde(default, deserialize_with = "present")]
  token_endpoint_auth_methods_supported: Option<Vec<String>>,
  // Track presence even for null, without retaining the supplied values.
  #[serde(default, deserialize_with = "present")]
  client_secret: Option<IgnoredAny>,
  #[serde(default, deserialize_with = "present")]
  client_secret_expires_at: Option<IgnoredAny>,
  #[serde(default, deserialize_with = "present")]
  grant_types: Option<Vec<String>>,
  #[serde(default, deserialize_with = "present")]
  scope: Option<String>,
  #[serde(default, deserialize_with = "present")]
  response_types: Option<Vec<String>>,
}

fn present<'de, D, T>(
  deserializer: D,
) -> std::result::Result<Option<T>, D::Error>
where
  D: Deserializer<'de>,
  T: Deserialize<'de>,
{
  T::deserialize(deserializer).map(Some)
}

impl Client {
  fn validate_auth(&self) -> Result<()> {
    use ClientAuthError::*;
    let preferred = self.token_endpoint_auth_method.as_ref();
    let methods =
      self.token_endpoint_auth_methods_supported.as_deref();
    let mut names =
      preferred.into_iter().chain(methods.unwrap_or_default());
    if self.client_secret.is_some()
      || self.client_secret_expires_at.is_some()
      || names.clone().any(|m| m.starts_with("client_secret"))
    {
      return Err(Error::ClientAuth(Secret));
    }
    if methods.is_some_and(|list| list.is_empty())
      || names.any(|m| {
        m.is_empty()
          || m
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
      })
    {
      return Err(Error::ClientAuth(Invalid));
    }
    let supports_none = match methods {
      Some(list) => {
        if preferred.is_some_and(|m| !list.contains(m)) {
          return Err(Error::ClientAuth(Conflict));
        }
        list.iter().any(|m| m == "none")
      }
      None => preferred.is_none_or(|m| m == "none"),
    };
    if !supports_none {
      return Err(Error::ClientAuth(Unsupported));
    }
    Ok(())
  }

  fn validate(&self, id: &str) -> Result<()> {
    if self.client_id != id
      || self.client_name.trim().is_empty()
      || self.client_name.len() > 256
      || self.redirect_uris.is_empty()
      || self.redirect_uris.len() > 64
      || self.scope.as_deref().is_some_and(|value| {
        // RFC 6749 scope-token. A client may also name scopes used by other servers.
        value.split(' ').any(|token| {
          token.is_empty()
            || !token.bytes().all(
              |b| matches!(b, 0x21 | 0x23..=0x5b | 0x5d..=0x7e),
            )
        })
      })
      || !self
        .redirect_uris
        .iter()
        .all(|u| redirect_url(u).is_ok())
      || !self.grant_types.as_ref().is_none_or(|v| {
        v.iter().any(|s| s == "authorization_code")
      })
      || !self
        .response_types
        .as_ref()
        .is_none_or(|v| v.iter().any(|s| s == "code"))
    {
      return Err(Error::Client);
    }
    self.validate_auth()
  }
  pub(super) fn permits(&self, uri: &str) -> bool {
    if self.redirect_uris.iter().any(|s| s == uri) {
      return true;
    }
    let Some(parts) = loopback_parts(uri) else {
      return false;
    };
    self
      .redirect_uris
      .iter()
      .any(|s| loopback_parts(s) == Some(parts))
  }
  pub(super) fn check_scope(
    &self,
    scopes: Scopes,
  ) -> Result<()> {
    if let Some(ceiling) = &self.scope
      && !scopes
        .names()
        .all(|name| ceiling.split(' ').any(|s| s == name))
    {
      return Err(Error::Scope);
    }
    Ok(())
  }
  pub(super) fn refresh(&self) -> bool {
    self
      .grant_types
      .as_ref()
      .is_some_and(|v| v.iter().any(|s| s == "refresh_token"))
  }
}

// RFC 8252 §7.3. Keep the raw components: URL normalization would also
// equate distinct spellings of the address, path and query.
fn loopback_parts(raw: &str) -> Option<(&str, &str, &str)> {
  let (scheme, tail) = raw.split_once("://")?;
  if !scheme.eq_ignore_ascii_case("http") {
    return None;
  }
  let (authority, suffix) = tail
    .split_at(tail.find(['/', '?', '#']).unwrap_or(tail.len()));
  let host = match authority.rsplit_once(':') {
    Some((host, port))
      if port.bytes().all(|b| b.is_ascii_digit()) =>
    {
      port.parse::<u16>().ok()?;
      host
    }
    _ => authority,
  };
  let ip = host
    .strip_prefix('[')
    .and_then(|v| v.strip_suffix(']'))
    .unwrap_or(host);
  ip.parse::<IpAddr>()
    .ok()?
    .is_loopback()
    .then_some((scheme, host, suffix))
}

fn absolute_url(raw: &str) -> Result<Url> {
  let (_, tail) = raw.split_once("://").ok_or(Error::Client)?;
  let authority =
    tail.split(['/', '?', '#']).next().unwrap_or("");
  if raw.len() > 2048
    || raw
      .bytes()
      .any(|b| b <= 0x20 || b == 0x7f || b == b'\\')
    || authority.is_empty()
    || authority.contains('@')
  {
    return Err(Error::Client);
  }
  let url = Url::parse(raw).map_err(|_| Error::Client)?;
  if url.host().is_none() || url.fragment().is_some() {
    return Err(Error::Client);
  }
  Ok(url)
}
pub(super) fn identifier(raw: &str) -> Result<Url> {
  let url = absolute_url(raw)?;
  let path = raw.split(['?', '#']).next().unwrap_or("");
  if url.scheme() != "https"
    || url.path() == "/"
    || url.query().is_some()
    || path.split('/').any(|s| {
      matches!(
        s.to_ascii_lowercase().replace("%2e", ".").as_str(),
        "." | ".."
      )
    })
  {
    return Err(Error::Client);
  }
  match url.host().ok_or(Error::Client)? {
    Host::Domain(d) => {
      let d = d.trim_end_matches('.');
      if !d.contains('.')
        || d.ends_with(".localhost")
        || d.ends_with(".local")
      {
        return Err(Error::Client);
      }
    }
    Host::Ipv4(ip) if !public(ip.into()) => {
      return Err(Error::Client);
    }
    Host::Ipv6(ip) if !public(ip.into()) => {
      return Err(Error::Client);
    }
    _ => {}
  }
  Ok(url)
}
pub(super) fn redirect_url(raw: &str) -> Result<Url> {
  let url = absolute_url(raw)?;
  let loopback = match url.host() {
    Some(Host::Ipv4(ip)) => ip.is_loopback(),
    Some(Host::Ipv6(ip)) => ip.is_loopback(),
    Some(Host::Domain("localhost")) => true,
    _ => false,
  };
  if !(url.scheme() == "https"
    || (url.scheme() == "http" && loopback))
    || url.query_pairs().any(|(k, _)| {
      matches!(k.as_ref(), "code" | "state" | "iss" | "error")
    })
  {
    return Err(Error::Client);
  }
  Ok(url)
}
fn public(ip: IpAddr) -> bool {
  match ip {
    IpAddr::V4(v) => {
      let [a, b, c, _] = v.octets();
      !v.is_private()
        && !v.is_loopback()
        && !v.is_link_local()
        && !v.is_documentation()
        && a != 0
        && v.octets() != [168,63,129,16] // Azure platform virtual address
        && a < 224
        && !(a == 100 && (64..128).contains(&b))
        && !(a == 198 && (18..=19).contains(&b))
        && !(a == 192
          && ((b == 0 && c == 0) || (b == 88 && c == 99)))
    }
    IpAddr::V6(v) => {
      let [first, second, ..] = v.segments();
      // Only global unicast; exclude transition, benchmark, reserved and
      // documentation blocks, including 6to4 (embedded IPv4 destinations).
      first >> 13 == 1
        && !(first == 0x2001
          && (second < 0x200 || second == 0xdb8))
        && first != 0x2002
        && first != 0x3ffe
        && !(first == 0x3fff && second < 0x1000)
    }
  }
}

struct Pinned(Vec<SocketAddr>);
impl Resolve for Pinned {
  fn resolve(&self, _: Name) -> Resolving {
    let addresses = self.0.clone();
    Box::pin(async move {
      Ok(Box::new(addresses.into_iter()) as Addrs)
    })
  }
}

fn cache_age(
  headers: &header::HeaderMap,
  received: SystemTime,
  response_delay: Duration,
) -> u64 {
  let mut max_age = None;
  let mut shared_max_age = None;
  for h in headers.get_all(header::CACHE_CONTROL) {
    let Ok(s) = h.to_str() else { return 0 };
    for directive in s.split(',').map(str::trim) {
      // An ambiguous list (such as a comma inside a quoted extension)
      // can safely be used for this request without caching it.
      if directive.contains('\\')
        || !directive.matches('"').count().is_multiple_of(2)
      {
        return 0;
      }
      let (name, value) =
        directive.split_once('=').unwrap_or((directive, ""));
      let slot = match name.trim().to_ascii_lowercase().as_str()
      {
        "no-cache" | "no-store" | "private" => return 0,
        "max-age" => &mut max_age,
        "s-maxage" => &mut shared_max_age,
        _ => continue,
      };
      let value = value.trim();
      let seconds = value
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(value);
      if !seconds.bytes().all(|b| b.is_ascii_digit()) {
        return 0;
      }
      let Ok(seconds) = seconds.parse::<u64>() else {
        return 0;
      };
      if slot.replace(seconds).is_some() {
        return 0;
      }
    }
  }
  let date_value = |v: &header::HeaderValue| {
    httpdate::parse_http_date(v.to_str().ok()?).ok()
  };
  let date = match headers.get(header::DATE) {
    None => received,
    Some(v) => match date_value(v) {
      Some(date) => date,
      None => return 0,
    },
  };
  let lifetime =
    shared_max_age
      .or(max_age)
      .unwrap_or_else(|| match headers.get(header::EXPIRES) {
        None => MAX_AGE,
        Some(v) => date_value(v)
          .and_then(|t| t.duration_since(date).ok())
          .map_or(0, |d| d.as_secs()),
      });
  let age = match headers.get(header::AGE) {
    None => 0,
    Some(v) => v
      .to_str()
      .ok()
      .and_then(|v| v.parse().ok())
      .unwrap_or(u64::MAX),
  };
  // RFC 9111 §4.2.3: Date and Age independently estimate current age.
  let apparent_age =
    received.duration_since(date).unwrap_or_default();
  let corrected_age =
    Duration::from_secs(age).saturating_add(response_delay);
  Duration::from_secs(lifetime.min(MAX_AGE))
    .saturating_sub(apparent_age.max(corrected_age))
    .as_secs()
}

impl Clients {
  pub(super) async fn get(
    &self,
    id: &str,
  ) -> Result<Arc<Client>> {
    let mut work =
      Work::start(Operation::ExternalDiscovery, Stage::Lookup);
    let result = self.resolve(id, &mut work).await;
    match &result {
      Ok(_) => work.success(),
      Err(Error::Busy) => work.denied(Code::RateLimited),
      Err(Error::ClientAuth(reason)) => {
        work.denied(reason.code())
      }
      Err(Error::Client) => work.denied(Code::InvalidResponse),
      Err(_) => work.failed(Code::AuthUnavailable),
    }
    result
  }

  async fn resolve(
    &self,
    id: &str,
    work: &mut Work,
  ) -> Result<Arc<Client>> {
    let url = identifier(id)?;
    if let Some((_, client)) = self
      .cache
      .lock()
      .map_err(|_| Error::Service)?
      .get(id)
      .filter(|(until, _)| *until > Instant::now())
    {
      work.stage(Stage::Matched);
      return Ok(client.clone());
    }
    work.stage(Stage::Acquire);
    let _permit = self
      .fetch_slots
      .try_acquire()
      .map_err(|_| Error::Busy)?;
    let (client, ttl) = match tokio::time::timeout(
      DEADLINE,
      fetch(url, id, work),
    )
    .await
    {
      Ok(result) => result?,
      Err(_) => {
        work.code(Code::ClientTimeout);
        return Err(Error::Service);
      }
    };
    work.stage(Stage::Verify);
    self.remember(id, client, ttl)
  }

  pub(super) fn remember(
    &self,
    id: &str,
    client: Client,
    ttl: u64,
  ) -> Result<Arc<Client>> {
    client.validate(id)?;
    let client = Arc::new(client);
    if ttl > 0 {
      let mut cache =
        self.cache.lock().map_err(|_| Error::Service)?;
      let now = Instant::now();
      cache.retain(|_, (until, _)| *until > now);
      if cache.len() >= MAX_CACHE
        && let Some(first) = cache
          .iter()
          .min_by_key(|(_, v)| v.0)
          .map(|(k, _)| k.clone())
      {
        cache.remove(&first);
      }
      cache.insert(
        id.into(),
        (
          now + Duration::from_secs(ttl.min(MAX_AGE)),
          client.clone(),
        ),
      );
    }
    Ok(client)
  }
}
async fn fetch(
  url: Url,
  id: &str,
  work: &mut Work,
) -> Result<(Client, u64)> {
  work.stage(Stage::Dns);
  let port =
    url.port_or_known_default().ok_or(Error::Client)?;
  let addrs: Vec<_> = match url.host().ok_or(Error::Client)? {
    Host::Domain(domain) => lookup_host((
      format!("{}.", domain.trim_end_matches('.')),
      port,
    ))
    .await
    .map_err(|_| {
      work.code(Code::DnsFailure);
      Error::Service
    })?
    .take(33)
    .collect(),
    Host::Ipv4(ip) => vec![SocketAddr::new(ip.into(), port)],
    Host::Ipv6(ip) => vec![SocketAddr::new(ip.into(), port)],
  };
  work.stage(Stage::Verify);
  if addrs.is_empty()
    || addrs.len() > 32
    || addrs.iter().any(|a| !public(a.ip()))
  {
    return Err(Error::Client);
  }
  work.stage(Stage::Prepare);
  let client = reqwest::Client::builder()
    .use_rustls_tls()
    .tls_built_in_root_certs(false)
    .tls_built_in_webpki_certs(true)
    .no_proxy()
    .https_only(true)
    .redirect(reqwest::redirect::Policy::none())
    .dns_resolver(Arc::new(Pinned(addrs)))
    .timeout(DEADLINE)
    .no_gzip()
    .no_brotli()
    .no_deflate()
    .no_zstd()
    .build()
    .map_err(|_| Error::Service)?;
  work.stage(Stage::Send);
  let request_started = Instant::now();
  let response = client
    .get(url)
    .header(header::ACCEPT, "application/json")
    .send()
    .await
    .map_err(|err| {
      work.code(if err.is_timeout() {
        Code::ClientTimeout
      } else if err.is_connect() {
        Code::ConnectFailed
      } else {
        Code::UpstreamTransport
      });
      Error::Service
    })?;
  decode_response(response, id, request_started, work).await
}

async fn decode_response(
  mut response: reqwest::Response,
  id: &str,
  request_started: Instant,
  work: &mut Work,
) -> Result<(Client, u64)> {
  work.stage(Stage::Headers);
  if response.status() != reqwest::StatusCode::OK {
    work.code(Code::UpstreamStatus);
    return Err(Error::Client);
  }
  if !response
    .headers()
    .get(header::CONTENT_TYPE)
    .and_then(|v| v.to_str().ok())
    .is_some_and(|v| {
      v.split(';')
        .next()
        .unwrap_or("")
        .trim()
        .eq_ignore_ascii_case("application/json")
    })
  {
    return Err(Error::Client);
  }
  if response
    .content_length()
    .is_some_and(|n| n > MAX_BYTES as u64)
  {
    work.code(Code::UpstreamLimit);
    return Err(Error::Client);
  }
  work.stage(Stage::Body);
  let mut bytes = Vec::new();
  while let Some(chunk) =
    response.chunk().await.map_err(|_| {
      work.code(Code::UpstreamBody);
      Error::Service
    })?
  {
    if chunk.len() > MAX_BYTES - bytes.len() {
      work.code(Code::UpstreamLimit);
      return Err(Error::Client);
    }
    bytes.extend_from_slice(&chunk);
  }
  work.stage(Stage::Decode);
  let metadata = decode_metadata(&bytes)?;
  work.stage(Stage::Verify);
  if metadata.client_id != id {
    work.code(Code::CimdIdMismatch);
    return Err(Error::Client);
  }
  let ttl = cache_age(
    response.headers(),
    SystemTime::now(),
    request_started.elapsed(),
  );
  Ok((metadata, ttl))
}

fn decode_metadata(bytes: &[u8]) -> Result<Client> {
  let mut input = serde_json::Deserializer::from_slice(bytes);
  let client = serde_path_to_error::deserialize(&mut input)
    .map_err(metadata_error)?;
  input.end().map_err(|_| Error::Client)?;
  Ok(client)
}

fn metadata_error(
  error: serde_path_to_error::Error<serde_json::Error>,
) -> Error {
  use ClientAuthError::*;
  if !error.inner().is_data() {
    return Error::Client;
  }
  if let Some(Segment::Map { key }) = error.path().iter().next()
  {
    return match key.as_str() {
      "token_endpoint_auth_method"
      | "token_endpoint_auth_methods_supported" => {
        Error::ClientAuth(Invalid)
      }
      _ => Error::Client,
    };
  }
  // Serde detects duplicate fields before reading their values, so the
  // path points at the enclosing object. Match only fixed field names.
  let message = error.inner().to_string();
  let duplicate = message.split(" at line ").next();
  match duplicate {
    Some(
      "duplicate field `token_endpoint_auth_method`"
      | "duplicate field `token_endpoint_auth_methods_supported`",
    ) => Error::ClientAuth(Invalid),
    Some(
      "duplicate field `client_secret`"
      | "duplicate field `client_secret_expires_at`",
    ) => Error::ClientAuth(Secret),
    _ => Error::Client,
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::{Value, json};
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  const ID: &str = "https://apps.example.org/clients/tools";
  const CALLBACK: &str = "http://127.0.0.1:1234/cb";
  fn metadata() -> Value {
    json!({"client_id":ID,"client_name":"Tools","redirect_uris":[CALLBACK]})
  }

  fn check_auth(
    document: &str,
    expected: Option<ClientAuthError>,
  ) {
    let clients = Clients::default();
    let result = decode_metadata(document.as_bytes())
      .and_then(|client| clients.remember(ID, client, 180));
    match expected {
      None => assert!(result.is_ok()),
      Some(reason) => assert!(matches!(
        result, Err(Error::ClientAuth(actual)) if actual == reason
      )),
    }
    assert_eq!(
      clients.cache.lock().unwrap().contains_key(ID),
      expected.is_none()
    );
  }

  #[test]
  fn only_a_consistent_declaration_with_none_is_accepted() {
    use ClientAuthError::*;
    let jwt = "private_key_jwt";
    let both = &["none", jwt][..];
    for (preferred, methods, expected) in [
      (None, None, None),
      (Some("none"), None, None),
      (None, Some(&["none"][..]), None),
      (Some("none"), Some(&["none"][..]), None),
      (None, Some(both), None),
      (Some("none"), Some(both), None),
      (Some(jwt), Some(both), None),
      (Some(jwt), Some(&[jwt, "none"]), None),
      (None, Some(&["none", "none"]), None),
      (None, Some(&["none", "example_unknown"]), None),
      (
        Some("example_unknown"),
        Some(&["example_unknown", "none"]),
        None,
      ),
      (Some(jwt), None, Some(Unsupported)),
      (None, Some(&[jwt]), Some(Unsupported)),
      (Some(jwt), Some(&[jwt]), Some(Unsupported)),
      (None, Some(&["NONE"]), Some(Unsupported)),
      (Some("none"), Some(&[jwt]), Some(Conflict)),
      (Some(jwt), Some(&["none"]), Some(Conflict)),
      (Some("none"), Some(&[]), Some(Invalid)),
      (Some(""), Some(&["", "none"]), Some(Invalid)),
      (None, Some(&["none", " NONE "]), Some(Invalid)),
      (None, Some(&["none", "a\tb"]), Some(Invalid)),
      (None, Some(&["none", "a\u{7f}b"]), Some(Invalid)),
      (Some("a\u{a0}b"), None, Some(Invalid)),
      (Some("client_secret_basic"), None, Some(Secret)),
      (
        Some("client_secret_jwt"),
        Some(&["none"]),
        Some(Secret),
      ),
      (
        None,
        Some(&["none", "client_secret_post"]),
        Some(Secret),
      ),
      (
        None,
        Some(&["none", "client_secret_custom"]),
        Some(Secret),
      ),
    ] {
      let mut document = metadata();
      if let Some(method) = preferred {
        document["token_endpoint_auth_method"] = json!(method);
      }
      if let Some(list) = methods {
        document["token_endpoint_auth_methods_supported"] =
          json!(list);
      }
      check_auth(&document.to_string(), expected);
    }
  }

  #[test]
  fn raw_auth_fields_reject_invalid_types_duplicates_and_secrets()
   {
    use ClientAuthError::*;
    // Keep duplicate keys in the input by avoiding a JSON object round trip.
    let base = metadata().to_string();
    let document = |fields: &str| {
      format!("{},{fields}}}", base.strip_suffix('}').unwrap())
    };
    for fields in [
      r#""token_endpoint_auth_method":null"#,
      r#""token_endpoint_auth_method":1"#,
      r#""token_endpoint_auth_method":["none"]"#,
      r#""token_endpoint_auth_methods_supported":null"#,
      r#""token_endpoint_auth_methods_supported":"none""#,
      r#""token_endpoint_auth_methods_supported":["none",1]"#,
      r#""token_endpoint_auth_methods_supported":["none",null]"#,
      r#""token_endpoint_auth_methods_supported":["none",{}]"#,
      r#""token_endpoint_auth_method":"none","token_endpoint_auth_method":"none""#,
      r#""token_endpoint_auth_methods_supported":["none"],"token_endpoint_auth_methods_supported":["none"]"#,
      r#""token_endpoint_auth_method":"none","token_endpoint_auth_\u006dethod":"private_key_jwt""#,
    ] {
      check_auth(&document(fields), Some(Invalid));
    }
    for fields in [
      r#""client_secret":null"#,
      r#""client_secret":"test""#,
      r#""client_secret":{"nested":[true]}"#,
      r#""client_secret_expires_at":null"#,
      r#""client_secret_expires_at":0"#,
      r#""client_secret_expires_at":false"#,
      r#""client_secret":null,"client_secret":null"#,
      r#""client_secret_expires_at":0,"client_secret_expires_at":0"#,
    ] {
      check_auth(&document(fields), Some(Secret));
    }
    for raw in [
      document(r#""token_endpoint_auth_method":"none","x":"#),
      document(
        r#""token_endpoint_auth_methods_supported":["none",]"#,
      ),
      document(r#""client_name":"Tools""#),
      document(r#""scope":null"#),
      format!("{base} true"),
    ] {
      assert!(matches!(
        decode_metadata(raw.as_bytes()),
        Err(Error::Client)
      ));
    }
  }

  #[test]
  fn only_public_destinations_and_exact_redirects() {
    for addr in [
      "127.0.0.1",
      "127.42.1.2",
      "0.0.0.1",
      "10.1.2.3",
      "172.16.1.1",
      "192.168.1.1",
      "169.254.169.254",
      "100.100.100.200",
      "198.19.1.1",
      "192.0.2.1",
      "224.0.0.1",
      "255.255.255.255",
      "168.63.129.16",
      "::",
      "::1",
      "fc00::1",
      "fe80::a",
      "ff02::1",
      "::ffff:127.0.0.1",
      "64:ff9b::a00:1",
      "2002::1",
      "2001:db8::1",
      "2001::1",
      "3fff::1",
    ] {
      assert!(!public(addr.parse().unwrap()));
    }
    for addr in ["1.1.1.1", "8.8.8.8", "2606:4700:4700::1111"] {
      assert!(public(addr.parse().unwrap()))
    }
    for id in [
      "http://example.org/client",
      "https://user@example.org/c",
      "https://@example.org/c",
      "https://example.org/",
      "https://example.org/a/%2e%2E/c",
      "https://127.1/client",
      "https://[::ffff:127.0.0.1]/client",
      "https://internal/client",
      "https://app.localhost/client",
      "https://example.org/c#fragment",
    ] {
      assert!(identifier(id).is_err())
    }
    let c: Client = serde_json::from_value(metadata()).unwrap();
    assert!(c.validate(ID).is_ok());
    assert!(!c.permits("http://127.0.0.1:1234/cb/"));
    assert!(!c.permits("http://localhost:1234/cb"));
    for url in [
      "https://good.example/cb",
      "http://[::1]:9999/cb",
      CALLBACK,
    ] {
      assert!(redirect_url(url).is_ok())
    }
    for url in [
      "http://good.example/cb",
      "https://good.example/cb#f",
      "https://good.example/cb?code=fixed",
      "https://wrong@good.example/cb",
    ] {
      assert!(redirect_url(url).is_err())
    }
  }

  #[test]
  fn only_numeric_http_loopback_registrations_allow_a_port_change()
   {
    for (registered, requested, expected) in [
      (
        "http://127.0.0.1/cb?x=1",
        "http://127.0.0.1:49321/cb?x=1",
        true,
      ),
      ("http://[::1]:80/cb", "http://[::1]:49321/cb", true),
      (
        "http://[::1]/cb",
        "http://[0:0:0:0:0:0:0:1]:49321/cb",
        false,
      ),
      (
        "http://127.0.0.1/cb",
        "http://127.0.0.2:49321/cb",
        false,
      ),
      (
        "http://127.0.0.1/cb",
        "http://127.0.0.1:49321/a/../cb",
        false,
      ),
      (
        "http://127.0.0.1/cb?x=%61",
        "http://127.0.0.1:49321/cb?x=a",
        false,
      ),
      (
        "http://127.0.0.1/cb",
        "HTTP://127.0.0.1:49321/cb",
        false,
      ),
      (
        "http://localhost/cb",
        "http://localhost:49321/cb",
        false,
      ),
      (
        "https://127.0.0.1/cb",
        "https://127.0.0.1:49321/cb",
        false,
      ),
      (
        "https://app.example/cb",
        "https://app.example:443/cb",
        false,
      ),
    ] {
      let mut m = metadata();
      m["redirect_uris"] = json!([registered]);
      let client: Client = serde_json::from_value(m).unwrap();
      client.validate(ID).unwrap();
      assert_eq!(client.permits(requested), expected);
    }
  }

  #[test]
  fn freshness_uses_http_precedence_and_the_greater_of_date_age_and_reported_age()
   {
    let received = httpdate::parse_http_date(
      "Sun, 06 Nov 1994 08:49:50 GMT",
    )
    .unwrap();
    let ttl = |h: &header::HeaderMap| {
      cache_age(h, received, Duration::from_secs(2))
    };
    let mut h = header::HeaderMap::new();
    h.insert(
      header::EXPIRES,
      "Sun, 06 Nov 1994 08:50:30 GMT".parse().unwrap(),
    );
    assert_eq!(ttl(&h), 38); // No Date: measure the lifetime from receipt.
    h.insert(
      header::DATE,
      "Sun, 06 Nov 1994 08:49:30 GMT".parse().unwrap(),
    );
    assert_eq!(ttl(&h), 40);
    h.insert(header::AGE, "30".parse().unwrap());
    assert_eq!(ttl(&h), 28); // Age includes 30 seconds upstream, plus two in transit.
    h.insert(
      header::CACHE_CONTROL,
      "max-age=120".parse().unwrap(),
    );
    assert_eq!(ttl(&h), 88);
    h.append(
      header::CACHE_CONTROL,
      "s-maxage=180".parse().unwrap(),
    );
    assert_eq!(ttl(&h), 148);
    h.remove(header::CACHE_CONTROL);
    h.insert(header::EXPIRES, "0".parse().unwrap());
    assert_eq!(ttl(&h), 0);
  }

  #[tokio::test]
  async fn pinned_dns_never_falls_back_to_a_second_lookup() {
    let addr: SocketAddr = "1.1.1.1:443".parse().unwrap();
    let resolver = Pinned(vec![addr]);
    for host in ["apps.example.org", "localhost"] {
      let name = host.parse().unwrap();
      assert!(
        resolver
          .resolve(name)
          .await
          .unwrap()
          .collect::<Vec<_>>()
          == [addr]
      );
    }
  }

  #[tokio::test]
  async fn metadata_identity_methods_freshness_and_body_limit()
  {
    let clients = Clients::default();
    for (k, v) in [
      ("client_id", json!("https://other.example.org/app")),
      ("grant_types", json!(["client_credentials"])),
      ("scope", Value::Null),
      ("scope", json!(["documents:read"])),
      ("scope", json!("documents:read\tdocuments:write")),
      ("response_types", json!(["token"])),
      ("redirect_uris", json!([])),
    ] {
      let mut m = metadata();
      m[k] = v;
      if let Ok(c) = serde_json::from_value(m) {
        assert!(clients.remember(ID, c, 180).is_err());
      }
      assert!(clients.cache.lock().unwrap().is_empty());
    }
    let mut h = header::HeaderMap::new();
    h.insert(
      header::CACHE_CONTROL,
      "max-age=5000".parse().unwrap(),
    );
    h.insert(header::AGE, "12".parse().unwrap());
    assert_eq!(
      cache_age(&h, SystemTime::now(), Duration::ZERO),
      MAX_AGE - 12
    );
    h.append(
      header::CACHE_CONTROL,
      "no-store".parse().unwrap(),
    );
    assert_eq!(
      cache_age(&h, SystemTime::now(), Duration::ZERO),
      0
    );
    let response =
      |status: u16, content: &str, body: Vec<u8>| {
        reqwest::Response::from(
          axum::http::Response::builder()
            .status(status)
            .header(header::CONTENT_TYPE, content)
            .body(reqwest::Body::from(body))
            .unwrap(),
        )
      };
    let json = metadata().to_string().into_bytes();
    let mut wrong_id = metadata();
    wrong_id["client_id"] =
      json!("https://other.example.org/app");
    let mut work =
      Work::start(Operation::ExternalDiscovery, Stage::Receive);
    for bad in [
      response(302, "application/json", json.clone()),
      response(200, "text/html", json.clone()),
      response(
        200,
        "application/json",
        wrong_id.to_string().into_bytes(),
      ),
      response(
        200,
        "application/json",
        vec![b' '; MAX_BYTES + 1],
      ),
    ] {
      assert!(matches!(
        decode_response(bad, ID, Instant::now(), &mut work)
          .await,
        Err(Error::Client)
      ));
    }
    let mut expired = response(
      200,
      "application/json; charset=utf-8",
      json.clone(),
    );
    expired.headers_mut().insert(
      header::EXPIRES,
      "Thu, 01 Jan 1970 00:00:00 GMT".parse().unwrap(),
    );
    let (c, ttl) =
      decode_response(expired, ID, Instant::now(), &mut work)
        .await
        .unwrap();
    assert_eq!(ttl, 0);
    clients.remember(ID, c, ttl).unwrap();
    assert!(clients.cache.lock().unwrap().is_empty());
    let (c, ttl) = decode_response(
      response(200, "application/json", json),
      ID,
      Instant::now(),
      &mut work,
    )
    .await
    .unwrap();
    assert!(ttl > 0);
    clients.remember(ID, c, ttl).unwrap();
    assert!(clients.get(ID).await.unwrap().permits(CALLBACK));
  }
}
