//! One owner-scoped catalog for both DB engines. Never hold a database
//! transaction open while waiting on an object store.
use super::{Error, Fields, ImageService, Metadata, now};
use crate::observe;
use anyhow::{Context, Result};
use axum::body::Bytes;
use serde::{Deserialize, Serialize};
use sousarc_logging::{Code, Level, Operation, Outcome, Stage};
use sousarc_store::Batch;
use uuid::Uuid;

pub(super) mod transfer;

pub(super) fn items(owner: Uuid) -> String {
  format!("images/{owner}/item/")
}

pub(super) fn item(owner: Uuid, key: Uuid) -> String {
  format!("{}{key}", items(owner))
}

fn id(owner: Uuid, name: &str) -> String {
  format!("images/{owner}/id/{name}")
}

fn request(owner: Uuid, token: Uuid) -> String {
  format!("images/{owner}/request/{token}")
}

#[derive(Serialize, Deserialize, Default)]
pub(super) struct Usage {
  pub used: u64,
  pub reserved: u64,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Record {
  pub metadata: Metadata,
  pub storage: String,
}

#[derive(Serialize, Deserialize)]
struct Receipt {
  key: Uuid,
  fingerprint: String,
}

// Cleanup is durably scheduled in the same batch as an upload reservation
// or a removal. A job owns the ID until the corresponding bytes are gone.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
enum Phase {
  Uploading { request: Uuid, deadline: u64 },
  Cancelled { request: Uuid },
  // An archive has no browser upload receipt. A fresh attempt fences
  // an old publication batch even if the same plan is retried.
  Importing { attempt: Uuid, deadline: u64 },
  Discarding { attempt: Uuid },
  Deleting,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Job {
  phase: Phase,
  owner: Uuid,
  key: Uuid,
  id: String,
  storage: String,
  size: u64,
}

impl Job {
  fn path(&self) -> String {
    format!("images/jobs/{}/{}", self.owner, self.key)
  }
}

impl ImageService {
  pub(super) async fn usage(
    &self,
    owner: Uuid,
    batch: &mut Batch,
  ) -> Result<Usage> {
    let path = format!("images/{owner}/bytes");
    let raw = self.db.get(&path).await?;
    let usage = raw
      .as_deref()
      .map(serde_json::from_slice)
      .transpose()?
      .unwrap_or_default();
    batch.checks.push((path, raw));
    Ok(usage)
  }

  pub(super) async fn read(
    &self,
    owner: Uuid,
    key: Uuid,
  ) -> Result<Record, Error> {
    let raw = self
      .db
      .get(&item(owner, key))
      .await?
      .ok_or(Error::NotFound)?;
    Ok(serde_json::from_slice(&raw)?)
  }

