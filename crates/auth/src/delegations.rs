//! Short-lived search bearers are valid only at their issuing authority
//! instance and while their originating browser session remains live.
use crate::{
  Auth, User,
  crypto::{hash, is_token, token},
  flows::Active,
  integrations::{Integration, Kind, OwnerRecord, record_key},
  records::{Account, CAS_RETRIES, Stored, insert, load, now},
  router::{SESSION_COOKIE, cookie_hash, only_header},
};
use axum::http::{HeaderMap, StatusCode, header};
use serde::{Deserialize, Serialize};
use sousarc_logging::{Operation, Stage};
use sousarc_model::external::{
  ExternalAccess, GrantTarget, TargetKind,
};
use sousarc_startup::StartupError;
use sousarc_store::{Batch, SharedStore};
use uuid::Uuid;

const TTL: u64 = 15 * 60;
const MAX_GRANTS: usize = 4096;
const MAX_SESSION_GRANTS: usize = 32;
const PREFIX: &str = "sarc_mcp_";
const EXPIRY: &str = "auth/search-delegation/expiry/";

pub struct DelegationSession {
  session_hash: String,
  user: User,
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

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct Issuer {
  process: Uuid,
  slot: Option<String>,
}

impl Issuer {
  pub(crate) fn new(slot: Option<String>) -> Self {
    Self {
      process: Uuid::now_v7(),
      slot,
    }
  }

  fn slot_key(slot: &str) -> String {
    format!("auth/search-delegation/issuer/{slot}")
  }

