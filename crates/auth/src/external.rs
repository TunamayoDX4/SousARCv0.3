//! Persistent personal grants and the cookie adapter for external search.
mod management;

use crate::{
  Auth,
  crypto::{hash, is_token},
  records::{Account, account_key, load, now},
  router::{
    Cookies, Error, SESSION_COOKIE, cookie_hash, only_header,
  },
};
use axum::http::{HeaderMap, StatusCode, header};
use serde::{Deserialize, Serialize};
use sousarc_model::external::{ExternalAccess, GrantTarget};
use sousarc_store::Batch;
use uuid::Uuid;

pub(super) use management::router;

const PREFIX: &str = "sarc_pat_";
const TTL: u64 = 30 * 24 * 60 * 60;

#[derive(Serialize, Deserialize)]
struct TokenInfo {
  id: Uuid,
  name: String,
  target: GrantTarget,
  read: bool,
  write: bool,
  created_at: u64,
  expires_at: u64,
}

#[derive(Serialize, Deserialize)]
struct Grant {
  info: TokenInfo,
  user_key: String,
  generation: u64,
  digest: String,
}

// The lookup and the owner-scoped grant are created and removed atomically.
#[derive(Serialize, Deserialize)]
struct Lookup {
  user_id: String,
  id: Uuid,
}

fn owner_prefix(user_id: &str) -> String {
  format!("auth/personal/grants/{user_id}/")
}

fn grant_key(user_id: &str, id: Uuid) -> String {
  format!("{}{id}", owner_prefix(user_id))
}

fn lookup_key(digest: &str) -> String {
  format!("auth/personal/bearer/{digest}")
}

pub(crate) fn cookies(headers: &HeaderMap) -> Cookies {
  Cookies {
    pre: None,
    session: cookie_hash(headers, SESSION_COOKIE),
  }
}

impl Auth {
  /// Authenticate a PAT for one of the two public bearer resources.
  pub async fn personal_access(
    &self,
    headers: &HeaderMap,
    resource_path: &str,
  ) -> Result<ExternalAccess, StatusCode> {
    if !matches!(
      resource_path,
      "/api/v1/external" | "/api/v1/mcp"
    ) {
      return Err(StatusCode::UNAUTHORIZED);
    }
    let bearer = only_header(headers, header::AUTHORIZATION)
      .and_then(|value| value.split_once(' '))
      .filter(|(scheme, _)| {
        scheme.eq_ignore_ascii_case("bearer")
      })
      .map(|(_, value)| value.trim_start_matches(' '))
      .filter(|value| {
        value.strip_prefix(PREFIX).is_some_and(|secret| {
          secret.len() == 43 && is_token::<32>(secret)
        })
      })
      .ok_or(StatusCode::UNAUTHORIZED)?;
    let digest = hash(bearer);
    let store = &self.0.store;
    let lookup = load::<Lookup>(store, lookup_key(&digest))
      .await
      .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
      .ok_or(StatusCode::UNAUTHORIZED)?;
    let grant = load::<Grant>(
      store,
      grant_key(&lookup.user_id, lookup.id),
    )
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
    .filter(|grant| {
      grant.info.id == lookup.id
        && grant.digest == digest
        && grant.info.expires_at > now()
    })
    .ok_or(StatusCode::UNAUTHORIZED)?;
    let account =
      load::<Account>(store, account_key(&lookup.user_id))
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
        .filter(|account| {
          account.user.id == lookup.user_id
            && account.user.key == grant.user_key
            && account.generation == grant.generation
        })
        .ok_or(StatusCode::UNAUTHORIZED)?;
    if grant.info.expires_at <= now() {
      return Err(StatusCode::UNAUTHORIZED);
    }
    let mut batch = Batch::default();
    grant.check(&mut batch);
    account.check(&mut batch);
    let info = grant.value.info;
    Ok(ExternalAccess {
      user: account.value.user,
      grant_id: info.id.to_string(),
      target: Some(info.target),
      read: info.read,
      write: info.write,
      expires_at: info.expires_at,
      public_origin: self.public_origin().into(),
      checks: batch.checks,
    })
  }

  /// An authenticated, same-origin browser may request search handles.
  pub async fn external_session(
    &self,
    headers: &HeaderMap,
  ) -> Result<ExternalAccess, StatusCode> {
    if !self.is_same_origin_write(headers) {
      return Err(StatusCode::FORBIDDEN);
    }
    let cookies = cookies(headers);
    let session_hash = cookies
      .session
      .as_ref()
      .ok_or(StatusCode::UNAUTHORIZED)?;
    let (_, session, account) = self
      .session_account(&cookies)
      .await
      .map_err(|error| match error {
        Error::Unauthenticated => StatusCode::UNAUTHORIZED,
        _ => StatusCode::SERVICE_UNAVAILABLE,
      })?;
    let mut batch = Batch::default();
    session.check(&mut batch);
    account.check(&mut batch);
    Ok(ExternalAccess {
      user: account.value.user,
      grant_id: hash(format!(
        "external-session/{session_hash}"
      )),
      target: None,
      read: true,
      write: false,
      expires_at: session.expires(),
      public_origin: self.public_origin().into(),
      checks: batch.checks,
    })
  }
}