  pub(super) async fn register(
    &self,
    owner: Uuid,
    token: Uuid,
    metadata: Metadata,
    bytes: Bytes,
  ) -> Result<Metadata, Error> {
    let key = metadata.key;
    let receipt_key = request(owner, token);
    let name = id(owner, &metadata.fields.id);
    let mut hash = blake3::Hasher::new();
    hash.update(&serde_json::to_vec(&(
      &metadata.fields,
      &metadata.media_type,
    ))?);
    let fingerprint =
      hash.update(&bytes).finalize().to_hex().to_string();
    let receipt = serde_json::to_vec(&Receipt {
      key,
      fingerprint: fingerprint.clone(),
    })?;
    let job = Job {
      phase: Phase::Uploading {
        request: token,
        deadline: now() + 3600,
      },
      owner,
      key,
      id: metadata.fields.id.clone(),
      size: metadata.size_bytes,
      storage: self.config.active_storage.clone(),
    };
    let backend = self.backend(&job.storage)?;
    loop {
      let mut batch = Batch::default();
      let mut usage = self.usage(owner, &mut batch).await?;
      // Look up the receipt after the ID so racing retries see their
      // successful request instead of an unrelated duplicate-name error.
      let duplicate = self.db.get(&name).await?.is_some();
      if let Some(raw) = self.db.get(&receipt_key).await? {
        let prior: Receipt = serde_json::from_slice(&raw)?;
        if prior.fingerprint != fingerprint {
          return Err(Error::Conflict);
        }
        return match self.read(owner, prior.key).await {
          Ok(record) => {
            observe::success(
              Operation::ImageWrite,
              Stage::Reused,
            );
            Ok(record.metadata)
          }
          Err(Error::NotFound) => Err(Error::Conflict),
          Err(e) => Err(e),
        };
      }
      if duplicate {
        return Err(Error::Duplicate);
      }
      usage.reserve(job.size, self.quota(owner))?;
      batch.checks.extend([
        (name.clone(), None),
        (receipt_key.clone(), None),
        (job.path(), None),
        (item(owner, key), None),
      ]);
      batch.writes.extend([
        (name.clone(), Some(key.as_bytes().to_vec())),
        (receipt_key.clone(), Some(receipt.clone())),
        (job.path(), Some(serde_json::to_vec(&job)?)),
        usage.write(owner)?,
      ]);
      if self.db.commit(batch).await? {
        observe::resource(
          Operation::ImageWrite,
          Stage::Prepare,
          Level::Debug,
          Outcome::Success,
          None,
        );
        break;
      }
    }

    if let Err(error) = backend.put(owner, key, bytes).await {
      self.cancel(&job).await?;
      return Err(error.into());
    }
    let record = Record {
      metadata,
      storage: job.storage.clone(),
    };
    loop {
      let mut batch = Batch::default();
      let mut usage = self.usage(owner, &mut batch).await?;
      let raw = serde_json::to_vec(&job)?;
      if self.db.get(&job.path()).await?.as_ref() != Some(&raw)
      {
        // An expired reservation was fenced during a slow PUT.
        backend.delete(owner, key).await?;
        return Err(Error::Conflict);
      }
      usage.publish(job.size)?;
      batch.checks.push((job.path(), Some(raw)));
      batch.writes.extend([
        (job.path(), None),
        (item(owner, key), Some(serde_json::to_vec(&record)?)),
        usage.write(owner)?,
      ]);
      if self.db.commit(batch).await? {
        observe::success(Operation::ImageWrite, Stage::Commit);
        return Ok(record.metadata);
      }
    }
  }

  pub(super) async fn update(
    &self,
    owner: Uuid,
    key: Uuid,
    revision: Uuid,
    fields: Fields,
  ) -> Result<Metadata, Error> {
    let path = item(owner, key);
    let raw =
      self.db.get(&path).await?.ok_or(Error::NotFound)?;
    let mut record: Record = serde_json::from_slice(&raw)?;
    if record.metadata.revision != revision {
      return Err(Error::Conflict);
    }
    let mut batch = Batch::default();
    batch.checks.push((path.clone(), Some(raw)));
    if fields.id != record.metadata.fields.id {
      let target = id(owner, &fields.id);
      if self.db.get(&target).await?.is_some() {
        return Err(Error::Duplicate);
      }
      batch.checks.push((target.clone(), None));
      batch.writes.extend([
        (id(owner, &record.metadata.fields.id), None),
        (target, Some(key.as_bytes().to_vec())),
      ]);
    }
    record.metadata.fields = fields;
    record.metadata.revision = Uuid::now_v7();
    batch
      .writes
      .push((path, Some(serde_json::to_vec(&record)?)));
    if !self.db.commit(batch).await? {
      return Err(Error::Conflict);
    }
    observe::success(Operation::ImageUpdate, Stage::Commit);
    Ok(record.metadata)
  }

