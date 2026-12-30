//! Document transfers publish the catalog in the caller's document batch.
//! Only reservations and recoverable storage jobs are committed here.
use super::{
  ImageService, Job, Phase, Record, id, item, items, now,
};
use crate::{Fields, ImageReadError, Metadata, validate};
use anyhow::{Context, Result, ensure};
use axum::body::Bytes;
use sousarc_document_archive::{Asset, MAX_BYTES, MAX_ENTRIES};
use sousarc_logging::{Level, Operation, Outcome, Stage};
use sousarc_store::Batch;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum AssetError {
  #[error("invalid_image")]
  Invalid,
  #[error("too_large")]
  TooLarge,
  #[error("quota_exceeded")]
  Quota,
  #[error("conflict")]
  Conflict,
}

#[derive(Clone)]
pub struct AssetPlan {
  pub keys: BTreeMap<Uuid, Uuid>,
  pub warnings: Vec<String>,
  owner: Uuid,
  targets: BTreeMap<Uuid, Target>,
}

impl std::fmt::Debug for AssetPlan {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("AssetPlan")
      .field("key_count", &self.keys.len())
      .field("warning_count", &self.warnings.len())
      .finish_non_exhaustive()
  }
}

#[derive(Clone)]
enum Target {
  Existing { revision: Uuid, bytes: Bytes },
  New { metadata: Metadata, bytes: Bytes },
}

#[must_use = "abort the reservations if the document batch does not commit"]
pub struct StagedAssets(Vec<Job>);

impl std::fmt::Debug for StagedAssets {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("StagedAssets")
      .field("count", &self.0.len())
      .finish()
  }
}

#[derive(Default)]
struct Candidates {
  revisions: BTreeMap<Uuid, Uuid>,
  ids: BTreeMap<String, Uuid>,
}

impl Candidates {
  // Keep the source key when returning to its owner. Prefer the same
  // image ID for repeated transfers that allocated a new key.
  fn select(
    &self,
    source: Uuid,
    name: &str,
  ) -> Option<(Uuid, Uuid)> {
    let key = if self.revisions.contains_key(&source) {
      source
    } else {
      *self
        .ids
        .get(name)
        .or_else(|| self.revisions.keys().next())?
    };
    Some((key, self.revisions[&key]))
  }
}

impl ImageService {
  pub fn max_image_bytes(&self) -> usize {
    self.config.max_upload_bytes
  }

  /// Pin presence or absence to the export snapshot. Archive buffers have
  /// their own aggregate limit and must not retain a per-read permit.
  pub async fn archive_asset(
    &self,
    owner: Uuid,
    key: Uuid,
    batch: &mut Batch,
  ) -> Result<Option<Asset>> {
    let Some(record) =
      self.catalog_snapshot(owner, key, batch).await?
    else {
      return Ok(None);
    };
    let _permit = self.processing.acquire().await?;
    let bytes = match self.original_bytes(owner, &record).await
    {
      Ok(bytes) => bytes,
      Err(ImageReadError::NotFound) => return Ok(None),
      Err(ImageReadError::TooLarge) => {
        return Err(AssetError::TooLarge.into());
      }
      Err(error) => return Err(error.into()),
    };
    let Fields {
      id,
      display_name,
      description,
    } = record.metadata.fields;
    Ok(Some(Asset {
      key,
      id,
      display_name,
      description,
      bytes,
    }))
  }

  async fn validate_asset(
    &self,
    asset: &Asset,
  ) -> Result<Metadata> {
    let fields = Fields {
      id: asset.id.clone(),
      display_name: asset.display_name.clone(),
      description: asset.description.clone(),
    };
    ensure!(fields.valid(), AssetError::Invalid);
    let permit =
      self.processing.clone().acquire_owned().await?;
    let bytes = asset.bytes.clone();
    let (media_type, width, height) =
      crate::observe::spawn_blocking(move || {
        let _permit = permit;
        let mime = image::guess_format(&bytes)
          .map_err(|_| AssetError::Invalid)?
          .to_mime_type();
        let (width, height) = validate::validate(&bytes, mime)
          .map_err(|e| {
            if e.is::<validate::LimitExceeded>() {
              AssetError::TooLarge
            } else {
              AssetError::Invalid
            }
          })?;
        Ok::<_, AssetError>((mime.to_owned(), width, height))
      })
      .await??;
    Ok(Metadata {
      key: Uuid::now_v7(),
      fields,
      media_type,
      size_bytes: asset.bytes.len() as u64,
      width,
      height,
      created_at: now(),
      revision: Uuid::now_v7(),
    })
  }

