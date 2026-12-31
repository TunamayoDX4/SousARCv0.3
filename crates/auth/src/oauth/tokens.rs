use super::grants::{
  EXPIRY_INDEX, Grant, expiry_key, grant_key, index_grant,
  remove_grant,
};
use super::*;
use crate::{
  crypto::{hash, is_token, matches_hash, token},
  records::{Account, CAS_RETRIES, account_key, insert},
  router::only_header,
};
use axum::{Form, extract::rejection::FormRejection};
use sousarc_logging::{Operation, Stage};
use sousarc_model::external::{ExternalAccess, GrantTarget};
use uuid::Uuid;

const CODE_TTL: u64 = 300;
const ACCESS_TTL: u64 = 900;
pub(super) const RENEWAL_DAYS: u64 = 30;
const GRANT_TTL: u64 = RENEWAL_DAYS * 24 * 3600;
const ACCESS: &str = "sarc_oauth_";
const REFRESH: &str = "sarc_refresh_";

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Authorization {
  pub account_id: String,
  pub user_key: String,
  pub generation: u64,
  pub client_id: String,
  pub redirect: String,
  pub resource: String,
  pub scopes: Scopes,
  pub challenge: String,
  pub refresh: bool,
}
#[derive(Clone, Serialize, Deserialize)]
struct Code {
  grant_id: String,
  consumed: bool,
  auth: Authorization,
  target: GrantTarget,
  expires: u64,
}
fn code_key(code: &str) -> String {
  format!("auth/oauth/code/{}", hash(code))
}
// Both deadlines are absolute. Collect a bounded slice of expired records on
// new approvals, including abandoned codes and families that were never used.
pub(super) async fn prune(auth: &Auth) -> Result<()> {
  crate::observation::job(
    Operation::OauthPrune,
    prune_batch(auth),
  )
  .await
}

async fn prune_batch(auth: &Auth) -> Result<Stage> {
  let cutoff = format!("{EXPIRY_INDEX}{:020}/", now() + 1);
  let rows =
    auth.0.store.scan_limited(EXPIRY_INDEX, 16).await?;
  let mut batch = Batch::default();
  for (index, marker) in
    rows.into_iter().take_while(|(k, _)| k < &cutoff)
  {
    let (_, key) = index
      .strip_prefix(EXPIRY_INDEX)
      .and_then(|s| s.split_once('/'))
      .ok_or(Error::Service)?;
    if !key.starts_with("auth/oauth/code/")
      && !key.starts_with("auth/oauth/grant/")
    {
      return Err(Error::Service);
    }
    batch.checks.push((index.clone(), Some(marker.clone())));
    if let Some(id) = key.strip_prefix(grants::GRANT_PREFIX)
      && let Some(grant) =
        load::<Grant>(&auth.0.store, key.to_owned()).await?
    {
      if grant.expires_at() <= now() {
        remove_grant(&mut batch, id, &grant);
        // Removal includes both the effective deadline and legacy marker.
        if index == expiry_key(key, grant.expires_at())
          || index == expiry_key(key, grant.expires)
        {
          continue;
        }
      } else {
        grant.check(&mut batch);
      }
    } else {
      // An orphaned legacy marker may still carry its old owner index key.
      if !marker.is_empty() {
        let owner_key = std::str::from_utf8(&marker)
          .map_err(|_| Error::Service)?;
        if !owner_key.starts_with(grants::OWNER_PREFIX) {
          return Err(Error::Service);
        }
        batch.writes.push((owner_key.to_owned(), None));
      }
      batch.writes.push((key.to_owned(), None));
    }
    batch.writes.push((index, None));
  }
  if batch.writes.is_empty() {
    return Ok(Stage::Unchanged);
  }
  Ok(if auth.0.store.commit(batch).await? {
    Stage::Deleted
  } else {
    Stage::Retry
  })
}

pub(super) fn stage_code(
  batch: &mut Batch,
  auth: Authorization,
  target: GrantTarget,
  grant_id: String,
) -> Result<String> {
  let code = token::<32>()?;
  let expires = now() + CODE_TTL;
  let key = code_key(&code);
  batch
    .writes
    .push((expiry_key(&key, expires), Some(Vec::new())));
  insert(
    batch,
    key,
    &Code {
      auth,
      target,
      expires,
      grant_id,
      consumed: false,
    },
  )?;
  Ok(code)
}

