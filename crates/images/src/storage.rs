use std::{
  fs::{self, DirBuilder},
  io::ErrorKind,
  net::IpAddr,
  path::{Path, PathBuf},
  sync::Arc,
};

use anyhow::{Context, Result, bail, ensure};
use axum::{
  body::{Body, Bytes, to_bytes},
  http::Uri,
};
use object_store::{
  ObjectStore, PutMode,
  aws::{AmazonS3Builder, S3ConditionalPut},
  local::LocalFileSystem,
  path::Path as ObjectPath,
};
use serde::Deserialize;
use uuid::Uuid;

use super::ImageReadError;

#[derive(Clone, Debug, Deserialize)]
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

#[derive(Clone)]
pub struct Storage {
  store: Arc<dyn ObjectStore>,
  prefix: ObjectPath,
}

impl Storage {
  pub fn open(
    config: &StorageConfig,
    images_root: &Path,
  ) -> Result<Self> {
    match config {
      StorageConfig::Filesystem { root } => {
        ensure!(
          root.is_none(),
          "omit filesystem root and migrate originals to the deployed image directory"
        );
        ensure_directory(images_root)?;
        Ok(Self {
          store: Arc::new(LocalFileSystem::new_with_prefix(
            images_root,
          )?),
          prefix: ObjectPath::default(),
        })
      }
      StorageConfig::S3 {
        endpoint,
        region,
        bucket,
        prefix,
        access_key_env,
        secret_key_env,
      } => {
        let allow_http = validate_endpoint(endpoint)?;
        ensure!(
          !region.trim().is_empty(),
          "image storage S3 region is empty"
        );
        ensure!(
          !bucket.is_empty()
            && !matches!(bucket.as_str(), "." | "..")
            && bucket
              .bytes()
              .all(|byte| byte.is_ascii_alphanumeric()
                || b"-_.".contains(&byte)),
          "invalid image storage S3 bucket"
        );
        let prefix = ObjectPath::parse(prefix)
          .context("invalid image storage S3 prefix")?;
        let access_key = credential(access_key_env)?;
        ensure!(
          access_key
            .bytes()
            .all(|byte| byte.is_ascii_graphic()),
          "image storage S3 access key is invalid"
        );
        let store = AmazonS3Builder::new()
          .with_endpoint(endpoint)
          .with_allow_http(allow_http)
          .with_region(region)
          .with_bucket_name(bucket)
          .with_access_key_id(access_key)
          .with_secret_access_key(credential(secret_key_env)?)
          .with_conditional_put(S3ConditionalPut::ETagMatch)
          .build()
          .context(
            "could not configure image storage S3 client",
          )?;
        Ok(Self {
          store: Arc::new(store),
          prefix,
        })
      }
    }
  }

  fn location(&self, owner: Uuid, key: Uuid) -> ObjectPath {
    self
      .prefix
      .child(owner.to_string())
      .child(key.to_string())
  }

  pub async fn put(
    &self,
    owner: Uuid,
    key: Uuid,
    bytes: Bytes,
  ) -> Result<()> {
    self
      .store
      .put_opts(
        &self.location(owner, key),
        bytes.into(),
        PutMode::Create.into(),
      )
      .await?;
    Ok(())
  }

  pub async fn get(
    &self,
    owner: Uuid,
    key: Uuid,
  ) -> Result<Body> {
    let object =
      self.store.get(&self.location(owner, key)).await?;
    Ok(Body::from_stream(object.into_stream()))
  }

  pub async fn get_bytes(
    &self,
    owner: Uuid,
    key: Uuid,
    size: usize,
  ) -> Result<Bytes, ImageReadError> {
    let object = self
      .store
      .get(&self.location(owner, key))
      .await
      .map_err(|error| match error {
        object_store::Error::NotFound { .. } => {
          ImageReadError::NotFound
        }
        error => ImageReadError::Unavailable(error.into()),
      })?;
    // The catalog's immutable original size also caps the actual download.
    // An inconsistent backend must not make us buffer arbitrary bytes.
    ensure_size(object.meta.size, size)?;
    let bytes =
      to_bytes(Body::from_stream(object.into_stream()), size)
        .await
        .context("could not buffer image original")?;
    ensure_size(bytes.len() as u64, size)?;
    Ok(bytes)
  }

  pub async fn delete(
    &self,
    owner: Uuid,
    key: Uuid,
  ) -> Result<()> {
    match self.store.delete(&self.location(owner, key)).await {
      Ok(()) | Err(object_store::Error::NotFound { .. }) => {
        Ok(())
      }
      Err(error) => Err(error.into()),
    }
  }
}

// The deployment validates the managed image root. Also reject links at
// each storage directory that may already exist below that root.
pub(super) fn ensure_directory(path: &Path) -> Result<()> {
  match fs::symlink_metadata(path) {
    Ok(meta) => {
      ensure!(
        meta.is_dir() && !meta.file_type().is_symlink(),
        "invalid image storage directory"
      );
      #[cfg(windows)]
      {
        use std::os::windows::fs::MetadataExt;
        ensure!(
          meta.file_attributes() & 0x400 == 0,
          "invalid image storage directory"
        );
      }
    }
    Err(error) if error.kind() == ErrorKind::NotFound => {
      #[cfg(unix)]
      {
        use std::os::unix::fs::DirBuilderExt;
        DirBuilder::new().mode(0o700).create(path)?;
      }
      #[cfg(not(unix))]
      DirBuilder::new().create(path)?;
    }
    Err(error) => return Err(error.into()),
  }
  Ok(())
}

fn ensure_size(
  actual: u64,
  expected: usize,
) -> Result<(), ImageReadError> {
  if actual != expected as u64 {
    return Err(ImageReadError::Unavailable(anyhow::anyhow!(
      "image original size differs from catalog"
    )));
  }
  Ok(())
}

fn validate_endpoint(endpoint: &str) -> Result<bool> {
  ensure!(
    !endpoint.contains(['?', '#', '\\']),
    "invalid image storage S3 endpoint"
  );
  let uri: Uri = endpoint
    .parse()
    .context("invalid image storage S3 endpoint")?;
  let authority = uri
    .authority()
    .context("image storage S3 endpoint requires a host")?;
  ensure!(
    !authority.as_str().contains('@'),
    "image storage S3 endpoint contains credentials"
  );
  let host = authority.host();
  ensure!(
    !host.is_empty(),
    "image storage S3 endpoint requires a host"
  );
  ensure!(
    authority.as_str() == host
      || authority.port_u16().is_some(),
    "image storage S3 endpoint has an invalid port"
  );
  let address =
    host.trim_start_matches('[').trim_end_matches(']');
  match uri.scheme_str() {
    Some("https") => Ok(false),
    Some("http")
      if host.eq_ignore_ascii_case("localhost")
        || address
          .parse::<IpAddr>()
          .is_ok_and(|ip| ip.is_loopback()) =>
    {
      Ok(true)
    }
    Some("http") => bail!(
      "HTTP image storage S3 endpoint requires a loopback host"
    ),
    _ => bail!(
      "image storage S3 endpoint requires HTTPS or loopback HTTP"
    ),
  }
}

fn credential(name: &str) -> Result<String> {
  let value = std::env::var(name).map_err(|_| {
    anyhow::anyhow!(
      "could not read image storage S3 credential from {name:?}"
    )
  })?;
  ensure!(
    !value.trim().is_empty(),
    "image storage S3 credential {name:?} is empty"
  );
  Ok(value)
}

#[cfg(test)]
mod tests;
