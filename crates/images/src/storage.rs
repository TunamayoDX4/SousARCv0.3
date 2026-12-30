use std::{
  fs::{self, DirBuilder},
  io::ErrorKind,
  path::Path,
  sync::Arc,
};

use anyhow::{Context, Result, ensure};
use axum::body::{Body, Bytes, to_bytes};
use futures_util::{StreamExt, stream::poll_fn};
use object_store::{
  ObjectStore, PutMode,
  aws::{AmazonS3Builder, S3ConditionalPut},
  local::LocalFileSystem,
  path::Path as ObjectPath,
};
use sousarc_config::StorageConfig;
use sousarc_logging::{
  Code, Event, Level, LogContext, Operation, Outcome, Stage,
};
use std::task::Poll;
use std::time::Instant;
use uuid::Uuid;

use super::ImageReadError;

#[derive(Clone)]
pub struct Storage {
  store: Arc<dyn ObjectStore>,
  prefix: ObjectPath,
}

// A response can be polled or dropped outside the request task. Retain only
// the logging context and byte counts, never an object name or its contents.
struct StorageEvent {
  context: Option<LogContext>,
  start: Instant,
  stage: Stage,
}

impl StorageEvent {
  fn new(stage: Stage) -> Self {
    Self {
      context: LogContext::current(),
      start: Instant::now(),
      stage,
    }
  }

  fn finish(&mut self, outcome: Outcome, code: Option<Code>) {
    let Some(ctx) = self.context.take() else {
      return;
    };
    let level = match outcome {
      Outcome::Success => Level::Debug,
      Outcome::Denied => Level::Info,
      Outcome::Failure => Level::Error,
      Outcome::Unknown => Level::Warn,
    };
    let mut event = ctx
      .event(Event::ResourceOperation, level)
      .operation(Operation::ImageStorage)
      .stage(self.stage)
      .duration(self.start.elapsed())
      .outcome(outcome);
    if let Some(code) = code {
      event = event.code(code);
    }
    let _ = event.emit();
  }

  fn failed(&mut self, error: &object_store::Error) {
    match error {
      object_store::Error::NotFound { .. } => {
        self.finish(Outcome::Denied, Some(Code::AssetNotFound))
      }
      object_store::Error::AlreadyExists { .. } => self
        .finish(Outcome::Denied, Some(Code::ResourceConflict)),
      _ => {
        self.finish(Outcome::Failure, Some(Code::StorageFailed))
      }
    }
  }
}

struct Original {
  event: StorageEvent,
  expected: u64,
  received: u64,
}

impl Original {
  fn complete(&mut self) {
    if self.received == self.expected {
      self.event.finish(Outcome::Success, None);
    } else {
      self
        .event
        .finish(Outcome::Failure, Some(Code::InvalidResponse));
    }
  }
}

impl Drop for Original {
  fn drop(&mut self) {
    if self.received == self.expected {
      self.complete();
    } else {
      self
        .event
        .finish(Outcome::Unknown, Some(Code::BodyInterrupted));
    }
  }
}

impl Storage {
  pub fn open(
    config: &StorageConfig,
    images_root: &Path,
  ) -> Result<Self> {
    config.validate().map_err(anyhow::Error::msg)?;
    match config {
      StorageConfig::Filesystem { .. } => {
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
        let allow_http = sousarc_config::s3_endpoint(endpoint)
          .map_err(anyhow::Error::msg)?;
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
    let mut event = StorageEvent::new(Stage::Write);
    let result = self
      .store
      .put_opts(
        &self.location(owner, key),
        bytes.into(),
        PutMode::Create.into(),
      )
      .await;
    if let Err(error) = result {
      event.failed(&error);
      return Err(error.into());
    }
    event.finish(Outcome::Success, None);
    Ok(())
  }

  pub async fn get(
    &self,
    owner: Uuid,
    key: Uuid,
    expected: Option<u64>,
    head_only: bool,
  ) -> Result<Body> {
    let mut event = StorageEvent::new(Stage::Read);
    let object = self
      .store
      .get(&self.location(owner, key))
      .await
      .inspect_err(|error| event.failed(error))?;
    let expected = expected.unwrap_or(object.meta.size);
    if object.meta.size != expected {
      event
        .finish(Outcome::Failure, Some(Code::InvalidResponse));
    }
    if head_only {
      event.stage = Stage::Lookup;
      event.finish(Outcome::Success, None);
      return Ok(Body::empty());
    }
    event.stage = Stage::Body;
    let mut stream = object.into_stream();
    let mut original = Original {
      event,
      expected,
      received: 0,
    };
    Ok(Body::from_stream(poll_fn(move |cx| {
      let poll = stream.poll_next_unpin(cx);
      match &poll {
        Poll::Ready(Some(Ok(bytes))) => {
          original.received = original
            .received
            .saturating_add(bytes.len() as u64);
        }
        Poll::Ready(Some(Err(error))) => {
          original.event.failed(error)
        }
        Poll::Ready(None) => original.complete(),
        Poll::Pending => {}
      }
      poll
    })))
  }

  pub async fn get_bytes(
    &self,
    owner: Uuid,
    key: Uuid,
    size: usize,
  ) -> Result<Bytes, ImageReadError> {
    let mut event = StorageEvent::new(Stage::Read);
    let object = self
      .store
      .get(&self.location(owner, key))
      .await
      .inspect_err(|error| event.failed(error))
      .map_err(|error| match error {
        object_store::Error::NotFound { .. } => {
          ImageReadError::NotFound
        }
        error => ImageReadError::Unavailable(error.into()),
      })?;
    // The catalog's immutable original size also caps the actual download.
    // An inconsistent backend must not make us buffer arbitrary bytes.
    ensure_size(object.meta.size, size).inspect_err(|_| {
      event
        .finish(Outcome::Failure, Some(Code::InvalidResponse))
    })?;
    let bytes =
      to_bytes(Body::from_stream(object.into_stream()), size)
        .await
        .inspect_err(|_| {
          event
            .finish(Outcome::Failure, Some(Code::StorageFailed))
        })
        .context("could not buffer image original")?;
    ensure_size(bytes.len() as u64, size).inspect_err(
      |_| {
        event
          .finish(Outcome::Failure, Some(Code::InvalidResponse))
      },
    )?;
    event.finish(Outcome::Success, None);
    Ok(bytes)
  }

  pub async fn delete(
    &self,
    owner: Uuid,
    key: Uuid,
  ) -> Result<()> {
    let mut event = StorageEvent::new(Stage::Deleted);
    match self.store.delete(&self.location(owner, key)).await {
      Ok(()) => event.finish(Outcome::Success, None),
      Err(object_store::Error::NotFound { .. }) => {
        event.stage = Stage::Unchanged;
        event.finish(Outcome::Success, None);
      }
      Err(error) => {
        event.failed(&error);
        return Err(error.into());
      }
    }
    Ok(())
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