#[derive(Deserialize)]
pub(super) struct TokenForm {
  grant_type: String,
  client_id: String,
  resource: String,
  redirect_uri: Option<String>,
  code: Option<String>,
  code_verifier: Option<String>,
  refresh_token: Option<String>,
  scope: Option<String>,
  #[serde(flatten)]
  extra: std::collections::BTreeMap<String, String>,
}
fn check_auth_params(
  extra: &std::collections::BTreeMap<String, String>,
) -> Result<()> {
  if [
    "client_secret",
    "client_assertion",
    "client_assertion_type",
    "token_endpoint_auth_method",
  ]
  .iter()
  .any(|k| extra.contains_key(*k))
  {
    Err(Error::Client)
  } else {
    Ok(())
  }
}

pub(super) async fn exchange(
  RequestOAuth(s): RequestOAuth,
  headers: HeaderMap,
  form: std::result::Result<Form<TokenForm>, FormRejection>,
) -> Result<Json<Value>> {
  public_client(&headers)?;
  let Form(q) = form.map_err(|_| Error::Request)?;
  if q.grant_type == "refresh_token" {
    s.auth.classify(Operation::OauthRefresh);
  }
  check_auth_params(&q.extra)?;
  resource_path(&s.auth, &q.resource)?;
  match q.grant_type.as_str() {
    "authorization_code" => exchange_code(&s, &q).await,
    "refresh_token" => rotate(&s, &q).await,
    _ => Err(Error::GrantType),
  }
}

fn valid_verifier(verifier: &str) -> bool {
  (43..=128).contains(&verifier.len())
    && verifier.bytes().all(|b| {
      b.is_ascii_alphanumeric()
        || matches!(b, b'-' | b'.' | b'_' | b'~')
    })
}

async fn current_account(
  auth: &Auth,
  id: &str,
  user_key: &str,
  generation: u64,
) -> Result<Stored<Account>> {
  let account: Stored<Account> =
    read(auth, account_key(id), Error::Grant).await?;
  if account.generation != generation
    || account.user.key != user_key
    || account.user.id != id
  {
    return Err(Error::Grant);
  }
  Ok(account)
}

async fn exchange_code(
  s: &OAuth,
  q: &TokenForm,
) -> Result<Json<Value>> {
  let raw = q
    .code
    .as_deref()
    .filter(|v| is_token::<32>(v))
    .ok_or(Error::Grant)?;
  let verifier = q
    .code_verifier
    .as_deref()
    .filter(|v| valid_verifier(v))
    .ok_or(Error::Grant)?;
  let code: Stored<Code> =
    read(&s.auth, code_key(raw), Error::Grant).await?;
  let auth = &code.auth;
  if code.expires <= now() {
    s.auth.stage(Stage::Expired);
    return Err(Error::Grant);
  }
  if q.client_id != auth.client_id
    || q.resource != auth.resource
    || q
      .redirect_uri
      .as_ref()
      .is_some_and(|uri| uri != &auth.redirect)
    || !matches_hash(&auth.challenge, verifier)
  {
    return Err(Error::Grant);
  }
  if q.refresh_token.is_some() || q.scope.is_some() {
    return Err(Error::Request);
  }
  if code.consumed {
    return reject_code_replay(&s.auth, &code).await;
  }
  let client = s.clients.get(&q.client_id).await?;
  if !client.permits(&auth.redirect) {
    return Err(Error::Client);
  }
  client.check_scope(auth.scopes)?;
  let account = current_account(
    &s.auth,
    &auth.account_id,
    &auth.user_key,
    auth.generation,
  )
  .await?;
  let id = &code.grant_id;
  let time = now();
  let family = (auth.refresh && client.refresh())
    .then(token::<32>)
    .transpose()?;
  let mut grant = Grant {
    account_id: auth.account_id.clone(),
    user_key: auth.user_key.clone(),
    generation: auth.generation,
    client_id: auth.client_id.clone(),
    client_name: Some(client.client_name.clone()),
    redirect: auth.redirect.clone(),
    resource: auth.resource.clone(),
    scopes: auth.scopes,
    target: code.target.clone(),
    expires: time
      + if family.is_some() {
        GRANT_TTL
      } else {
        ACCESS_TTL
      },
    access_expires: 0,
    access_hash: String::new(),
    refresh_hash: None,
    family_hash: family.as_ref().map(hash),
  };
  let response =
    issue_pair(&mut grant, id, family.as_deref(), time)?;
  let mut batch = Batch::default();
  account.check(&mut batch);
  let mut consumed = code.value.clone();
  consumed.consumed = true;
  code.replace(&mut batch, &consumed)?;
  let key = grant_key(id);
  index_grant(&mut batch, id, &grant)?;
  insert(&mut batch, key, &grant)?;
  if s
    .auth
    .token_change(batch, code.expires, Operation::OauthExchange)
    .await?
  {
    return Ok(response);
  }
  s.auth.retry();
  // Another redemption may have won after both requests verified the PKCE.
  let current: Stored<Code> =
    read(&s.auth, code_key(raw), Error::Grant).await?;
  if current.consumed && current.grant_id == code.grant_id {
    return reject_code_replay(&s.auth, &current).await;
  }
  Err(Error::Grant)
}

