//! Fixed-size per-PAT slots keep lookup, listing and concurrent allocation bounded.
use super::{AuthorityAccess, ReadError};
use crate::catalog::{decode, encode};
use crate::observe;
use anyhow::Context;
use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sousarc_logging::{Code, Level, Operation, Outcome, Stage};
use sousarc_store::{Batch, SharedStore};
use std::time::Instant;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

pub(super) const SLOTS: u8 = 32;
const EXPIRY_PREFIX: &str = "browse/expiry/";
const CLEANUP_BATCH: usize = 64;
const HISTORY: usize = 64;

pub(super) fn now() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap_or_default()
    .as_secs()
}

pub(super) fn scope(
  access: &AuthorityAccess,
) -> Result<(&str, String), ReadError> {
  let name = access
    .grant
    .session_name
    .as_deref()
    .filter(|_| {
      access.grant.read && access.grant.target.is_some()
    })
    .ok_or(ReadError::FORBIDDEN)?;
  // Preserve existing PAT slots at the root. A mounted reader has
  // a separate history, including when only the public path changes.
  let mut hash = Sha256::new();
  hash.update(access.grant.grant_id.as_bytes());
  if !access.grant.public_path.is_empty() {
    hash.update([0]);
    hash.update(access.grant.public_base().as_bytes());
  }
  let grant = hash.finalize();
  Ok((name, format!("browse/pat/{}/{grant:x}/", access.owner)))
}

pub(super) fn slot_key(prefix: &str, slot: u8) -> String {
  format!("{prefix}{slot:02x}")
}

pub(super) fn record_key(
  access: &AuthorityAccess,
  code: &str,
) -> Result<String, ReadError> {
  let (name, prefix) = scope(access)?;
  let (label, encoded) =
    code.split_once(':').ok_or(ReadError::NOT_FOUND)?;
  if name != label || encoded.len() != 43 {
    return Err(ReadError::NOT_FOUND);
  }
  let bytes = URL_SAFE_NO_PAD
    .decode(encoded)
    .map_err(|_| ReadError::NOT_FOUND)?;
  if bytes.len() != 32 || bytes[0] >= SLOTS {
    return Err(ReadError::NOT_FOUND);
  }
  Ok(slot_key(&prefix, bytes[0]))
}

pub(super) fn random_token() -> [u8; 32] {
  // Two independent UUIDv4 draws supply 244 random bits. Byte zero is
  // reserved for the storage slot, leaving more than 128 random bits.
  let mut bytes = [0; 32];
  bytes[..16].copy_from_slice(Uuid::new_v4().as_bytes());
  bytes[16..].copy_from_slice(Uuid::new_v4().as_bytes());
  bytes
}

pub(super) fn session_code(
  name: &str,
  slot: u8,
  mut bytes: [u8; 32],
) -> String {
  bytes[0] = slot;
  format!("{name}:{}", URL_SAFE_NO_PAD.encode(bytes))
}

pub(super) fn expiry_key(
  expires: u64,
  primary: &str,
) -> String {
  format!("{EXPIRY_PREFIX}{expires:016x}/{primary}")
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Location {
  pub key: Uuid,
  pub heading_id: Option<Uuid>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Session {
  pub code: String,
  pub revision: u64,
  pub idle_seconds: u64,
  pub expires_at: u64,
  pub current: Option<Location>,
  pub back: Vec<Location>,
  pub forward: Vec<Location>,
}

impl Session {
  pub fn push(
    history: &mut Vec<Location>,
    old: Option<Location>,
  ) {
    if let Some(old) = old {
      if history.len() >= HISTORY {
        history.remove(0);
      }
      history.push(old);
    }
  }

  pub fn renew(
    &mut self,
    primary: &str,
    pat_expiry: u64,
    batch: &mut Batch,
  ) -> anyhow::Result<()> {
    let next_expiry = self
      .expires_at
      .max(now().saturating_add(self.idle_seconds))
      .min(pat_expiry);
    if next_expiry != self.expires_at {
      batch
        .writes
        .push((expiry_key(self.expires_at, primary), None));
      batch
        .writes
        .push((expiry_key(next_expiry, primary), Some(vec![])));
    }
    self.expires_at = next_expiry;
    batch
      .writes
      .push((primary.to_owned(), Some(encode(self)?)));
    Ok(())
  }
}

// Expiry and primary keys are changed together in every transaction. The
// checks here also make cleanup safe across processes, renewals and slot reuse.
pub(super) async fn cleanup(
  store: &SharedStore,
  cutoff: u64,
) -> anyhow::Result<usize> {
  let start = Instant::now();
  let mut removed = 0u32;
  let result = expire(store, cutoff, &mut removed).await;
  let (stage, level, outcome, code) = match &result {
    Err(_) => (
      Stage::Retry,
      Level::Warn,
      Outcome::Failure,
      Some(Code::JobFailed),
    ),
    Ok(n) if *n == CLEANUP_BATCH => {
      (Stage::Drain, Level::Debug, Outcome::Success, None)
    }
    Ok(_) if removed == 0 => {
      (Stage::Unchanged, Level::Debug, Outcome::Success, None)
    }
    Ok(_) => {
      (Stage::Expired, Level::Info, Outcome::Success, None)
    }
  };
  observe::job(
    Operation::Browse,
    stage,
    level,
    outcome,
    code,
    start,
    removed,
  );
  result
}

async fn expire(
  store: &SharedStore,
  cutoff: u64,
  removed: &mut u32,
) -> anyhow::Result<usize> {
  let rows =
    store.scan_limited(EXPIRY_PREFIX, CLEANUP_BATCH).await?;
  let mut processed = 0;
  for (index, value) in rows {
    let (stamp, primary) = index[EXPIRY_PREFIX.len()..]
      .split_once('/')
      .context("invalid browsing expiry key")?;
    let expires = u64::from_str_radix(stamp, 16)?;
    if expires > cutoff {
      break;
    }
    anyhow::ensure!(
      primary.starts_with("browse/pat/"),
      "invalid browsing primary key"
    );
    let primary = primary.to_owned();
    let bytes = store.get(&primary).await?;
    let session: Option<Session> =
      bytes.as_deref().map(decode).transpose()?;
    let mut batch = Batch {
      checks: vec![
        (primary.to_owned(), bytes),
        (index.clone(), Some(value)),
      ],
      writes: vec![(index, None)],
    };
    let expired = session
      .is_some_and(|session| session.expires_at == expires);
    if expired {
      batch.writes.push((primary, None));
    }
    if store.commit(batch).await? && expired {
      *removed = removed.saturating_add(1);
    }
    processed += 1;
  }
  Ok(processed)
}

pub async fn start_browse_session_cleanup(
  store: SharedStore,
) -> anyhow::Result<tokio::task::JoinHandle<()>> {
  let mut more = observe::independent(cleanup(&store, now()))
    .await?
    == CLEANUP_BATCH;
  Ok(tokio::spawn(async move {
    loop {
      if more {
        tokio::task::yield_now().await;
      } else {
        tokio::time::sleep(Duration::from_secs(60)).await;
      }
      more = observe::independent(cleanup(&store, now()))
        .await
        .is_ok_and(|n| n == CLEANUP_BATCH);
    }
  }))
}