  pub(super) async fn remove(
    &self,
    owner: Uuid,
    key: Uuid,
    revision: Uuid,
  ) -> Result<(), Error> {
    let path = item(owner, key);
    let raw =
      self.db.get(&path).await?.ok_or(Error::NotFound)?;
    let record: Record = serde_json::from_slice(&raw)?;
    if record.metadata.revision != revision {
      return Err(Error::Conflict);
    }
    self.backend(&record.storage)?;
    let job = Job {
      owner,
      key,
      storage: record.storage,
      phase: Phase::Deleting,
      id: record.metadata.fields.id,
      size: record.metadata.size_bytes,
    };
    let batch = Batch {
      checks: vec![
        (path.clone(), Some(raw)),
        (job.path(), None),
      ],
      writes: vec![
        (path, None),
        (job.path(), Some(serde_json::to_vec(&job)?)),
      ],
    };
    if !self.db.commit(batch).await? {
      return Err(Error::Conflict);
    }
    // Once hidden, a failed physical deletion can be retried by recovery.
    observe::success(Operation::ImageDelete, Stage::Commit);
    let _ = self.finish_cleanup(&job).await;
    Ok(())
  }

  async fn cancel(&self, job: &Job) -> Result<bool> {
    let mut cancelled = job.clone();
    cancelled.phase = match job.phase {
      Phase::Uploading { request, .. } => {
        Phase::Cancelled { request }
      }
      Phase::Importing { attempt, .. } => {
        Phase::Discarding { attempt }
      }
      _ => return Ok(false),
    };
    if self
      .db
      .commit(Batch {
        checks: vec![(
          job.path(),
          Some(serde_json::to_vec(job)?),
        )],
        writes: vec![(
          job.path(),
          Some(serde_json::to_vec(&cancelled)?),
        )],
      })
      .await?
    {
      observe::cleanup(
        Stage::Cancelled,
        Outcome::Success,
        None,
      );
      return self.finish_cleanup(&cancelled).await;
    }
    observe::cleanup(
      Stage::Unchanged,
      Outcome::Denied,
      Some(Code::DbNotApplied),
    );
    Ok(false)
  }

  async fn finish_cleanup(&self, job: &Job) -> Result<bool> {
    self.cleanup_original(job).await.inspect_err(|_| {
      observe::cleanup(
        Stage::Retry,
        Outcome::Failure,
        Some(Code::JobRetry),
      );
    })
  }

  async fn cleanup_original(&self, job: &Job) -> Result<bool> {
    // A retried plan uses the same image keys. A recovery snapshot
    // predating rollback must not delete the next attempt's original.
    let _guard;
    if matches!(job.phase, Phase::Discarding { .. }) {
      _guard = self.import_cleanup.lock().await;
      if self.db.get(&job.path()).await?
        != Some(serde_json::to_vec(job)?)
      {
        observe::cleanup(
          Stage::Unchanged,
          Outcome::Denied,
          Some(Code::DbNotApplied),
        );
        return Ok(false);
      }
    }
    self
      .backend(&job.storage)?
      .delete(job.owner, job.key)
      .await?;
    self.release(job).await
  }

  async fn release(&self, job: &Job) -> Result<bool> {
    let raw = serde_json::to_vec(job)?;
    loop {
      let mut batch = Batch::default();
      let mut usage = self.usage(job.owner, &mut batch).await?;
      if self.db.get(&job.path()).await?.as_ref() != Some(&raw)
      {
        observe::cleanup(
          Stage::Unchanged,
          Outcome::Denied,
          Some(Code::DbNotApplied),
        );
        return Ok(false);
      }
      let charged = match job.phase {
        Phase::Deleting => &mut usage.used,
        Phase::Discarding { .. } | Phase::Importing { .. } => {
          &mut usage.reserved
        }
        Phase::Cancelled { request: token } => {
          batch.writes.push((request(job.owner, token), None));
          &mut usage.reserved
        }
        Phase::Uploading { .. } => {
          anyhow::bail!("active upload")
        }
      };
      *charged = charged
        .checked_sub(job.size)
        .context("missing image charge")?;
      batch.checks.push((job.path(), Some(raw.clone())));
      batch.writes.extend([
        (id(job.owner, &job.id), None),
        (job.path(), None),
        usage.write(job.owner)?,
      ]);
      if self.db.commit(batch).await? {
        observe::cleanup(
          Stage::Released,
          Outcome::Success,
          None,
        );
        return Ok(true);
      }
    }
  }