async fn reject_code_replay(
  auth: &Auth,
  code: &Stored<Code>,
) -> Result<Json<Value>> {
  auth.replay();
  for _ in 0..CAS_RETRIES {
    let Some(grant) =
      load::<Grant>(&auth.0.store, grant_key(&code.grant_id))
        .await?
    else {
      return Err(Error::Grant);
    };
    let mut batch = Batch::default();
    code.check(&mut batch);
    remove_grant(&mut batch, &code.grant_id, &grant);
    if code.expires <= now() {
      return Err(Error::Grant);
    }
    if auth
      .revoke(
        batch,
        Some(code.expires),
        Operation::OauthReuse,
        None,
        None,
      )
      .await?
    {
      return Err(Error::Grant);
    }
    auth.retry();
  }
  Err(Error::Service)
}

fn issue_pair(
  grant: &mut Grant,
  id: &str,
  family: Option<&str>,
  time: u64,
) -> Result<Json<Value>> {
  let access = format!("{ACCESS}{id}.{}", token::<32>()?);
  grant.access_hash = hash(&access);
  grant.access_expires = grant.expires.min(time + ACCESS_TTL);
  let mut response = json!({
    "access_token":access, "token_type":"Bearer",
    "expires_in":grant.access_expires.saturating_sub(time),
    "scope":grant.scopes.names().collect::<Vec<_>>().join(" "),
  });
  if let Some(family) = family {
    let refresh =
      format!("{REFRESH}{id}.{family}.{}", token::<32>()?);
    grant.refresh_hash = Some(hash(&refresh));
    response["refresh_token"] = refresh.into();
  }
  Ok(Json(response))
}

fn split_token<'a>(
  raw: &'a str,
  prefix: &str,
) -> Option<(&'a str, &'a str)> {
  let (id, secret) =
    raw.strip_prefix(prefix)?.split_once('.')?;
  let uuid = Uuid::parse_str(id).ok()?;
  (uuid.get_version_num() == 7 && uuid.to_string() == id)
    .then_some((id, secret))
}
fn access_id(raw: &str) -> Option<&str> {
  let (id, secret) = split_token(raw, ACCESS)?;
  is_token::<32>(secret).then_some(id)
}
fn refresh_parts(raw: &str) -> Option<(&str, &str)> {
  let (id, secrets) = split_token(raw, REFRESH)?;
  let (family, secret) = secrets.split_once('.')?;
  (is_token::<32>(family) && is_token::<32>(secret))
    .then_some((id, family))
}

async fn rotate(
  s: &OAuth,
  q: &TokenForm,
) -> Result<Json<Value>> {
  let raw = q.refresh_token.as_deref().ok_or(Error::Request)?;
  let (id, family) = refresh_parts(raw).ok_or(Error::Grant)?;
  if q.code.is_some()
    || q.redirect_uri.is_some()
    || q.code_verifier.is_some()
  {
    return Err(Error::Request);
  }
  for _ in 0..CAS_RETRIES {
    let old: Stored<Grant> =
      read(&s.auth, grant_key(id), Error::Grant).await?;
    if old.expires <= now() {
      s.auth.stage(Stage::Expired);
      return Err(Error::Grant);
    }
    if old.client_id != q.client_id
      || old.resource != q.resource
      || !old
        .family_hash
        .as_ref()
        .is_some_and(|h| matches_hash(h, family))
    {
      return Err(Error::Grant);
    }
    let mut batch = Batch::default();
    if !old
      .refresh_hash
      .as_ref()
      .is_some_and(|h| matches_hash(h, raw))
    {
      // A spent credential from this family has returned. Race the current
      // generation under CAS so a simultaneous rotation cannot escape revocation.
      remove_grant(&mut batch, id, &old);
      s.auth.replay();
      if s
        .auth
        .revoke(batch, None, Operation::OauthReuse, None, None)
        .await?
      {
        return Err(Error::Grant);
      }
      s.auth.retry();
      continue;
    }
    let client = s.clients.get(&q.client_id).await?;
    if !client.refresh() || !client.permits(&old.redirect) {
      return Err(Error::Client);
    }
    let account = current_account(
      &s.auth,
      &old.account_id,
      &old.user_key,
      old.generation,
    )
    .await?;
    let mut next = old.value.clone();
    if let Some(scope) = &q.scope {
      let requested = Scopes::parse(scope)?;
      if (requested.read && !next.scopes.read)
        || (requested.write && !next.scopes.write)
        || (requested.images && !next.scopes.images)
        || (requested.batch_export && !next.scopes.batch_export)
      {
        return Err(Error::Scope);
      }
      next.scopes = requested;
    }
    client.check_scope(next.scopes)?;
    let response =
      issue_pair(&mut next, id, Some(family), now())?;
    account.check(&mut batch);
    old.replace(&mut batch, &next)?;
    index_grant(&mut batch, id, &next)?;
    if s
      .auth
      .token_change(
        batch,
        next.expires,
        Operation::OauthRefresh,
      )
      .await?
    {
      return Ok(response);
    }
    s.auth.retry();
  }
  Err(Error::Service)
}