  /// Validate every input, including reuse candidates. Quota is checked
  /// later, once the user has chosen which documents to apply.
  pub async fn plan_assets(
    &self,
    owner: Uuid,
    assets: &[Asset],
  ) -> Result<AssetPlan> {
    ensure!(assets.len() <= MAX_ENTRIES, AssetError::TooLarge);
    let mut plan = AssetPlan {
      keys: BTreeMap::new(),
      warnings: Vec::new(),
      owner,
      targets: BTreeMap::new(),
    };
    if assets.is_empty() {
      return Ok(plan);
    }
    let mut remaining = MAX_BYTES;
    let mut pending = BTreeMap::new();
    let mut sizes = BTreeSet::new();
    let mut matches = BTreeMap::<Bytes, Candidates>::new();
    for asset in assets {
      ensure!(
        asset.key.get_version_num() == 7
          && asset.key.get_variant() == uuid::Variant::RFC4122
          && !pending.contains_key(&asset.key),
        AssetError::Invalid
      );
      ensure!(
        asset.bytes.len() <= self.max_image_bytes(),
        AssetError::TooLarge
      );
      remaining = remaining
        .checked_sub(asset.bytes.len())
        .ok_or(AssetError::TooLarge)?;
      let metadata = self.validate_asset(asset).await?;
      sizes.insert(metadata.size_bytes);
      matches.entry(asset.bytes.clone()).or_default();
      pending
        .insert(asset.key, (metadata, asset.bytes.clone()));
    }

    self.find_originals(owner, &sizes, &mut matches).await?;

    let mut names = BTreeSet::new();
    let mut counters = BTreeMap::new();
    for (source, (mut metadata, bytes)) in pending {
      if let Some((key, revision)) =
        matches[&bytes].select(source, &metadata.fields.id)
      {
        plan.keys.insert(source, key);
        plan
          .targets
          .insert(key, Target::Existing { revision, bytes });
        continue;
      }
      let original = &metadata.fields.id;
      let mut name = original.clone();
      let index =
        counters.entry(original.clone()).or_insert(1u64);
      while names.contains(&name)
        || self.db.get(&id(owner, &name)).await?.is_some()
      {
        *index += 1;
        let suffix = format!("-{index}");
        // Fields::valid limits the base to ASCII.
        let base =
          &original[..original.len().min(32 - suffix.len())];
        name = format!("{base}{suffix}");
      }
      if &name != original {
        plan.warnings.push(format!(
          "画像 ID「{original}」を「{name}」に変更します。"
        ));
      }
      names.insert(name.clone());
      metadata.fields.id = name;
      plan.keys.insert(source, metadata.key);
      plan
        .targets
        .insert(metadata.key, Target::New { metadata, bytes });
    }
    Ok(plan)
  }

  async fn find_originals(
    &self,
    owner: Uuid,
    sizes: &BTreeSet<u64>,
    matches: &mut BTreeMap<Bytes, Candidates>,
  ) -> Result<()> {
    // Check each potential original at most once, scoped to this owner.
    // Size only narrows the search. Map lookup compares the actual bytes.
    let mut cursor = None;
    loop {
      let rows = self
        .db
        .scan_before(&items(owner), cursor.as_deref(), 128)
        .await?;
      let count = rows.len();
      for (path, raw) in rows {
        let record: Record = serde_json::from_slice(&raw)?;
        let key = record.metadata.key;
        ensure!(
          path == item(owner, key),
          "invalid image catalog key"
        );
        cursor = Some(key.to_string());
        if !sizes.contains(&record.metadata.size_bytes) {
          continue;
        }
        let _permit = self.processing.acquire().await?;
        let bytes =
          match self.original_bytes(owner, &record).await {
            Ok(bytes) => bytes,
            Err(ImageReadError::NotFound) => continue,
            Err(error) => return Err(error.into()),
          };
        if let Some(candidates) = matches.get_mut(&bytes) {
          candidates
            .revisions
            .insert(key, record.metadata.revision);
          candidates.ids.insert(record.metadata.fields.id, key);
        }
      }
      if count < 128 {
        break;
      }
    }

    Ok(())
  }