  // A peer can manage this delegation while the issuing listener still
  // owns its boot generation. The bearer itself also requires a local match.
  pub(crate) async fn current(
    &self,
    auth: &Auth,
    batch: &mut Batch,
  ) -> anyhow::Result<bool> {
    let Some(slot) = &self.slot else {
      return Ok(
        self.process == auth.0.delegation_issuer.process,
      );
    };
    let key = Self::slot_key(slot);
    let expected = Some(self.process.as_bytes().to_vec());
    if auth.0.store.get(&key).await? != expected {
      return Ok(false);
    }
    batch.checks.push((key, expected));
    Ok(true)
  }
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Binding {
  pub issuer: Issuer,
  pub session_hash: String,
  digest: String,
}

// The lookup namespace includes a fresh server-instance identifier. A new
// instance sharing the database cannot authenticate an earlier instance's token.
fn lookup_prefix(process: Uuid) -> String {
  format!("auth/search-delegation/bearer/{process}/")
}

impl Binding {
  fn lookup_key(&self) -> String {
    format!(
      "{}{}",
      lookup_prefix(self.issuer.process),
      self.digest
    )
  }
}

#[derive(Deserialize, Serialize)]
struct Lookup {
  owner_key: String,
  session_hash: String,
  expires: u64,
}

fn expiry_key(expires: u64, id: &str) -> String {
  format!("{EXPIRY}{expires:020}/{id}")
}

#[derive(Deserialize, Serialize)]
struct ExpiredKeys {
  lookup: String,
  owner: String,
}

// Clean up even if the process that issued the delegation has stopped.
async fn prune(auth: &Auth) -> anyhow::Result<()> {
  crate::observation::job(
    Operation::ExternalCleanup,
    prune_batch(auth),
  )
  .await
}

async fn prune_batch(auth: &Auth) -> anyhow::Result<Stage> {
  let cutoff = format!("{EXPIRY}{:020}/", now() + 1);
  let rows = auth.0.store.scan_limited(EXPIRY, 32).await?;
  let mut batch = Batch::default();
  for (key, raw) in
    rows.into_iter().take_while(|(key, _)| key < &cutoff)
  {
    let keys: ExpiredKeys = serde_json::from_slice(&raw)?;
    batch.checks.push((key.clone(), Some(raw)));
    batch.writes.extend([
      (key, None),
      (keys.lookup, None),
      (keys.owner, None),
    ]);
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

pub(crate) fn remove(
  batch: &mut Batch,
  binding: &Binding,
  item: &Integration,
) {
  batch.writes.push((binding.lookup_key(), None));
  batch
    .writes
    .push((expiry_key(item.expires_at, &item.id), None));
}

impl Auth {
  /// Register a fresh boot after acquiring a stable authority listener.
  /// Starting a peer with another identity leaves this listener's grants live.
  pub async fn for_authority(
    store: SharedStore,
    config: crate::AuthConfig,
    listener_identity: &str,
  ) -> anyhow::Result<Self> {
    Self::from_prepared_authority(
      store,
      config.prepare()?,
      listener_identity,
    )
    .await
  }

  /// Register the issuer only after the settings and listener are ready.
  pub async fn from_prepared_authority(
    store: SharedStore,
    config: crate::PreparedAuth,
    listener_identity: &str,
  ) -> anyhow::Result<Self> {
    Self::register_issuer(
      store,
      config,
      listener_identity,
      crate::observation::Audit::Unavailable,
    )
    .await
  }

  /// Authority の実行入口。業務と監査は同じ Store と Logger を共有する。
  pub async fn from_prepared_authority_observed(
    store: SharedStore,
    config: crate::PreparedAuth,
    listener_identity: &str,
    logger: sousarc_logging::Logger,
    audit: sousarc_logging::audit::AuditHandle,
  ) -> anyhow::Result<Self> {
    let audit =
      crate::observation::Audit::new(&store, logger, audit)?;
    Self::register_issuer(
      store,
      config,
      listener_identity,
      audit,
    )
    .await
  }

  async fn register_issuer(
    store: SharedStore,
    config: crate::PreparedAuth,
    listener_identity: &str,
    audit: crate::observation::Audit,
  ) -> anyhow::Result<Self> {
    let slot = hash(listener_identity);
    let issuer = Issuer::new(Some(slot.clone()));
    let process = issuer.process;
    let auth = Self::attach(store, config, issuer, audit);
    let registration_failure = || {
      StartupError::new(
        "認証の発行元の登録",
        "起動した認証の発行元を保存先に登録できません。",
        "保存先の稼働状態と読み書き権限を確認してください。",
      )
    };
    anyhow::ensure!(
      auth
        .0
        .store
        .commit(Batch {
          writes: vec![(
            Issuer::slot_key(&slot),
            Some(process.as_bytes().to_vec())
          )],
          ..Default::default()
        })
        .await
        .map_err(|_| registration_failure())?,
      registration_failure()
    );
    Ok(auth)
  }

  pub fn accepts_mcp_origin(
    &self,
    headers: &HeaderMap,
  ) -> bool {
    !headers.contains_key(header::ORIGIN)
      || only_header(headers, header::ORIGIN)
        == Some(self.public_origin())
  }

  pub async fn delegation_session(
    &self,
    headers: &HeaderMap,
  ) -> Result<DelegationSession, StatusCode> {
    self
      .access(Operation::AccessCheck, async move |auth| {
        auth.check_delegation_session(headers).await
      })
      .await
  }

  async fn check_delegation_session(
    &self,
    headers: &HeaderMap,
  ) -> Result<DelegationSession, StatusCode> {
    if !self.is_same_origin_write(headers) {
      return Err(StatusCode::FORBIDDEN);
    }
    let session_hash = cookie_hash(headers, SESSION_COOKIE)
      .ok_or(StatusCode::UNAUTHORIZED)?;
    let (user, _) = self.live_session(&session_hash).await?;
    Ok(DelegationSession { session_hash, user })
  }

  async fn bound_session(
    &self,
    session_hash: &str,
  ) -> Result<(Active, Stored<Account>), StatusCode> {
    let cookies = crate::router::Cookies {
      session: Some(session_hash.to_owned()),
      pre: None,
    };
    self
      .session_account(&cookies)
      .await
      .map(|(_, session, account)| (session, account))
      .map_err(|e| match e {
        crate::router::Error::Unauthenticated => {
          StatusCode::UNAUTHORIZED
        }
        _ => StatusCode::SERVICE_UNAVAILABLE,
      })
  }

  async fn check_delegation_capacity(
    &self,
    session_hash: &str,
  ) -> Result<(), StatusCode> {
    let prefix =
      lookup_prefix(self.0.delegation_issuer.process);
    let time = now();
    let mut total = 0;
    let mut in_session = 0;
    for (_, bytes) in self
      .0
      .store
      .scan(&prefix)
      .await
      .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
    {
      let lookup: Lookup = serde_json::from_slice(&bytes)
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
      if lookup.expires > time {
        total += 1;
        if lookup.session_hash == session_hash {
          in_session += 1;
        }
      }
    }
    if total >= MAX_GRANTS || in_session >= MAX_SESSION_GRANTS {
      return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    Ok(())
  }

  pub async fn issue_search_delegation(
    &self,
    session: DelegationSession,
    book: Uuid,
  ) -> Result<IssuedDelegation, StatusCode> {
    self
      .access(Operation::DelegationIssue, async move |auth| {
        auth.check_issue_search_delegation(session, book).await
      })
      .await
  }

  async fn check_issue_search_delegation(
    &self,
    session: DelegationSession,
    book: Uuid,
  ) -> Result<IssuedDelegation, StatusCode> {
    let unavailable = |_| StatusCode::SERVICE_UNAVAILABLE;
    prune(self).await.map_err(unavailable)?;
    let token = format!(
      "{PREFIX}{}",
      token::<32>().map_err(unavailable)?
    );
    let id = Uuid::now_v7().to_string();
    // Only this boot can issue into this lookup namespace. Serialize the
    // capacity scan with the insert; peers can only free capacity.
    let _admission = self.0.issue_delegation.lock().await;
    self
      .check_delegation_capacity(&session.session_hash)
      .await?;
    for _ in 0..CAS_RETRIES {
      let (origin_session, account) =
        self.bound_session(&session.session_hash).await?;
      if account.user.key != session.user.key {
        return Err(StatusCode::UNAUTHORIZED);
      }
      let expires_at =
        origin_session.expires().min(now() + TTL);
      let owner = record_key(
        &account.user.key,
        account.generation,
        Kind::McpDelegation,
        &id,
      );
      let binding = Binding {
        issuer: self.0.delegation_issuer.clone(),
        session_hash: session.session_hash.clone(),
        digest: hash(&token),
      };
      let lookup = binding.lookup_key();
      let mut batch = Batch::default();
      if !binding
        .issuer
        .current(self, &mut batch)
        .await
        .map_err(unavailable)?
      {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
      }
      account.check(&mut batch);
      origin_session.check(&mut batch);
      insert(
        &mut batch,
        lookup.clone(),
        &Lookup {
          owner_key: owner.clone(),
          session_hash: session.session_hash.clone(),
          expires: expires_at,
        },
      )
      .map_err(unavailable)?;
      insert(
        &mut batch,
        expiry_key(expires_at, &id),
        &ExpiredKeys { lookup, owner },
      )
      .map_err(unavailable)?;
      OwnerRecord {
        item: Integration {
          kind: Kind::McpDelegation,
          id: id.clone(),
          name: "検索専用の短期MCP委任".into(),
          target: GrantTarget {
            kind: TargetKind::Book,
            key: book.to_string(),
          },
          read: true,
          write: false,
          images: false,
          batch_export: false,
          sessions: false,
          expires_at,
          client_id: None,
          resource: None,
          replaces_id: None,
        },
        delegation: Some(binding),
      }
      .stage_index(
        &mut batch,
        &account.user.key,
        account.generation,
      )
      .map_err(unavailable)?;
      if self
        .grant(
          batch,
          expires_at,
          Operation::DelegationIssue,
          &account.user,
        )
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
      {
        return Ok(IssuedDelegation { token, expires_at });
      }
      self.retry();
    }
    Err(StatusCode::SERVICE_UNAVAILABLE)
  }

  pub async fn delegated_search_user(
    &self,
    headers: &HeaderMap,
  ) -> Result<(ExternalAccess, Uuid), StatusCode> {
    self
      .access(Operation::AccessCheck, async move |auth| {
        auth.stage(Stage::Verify);
        auth.check_delegated_search_user(headers).await
      })
      .await
  }

  async fn check_delegated_search_user(
    &self,
    headers: &HeaderMap,
  ) -> Result<(ExternalAccess, Uuid), StatusCode> {
    let unauthorized = StatusCode::UNAUTHORIZED;
    let unavailable = |_| StatusCode::SERVICE_UNAVAILABLE;
    let token = only_header(headers, header::AUTHORIZATION)
      .and_then(sousarc_model::external::bearer_token)
      .filter(|value| {
        value.strip_prefix(PREFIX).is_some_and(|secret| {
          secret.len() == 43 && is_token::<32>(secret)
        })
      })
      .ok_or(unauthorized)?;
    let process = self.0.delegation_issuer.process;
    let digest = hash(token);
    let key = format!("{}{digest}", lookup_prefix(process));
    let lookup = load::<Lookup>(&self.0.store, key)
      .await
      .map_err(unavailable)?
      .filter(|l| l.expires > now())
      .ok_or(unauthorized)?;
    let owner = load::<OwnerRecord>(
      &self.0.store,
      lookup.owner_key.clone(),
    )
    .await
    .map_err(unavailable)?
    .ok_or(unauthorized)?;
    let binding =
      owner.delegation.as_ref().ok_or(unauthorized)?;
    if owner.item.kind != Kind::McpDelegation
      || owner.item.target.kind != TargetKind::Book
      || !owner.item.read
      || binding.digest != digest
      || binding.issuer.process != process
      || binding.session_hash != lookup.session_hash
    {
      return Err(unauthorized);
    }
    let (session, account) =
      self.bound_session(&binding.session_hash).await?;
    if lookup.owner_key
      != record_key(
        &account.user.key,
        account.generation,
        Kind::McpDelegation,
        &owner.item.id,
      )
    {
      return Err(unauthorized);
    }
    let mut batch = Batch::default();
    if !binding
      .issuer
      .current(self, &mut batch)
      .await
      .map_err(unavailable)?
    {
      return Err(unauthorized);
    }
    lookup.check(&mut batch);
    owner.check(&mut batch);
    session.check(&mut batch);
    account.check(&mut batch);
    let expires_at = owner
      .item
      .expires_at
      .min(lookup.expires)
      .min(session.expires());
    if !self
      .0
      .store
      .commit_before(batch.clone(), Some(expires_at))
      .await
      .map_err(unavailable)?
    {
      return Err(unauthorized);
    }
    let book = Uuid::parse_str(&owner.item.target.key)
      .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    // Keep the complete credential comparison for the search's final
    // generation check, including revocation and the issuing process.
    let access = ExternalAccess {
      user: account.value.user,
      grant_id: owner.value.item.id,
      session_name: None,
      target: Some(owner.value.item.target),
      read: true,
      write: false,
      batch_export: false,
      images: false,
      expires_at,
      public_origin: self.public_origin().into(),
      public_path: self.public_path().into(),
      checks: batch.checks,
    };
    Ok((access, book))
  }
}
