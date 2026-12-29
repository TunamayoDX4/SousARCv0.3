mod challenges;
mod config;
mod crypto;
mod delegations;
mod external;
mod flows;
mod integrations;
mod oauth;
mod records;
mod router;

pub use config::AuthConfig;
pub use delegations::{DelegationSession, IssuedDelegation};
pub use sousarc_model::User;

use anyhow::Result;
use axum::{
  Router,
  http::{HeaderMap, StatusCode},
};
use config::Mailer;
use records::{
  Account, Session, account_key, load, session_key,
};
use sousarc_store::SharedStore;
use std::sync::Arc;
use tokio::sync::Semaphore;
use webauthn_rs::Webauthn;

#[derive(Clone)]
pub struct Auth(Arc<Inner>);

/// Validated authentication settings, ready to attach to a store.
pub struct PreparedAuth {
  public_url: sousarc_config::PublicUrl,
  webauthn: Webauthn,
  mailer: Option<Mailer>,
  verifier_protocols: Vec<config::VerifierProtocol>,
  batch_export_enabled: bool,
}

impl PreparedAuth {
  /// Set only from the authority's server configuration.
  pub fn with_batch_export(mut self, enabled: bool) -> Self {
    self.batch_export_enabled = enabled;
    self
  }
}

impl AuthConfig {
  /// Validate WebAuthn and SMTP before initializing a database.
  pub fn prepare(
    self,
  ) -> Result<PreparedAuth, sousarc_startup::StartupError> {
    let verifier_protocols = self.verifier_protocols.clone();
    let (public_url, webauthn, mailer) = self.build()?;
    Ok(PreparedAuth {
      public_url,
      webauthn,
      mailer,
      verifier_protocols,
      batch_export_enabled: false,
    })
  }
}

struct Inner {
  store: SharedStore,
  public_url: sousarc_config::PublicUrl,
  webauthn: Webauthn,
  mailer: Option<Mailer>,
  verifier_protocols: Vec<config::VerifierProtocol>,
  batch_export_enabled: bool,
  secret_work: Arc<Semaphore>,
  delegation_issuer: delegations::Issuer,
  issue_delegation: tokio::sync::Mutex<()>,
}

impl Auth {
  pub fn new(
    store: SharedStore,
    config: AuthConfig,
  ) -> Result<Self> {
    Ok(Self::with_issuer(
      store,
      config.prepare()?,
      delegations::Issuer::new(None),
    ))
  }

  fn with_issuer(
    store: SharedStore,
    config: PreparedAuth,
    delegation_issuer: delegations::Issuer,
  ) -> Self {
    Self(Arc::new(Inner {
      store,
      public_url: config.public_url,
      webauthn: config.webauthn,
      mailer: config.mailer,
      verifier_protocols: config.verifier_protocols,
      batch_export_enabled: config.batch_export_enabled,
      secret_work: Arc::new(Semaphore::new(2)),
      delegation_issuer,
      issue_delegation: Default::default(),
    }))
  }

  pub fn router(&self) -> Router {
    router::build(self.clone())
      .merge(external::router(self.clone()))
  }

  pub fn public_origin(&self) -> &str {
    self.0.public_url.origin()
  }

  pub fn public_path(&self) -> &str {
    self.0.public_url.path()
  }

  pub fn public_base(&self) -> &str {
    self.0.public_url.base()
  }

  pub async fn current_user(
    &self,
    headers: &HeaderMap,
  ) -> Result<User, StatusCode> {
    let hash =
      router::cookie_hash(headers, router::SESSION_COOKIE)
        .ok_or(StatusCode::UNAUTHORIZED)?;
    self.live_session(&hash).await.map(|(user, _)| user)
  }

  async fn live_session(
    &self,
    hash: &str,
  ) -> Result<(User, u64), StatusCode> {
    let session =
      load::<Session>(&self.0.store, session_key(hash))
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
        .filter(|session| session.expires > records::now())
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let account =
      load::<Account>(&self.0.store, account_key(&session.id))
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
        .ok_or(StatusCode::UNAUTHORIZED)?;
    if session.expires <= records::now()
      || session.generation != account.generation
      || session.id != account.user.id
    {
      return Err(StatusCode::UNAUTHORIZED);
    }
    Ok((account.value.user, session.expires))
  }

  async fn secret_work<T: Send + 'static>(
    &self,
    work: impl FnOnce() -> Result<T> + Send + 'static,
  ) -> Result<T> {
    let permit =
      self.0.secret_work.clone().acquire_owned().await?;
    tokio::task::spawn_blocking(move || {
      let _permit = permit;
      work()
    })
    .await?
  }
}

pub async fn lookup_user(
  store: &SharedStore,
  id: &str,
) -> Result<Option<User>> {
  if !router::valid_id(id) {
    return Ok(None);
  }
  Ok(
    load::<Account>(store, account_key(id))
      .await?
      .map(|account| account.value.user),
  )
}

#[cfg(test)]
mod tests;
