//! Browser-owned views of bearer grants. The owner key and account generation
//! are part of the storage address and come from the authenticated session.
mod management;

pub(crate) use management::router;

use crate::{
  Auth,
  records::{Account, Session, load, now, session_key},
};
use serde::{Deserialize, Serialize};
use sousarc_model::external::GrantTarget;
use sousarc_store::Batch;
use uuid::Uuid;

#[derive(
  Clone,
  Copy,
  Debug,
  Deserialize,
  Serialize,
  PartialEq,
  Eq,
  Hash,
)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
  Pat,
  Oauth,
  McpDelegation,
}

impl Kind {
  fn label(self) -> &'static str {
    match self {
      Self::Pat => "pat",
      Self::Oauth => "oauth",
      Self::McpDelegation => "mcp_delegation",
    }
  }
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Integration {
  pub kind: Kind,
  pub id: String,
  pub name: String,
  pub target: GrantTarget,
  pub read: bool,
  pub write: bool,
  #[serde(default)]
  pub images: bool,
  #[serde(default)]
  pub batch_export: bool,
  #[serde(default)]
  pub sessions: bool,
  pub expires_at: u64,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub client_id: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub resource: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub replaces_id: Option<Uuid>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct OwnerRecord {
  pub item: Integration,
  pub delegation: Option<crate::delegations::Binding>,
}

fn prefix(owner: &str, generation: u64) -> String {
  format!("auth/integrations/owner/{owner}/{generation}/")
}

pub(crate) fn record_key(
  owner: &str,
  generation: u64,
  kind: Kind,
  id: &str,
) -> String {
  format!("{}{id}/{}", prefix(owner, generation), kind.label())
}

fn change_key(owner: &str, generation: u64) -> String {
  format!("auth/integrations/change/{owner}/{generation}")
}

impl OwnerRecord {
  pub(crate) fn stage_index(
    &self,
    batch: &mut Batch,
    owner: &str,
    generation: u64,
  ) -> anyhow::Result<()> {
    batch.writes.push((
      record_key(
        owner,
        generation,
        self.item.kind,
        &self.item.id,
      ),
      Some(serde_json::to_vec(self)?),
    ));
    // Guard against an insertion sorting anywhere within a scanned snapshot.
    // Removals are guarded by the individual rows and cannot add a member.
    batch.writes.push((
      change_key(owner, generation),
      Some(Uuid::now_v7().as_bytes().to_vec()),
    ));
    Ok(())
  }

  async fn live_until(
    &self,
    auth: &Auth,
    account: &Account,
    batch: &mut Batch,
  ) -> anyhow::Result<u64> {
    let expires = self.item.expires_at;
    if expires <= now() || self.item.kind != Kind::McpDelegation
    {
      return Ok(expires);
    }
    let binding =
      self.delegation.as_ref().ok_or_else(|| {
        anyhow::anyhow!("missing delegation binding")
      })?;
    if !binding.issuer.current(auth, batch).await? {
      return Ok(0);
    }
    let session = load::<Session>(
      &auth.0.store,
      session_key(&binding.session_hash),
    )
    .await?;
    let Some(session) = session.filter(|s| {
      s.id == account.user.id
        && s.generation == account.generation
    }) else {
      return Ok(0);
    };
    session.check(batch);
    Ok(expires.min(session.expires))
  }
}

pub(crate) fn remove_record(
  batch: &mut Batch,
  owner: &str,
  generation: u64,
  kind: Kind,
  id: &str,
) {
  batch
    .writes
    .push((record_key(owner, generation, kind, id), None));
}
