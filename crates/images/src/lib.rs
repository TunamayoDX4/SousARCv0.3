//! Private account images served by the authority.
#![forbid(unsafe_code)]

mod api;
mod catalog;
mod reading;
mod storage;
mod validate;
mod vision;

pub use reading::{ImageData, ImageReadError};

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

/// Backends prepared before opening the catalog database.
pub struct PreparedImages {
  config: ImageConfig,
  storage: BTreeMap<String, Storage>,
}

impl ImageConfig {
  /// The caller supplies the deployed image directory.
  pub fn prepare(
    mut self,
    images_root: &Path,
  ) -> Result<PreparedImages> {
    ensure!(
      self.max_upload_bytes > 0
        && self
          .max_upload_bytes
          .checked_add(api::OVERHEAD)
          .is_some(),
      "invalid images.max_upload_bytes"
    );
    let local = self
      .storages
      .entry("local".into())
      .or_insert(StorageConfig::Filesystem { root: None });
    ensure!(
      matches!(local, StorageConfig::Filesystem { root: None }),
      "local image storage requires kind = filesystem and no root"
    );
    ensure!(
      self.storages.contains_key(&self.active_storage),
      "unknown images.active_storage"
    );
    storage::ensure_directory(images_root)?;
    let mut storage = BTreeMap::new();
    for (name, settings) in &self.storages {
      ensure!(!name.is_empty(), "empty image storage name");
      let root = if name != "local"
        && matches!(settings, StorageConfig::Filesystem { .. })
      {
        // Keep each additional storage outside local's UUID directories.
        // Portable names also avoid collisions on case-insensitive filesystems.
        ensure!(
          name.bytes().all(|byte| byte.is_ascii_lowercase()
            || byte.is_ascii_digit()
            || matches!(byte, b'-' | b'_')),
          "invalid filesystem storage name"
        );
        let directory = images_root.join(".storages");
        storage::ensure_directory(&directory)?;
        directory.join(format!("storage-{name}"))
      } else {
        images_root.to_owned()
      };
      storage
        .insert(name.clone(), Storage::open(settings, &root)?);
    }
    Ok(PreparedImages {
      config: self,
      storage,
    })
  }
}

/// The authority's shared owner-scoped image catalog and storage service.
pub struct ImageService {
  db: SharedStore,
  config: ImageConfig,
  storage: BTreeMap<String, Storage>,
  // Bound the number of uploads, buffered reads and decoded frames at once.
  processing: Arc<Semaphore>,
}

impl PreparedImages {
  /// Attach the catalog database and start one recovery loop.
  pub fn start(self, db: SharedStore) -> Arc<ImageService> {
    let service = Arc::new(self.open(db));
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
    service
  }

  fn open(self, db: SharedStore) -> ImageService {
    ImageService {
      db,
      config: self.config,
      storage: self.storage,
      processing: Arc::new(Semaphore::new(2)),
    }
  }
}

impl ImageService {
  /// Initialize storage and start one recovery loop for this service.
  /// The authority should share the returned Arc with both routers.
  pub fn start(
    db: SharedStore,
    config: ImageConfig,
    images_root: &Path,
  ) -> Result<Arc<Self>> {
    Ok(config.prepare(images_root)?.start(db))
  }

  /// Construct the existing browser routes using the shared service.
  pub fn router(self: &Arc<Self>) -> axum::Router {
    api::routes(self.clone())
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
  images_root: &Path,
) -> Result<axum::Router> {
  Ok(ImageService::start(db, config, images_root)?.router())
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
