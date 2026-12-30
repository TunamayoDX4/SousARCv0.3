//! Browser-session management for individual OAuth families.
use super::grants::*;
use crate::{
  Auth,
  external::cookies,
  observation::{RequestAuth, route},
  records::{CAS_RETRIES, load, now},
  router::{Error, Result},
};
use axum::{
  Json, Router,
  extract::{Path, Query},
  http::{HeaderMap, StatusCode},
  response::{IntoResponse, Response},
  routing::{delete, get},
};
use serde_json::json;
use sousarc_logging::{Operation, Stage};
use sousarc_store::Batch;
use uuid::Uuid;

pub(crate) fn router(auth: &Auth) -> Router<Auth> {
  Router::new()
    .route(
      "/oauth-grants",
      route(auth, Operation::OauthList, get(list)),
    )
    .route(
      "/oauth-grants/{id}",
      route(auth, Operation::OauthRevoke, delete(revoke)),
    )
}

const INDEX_READY: &str =
  "auth/oauth/migrations/owner-index-v2";
const PAGE_SIZE: usize = 25;

#[derive(serde::Deserialize)]
struct GrantPage {
  cursor: Option<String>,
}

fn valid_id(id: &str) -> bool {
  Uuid::parse_str(id).is_ok_and(|v| {
    v.get_version_num() == 7 && v.to_string() == id
  })
}

pub(crate) async fn ensure_owner_index(
  auth: &Auth,
) -> Result<()> {
  crate::observation::job(
    Operation::ExternalCleanup,
    ensure_owner_index_batch(auth),
  )
  .await
}

async fn ensure_owner_index_batch(
  auth: &Auth,
) -> Result<Stage> {
  let store = &auth.0.store;
  let mut conflicted = false;
  if store.get(INDEX_READY).await?.is_some() {
    return Ok(Stage::Unchanged);
  }
  // Families issued before owner indexing have only a canonical record.
  // A concurrent rotation updates its own index; a deletion removes it.
  // Either wins over this snapshot without recreating a revoked family.
  let mut cursor = None;
  loop {
    let rows = store
      .scan_before(GRANT_PREFIX, cursor.as_deref(), 100)
      .await?;
    let full = rows.len() == 100;
    for (key, raw) in rows {
      let grant: Grant = serde_json::from_slice(&raw)?;
      let id = key
        .strip_prefix(GRANT_PREFIX)
        .ok_or(Error::Unavailable)?;
      cursor = Some(id.to_owned());
      let mut batch = Batch::default();
      index_grant(&mut batch, id, &grant)?;
      batch.checks.push((key, Some(raw)));
      conflicted |= !store.commit(batch).await?;
    }
    if !full {
      break;
    }
  }
  conflicted |= !store
    .commit(Batch {
      writes: vec![(INDEX_READY.into(), Some(Vec::new()))],
      ..Batch::default()
    })
    .await?;
  Ok(if conflicted {
    Stage::Retry
  } else {
    Stage::Updated
  })
}

async fn list(
  RequestAuth(auth): RequestAuth,
  headers: HeaderMap,
  Query(page): Query<GrantPage>,
) -> Result<Response> {
  let (_, session, account) =
    auth.session_account(&cookies(&headers)).await?;
  ensure_owner_index(&auth).await?;
  let prefix =
    owner_prefix(&account.user.key, account.generation);
  if page.cursor.as_deref().is_some_and(|id| !valid_id(id)) {
    return Err(Error::InvalidRequest);
  }
  let mut rows = auth
    .0
    .store
    .scan_before(&prefix, page.cursor.as_deref(), PAGE_SIZE + 1)
    .await?;
  let next_cursor = if rows.len() > PAGE_SIZE {
    rows.truncate(PAGE_SIZE);
    rows
      .last()
      .and_then(|(key, _)| key.strip_prefix(&prefix))
      .map(str::to_owned)
  } else {
    None
  };
  let mut grants = Vec::with_capacity(rows.len());
  for (_, raw) in rows {
    grants.push(serde_json::from_slice::<GrantInfo>(&raw)?);
  }
  let time = now();
  if session.expires() <= time {
    return Err(Error::Unauthenticated);
  }
  grants.retain(|grant| grant.expires_at > time);
  Ok(
    Json(
      json!({ "grants": grants, "next_cursor": next_cursor }),
    )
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
  let missing = || {
    (
      StatusCode::NOT_FOUND,
      Json(json!({"error": "not_found"})),
    )
      .into_response()
  };
  for _ in 0..CAS_RETRIES {
    let (_, session, account) =
      auth.session_account(&cookies).await?;
    if !valid_id(&id) {
      return Ok(missing());
    }
    let Some(grant) =
      load::<Grant>(&auth.0.store, grant_key(&id))
        .await?
        .filter(|g| {
          g.user_key == account.user.key
            && g.account_id == account.user.id
            && g.generation == account.generation
        })
    else {
      return Ok(missing());
    };
    let mut batch = Batch::default();
    session.check(&mut batch);
    account.check(&mut batch);
    remove_grant(&mut batch, &id, &grant);
    if auth
      .revoke(
        batch,
        Some(session.expires()),
        Operation::OauthRevoke,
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

pub(crate) async fn stage_revoke(
  auth: &Auth,
  account: &crate::records::Account,
  id: &str,
  batch: &mut Batch,
) -> anyhow::Result<bool> {
  let Some(grant) = load::<Grant>(&auth.0.store, grant_key(id))
    .await?
    .filter(|g| {
      g.account_id == account.user.id
        && g.user_key == account.user.key
        && g.generation == account.generation
    })
  else {
    return Ok(false);
  };
  remove_grant(batch, id, &grant);
  Ok(true)
}
