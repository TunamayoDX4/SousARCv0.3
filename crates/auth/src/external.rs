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
use sousarc_logging::{Operation, Stage};
use sousarc_model::external::{ExternalAccess, GrantTarget};
use sousarc_store::Batch;
use uuid::Uuid;

use crate::integrations::{
  Integration, Kind, OwnerRecord, remove_record,
};
use crate::records::Stored;
pub(super) use management::{
  is_token_id, not_found, router, stale_cursor,
};

const PREFIX: &str = "sarc_pat_";
const TTL: u64 = 30 * 24 * 60 * 60;

#[derive(Serialize, Deserialize)]
struct TokenInfo {
  id: Uuid,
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
  #[serde(skip_serializing_if = "Option::is_none")]
  replaces_id: Option<Uuid>,
  created_at: u64,
  expires_at: u64,
}

#[derive(Serialize, Deserialize)]
struct Grant {
  info: TokenInfo,
  user_key: String,
  generation: u64,
  // Grant bytes guard in-flight reads, including a disable/re-enable cycle.
  #[serde(default)]
  batch_export_generation: u64,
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

impl Grant {
  fn index(&self, batch: &mut Batch) -> anyhow::Result<()> {
    let info = &self.info;
    OwnerRecord {
      item: Integration {
        kind: Kind::Pat,
        id: info.id.to_string(),
        name: info.name.clone(),
        target: info.target.clone(),
        read: info.read,
        write: info.write,
        images: info.images,
        batch_export: info.batch_export,
        sessions: info.sessions,
        expires_at: info.expires_at,
        replaces_id: info.replaces_id,
        client_id: None,
        resource: None,
      },
      delegation: None,
    }
    .stage_index(batch, &self.user_key, self.generation)
  }
}

pub(super) async fn migrate_owner(
  auth: &Auth,
  account: &Account,
) -> anyhow::Result<()> {
  crate::observation::job(
    Operation::ExternalCleanup,
    migrate_owner_batch(auth, account),
  )
  .await
}

async fn migrate_owner_batch(
  auth: &Auth,
  account: &Account,
) -> anyhow::Result<Stage> {
  let store = &auth.0.store;
  let mut conflicted = false;
  let ready = format!(
    "auth/integrations/pat-migration/{}/{}",
    account.user.key, account.generation
  );
  if store.get(&ready).await?.is_some() {
    return Ok(Stage::Unchanged);
  }
  for (key, raw) in
    store.scan(&owner_prefix(&account.user.id)).await?
  {
    let grant: Grant = serde_json::from_slice(&raw)?;
    if grant.user_key == account.user.key
      && grant.generation == account.generation
    {
      let owner_key = crate::integrations::record_key(
        &grant.user_key,
        grant.generation,
        Kind::Pat,
        &grant.info.id.to_string(),
      );
      if store.get(&owner_key).await?.is_some() {
        continue;
      }
      let mut batch = Batch::default();
      batch.checks.push((owner_key, None));
      batch.checks.push((key, Some(raw)));
      grant.index(&mut batch)?;
      conflicted |= !store.commit(batch).await?;
    }
  }
  conflicted |= !store
    .commit(Batch {
      writes: vec![(ready, Some(vec![]))],
      ..Default::default()
    })
    .await?;
  Ok(if conflicted {
    Stage::Retry
  } else {
    Stage::Updated
  })
}

async fn owned_grant(
  auth: &Auth,
  account: &Account,
  id: Uuid,
) -> anyhow::Result<Option<Stored<Grant>>> {
  Ok(
    load::<Grant>(
      &auth.0.store,
      grant_key(&account.user.id, id),
    )
    .await?
    .filter(|g| {
      g.info.id == id
        && g.user_key == account.user.key
        && g.generation == account.generation
    }),
  )
}

fn remove_grant(batch: &mut Batch, grant: &Stored<Grant>) {
  grant.remove(batch);
  batch.writes.push((lookup_key(&grant.digest), None));
  remove_record(
    batch,
    &grant.user_key,
    grant.generation,
    Kind::Pat,
    &grant.info.id.to_string(),
  );
}

pub(super) async fn stage_revoke(
  auth: &Auth,
  account: &Account,
  id: &str,
  batch: &mut Batch,
) -> anyhow::Result<bool> {
  let Some(grant) =
    owned_grant(auth, account, Uuid::parse_str(id)?).await?
  else {
    return Ok(false);
  };
  remove_grant(batch, &grant);
  Ok(true)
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
    self
      .access(Operation::AccessCheck, async move |auth| {
        auth.check_personal_access(headers, resource_path).await
      })
      .await
  }

  async fn check_personal_access(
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
      .and_then(sousarc_model::external::bearer_token)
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
      batch_export: self.0.batch_export_enabled
        && info.read
        && info.batch_export,
      images: info.images && info.read,
      session_name: (info.sessions && info.read)
        .then_some(info.name),
      user: account.value.user,
      grant_id: info.id.to_string(),
      target: Some(info.target),
      read: info.read,
      write: info.write,
      expires_at: info.expires_at,
      public_origin: self.public_origin().into(),
      public_path: self.public_path().into(),
      checks: batch.checks,
    })
  }

  /// Authenticate same-origin browser queries, including document exports.
  pub async fn external_session(
    &self,
    headers: &HeaderMap,
  ) -> Result<ExternalAccess, StatusCode> {
    self
      .access(Operation::AccessCheck, async move |auth| {
        auth.check_external_session(headers).await
      })
      .await
  }

  async fn check_external_session(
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
      batch_export: self.0.batch_export_enabled,
      images: false,
      session_name: None,
      user: account.value.user,
      grant_id: hash(format!(
        "external-session/{session_hash}"
      )),
      target: None,
      read: true,
      write: false,
      expires_at: session.expires(),
      public_origin: self.public_origin().into(),
      public_path: self.public_path().into(),
      checks: batch.checks,
    })
  }
}
