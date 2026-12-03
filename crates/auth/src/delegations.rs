use crate::{
  Auth, User,
  crypto::{hash, is_token, token},
  records::now,
  router::{SESSION_COOKIE, cookie_hash, only_header},
};
use axum::http::{HeaderMap, StatusCode, header};
use serde::Serialize;
use std::{collections::HashMap, sync::Mutex};
use uuid::Uuid;

const TTL: u64 = 15 * 60;
const MAX_GRANTS: usize = 4096;
const MAX_SESSION_GRANTS: usize = 32;
const PREFIX: &str = "sarc_mcp_";

pub struct DelegationSession {
  session_hash: String,
  user: User,
  expires_at: u64,
}

impl DelegationSession {
  pub fn user(&self) -> &User {
    &self.user
  }
}

#[derive(Serialize)]
pub struct IssuedDelegation {
  pub token: String,
  pub expires_at: u64,
}

#[derive(Clone)]
struct Grant {
  session_hash: String,
  book: Uuid,
  expires_at: u64,
}

#[derive(Default)]
pub(crate) struct Grants(Mutex<HashMap<String, Grant>>);

impl Auth {
  pub fn accepts_mcp_origin(
    &self,
    headers: &HeaderMap,
  ) -> bool {
    !headers.contains_key(header::ORIGIN)
      || only_header(headers, header::ORIGIN)
        == Some(self.0.origin.as_str())
  }

  /// Authenticate the browser and bind issuance to this specific session.
  pub async fn delegation_session(
    &self,
    headers: &HeaderMap,
  ) -> Result<DelegationSession, StatusCode> {
    if !self.is_same_origin_write(headers) {
      return Err(StatusCode::FORBIDDEN);
    }
    let session_hash = cookie_hash(headers, SESSION_COOKIE)
      .ok_or(StatusCode::UNAUTHORIZED)?;
    let (user, expires_at) =
      self.live_session(&session_hash).await?;
    Ok(DelegationSession {
      session_hash,
      user,
      expires_at,
    })
  }

  /// Issue a grant after the caller has checked the Book for this user.
  pub fn issue_search_delegation(
    &self,
    session: DelegationSession,
    book: Uuid,
  ) -> Result<IssuedDelegation, StatusCode> {
    let mut grants = self
      .0
      .delegations
      .0
      .lock()
      .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let time = now();
    let expires_at = session.expires_at.min(time + TTL);
    if expires_at <= time {
      return Err(StatusCode::UNAUTHORIZED);
    }
    grants.retain(|_, grant| grant.expires_at > time);
    if grants.len() >= MAX_GRANTS
      || grants
        .values()
        .filter(|grant| {
          grant.session_hash == session.session_hash
        })
        .take(MAX_SESSION_GRANTS)
        .count()
        >= MAX_SESSION_GRANTS
    {
      return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    let secret = token::<32>()
      .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let token = format!("{PREFIX}{secret}");
    let key = hash(&token);
    let std::collections::hash_map::Entry::Vacant(entry) =
      grants.entry(key)
    else {
      return Err(StatusCode::SERVICE_UNAVAILABLE);
    };
    entry.insert(Grant {
      session_hash: session.session_hash,
      book,
      expires_at,
    });
    Ok(IssuedDelegation { token, expires_at })
  }

  /// Accept only delegation credentials and resolve the live browser session.
  pub async fn delegated_search_user(
    &self,
    headers: &HeaderMap,
  ) -> Result<(User, Uuid), StatusCode> {
    let token = only_header(headers, header::AUTHORIZATION)
      .and_then(|header| header.split_once(' '))
      .filter(|(scheme, _)| {
        scheme.eq_ignore_ascii_case("Bearer")
      })
      .map(|(_, value)| value.trim_start_matches(' '))
      .filter(|value| {
        value.strip_prefix(PREFIX).is_some_and(|secret| {
          secret.len() == 43 && is_token::<32>(secret)
        })
      })
      .ok_or(StatusCode::UNAUTHORIZED)?;
    let grant = self
      .0
      .delegations
      .0
      .lock()
      .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
      .get(&hash(token))
      .filter(|grant| grant.expires_at > now())
      .cloned()
      .ok_or(StatusCode::UNAUTHORIZED)?;
    let (user, _) =
      self.live_session(&grant.session_hash).await?;
    if grant.expires_at <= now() {
      return Err(StatusCode::UNAUTHORIZED);
    }
    Ok((user, grant.book))
  }
}
