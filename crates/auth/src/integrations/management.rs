use super::{
  Kind, OwnerRecord, change_key, prefix, record_key,
};
use crate::{
  Auth,
  crypto::hash,
  delegations,
  external::{
    self, cookies, is_token_id, not_found, stale_cursor,
  },
  oauth,
  observation::{RequestAuth, route},
  records::{Account, CAS_RETRIES, load, now},
  router::{Error, Post, Result},
};
use axum::{
  Json, Router,
  extract::{Path, Query, rejection::QueryRejection},
  http::HeaderMap,
  response::{IntoResponse, Response},
  routing::{get, post},
};
use serde::Deserialize;
use serde_json::json;
use sousarc_logging::{Operation, Stage};
use sousarc_store::Batch;
use std::collections::HashSet;

const PAGE_SIZE: usize = 25;

pub(crate) fn router(auth: &Auth) -> Router<Auth> {
  Router::new()
    .route(
      "/integrations",
      route(auth, Operation::IntegrationList, get(list)),
    )
    .route(
      "/integrations/{kind}/{id}",
      route(auth, Operation::IntegrationDetail, get(detail)),
    )
    .route(
      "/integrations/revoke",
      route(auth, Operation::IntegrationRevoke, post(revoke)),
    )
}

async fn migrate(auth: &Auth, account: &Account) -> Result<()> {
  external::migrate_owner(auth, account).await?;
  oauth::management::ensure_owner_index(auth).await
}

struct Snapshot {
  rows: Vec<OwnerRecord>,
  revision: String,
}

// Guard the membership, metadata, session liveness and earliest expiry in
// the same batch that will return or revoke this snapshot.
async fn snapshot(
  auth: &Auth,
  account: &Account,
  batch: &mut Batch,
  deadline: &mut u64,
) -> Result<Snapshot> {
  let store = &auth.0.store;
  let owner = &account.user.key;
  let key = change_key(owner, account.generation);
  let version = store.get(&key).await?;
  batch.checks.push((key, version));
  let mut rows = Vec::new();
  let time = now();
  for (key, raw) in store
    .scan(&prefix(owner, account.generation))
    .await?
    .into_iter()
    .rev()
  {
    let row: OwnerRecord = serde_json::from_slice(&raw)?;
    let expires = row.live_until(auth, account, batch).await?;
    if expires > time {
      batch.checks.push((key, Some(raw)));
      *deadline = (*deadline).min(expires);
      rows.push(row);
    }
  }
  let items: Vec<_> =
    rows.iter().map(|row| &row.item).collect();
  let revision = hash(serde_json::to_vec(&(
    owner,
    account.generation,
    items,
  ))?);
  Ok(Snapshot { rows, revision })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
  cursor: Option<String>,
}

async fn list(
  RequestAuth(auth): RequestAuth,
  headers: HeaderMap,
  query: std::result::Result<Query<Page>, QueryRejection>,
) -> Result<Response> {
  let Query(query) =
    query.map_err(|_| Error::InvalidRequest)?;
  let cookies = cookies(&headers);
  for _ in 0..CAS_RETRIES {
    let (_, session, account) =
      auth.session_account(&cookies).await?;
    migrate(&auth, &account).await?;
    let mut deadline = session.expires();
    let mut batch = Batch::default();
    account.check(&mut batch);
    session.check(&mut batch);
    let Snapshot { rows, revision } =
      snapshot(&auth, &account, &mut batch, &mut deadline)
        .await?;
    if !auth.commit_before(batch, deadline).await? {
      auth.retry();
      continue;
    }
    let start = if let Some(cursor) = &query.cursor {
      let (expected, offset) =
        cursor.split_once('.').ok_or(Error::InvalidRequest)?;
      let offset: usize =
        offset.parse().map_err(|_| Error::InvalidRequest)?;
      if !crate::crypto::is_token::<32>(expected)
        || offset == 0
        || !offset.is_multiple_of(PAGE_SIZE)
      {
        return Err(Error::InvalidRequest);
      }
      if expected != revision {
        return Ok(stale_cursor());
      }
      if offset >= rows.len() {
        return Err(Error::InvalidRequest);
      }
      offset
    } else {
      0
    };
    let total = rows.len();
    let end = (start + PAGE_SIZE).min(total);
    let items: Vec<_> =
      rows[start..end].iter().map(|row| &row.item).collect();
    let next_cursor =
      (end < total).then(|| format!("{revision}.{end}"));
    return Ok(Json(json!({ "items": items, "next_cursor": next_cursor, "total": total, "revision": revision })).into_response());
  }
  Err(Error::Unavailable)
}

