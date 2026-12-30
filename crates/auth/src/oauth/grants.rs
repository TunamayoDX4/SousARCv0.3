use super::{Scopes, Stored};
use crate::integrations::{
  Integration, Kind, OwnerRecord, remove_record,
};
use serde::{Deserialize, Serialize};
use sousarc_model::external::GrantTarget;
use sousarc_store::Batch;

pub(super) const GRANT_PREFIX: &str = "auth/oauth/grant/";
pub(super) const OWNER_PREFIX: &str = "auth/oauth/owner/";
pub(super) const EXPIRY_INDEX: &str = "auth/oauth/expiry/";

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Grant {
  pub(super) account_id: String,
  pub(super) user_key: String,
  pub(super) generation: u64,
  pub(super) client_id: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub(super) client_name: Option<String>,
  pub(super) redirect: String,
  pub(super) resource: String,
  pub(super) target: GrantTarget,
  pub(super) scopes: Scopes,
  pub(super) expires: u64,
  pub(super) access_expires: u64,
  pub(super) access_hash: String,
  // A constant family proof authenticates a previously rotated token. A
  // separate random secret, changed on every exchange, is needed to spend it.
  pub(super) family_hash: Option<String>,
  pub(super) refresh_hash: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct GrantInfo {
  id: String,
  client_id: String,
  target: GrantTarget,
  resource: String,
  read: bool,
  write: bool,
  #[serde(default)]
  images: bool,
  #[serde(default)]
  batch_export: bool,
  pub(super) expires_at: u64,
}

pub(super) fn owner_prefix(
  user_key: &str,
  generation: u64,
) -> String {
  format!("{OWNER_PREFIX}{user_key}/{generation}/")
}

pub(super) fn grant_key(id: &str) -> String {
  format!("{GRANT_PREFIX}{id}")
}

pub(super) fn expiry_key(key: &str, expires: u64) -> String {
  format!("{EXPIRY_INDEX}{expires:020}/{key}")
}

impl Grant {
  fn owner_key(&self, id: &str) -> String {
    format!(
      "{}{id}",
      owner_prefix(&self.user_key, self.generation)
    )
  }

  pub(super) fn expires_at(&self) -> u64 {
    if self.refresh_hash.is_some() {
      self.expires
    } else {
      self.access_expires.min(self.expires)
    }
  }
}

// Every canonical grant write stages its owner view in the same CAS batch.
// The expiry marker carries the owner key so pruning removes both rows.
pub(super) fn index_grant(
  batch: &mut Batch,
  id: &str,
  grant: &Grant,
) -> anyhow::Result<()> {
  let owner = grant.owner_key(id);
  let key = grant_key(id);
  let expires_at = grant.expires_at();
  let info = GrantInfo {
    id: id.to_owned(),
    client_id: grant.client_id.clone(),
    target: grant.target.clone(),
    resource: grant.resource.clone(),
    read: grant.scopes.read,
    write: grant.scopes.write,
    images: grant.scopes.images,
    batch_export: grant.scopes.batch_export,
    expires_at,
  };
  OwnerRecord {
    item: Integration {
      kind: Kind::Oauth,
      id: id.into(),
      name: grant
        .client_name
        .as_ref()
        .unwrap_or(&grant.client_id)
        .clone(),
      target: grant.target.clone(),
      read: grant.scopes.read,
      write: grant.scopes.write,
      images: grant.scopes.images,
      batch_export: grant.scopes.batch_export,
      sessions: false,
      expires_at,
      client_id: Some(grant.client_id.clone()),
      resource: Some(grant.resource.clone()),
      replaces_id: None,
    },
    delegation: None,
  }
  .stage_index(batch, &grant.user_key, grant.generation)?;
  batch
    .writes
    .push((owner.clone(), Some(serde_json::to_vec(&info)?)));
  if expires_at != grant.expires {
    // Older code-only grants used the family's 30-day storage deadline.
    batch
      .writes
      .push((expiry_key(&key, grant.expires), None));
  }
  batch.writes.push((
    expiry_key(&key, expires_at),
    Some(owner.into_bytes()),
  ));
  Ok(())
}

pub(super) fn remove_grant(
  batch: &mut Batch,
  id: &str,
  grant: &Stored<Grant>,
) {
  let key = grant_key(id);
  grant.remove(batch);
  remove_record(
    batch,
    &grant.user_key,
    grant.generation,
    Kind::Oauth,
    id,
  );
  batch.writes.push((grant.owner_key(id), None));
  batch
    .writes
    .push((expiry_key(&key, grant.expires_at()), None));
  if grant.expires_at() != grant.expires {
    batch
      .writes
      .push((expiry_key(&key, grant.expires), None));
  }
}