  pub(super) async fn recover(&self) -> Result<()> {
    let start = std::time::Instant::now();
    let mut completed = 0u32;
    let mut partial = false;
    let result =
      self.recover_jobs(&mut completed, &mut partial).await;
    observe::recovery(
      start,
      completed,
      partial,
      result.is_err(),
    );
    result
  }

  async fn recover_jobs(
    &self,
    completed: &mut u32,
    partial: &mut bool,
  ) -> Result<()> {
    for (_, raw) in self.db.scan("images/jobs/").await? {
      let job: Job = serde_json::from_slice(&raw)?;
      let result = match job.phase {
        Phase::Uploading { deadline, .. }
        | Phase::Importing { deadline, .. }
          if deadline > now() =>
        {
          observe::resource(
            Operation::ImageStorage,
            Stage::Pending,
            Level::Trace,
            Outcome::Unknown,
            None,
          );
          continue;
        }
        Phase::Uploading { .. } | Phase::Importing { .. } => {
          self.cancel(&job).await
        }
        _ => self.finish_cleanup(&job).await,
      };
      match result {
        Ok(true) => *completed = completed.saturating_add(1),
        Ok(false) => {}
        Err(_) => *partial = true,
      }
    }
    Ok(())
  }
}

impl Usage {
  fn reserve(
    &mut self,
    size: u64,
    quota: u64,
  ) -> Result<(), Error> {
    let total = self
      .used
      .checked_add(self.reserved)
      .and_then(|n| n.checked_add(size));
    if total.is_none_or(|n| n > quota) {
      return Err(Error::Quota);
    }
    self.reserved += size;
    Ok(())
  }

  fn publish(&mut self, size: u64) -> Result<()> {
    self.reserved = self
      .reserved
      .checked_sub(size)
      .context("missing image reservation")?;
    self.used = self
      .used
      .checked_add(size)
      .context("invalid image charge")?;
    Ok(())
  }

  fn write(
    &self,
    owner: Uuid,
  ) -> Result<(String, Option<Vec<u8>>)> {
    Ok((
      format!("images/{owner}/bytes"),
      Some(serde_json::to_vec(self)?),
    ))
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::ImageConfig;

  #[tokio::test]
  async fn expired_upload_is_recovered_without_charging_or_reusing_its_bytes()
   {
    let temp = tempfile::tempdir().unwrap();
    let db =
      sousarc_fjall::open(&temp.path().join("db")).unwrap();
    let service = ImageConfig::default()
      .prepare(&temp.path().join("images"))
      .unwrap()
      .open(db.clone());
    let owner = Uuid::now_v7();
    let key = Uuid::now_v7();
    let token = Uuid::now_v7();
    let job = Job {
      owner,
      key,
      storage: "local".into(),
      id: "sample".into(),
      size: 6,
      phase: Phase::Uploading {
        request: token,
        deadline: 0,
      },
    };
    let batch = Batch {
      checks: vec![],
      writes: vec![
        (job.path(), Some(serde_json::to_vec(&job).unwrap())),
        (request(owner, token), Some(vec![])),
        (id(owner, &job.id), Some(key.as_bytes().to_vec())),
        Usage {
          used: 5,
          reserved: 6,
        }
        .write(owner)
        .unwrap(),
      ],
    };
    assert!(db.commit(batch).await.unwrap());
    let backend = service.backend("local").unwrap();
    backend
      .put(owner, key, Bytes::from_static(b"123456"))
      .await
      .unwrap();
    assert!(matches!(
      service.read(owner, key).await,
      Err(Error::NotFound)
    ));
    let (a, b) =
      tokio::join!(service.recover(), service.recover());
    a.unwrap();
    b.unwrap();
    assert!(
      backend.get(owner, key, None, false).await.is_err()
    );
    let usage = service
      .usage(owner, &mut Batch::default())
      .await
      .unwrap();
    assert_eq!((usage.reserved, usage.used), (0, 5));
    for name in
      [job.path(), request(owner, token), id(owner, &job.id)]
    {
      assert!(db.get(&name).await.unwrap().is_none());
    }
  }
}