#[derive(Deserialize)]
pub(super) struct Revocation {
  token: String,
  client_id: String,
  #[serde(flatten)]
  extra: std::collections::BTreeMap<String, String>,
}
pub(super) async fn revoke(
  RequestOAuth(s): RequestOAuth,
  headers: HeaderMap,
  form: std::result::Result<Form<Revocation>, FormRejection>,
) -> Result<StatusCode> {
  public_client(&headers)?;
  let Form(q) = form.map_err(|_| Error::Request)?;
  check_auth_params(&q.extra)?;
  let refresh = refresh_parts(&q.token);
  let Some(id) =
    access_id(&q.token).or_else(|| refresh.map(|(id, _)| id))
  else {
    s.auth.stage(Stage::Unchanged);
    return Ok(StatusCode::OK);
  };
  for _ in 0..CAS_RETRIES {
    let Some(grant) =
      load::<Grant>(&s.auth.0.store, grant_key(id)).await?
    else {
      s.auth.stage(Stage::Unchanged);
      return Ok(StatusCode::OK);
    };
    if grant.client_id != q.client_id
      || !(matches_hash(&grant.access_hash, &q.token)
        || refresh.is_some_and(|(_, family)| {
          grant
            .family_hash
            .as_ref()
            .is_some_and(|h| matches_hash(h, family))
        }))
    {
      s.auth.stage(Stage::Unchanged);
      return Ok(StatusCode::OK);
    }
    let mut batch = Batch::default();
    remove_grant(&mut batch, id, &grant);
    if s
      .auth
      .revoke(batch, None, Operation::OauthRevoke, None, None)
      .await?
    {
      return Ok(StatusCode::OK);
    }
    s.auth.retry();
  }
  Err(Error::Service)
}

impl Auth {
  /// Resolve an opaque OAuth access token against the canonical resource and
  /// return both live store guards for a subsequent atomic document mutation.
  pub async fn oauth_access(
    &self,
    headers: &HeaderMap,
    path: &str,
  ) -> std::result::Result<ExternalAccess, StatusCode> {
    self
      .access(Operation::AccessCheck, async move |auth| {
        auth.check_oauth_access(headers, path).await
      })
      .await
  }

  async fn check_oauth_access(
    &self,
    headers: &HeaderMap,
    path: &str,
  ) -> std::result::Result<ExternalAccess, StatusCode> {
    let unauthorized = StatusCode::UNAUTHORIZED;
    if !matches!(path, REST | MCP) {
      return Err(unauthorized);
    }
    let raw = only_header(headers, header::AUTHORIZATION)
      .and_then(sousarc_model::external::bearer_token)
      .ok_or(unauthorized)?;
    let id = access_id(raw).ok_or(unauthorized)?;
    let grant = load::<Grant>(&self.0.store, grant_key(id))
      .await
      .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
      .ok_or(unauthorized)?;
    let expires = grant.access_expires.min(grant.expires);
    if expires <= now()
      || (path == MCP && grant.scopes.write)
      || resource_path(self, &grant.resource).ok() != Some(path)
      || !matches_hash(&grant.access_hash, raw)
    {
      return Err(unauthorized);
    }
    let account = current_account(
      self,
      &grant.account_id,
      &grant.user_key,
      grant.generation,
    )
    .await
    .map_err(|e| match e {
      Error::Service | Error::Unknown => e.status(),
      _ => unauthorized,
    })?;
    if expires <= now() {
      return Err(unauthorized);
    }
    let mut guards = Batch::default();
    account.check(&mut guards);
    grant.check(&mut guards);
    Ok(ExternalAccess {
      batch_export: self.0.batch_export_enabled
        && grant.scopes.read
        && grant.scopes.batch_export,
      images: grant.scopes.images && grant.scopes.read,
      session_name: None,
      user: account.value.user,
      grant_id: format!("oauth:{id}"),
      target: Some(grant.target.clone()),
      read: grant.scopes.read,
      write: grant.scopes.write,
      expires_at: expires,
      public_origin: self.public_origin().into(),
      public_path: self.public_path().into(),
      checks: guards.checks,
    })
  }
}
