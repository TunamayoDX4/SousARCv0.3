//! Private account images served by the authority.
#![forbid(unsafe_code)]

mod api;
mod catalog;
mod storage;
mod validate;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sousarc_store::{Batch, SharedStore};
use std::{
  collections::{BTreeMap, BTreeSet},
  path::Path,
  sync::Arc,
  time::{Duration, SystemTime, UNIX_EPOCH},
};
use storage::{Storage, StorageConfig};
use tokio::sync::Semaphore;
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ImageConfig {
  active_storage: String,
  storages: BTreeMap<String, StorageConfig>,
  default_user_quota_bytes: u64,
  max_upload_bytes: usize,
}

impl Default for ImageConfig {
  fn default() -> Self {
    Self {
      active_storage: "local".into(),
      storages: BTreeMap::new(),
      default_user_quota_bytes: 256 * 1024 * 1024,
      max_upload_bytes: 32 * 1024 * 1024,
    }
  }
}

struct Service {
  db: SharedStore,
  config: ImageConfig,
  storage: BTreeMap<String, Storage>,
  // Bound the number of originals and decoded frames in memory at once.
  uploads: Arc<Semaphore>,
}

impl Service {
  fn open(
    db: SharedStore,
    mut config: ImageConfig,
    file: &Path,
  ) -> Result<Self> {
    ensure!(
      config.max_upload_bytes > 0
        && config
          .max_upload_bytes
          .checked_add(api::OVERHEAD)
          .is_some(),
      "invalid images.max_upload_bytes"
    );
    if config.storages.is_empty() {
      config.storages.insert(
        "local".into(),
        StorageConfig::Filesystem {
          root: "resources/images".into(),
        },
      );
    }
    ensure!(
      config.storages.contains_key(&config.active_storage),
      "unknown images.active_storage"
    );
    let mut storage = BTreeMap::new();
    for (name, settings) in &config.storages {
      ensure!(!name.is_empty(), "empty image storage name");
      storage
        .insert(name.clone(), Storage::open(settings, file)?);
    }
    Ok(Self {
      db,
      config,
      storage,
      uploads: Arc::new(Semaphore::new(2)),
    })
  }

  fn backend(&self, id: &str) -> Result<&Storage> {
    self
      .storage
      .get(id)
      .context("image storage is unavailable")
  }

  fn quota(&self, _owner: Uuid) -> u64 {
    self.config.default_user_quota_bytes
  }
}

pub fn router(
  db: SharedStore,
  config: ImageConfig,
  file: &Path,
) -> Result<axum::Router> {
  let service = Arc::new(Service::open(db, config, file)?);
  let weak = Arc::downgrade(&service);
  tokio::spawn(async move {
    let mut tick =
      tokio::time::interval(Duration::from_secs(60));
    loop {
      tick.tick().await;
      let Some(s) = weak.upgrade() else { break };
      if let Err(error) = s.recover().await {
        eprintln!("画像の未完了処理を再試行します。{error}");
      }
    }
  });
  Ok(api::routes(service))
}

/// Pin newly introduced image references to the same commit as the body.
/// Unchanged references can survive deliberate deletion of their original.
pub async fn check_references(
  db: &SharedStore,
  owner: Uuid,
  keys: &BTreeSet<Uuid>,
  batch: &mut Batch,
) -> Result<bool> {
  for key in keys {
    let path = catalog::item(owner, *key);
    let Some(bytes) = db.get(&path).await? else {
      return Ok(false);
    };
    batch.checks.push((path, Some(bytes)));
  }
  Ok(true)
}

#[derive(Clone, Serialize, Deserialize, Debug)]
struct Metadata {
  key: Uuid,
  #[serde(flatten)]
  fields: Fields,
  media_type: String,
  size_bytes: u64,
  width: u32,
  height: u32,
  created_at: u64,
  revision: Uuid,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
struct Fields {
  id: String,
  display_name: String,
  description: String,
}

impl Fields {
  fn valid(&self) -> bool {
    let name = &self.display_name;
    (1..=32).contains(&self.id.len())
      && self.id.bytes().all(|c| {
        c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')
      })
      && !name.trim().is_empty()
      && !name.chars().any(|c| {
        c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
      })
      && sousarc_ssdf::summary_units(name) <= 60
      && !self.description.chars().any(|c| {
        c.is_control() && !matches!(c, '\n' | '\r' | '\t')
      })
      && sousarc_ssdf::summary_units(&self.description) <= 600
  }
}

fn now() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap_or_default()
    .as_secs()
}

#[derive(Debug, thiserror::Error)]
enum Error {
  #[error("invalid_request")]
  Invalid,
  #[error("invalid_image")]
  Image,
  #[error("too_large")]
  TooLarge,
  #[error("quota_exceeded")]
  Quota,
  #[error("duplicate_id")]
  Duplicate,
  #[error("conflict")]
  Conflict,
  #[error("not_found")]
  NotFound,
  #[error("unavailable")]
  Internal(#[from] anyhow::Error),
}

impl From<serde_json::Error> for Error {
  fn from(error: serde_json::Error) -> Self {
    Self::Internal(error.into())
  }
}

#[cfg(test)]
mod tests;