async fn detail(
  RequestAuth(auth): RequestAuth,
  Path((kind, id)): Path<(String, String)>,
  headers: HeaderMap,
) -> Result<Response> {
  let cookies = cookies(&headers);
  for _ in 0..CAS_RETRIES {
    let (_, session, account) =
      auth.session_account(&cookies).await?;
    let kind = match kind.as_str() {
      "pat" => Kind::Pat,
      "oauth" => Kind::Oauth,
      "mcp_delegation" => Kind::McpDelegation,
      _ => return Ok(not_found()),
    };
    if !is_token_id(&id) {
      return Ok(not_found());
    }
    migrate(&auth, &account).await?;
    let key = record_key(
      &account.user.key,
      account.generation,
      kind,
      &id,
    );
    let Some(row) =
      load::<OwnerRecord>(&auth.0.store, key).await?
    else {
      return Ok(not_found());
    };
    let mut batch = Batch::default();
    row.check(&mut batch);
    account.check(&mut batch);
    session.check(&mut batch);
    let mut deadline = session.expires();
    if kind != Kind::Pat {
      let expires =
        row.live_until(&auth, &account, &mut batch).await?;
      if expires <= now() {
        return Ok(not_found());
      }
      deadline = deadline.min(expires);
    }
    if auth.commit_before(batch, deadline).await? {
      return Ok(Json(row.value.item).into_response());
    }
    auth.retry();
  }
  Err(Error::Unavailable)
}

#[derive(Deserialize, Eq, PartialEq, Hash)]
#[serde(deny_unknown_fields)]
struct Reference {
  kind: Kind,
  id: String,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Selection {
  Selected { items: Vec<Reference> },
  All { all: bool, revision: String },
}

async fn stage_revoke(
  auth: &Auth,
  account: &Account,
  row: &OwnerRecord,
  batch: &mut Batch,
) -> Result<bool> {
  let id = &row.item.id;
  Ok(match row.item.kind {
    Kind::Pat => {
      external::stage_revoke(auth, account, id, batch).await?
    }
    Kind::Oauth => {
      oauth::management::stage_revoke(auth, account, id, batch)
        .await?
    }
    Kind::McpDelegation => {
      let binding =
        row.delegation.as_ref().ok_or(Error::Unavailable)?;
      delegations::remove(batch, binding, &row.item);
      super::remove_record(
        batch,
        &account.user.key,
        account.generation,
        Kind::McpDelegation,
        id,
      );
      true
    }
  })
}

async fn revoke(
  RequestAuth(auth): RequestAuth,
  Post(cookies, request): Post<Selection>,
) -> Result<Response> {
  match &request {
    Selection::Selected { items } => {
      let mut seen = HashSet::new();
      if items.is_empty()
        || items
          .iter()
          .any(|r| !is_token_id(&r.id) || !seen.insert(r))
      {
        return Err(Error::InvalidRequest);
      }
    }
    Selection::All { all, revision }
      if !all || revision.is_empty() =>
    {
      return Err(Error::InvalidRequest);
    }
    _ => {}
  }
  for _ in 0..CAS_RETRIES {
    let (_, session, account) =
      auth.session_account(&cookies).await?;
    migrate(&auth, &account).await?;
    let mut deadline = session.expires();
    let mut batch = Batch::default();
    account.check(&mut batch);
    session.check(&mut batch);
    let rows = match &request {
      Selection::All { revision, .. } => {
        let current =
          snapshot(&auth, &account, &mut batch, &mut deadline)
            .await?;
        if revision != &current.revision {
          return Ok(stale_cursor());
        }
        current.rows
      }
      Selection::Selected { items } => {
        let mut rows = Vec::with_capacity(items.len());
        for reference in items {
          let key = record_key(
            &account.user.key,
            account.generation,
            reference.kind,
            &reference.id,
          );
          let Some(row) =
            load::<OwnerRecord>(&auth.0.store, key).await?
          else {
            return Ok(not_found());
          };
          let expires =
            row.live_until(&auth, &account, &mut batch).await?;
          if expires <= now() {
            return Ok(not_found());
          }
          row.check(&mut batch);
          deadline = deadline.min(expires);
          rows.push(row.value);
        }
        rows
      }
    };
    let mut complete = true;
    for row in &rows {
      if !stage_revoke(&auth, &account, row, &mut batch).await?
      {
        complete = false;
        break;
      }
    }
    if !complete {
      auth.retry();
      continue;
    }
    let applied = if rows.is_empty() {
      auth.stage(Stage::Unchanged);
      auth.commit_before(batch, deadline).await?
    } else {
      let count = u32::try_from(rows.len())
        .map_err(|_| Error::Unavailable)?;
      auth
        .revoke(
          batch,
          Some(deadline),
          Operation::IntegrationRevoke,
          Some(&account.user),
          Some(count),
        )
        .await?
    };
    if applied {
      return Ok(
        Json(json!({ "revoked": rows.len() })).into_response(),
      );
    }
    auth.retry();
  }
  Err(Error::Unavailable)
}
