//! Owner-scoped reads for callers that already checked document authorization.
use super::{ImageService, catalog, vision};
use anyhow::Context;
use axum::body::Bytes;
use sousarc_logging::{Level, Operation, Stage};
use sousarc_model::external::images::ImageVariant;
use sousarc_store::Batch;
use tokio::sync::OwnedSemaphorePermit;
use uuid::Uuid;

#[derive(thiserror::Error)]
pub enum ImageReadError {
  #[error("not_found")]
  NotFound,
  #[error("too_large")]
  TooLarge,
  #[error("invalid_image")]
  Conversion,
  #[error("unavailable")]
  Unavailable(#[from] anyhow::Error),
}

impl std::fmt::Debug for ImageReadError {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.write_str(match self {
      Self::NotFound => "NotFound",
      Self::TooLarge => "TooLarge",
      Self::Conversion => "Conversion",
      Self::Unavailable(_) => "Unavailable",
    })
  }
}

pub struct ImageData {
  pub mime_type: String,
  pub bytes: Bytes,
}

impl std::fmt::Debug for ImageData {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("ImageData")
      .field("size_bytes", &self.bytes.len())
      .finish()
  }
}

// Keep the memory permit for as long as the returned bytes (or a clone)
// are held by the authority's response body.
struct BufferedImage {
  bytes: Bytes,
  _permit: OwnedSemaphorePermit,
}

impl AsRef<[u8]> for BufferedImage {
  fn as_ref(&self) -> &[u8] {
    &self.bytes
  }
}

impl ImageService {
  pub(super) async fn catalog_snapshot(
    &self,
    owner: Uuid,
    key: Uuid,
    batch: &mut Batch,
  ) -> anyhow::Result<Option<catalog::Record>> {
    let path = catalog::item(owner, key);
    let raw = self.db.get(&path).await?;
    let record = raw
      .as_deref()
      .map(serde_json::from_slice::<catalog::Record>)
      .transpose()?;
    if let Some(record) = &record {
      anyhow::ensure!(
        record.metadata.key == key,
        "invalid image catalog key"
      );
    }
    batch.checks.push((path, raw));
    Ok(record)
  }

  /// Check catalog presence without accessing object storage. The caller
  /// deduplicates image UUIDs and commits the appended check together with
  /// its document and credential checks before returning the result.
  pub async fn exists(
    &self,
    owner: Uuid,
    key: Uuid,
    batch: &mut Batch,
  ) -> Result<bool, ImageReadError> {
    Ok(
      self
        .catalog_snapshot(owner, key, batch)
        .await?
        .is_some(),
    )
  }

  /// Read a single authorized reference and append its exact catalog check
  /// to the caller's batch. The caller must verify that batch at completion.
  /// The original buffer is limited by the configured maximum upload size;
  /// vision additionally enforces its own output and decoder limits.
  pub async fn read_image(
    &self,
    owner: Uuid,
    key: Uuid,
    variant: ImageVariant,
    batch: &mut Batch,
  ) -> Result<ImageData, ImageReadError> {
    let permit = self
      .processing
      .clone()
      .acquire_owned()
      .await
      .context("image processing is unavailable")?;
    let record = self
      .catalog_snapshot(owner, key, batch)
      .await?
      .ok_or(ImageReadError::NotFound)?;
    let bytes = self.original_bytes(owner, &record).await?;
    let mime_type = record.metadata.media_type;
    let (image, permit) = match variant {
      ImageVariant::Stored => {
        (ImageData { mime_type, bytes }, permit)
      }
      ImageVariant::Vision => {
        crate::observe::spawn_blocking(move || {
          // Hold the permit even if the async caller disconnects.
          let image = vision::convert(&bytes, &mime_type)?;
          Ok::<_, ImageReadError>((image, permit))
        })
        .await
        .context("image conversion task failed")
        .map_err(ImageReadError::from)
        .and_then(|result| result)
        .inspect_err(|error| {
          let (outcome, code) =
            crate::observe::read_error(error);
          crate::observe::resource(
            Operation::ImageFetch,
            Stage::Decode,
            Level::Warn,
            outcome,
            Some(code),
          );
        })?
      }
    };
    Ok(ImageData {
      mime_type: image.mime_type,
      bytes: Bytes::from_owner(BufferedImage {
        bytes: image.bytes,
        _permit: permit,
      }),
    })
  }

  pub(super) async fn original_bytes(
    &self,
    owner: Uuid,
    record: &catalog::Record,
  ) -> Result<Bytes, ImageReadError> {
    let size = usize::try_from(record.metadata.size_bytes)
      .map_err(|_| ImageReadError::TooLarge)?;
    if size > self.config.max_upload_bytes {
      return Err(ImageReadError::TooLarge);
    }
    self
      .backend(&record.storage)?
      .get_bytes(owner, record.metadata.key, size)
      .await
  }
}
