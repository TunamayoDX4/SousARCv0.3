use super::SMALL;
use super::authority::{Call, Failure, Result, decode};
use axum::http::Method;
use sousarc_model::external::{
  DocumentSnapshot, DocumentVersion,
};
use sousarc_ssdf::Document;
use std::{
  collections::VecDeque,
  sync::{Arc, Mutex},
};
use uuid::Uuid;

/// The authority sends the named SSDF as JSON, plus bounded metadata.
pub(super) fn transfer_limit(
  document_request_bytes: usize,
) -> usize {
  let body_limit = document_request_bytes.saturating_sub(
    sousarc_transport::document_request_limit(0),
  );
  body_limit
    .saturating_mul(6)
    .saturating_add(8 * 1024 * 1024 + 1024)
}

pub(super) type Snapshot = DocumentSnapshot<Document>;

#[derive(PartialEq)]
struct CacheKey {
  owner: Uuid,
  grant: String,
  write: bool,
  channel: &'static str,
  key: Uuid,
  version: String,
}

struct Entry {
  key: CacheKey,
  snapshot: Arc<Snapshot>,
  bytes: usize,
}

#[derive(Clone, Default)]
pub(super) struct SnapshotCache(Arc<Mutex<VecDeque<Entry>>>);

impl SnapshotCache {
  fn get(&self, key: &CacheKey) -> Option<Arc<Snapshot>> {
    self
      .0
      .lock()
      .unwrap()
      .iter()
      .find(|e| e.key == *key)
      .map(|e| e.snapshot.clone())
  }

  fn put(
    &self,
    key: CacheKey,
    snapshot: Arc<Snapshot>,
    bytes: usize,
  ) {
    const TOTAL: usize = 32 * 1024 * 1024;
    if bytes > TOTAL / 4 {
      return;
    }
    let mut entries = self.0.lock().unwrap();
    entries.retain(|e| e.key != key);
    let mut total =
      bytes + entries.iter().map(|e| e.bytes).sum::<usize>();
    while entries.len() >= 64 || total > TOTAL {
      total -= entries
        .pop_front()
        .expect("cache contains an older entry")
        .bytes;
    }
    entries.push_back(Entry {
      key,
      snapshot,
      bytes,
    });
  }
}

pub(super) fn document_key(raw: &str) -> Result<Uuid> {
  Uuid::parse_str(raw)
    .ok()
    .filter(|id| {
      id.get_version_num() == 7
        && id.get_variant() == uuid::Variant::RFC4122
        && id.to_string() == raw
    })
    .ok_or_else(Failure::upstream)
}

impl Call {
  pub(super) async fn version(
    &self,
    key: Uuid,
  ) -> Result<DocumentVersion> {
    self.require(self.principal.read)?;
    let base = format!("/documents/{key}");
    let (_, bytes) = self
      .request(
        Method::GET,
        &format!("{base}/version"),
        None,
        SMALL,
      )
      .await?;
    let version: DocumentVersion = decode(&bytes)?;
    if document_key(&version.key)? != key
      || version.version.is_empty()
    {
      return Err(Failure::upstream());
    }
    Ok(version)
  }

  pub(super) async fn snapshot(
    &self,
    key: Uuid,
  ) -> Result<Arc<Snapshot>> {
    let version = self.version(key).await?;
    let mut cache_key = CacheKey {
      owner: self.principal.user_key,
      grant: self.principal.grant_id.clone(),
      channel: self.channel,
      write: self.principal.write,
      key,
      version: version.version,
    };
    let cache = &self.up.handles.snapshots;
    if let Some(snapshot) = cache.get(&cache_key)
      && snapshot.version.revision == version.revision
    {
      return Ok(snapshot);
    }
    let (_, bytes) = self
      .request(
        Method::GET,
        &format!("/documents/{key}/snapshot"),
        None,
        transfer_limit(self.up.document_limit),
      )
      .await?;
    let wire_size = bytes.len();
    let snapshot: Arc<Snapshot> =
      tokio::task::spawn_blocking(move || {
        decode(&bytes).map(Arc::new)
      })
      .await
      .map_err(|_| Failure::upstream())??;
    if document_key(&snapshot.version.key)? != key
      || snapshot.metadata.entry.key != snapshot.version.key
      || snapshot.version.version.is_empty()
    {
      return Err(Failure::upstream());
    }
    // A concurrent edit may legitimately make the snapshot newer than the version probe.
    cache_key.version.clone_from(&snapshot.version.version);
    cache.put(cache_key, snapshot.clone(), wire_size);
    Ok(snapshot)
  }
}
