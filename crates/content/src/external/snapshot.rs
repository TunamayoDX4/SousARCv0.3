use super::SMALL;
use super::authority::{Call, Failure, Result, decode};
use axum::http::Method;
use sousarc_logging::{Operation, Stage};
use sousarc_model::external::{
  DocumentSnapshot, DocumentVersion,
};
use sousarc_ssdf::{Document, resolution::Source};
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
enum Representation {
  Snapshot,
  Dependency,
}

#[derive(PartialEq)]
struct CacheKey {
  representation: Representation,
  owner: Uuid,
  grant: String,
  write: bool,
  channel: &'static str,
  key: Uuid,
  version: String,
}

// Share the eviction budget, but never serve a compact dependency as a
// snapshot or copy a snapshot whose dependency cost is unknown.
#[derive(Clone)]
enum Cached {
  Snapshot(Arc<Snapshot>),
  Dependency { source: Source, revision: String },
}

struct Entry {
  key: CacheKey,
  value: Cached,
  bytes: usize,
}

#[derive(Clone, Default)]
pub(super) struct SnapshotCache(Arc<Mutex<VecDeque<Entry>>>);

impl SnapshotCache {
  fn get(&self, key: &CacheKey) -> Option<(Cached, usize)> {
    self
      .0
      .lock()
      .unwrap()
      .iter()
      .find(|e| e.key == *key)
      .map(|e| (e.value.clone(), e.bytes))
  }

  fn put(&self, key: CacheKey, value: Cached, bytes: usize) {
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
    entries.push_back(Entry { key, value, bytes });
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

  fn cache_key(
    &self,
    key: Uuid,
    version: String,
    representation: Representation,
  ) -> CacheKey {
    CacheKey {
      representation,
      owner: self.principal.user_key,
      grant: self.principal.grant_id.clone(),
      channel: self.channel,
      write: self.principal.write,
      key,
      version,
    }
  }

  // None means this authorized document exceeds the remaining budget.
  pub(super) async fn dependency(
    &self,
    key: Uuid,
    remaining: usize,
  ) -> Result<(DocumentVersion, Option<Source>)> {
    let version = self.version(key).await?;
    let cache_key = self.cache_key(
      key,
      version.version.clone(),
      Representation::Dependency,
    );
    let cache = &self.up.handles.snapshots;
    if let Some((Cached::Dependency { source, revision }, cost)) =
      cache.get(&cache_key)
      && revision == version.revision
    {
      crate::operations::cache(
        Operation::SearchSnapshot,
        Stage::Reused,
      );
      return Ok((
        version,
        (cost <= remaining).then_some(source),
      ));
    }
    let path = super::query_path(
      format!("/documents/{key}/dependency"),
      &[
        ("bytes", &remaining.to_string()),
        ("version", &version.version),
      ],
    );
    // [title,body] has three framing bytes plus null for an unsaved body.
    let bytes = match self
      .request(Method::GET, &path, None, remaining + 7)
      .await
    {
      Ok((_, bytes)) => bytes,
      Err(e) if e.dependency_too_large() => {
        return Ok((version, None));
      }
      Err(e) => return Err(e),
    };
    let wire_size = bytes.len();
    let source = super::resolution::blocking(move || {
      let (title, body): (String, Option<Document>) =
        decode(&bytes)?;
      Ok(Source {
        title,
        body: body.map(Arc::new),
      })
    })
    .await?;
    let cost =
      wire_size - if source.body.is_some() { 3 } else { 7 };
    if cost > remaining {
      return Ok((version, None));
    }
    cache.put(
      cache_key,
      Cached::Dependency {
        source: source.clone(),
        revision: version.revision.clone(),
      },
      cost,
    );
    Ok((version, Some(source)))
  }

  pub(super) async fn snapshot(
    &self,
    key: Uuid,
  ) -> Result<Arc<Snapshot>> {
    let version = self.version(key).await?;
    let mut cache_key = self.cache_key(
      key,
      version.version,
      Representation::Snapshot,
    );
    let cache = &self.up.handles.snapshots;
    if let Some((Cached::Snapshot(snapshot), _)) =
      cache.get(&cache_key)
      && snapshot.version.revision == version.revision
    {
      crate::operations::cache(
        Operation::SearchSnapshot,
        Stage::Reused,
      );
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
    let ctx = sousarc_logging::LogContext::current()
      .and_then(|ctx| ctx.child().ok());
    let snapshot: Arc<Snapshot> =
      tokio::task::spawn_blocking(move || {
        let parse = || decode(&bytes).map(Arc::new);
        match ctx {
          Some(ctx) => ctx.sync_scope(parse),
          None => parse(),
        }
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
    cache.put(
      cache_key,
      Cached::Snapshot(snapshot.clone()),
      wire_size,
    );
    Ok(snapshot)
  }
}
