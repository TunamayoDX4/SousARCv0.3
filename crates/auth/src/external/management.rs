use super::{
  Grant, Lookup, PREFIX, TTL, TokenInfo, cookies, grant_key,
  lookup_key, owner_prefix,
};
use crate::{
  Auth,
  crypto::{hash, token},
  records::{CAS_RETRIES, insert, load, now},
  router::{Error, Post, Result},
};
use axum::{
  Json, Router,
  extract::{Path, Query, State, rejection::QueryRejection},
  http::{HeaderMap, HeaderValue, StatusCode, header},
  middleware::map_response,
  response::{IntoResponse, Response},
  routing::{delete, get},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sousarc_model::external::GrantTarget;
use sousarc_store::Batch;
use uuid::Uuid;

const PAGE_SIZE: usize = 25;
const SCAN_BUDGET: usize = 100;

pub(crate) fn router(auth: Auth) -> Router {
  Router::new()
    .merge(crate::integrations::router())
    .route("/api-tokens", get(list).post(issue))
    .route("/api-tokens/{id}", delete(revoke))
    .method_not_allowed_fallback(|| async {
      (
        StatusCode::METHOD_NOT_ALLOWED,
        Json(json!({"error": "invalid_request"})),
      )
    })
    .layer(map_response(|mut response: Response| async move {
      response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
      );
      response
    }))
    .with_state(auth)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateToken {
  replaces_id: Option<String>,
  name: String,
  target: GrantTarget,
  read: bool,
  write: bool,
  #[serde(default)]
  images: bool,
  #[serde(default)]
  sessions: bool,
}

#[derive(Deserialize)]
struct ListTokens {
  cursor: Option<String>,
}

#[derive(Serialize)]
struct TokenPage {
  tokens: Vec<TokenInfo>,
  #[serde(skip_serializing_if = "Option::is_none")]
  next_cursor: Option<String>,
}

fn list_revision_key(user_key: &str) -> String {
  format!("auth/personal/list-revision/{user_key}")
}

pub(crate) fn is_token_id(id: &str) -> bool {
  Uuid::parse_str(id).is_ok_and(|parsed| {
    parsed.get_version_num() == 7 && parsed.to_string() == id
  })
}

pub(crate) fn stale_cursor() -> Response {
  (
    StatusCode::CONFLICT,
    Json(json!({"error":"stale_cursor"})),
  )
    .into_response()
}

pub(crate) fn not_found() -> Response {
  (
    StatusCode::NOT_FOUND,
    Json(json!({"error":"not_found"})),
  )
    .into_response()
}

fn audit(action: &str, grant: &Grant, status: StatusCode) {
  eprintln!(
    "{}",
    json!({"event":"personal_api_token","time":now(),"action":action,
      "user":grant.user_key,"grant_id":grant.info.id,"target":grant.info.target,
      "read":grant.info.read,"write":grant.info.write,"sessions":grant.info.sessions,
      "images":grant.info.images,
      "status":status.as_u16()})
  );
}

fn valid_token_name(name: &str) -> bool {
  (1..=80).contains(&name.len())
    && name.bytes().all(|byte| {
      byte.is_ascii_alphanumeric()
        || matches!(byte, b'-' | b'.' | b'_' | b'~')
    })
}

async fn issue(
  State(auth): State<Auth>,
  Post(cookies, input): Post<CreateToken>,
) -> Result<Response> {
  let (_, session, account) =
    auth.session_account(&cookies).await?;
  if !valid_token_name(&input.name)
    || !(input.read || input.write)
    || ((input.sessions || input.images) && !input.read)
  {
    return Err(Error::InvalidRequest);
  }
  if !sousarc_documents::grant_target_visible(
    &auth.0.store,
    &account.user,
    &input.target,
  )
  .await?
  {
    return Ok(not_found());
  }

  let mut batch = Batch::default();
  let replaces_id = if let Some(id) = input.replaces_id {
    let Some(id) = Uuid::parse_str(&id).ok().filter(|v| {
      v.to_string() == id && v.get_version_num() == 7
    }) else {
      return Err(Error::InvalidRequest);
    };
    let Some(old) =
      super::owned_grant(&auth, &account, id).await?
    else {
      return Ok(not_found());
    };
    old.check(&mut batch);
    Some(id)
  } else {
    None
  };
  let bearer = format!("{PREFIX}{}", token::<32>()?);
  let id = Uuid::now_v7();
  let created_at = now();
  let expires_at = created_at + TTL;
  let lookup = Lookup {
    user_id: account.user.id.clone(),
    id,
  };
  let grant = Grant {
    info: TokenInfo {
      id,
      name: input.name,
      target: input.target,
      read: input.read,
      write: input.write,
      images: input.images,
      sessions: input.sessions,
      replaces_id,
      created_at,
      expires_at,
    },
    user_key: account.user.key.clone(),
    generation: account.generation,
    digest: hash(&bearer),
  };
  grant.index(&mut batch)?;
  session.check(&mut batch);
  account.check(&mut batch);
  insert(&mut batch, grant_key(&lookup.user_id, id), &grant)?;
  insert(&mut batch, lookup_key(&grant.digest), &lookup)?;
  batch.writes.push((
    list_revision_key(&account.user.key),
    Some(id.to_string().into_bytes()),
  ));
  if !auth.commit_before(batch, session.expires()).await? {
    // Distinguish an expired or revoked session from a conflicting update.
    auth.session_account(&cookies).await?;
    return Err(Error::InvalidFlow);
  }
  audit("issue", &grant, StatusCode::CREATED);
  let receipt = json!({
    "id": id,
    "token": bearer,
    "expires_at": expires_at,
  });
  Ok((StatusCode::CREATED, Json(receipt)).into_response())
}

async fn list(
  State(auth): State<Auth>,
  headers: HeaderMap,
  query: std::result::Result<Query<ListTokens>, QueryRejection>,
) -> Result<Response> {
  let (_, session, account) =
    auth.session_account(&cookies(&headers)).await?;
  let Query(query) =
    query.map_err(|_| Error::InvalidRequest)?;
  let store = &auth.0.store;
  let revision_key = list_revision_key(&account.user.key);
  let revision = store.get(&revision_key).await?;
  let revision_id = std::str::from_utf8(
    revision.as_deref().unwrap_or_default(),
  )
  .map_err(|_| Error::Unavailable)?;
  let scope =
    format!("v1.{}.{}.", account.user.key, account.generation);
  let before = if let Some(cursor) = query.cursor.as_deref() {
    let (cursor_revision, id) = cursor
      .strip_prefix(&scope)
      .and_then(|rest| rest.split_once('.'))
      .filter(|(revision, id)| {
        (revision.is_empty() || is_token_id(revision))
          && is_token_id(id)
      })
      .ok_or(Error::InvalidRequest)?;
    if cursor_revision != revision_id {
      return Ok(stale_cursor());
    }
    Some(id)
  } else {
    None
  };

  let prefix = owner_prefix(&account.user.id);
  let mut rows = store
    .scan_before(&prefix, before, SCAN_BUDGET + 1)
    .await?
    .into_iter();
  let mut tokens = Vec::with_capacity(PAGE_SIZE);
  let mut last_key = None;
  for (key, raw) in rows.by_ref().take(SCAN_BUDGET) {
    let grant: Grant = serde_json::from_slice(&raw)?;
    last_key = Some(key);
    if grant.user_key == account.user.key
      && grant.generation == account.generation
    {
      tokens.push(grant.info);
      if tokens.len() == PAGE_SIZE {
        break;
      }
    }
  }
  // A new issuance can sort ahead of any cursor. Its owner-local revision
  // changes in the same batch so traversal can restart from the newest page.
  if revision != store.get(&revision_key).await? {
    return Ok(stale_cursor());
  }
  if session.expires() <= now() {
    return Err(Error::Unauthenticated);
  }
  let next_cursor = match last_key {
    Some(key) if rows.next().is_some() => {
      let id = key
        .strip_prefix(&prefix)
        .filter(|id| is_token_id(id))
        .ok_or(Error::Unavailable)?;
      Some(format!("{scope}{revision_id}.{id}"))
    }
    _ => None,
  };
  Ok(
    Json(TokenPage {
      tokens,
      next_cursor,
    })
    .into_response(),
  )
}

async fn revoke(
  State(auth): State<Auth>,
  Path(id): Path<String>,
  headers: HeaderMap,
) -> Result<Response> {
  if !auth.is_same_origin_write(&headers) {
    return Err(Error::Forbidden);
  }
  let cookies = cookies(&headers);
  for _ in 0..CAS_RETRIES {
    let (_, session, account) =
      auth.session_account(&cookies).await?;
    let Some(id) = Uuid::parse_str(&id)
      .ok()
      .filter(|parsed| parsed.to_string() == id)
    else {
      return Ok(not_found());
    };
    let Some(grant) = load::<Grant>(
      &auth.0.store,
      grant_key(&account.user.id, id),
    )
    .await?
    .filter(|grant| {
      grant.user_key == account.user.key && grant.info.id == id
    }) else {
      return Ok(not_found());
    };
    let mut batch = Batch::default();
    session.check(&mut batch);
    account.check(&mut batch);
    super::remove_grant(&mut batch, &grant);
    if auth.commit_before(batch, session.expires()).await? {
      audit("revoke", &grant, StatusCode::NO_CONTENT);
      return Ok(StatusCode::NO_CONTENT.into_response());
    }
  }
  Err(Error::Unavailable)
}
