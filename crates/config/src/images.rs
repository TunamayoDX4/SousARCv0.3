use serde::Deserialize;
use std::{collections::BTreeMap, path::PathBuf};

pub const IMAGE_REQUEST_OVERHEAD: usize = 128 * 1024;

pub fn default_max_upload_bytes() -> usize {
  32 * 1024 * 1024
}

pub fn image_request_limit(
  max_upload_bytes: usize,
) -> Result<usize, &'static str> {
  if max_upload_bytes == 0 {
    return Err("invalid images.max_upload_bytes");
  }
  max_upload_bytes
    .checked_add(IMAGE_REQUEST_OVERHEAD)
    .ok_or("invalid images.max_upload_bytes")
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ImageConfig {
  pub active_storage: String,
  pub storages: BTreeMap<String, StorageConfig>,
  pub default_user_quota_bytes: u64,
  pub max_upload_bytes: usize,
}

impl Default for ImageConfig {
  fn default() -> Self {
    Self {
      active_storage: "local".into(),
      storages: BTreeMap::new(),
      default_user_quota_bytes: 256 * 1024 * 1024,
      max_upload_bytes: default_max_upload_bytes(),
    }
  }
}

impl ImageConfig {
  pub fn validate(&self) -> Result<(), &'static str> {
    image_request_limit(self.max_upload_bytes)?;
    if self.storages.get("local").is_some_and(|local| {
      !matches!(local, StorageConfig::Filesystem { root: None })
    }) {
      return Err(
        "local image storage requires kind = filesystem and no root",
      );
    }
    if self.active_storage != "local"
      && !self.storages.contains_key(&self.active_storage)
    {
      return Err("unknown images.active_storage");
    }
    for (name, settings) in &self.storages {
      if name.is_empty() {
        return Err("empty image storage name");
      }
      if matches!(settings, StorageConfig::Filesystem { .. })
        && !name.bytes().all(|byte| {
          byte.is_ascii_lowercase()
            || byte.is_ascii_digit()
            || matches!(byte, b'-' | b'_')
        })
      {
        return Err("invalid filesystem storage name");
      }
      settings.validate()?;
    }
    Ok(())
  }

  pub fn image_directories(
    &self,
  ) -> impl Iterator<Item = &str> {
    self.storages.iter().filter_map(|(name, storage)| {
      (name != "local"
        && matches!(storage, StorageConfig::Filesystem { .. }))
      .then_some(name.as_str())
    })
  }
}

#[derive(Clone, Deserialize)]
#[serde(
  tag = "kind",
  rename_all = "snake_case",
  deny_unknown_fields
)]
pub enum StorageConfig {
  Filesystem {
    root: Option<PathBuf>,
  },
  S3 {
    endpoint: String,
    region: String,
    bucket: String,
    #[serde(default)]
    prefix: String,
    access_key_env: String,
    secret_key_env: String,
  },
}

impl std::fmt::Debug for StorageConfig {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.write_str(match self {
      Self::Filesystem { .. } => "Filesystem",
      Self::S3 { .. } => "S3",
    })
  }
}

impl StorageConfig {
  pub fn validate(&self) -> Result<(), &'static str> {
    match self {
      Self::Filesystem { root } => {
        if root.is_some() {
          return Err(
            "omit filesystem root and migrate originals to the deployed image directory",
          );
        }
      }
      Self::S3 {
        endpoint,
        region,
        bucket,
        prefix,
        access_key_env,
        secret_key_env,
      } => {
        sousarc_transport::s3_endpoint(endpoint)?;
        if region.trim().is_empty() {
          return Err("image storage S3 region is empty");
        }
        if bucket.is_empty()
          || matches!(bucket.as_str(), "." | "..")
          || !bucket.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
              || b"-_.".contains(&byte)
          })
        {
          return Err("invalid image storage S3 bucket");
        }
        if !valid_prefix(prefix) {
          return Err("invalid image storage S3 prefix");
        }
        if !super::valid_env_name(access_key_env)
          || !super::valid_env_name(secret_key_env)
        {
          return Err(
            "invalid image storage S3 credential environment name",
          );
        }
      }
    }
    Ok(())
  }

  pub fn environment(&self) -> impl Iterator<Item = &str> {
    self.environment_settings().map(|(_, name)| name)
  }

  pub(crate) fn environment_settings(
    &self,
  ) -> impl Iterator<Item = (&'static str, &str)> {
    match self {
      Self::Filesystem { .. } => None,
      Self::S3 {
        access_key_env,
        secret_key_env,
        ..
      } => Some([
        (
          "images.storages.*.access_key_env",
          access_key_env.as_str(),
        ),
        (
          "images.storages.*.secret_key_env",
          secret_key_env.as_str(),
        ),
      ]),
    }
    .into_iter()
    .flatten()
  }
}

// Match object_store's path grammar: one optional leading and trailing
// delimiter, nonempty segments other than "." and "..", no ASCII controls.
fn valid_prefix(prefix: &str) -> bool {
  let prefix = prefix.strip_prefix('/').unwrap_or(prefix);
  if prefix.is_empty() {
    return true;
  }
  prefix
    .strip_suffix('/')
    .unwrap_or(prefix)
    .split('/')
    .all(|part| {
      !part.is_empty()
        && !matches!(part, "." | "..")
        && !part.bytes().any(|byte| byte.is_ascii_control())
    })
}
