use crate::User;
use anyhow::Result;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sousarc_store::{Batch, SharedStore};
use std::{
  ops::Deref,
  time::{SystemTime, UNIX_EPOCH},
};
use webauthn_rs::prelude::{
  Passkey, PasskeyAuthentication, PasskeyRegistration,
};

pub(crate) const PRE_TTL: u64 = 15 * 60;
pub(crate) const SESSION_TTL: u64 = 12 * 60 * 60;
pub(crate) const CHALLENGE_TTL: u64 = 5 * 60;
pub(crate) const EMAIL_TTL: u64 = 10 * 60;
pub(crate) const RATE_WINDOW: u64 = 10 * 60;
pub(crate) const CAS_RETRIES: usize = 16;

pub(crate) fn now() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap_or_default()
    .as_secs()
}

pub(crate) fn account_key(id: &str) -> String {
  format!("auth/account/{id}")
}
pub(crate) fn pre_key(hash: &str) -> String {
  format!("auth/pre/{hash}")
}
pub(crate) fn session_key(hash: &str) -> String {
  format!("auth/session/{hash}")
}
pub(crate) fn flow_key(id: &str) -> String {
  format!("auth/flow/{id}")
}
pub(crate) fn challenge_key(id: &str) -> String {
  format!("auth/challenge/{id}")
}
pub(crate) fn credential_key(id: &str) -> String {
  format!("auth/credential/{id}")
}
pub(crate) fn public_key_index(hash: &str) -> String {
  format!("auth/public-key/{hash}")
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Account {
  pub user: User,
  // A missing field is invalid. An explicit null marks an account without email.
  #[serde(deserialize_with = "Deserialize::deserialize")]
  pub email: Option<String>,
  pub generation: u64,
  pub credentials: Vec<Credential>,
  pub recovery: Vec<Option<String>>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) enum Credential {
  Webauthn(Box<Passkey>),
  MlDsa {
    id: String,
    spki: String,
    pin_hash: String,
  },
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
pub(crate) enum Method {
  #[serde(rename = "webauthn")]
  Webauthn,
  #[serde(rename = "ml-dsa-87")]
  MlDsa,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Session {
  pub id: String,
  pub generation: u64,
  pub expires: u64,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Pre {
  pub expires: u64,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) enum Binding {
  Pre(String),
  Session(String),
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct EmailToken {
  pub hash: String,
  pub expires: u64,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Flow {
  pub binding: Binding,
  pub id: String,
  pub generation: Option<u64>,
  pub expires: u64,
  pub challenge: Option<String>,
  pub state: FlowState,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) enum FlowState {
  Register {
    user: User,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    email: Option<String>,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    token: Option<EmailToken>,
  },
  Add,
  // Existing Recovery records always require both proofs.
  #[serde(rename = "Recovery")]
  RecoveryEmail {
    token: Option<EmailToken>,
  },
  RecoveryCode,
  Replace,
}

#[derive(
  Clone, Copy, PartialEq, Eq, Serialize, Deserialize,
)]
pub(crate) enum Purpose {
  Register,
  Add,
  Replace,
  Login,
  Reauth,
}

impl Purpose {
  pub fn label(self) -> &'static str {
    match self {
      Self::Register => "register",
      Self::Add => "add",
      Self::Replace => "replace",
      Self::Login => "login",
      Self::Reauth => "reauth",
    }
  }

  pub fn creates_credential(self) -> bool {
    matches!(self, Self::Register | Self::Add | Self::Replace)
  }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Challenge {
  pub binding: Binding,
  pub id: String,
  pub generation: Option<u64>,
  pub expires: u64,
  pub purpose: Purpose,
  pub flow_id: Option<String>,
  pub state: ChallengeState,
}

#[derive(Serialize, Deserialize)]
pub(crate) enum ChallengeState {
  WebauthnCreate(PasskeyRegistration),
  WebauthnGet(PasskeyAuthentication),
  MlDsa { nonce: String, allowed: Vec<String> },
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Rate {
  pub expires: u64,
  pub count: u8,
}

pub(crate) struct Stored<T> {
  key: String,
  raw: Vec<u8>,
  pub value: T,
}

impl<T> Deref for Stored<T> {
  type Target = T;

  fn deref(&self) -> &T {
    &self.value
  }
}

impl<T: Serialize> Stored<T> {
  pub fn check(&self, batch: &mut Batch) {
    batch
      .checks
      .push((self.key.clone(), Some(self.raw.clone())));
  }

  pub fn replace(
    &self,
    batch: &mut Batch,
    value: &T,
  ) -> Result<()> {
    self.check(batch);
    batch.writes.push((
      self.key.clone(),
      Some(serde_json::to_vec(value)?),
    ));
    Ok(())
  }

  pub fn remove(&self, batch: &mut Batch) {
    self.check(batch);
    batch.writes.push((self.key.clone(), None));
  }
}

pub(crate) async fn load<T: DeserializeOwned>(
  store: &SharedStore,
  key: String,
) -> Result<Option<Stored<T>>> {
  store
    .get(&key)
    .await?
    .map(|raw| {
      let value = serde_json::from_slice(&raw)?;
      Ok(Stored { key, raw, value })
    })
    .transpose()
}

pub(crate) fn insert(
  batch: &mut Batch,
  key: String,
  value: &impl Serialize,
) -> Result<()> {
  batch.checks.push((key.clone(), None));
  batch
    .writes
    .push((key, Some(serde_json::to_vec(value)?)));
  Ok(())
}
