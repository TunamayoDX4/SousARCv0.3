use super::{
  Grant, Lookup, PREFIX, TTL, TokenInfo, cookies, grant_key,
  lookup_key, owner_prefix,
};
use crate::{
  Auth,
  crypto::{hash, token},
  observation::{RequestAuth, route},
  records::{CAS_RETRIES, insert, load, now},
  router::{Error, Post, Result},
};
use axum::{
  Json, Router,
  extract::{Path, Query, rejection::QueryRejection},
  http::{HeaderMap, HeaderValue, StatusCode, header},
  middleware::map_response,
  response::{IntoResponse, Response},
  routing::{delete, get, patch, post},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sousarc_logging::{Operation, Stage};
use sousarc_model::external::GrantTarget;
use sousarc_store::Batch;
use uuid::Uuid;

const PAGE_SIZE: usize = 25;
const SCAN_BUDGET: usize = 100;

pub(crate) fn router(auth: Auth) -> Router {
  Router::new()
    .merge(crate::integrations::router(&auth))
    .route(
      "/api-tokens",
      route(&auth, Operation::PatList, get(list)).merge(route(
        &auth,
        Operation::PatIssue,
        post(issue),
      )),
    )
    .route(
      "/api-tokens/{id}",
      route(&auth, Operation::PatRevoke, delete(revoke)).merge(
        route(
          &auth,
          Operation::PatUpdate,
          patch(update_batch_export),
        ),
      ),
    )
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
  batch_export: bool,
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
  parse_token_id(id).is_some()
}

fn parse_token_id(id: &str) -> Option<Uuid> {
  Uuid::parse_str(id).ok().filter(|parsed| {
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

fn valid_token_name(name: &str) -> bool {
  (1..=80).contains(&name.len())
    && name.bytes().all(|byte| {
      byte.is_ascii_alphanumeric()
        || matches!(byte, b'-' | b'.' | b'_' | b'~')
    })
}

async fn issue(
  RequestAuth(auth): RequestAuth,
  Post(cookies, input): Post<CreateToken>,
) -> Result<Response> {
  let operation = if input.replaces_id.is_some() {
    Operation::PatReissue
  } else {
    Operation::PatIssue
  };
  auth.classify(operation);
  let (_, session, account) =
    auth.session_account(&cookies).await?;
  if !valid_token_name(&input.name)
    || !(input.read || input.write)
    || ((input.sessions || input.images || input.batch_export)
      && !input.read)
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
    let Some(id) = parse_token_id(&id) else {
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
      batch_export: input.batch_export,
      sessions: input.sessions,
      replaces_id,
      created_at,
      expires_at,
    },
    user_key: account.user.key.clone(),
    generation: account.generation,
    batch_export_generation: 0,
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
  if !auth
    .grant(batch, session.expires(), operation, &account.user)
    .await?
  {
    // Distinguish an expired or revoked session from a conflicting update.
    auth.stage(Stage::Commit);
    auth.session_account(&cookies).await?;
    return Err(Error::InvalidFlow);
  }
  let receipt = json!({
    "id": id,
    "token": bearer,
    "expires_at": expires_at,
  });
  Ok((StatusCode::CREATED, Json(receipt)).into_response())
}

// Require a single named permission. A one-field struct would also
// deserialize a positional JSON array such as [true].
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum TokenPatch {
  BatchExport(bool),
}

async fn update_batch_export(
  RequestAuth(auth): RequestAuth,
  Path(id): Path<String>,
  Post(cookies, TokenPatch::BatchExport(enabled)): Post<
    TokenPatch,
  >,
) -> Result<Response> {
  for _ in 0..CAS_RETRIES {
    let (_, session, account) =
      auth.session_account(&cookies).await?;
    let Some(id) = parse_token_id(&id) else {
      return Ok(not_found());
    };
    let Some(mut grant) =
      super::owned_grant(&auth, &account, id).await?
    else {
      return Ok(not_found());
    };
    if grant.info.expires_at <= now() {
      auth.stage(Stage::Expired);
      return Ok(not_found());
    }
    if enabled && !grant.info.read {
      return Err(Error::InvalidRequest);
    }

    let mut batch = Batch::default();
    session.check(&mut batch);
    account.check(&mut batch);
    let changed = enabled != grant.info.batch_export;
    if changed {
      grant.value.info.batch_export = enabled;
      grant.value.batch_export_generation = grant
        .batch_export_generation
        .checked_add(1)
        .ok_or(Error::Unavailable)?;
      grant.replace(&mut batch, &grant.value)?;
      grant.index(&mut batch)?;
      batch.writes.push((
        list_revision_key(&account.user.key),
        Some(Uuid::now_v7().to_string().into_bytes()),
      ));
    } else {
      grant.check(&mut batch);
    }
    let deadline = session.expires().min(grant.info.expires_at);
    let applied = if !changed {
      auth.stage(Stage::Unchanged);
      auth.commit_before(batch, deadline).await?
    } else if enabled {
      auth
        .grant(
          batch,
          deadline,
          Operation::PatUpdate,
          &account.user,
        )
        .await?
    } else {
      auth
        .revoke(
          batch,
          Some(deadline),
          Operation::PatUpdate,
          Some(&account.user),
          None,
        )
        .await?
    };
    if applied {
      return Ok(StatusCode::NO_CONTENT.into_response());
    }
    auth.retry();
  }
  Err(Error::Unavailable)
}

async fn list(
  RequestAuth(auth): RequestAuth,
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
  // Issuing or editing a token can change an already visited page.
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
  RequestAuth(auth): RequestAuth,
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
    if auth
      .revoke(
        batch,
        Some(session.expires()),
        Operation::PatRevoke,
        Some(&account.user),
        None,
      )
      .await?
    {
      return Ok(StatusCode::NO_CONTENT.into_response());
    }
    auth.retry();
  }
  Err(Error::Unavailable)
}