  /// Reserve IDs and quota before writing any originals. The caller owns
  /// publication and must abort the returned jobs on any commit failure.
  pub async fn stage_assets(
    &self,
    owner: Uuid,
    plan: &AssetPlan,
    used: &BTreeSet<Uuid>,
    batch: &mut Batch,
  ) -> Result<StagedAssets> {
    ensure!(plan.owner == owner, AssetError::Conflict);
    let mut publish = Batch::default();
    let mut uploads = Vec::new();
    for key in used {
      match plan.targets.get(key).ok_or(AssetError::Invalid)? {
        Target::Existing { revision, bytes } => {
          let record = self
            .catalog_snapshot(owner, *key, &mut publish)
            .await?
            .ok_or(AssetError::Conflict)?;
          ensure!(
            record.metadata.revision == *revision,
            AssetError::Conflict
          );
          let _permit = self.processing.acquire().await?;
          match self.original_bytes(owner, &record).await {
            Ok(actual) if actual == *bytes => {}
            Ok(_) | Err(ImageReadError::NotFound) => {
              return Err(AssetError::Conflict.into());
            }
            Err(e) => return Err(e.into()),
          }
        }
        Target::New { metadata, bytes } => {
          uploads.push((metadata, bytes))
        }
      }
    }

    let mut jobs = Vec::new();
    if !uploads.is_empty() {
      let backend =
        self.backend(&self.config.active_storage)?;
      let deadline = now() + 3600;
      jobs = self
        .reserve_import(owner, &uploads, deadline, &mut publish)
        .await?;
      for (i, (metadata, bytes)) in
        uploads.into_iter().enumerate()
      {
        if now() >= deadline {
          self.rollback(&jobs, i).await?;
          return Err(AssetError::Conflict.into());
        }
        if let Err(error) =
          backend.put(owner, metadata.key, bytes.clone()).await
        {
          // Create-only PUT cannot own an object that already existed.
          let exists = matches!(
            error.downcast_ref::<object_store::Error>(),
            Some(object_store::Error::AlreadyExists { .. })
          );
          self
            .rollback(&jobs, if exists { i } else { i + 1 })
            .await?;
          return Err(error);
        }
        // Recovery can fence an expired reservation during a slow PUT.
        // Remove this late write even if recovery already released its job.
        if now() >= deadline {
          let late = backend.delete(owner, metadata.key).await;
          self.rollback(&jobs, i + 1).await?;
          late?;
          return Err(AssetError::Conflict.into());
        }
      }
    }
    batch.checks.extend(publish.checks);
    batch.writes.extend(publish.writes);
    Ok(StagedAssets(jobs))
  }

  async fn reserve_import(
    &self,
    owner: Uuid,
    uploads: &[(&Metadata, &Bytes)],
    deadline: u64,
    publish: &mut Batch,
  ) -> Result<Vec<Job>> {
    let storage = &self.config.active_storage;
    let mut reserve = Batch::default();
    let mut usage = self.usage(owner, &mut reserve).await?;
    let mut jobs = Vec::new();
    let attempt = Uuid::now_v7();
    for (metadata, _) in uploads {
      let key = metadata.key;
      let job = Job {
        phase: Phase::Importing { attempt, deadline },
        owner,
        key,
        id: metadata.fields.id.clone(),
        size: metadata.size_bytes,
        storage: storage.clone(),
      };
      usage
        .reserve(job.size, self.quota(owner))
        .map_err(|_| AssetError::Quota)?;
      let name = id(owner, &job.id);
      let path = item(owner, key);
      reserve.checks.extend([
        (name.clone(), None),
        (path.clone(), None),
        (job.path(), None),
      ]);
      let reservation = [
        (name, Some(key.as_bytes().to_vec())),
        (job.path(), Some(serde_json::to_vec(&job)?)),
      ];
      reserve.writes.extend(reservation.clone());
      publish.checks.extend(reservation);
      publish.checks.push((path.clone(), None));
      let record = Record {
        metadata: (*metadata).clone(),
        storage: storage.clone(),
      };
      publish.writes.extend([
        (job.path(), None),
        (path, Some(serde_json::to_vec(&record)?)),
      ]);
      jobs.push(job);
    }
    let reserved = usage.write(owner)?;
    reserve.writes.push(reserved.clone());
    publish.checks.push(reserved);
    for job in &jobs {
      usage.publish(job.size)?;
    }
    publish.writes.push(usage.write(owner)?);
    match self.db.commit(reserve).await {
      Ok(true) => {
        crate::observe::resource(
          Operation::ImageStorage,
          Stage::Prepare,
          Level::Debug,
          Outcome::Success,
          None,
        );
        Ok(jobs)
      }
      Ok(false) => Err(AssetError::Conflict.into()),
      Err(error) => {
        // A lost acknowledgement can leave committed reservations.
        // Release only jobs belonging to this exact attempt.
        self.rollback(&jobs, 0).await?;
        Err(error)
      }
    }
  }

  /// The exact job check fences cleanup against a successful (possibly
  /// ambiguously acknowledged) document commit. Always try every job.
  pub async fn abort_assets(
    &self,
    staged: StagedAssets,
  ) -> Result<()> {
    self.rollback(&staged.0, staged.0.len()).await
  }

  async fn rollback(
    &self,
    jobs: &[Job],
    written: usize,
  ) -> Result<()> {
    let mut result = Ok(());
    for (i, job) in jobs.iter().enumerate() {
      let cleanup = if i < written {
        self.cancel(job).await
      } else {
        self.release(job).await
      };
      result = result.and(cleanup.map(|_| ()));
    }
    result.context("image import cleanup pending recovery")
  }
}

#[cfg(test)]
mod tests;
