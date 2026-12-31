use super::*;
use crate::ImageConfig;
use image::{DynamicImage, ImageFormat};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use std::{io::Cursor, time::Duration};

fn service(dir: &tempfile::TempDir) -> ImageService {
  let db = sousarc_fjall::open(&dir.path().join("db")).unwrap();
  ImageConfig::default()
    .prepare(&dir.path().join("images"))
    .unwrap()
    .open(db)
}

fn asset(id: &str, format: ImageFormat) -> Asset {
  let mut buf = Cursor::new(Vec::new());
  DynamicImage::new_rgb8(23, 11)
    .write_to(&mut buf, format)
    .unwrap();
  Asset {
    key: Uuid::now_v7(),
    id: id.into(),
    display_name: "画像".into(),
    description: "一行目\n二行目".into(),
    bytes: buf.into_inner().into(),
  }
}

fn all(plan: &AssetPlan) -> BTreeSet<Uuid> {
  plan.keys.values().copied().collect()
}

async fn usage(s: &ImageService, owner: Uuid) -> (u64, u64) {
  let usage =
    s.usage(owner, &mut Batch::default()).await.unwrap();
  (usage.used, usage.reserved)
}

async fn import(
  s: &ImageService,
  owner: Uuid,
  asset: &Asset,
) -> Uuid {
  let plan = s
    .plan_assets(owner, std::slice::from_ref(asset))
    .await
    .unwrap();
  let mut batch = Batch::default();
  let staged = s
    .stage_assets(owner, &plan, &all(&plan), &mut batch)
    .await
    .unwrap();
  assert!(s.db.commit(batch).await.unwrap());
  drop(staged);
  plan.keys[&asset.key]
}

#[tokio::test]
async fn publish_and_export_four_originals_in_one_snapshot()
-> Result<()> {
  let dir = tempfile::tempdir()?;
  let s = service(&dir);
  let owner = Uuid::now_v7();
  let mut originals = [
    asset("one", ImageFormat::Png),
    asset("two", ImageFormat::Jpeg),
    asset("three", ImageFormat::Gif),
    asset("four", ImageFormat::WebP),
  ];
  let total = originals
    .iter()
    .map(|a| a.bytes.len() as u64)
    .sum::<u64>();
  let plan = s.plan_assets(owner, &originals).await?;
  assert!(plan.warnings.is_empty());
  let mut batch = Batch::default();
  batch.writes.push(("document".into(), Some(vec![1])));
  let staged = s
    .stage_assets(owner, &plan, &all(&plan), &mut batch)
    .await?;
  assert_eq!(usage(&s, owner).await, (0, total));
  assert!(s.db.scan(&items(owner)).await?.is_empty());
  assert!(s.db.get("document").await?.is_none());
  assert!(s.db.commit(batch).await?);
  // A commit with a lost acknowledgement must not delete live originals.
  s.abort_assets(staged).await?;
  assert_eq!(s.db.get("document").await?, Some(vec![1]));
  assert_eq!(usage(&s, owner).await, (total, 0));
  assert!(s.db.scan("images/jobs/").await?.is_empty());
  let mut snapshot = Batch::default();
  let mut exported = Vec::new();
  for a in &mut originals {
    let key = plan.keys[&a.key];
    assert_ne!(a.key, key);
    a.key = key;
    let metadata = s.read(owner, key).await?.metadata;
    assert_eq!((metadata.width, metadata.height), (23, 11));
    let found = tokio::time::timeout(
      Duration::from_secs(3),
      s.archive_asset(owner, key, &mut snapshot),
    )
    .await??
    .unwrap();
    exported.push(found);
  }
  assert_eq!(exported, originals);
  assert!(s.db.commit(snapshot.clone()).await?);
  let key = exported[0].key;
  let mut other = Batch::default();
  assert!(
    s.archive_asset(Uuid::now_v7(), key, &mut other)
      .await?
      .is_none()
  );
  assert_eq!(other.checks[0].1, None);
  let m = s.read(owner, key).await?.metadata;
  s.remove(owner, key, m.revision).await?;
  assert!(!s.db.commit(snapshot).await?);
  Ok(())
}

#[tokio::test]
async fn validation_is_typed_and_side_effect_free() -> Result<()>
{
  let dir = tempfile::tempdir()?;
  let mut s = service(&dir);
  let owner = Uuid::now_v7();
  let good = asset("a", ImageFormat::Png);
  for bad in [
    Asset {
      key: Uuid::nil(),
      ..good.clone()
    },
    Asset {
      id: "../".into(),
      ..good.clone()
    },
    Asset {
      description: "x".repeat(601),
      ..good.clone()
    },
    Asset {
      display_name: "  ".into(),
      ..good.clone()
    },
    Asset {
      bytes: good.bytes.slice(..12),
      ..good.clone()
    },
  ] {
    let e = s.plan_assets(owner, &[bad]).await.unwrap_err();
    assert!(matches!(
      e.downcast_ref(),
      Some(AssetError::Invalid)
    ));
  }
  let e = s
    .plan_assets(owner, &[good.clone(), good.clone()])
    .await
    .unwrap_err();
  assert!(matches!(
    e.downcast_ref(),
    Some(AssetError::Invalid)
  ));
  s.config.max_upload_bytes = good.bytes.len() - 1;
  assert_eq!(s.max_image_bytes(), good.bytes.len() - 1);
  let e = s.plan_assets(owner, &[good]).await.unwrap_err();
  assert!(matches!(
    e.downcast_ref(),
    Some(AssetError::TooLarge)
  ));
  assert!(s.db.scan("images/").await?.is_empty());
  Ok(())
}

#[tokio::test]
async fn reuse_checks_owner_bytes_and_revision_again_at_apply()
-> Result<()> {
  let dir = tempfile::tempdir()?;
  let mut s = service(&dir);
  let owner = Uuid::now_v7();
  let other = Uuid::now_v7();
  let mut a = asset("a", ImageFormat::Png);
  let key = import(&s, owner, &a).await;
  let size = a.bytes.len() as u64;
  a.key = key;
  assert_ne!(
    s.plan_assets(other, &[a.clone()]).await?.keys[&key],
    key
  );
  a.key = Uuid::now_v7();
  a.id = "renamed".into();
  s.config.default_user_quota_bytes = size;
  let plan = s.plan_assets(owner, &[a.clone()]).await?;
  assert_eq!(plan.keys[&a.key], key);
  let used = all(&plan);
  let mut batch = Batch::default();
  assert!(
    s.stage_assets(other, &plan, &used, &mut batch)
      .await
      .is_err()
  );
  let staged =
    s.stage_assets(owner, &plan, &used, &mut batch).await?;
  assert!(batch.writes.is_empty());
  assert_eq!(usage(&s, owner).await, (size, 0));
  let path = dir
    .path()
    .join("images")
    .join(owner.to_string())
    .join(key.to_string());
  std::fs::write(&path, vec![0; size as usize])?;
  let e = s
    .stage_assets(owner, &plan, &used, &mut Batch::default())
    .await
    .unwrap_err();
  assert!(matches!(
    e.downcast_ref(),
    Some(AssetError::Conflict)
  ));
  a.key = key;
  a.id = "a".into();
  let other = s.plan_assets(owner, &[a.clone()]).await?;
  assert_ne!(other.keys[&key], key);
  assert_eq!(other.warnings.len(), 1);
  std::fs::write(path, &a.bytes)?;
  let m = s.read(owner, key).await?.metadata;
  s.update(owner, key, m.revision, m.fields).await?;
  assert!(!s.db.commit(batch).await?);
  s.abort_assets(staged).await?;
  assert!(
    s.stage_assets(owner, &plan, &used, &mut Batch::default())
      .await
      .is_err()
  );
  Ok(())
}

#[tokio::test]
async fn reserve_only_used_images_and_fence_a_failed_document_commit()
-> Result<()> {
  let dir = tempfile::tempdir()?;
  let mut s = service(&dir);
  let owner = Uuid::now_v7();
  let name = "a".repeat(32);
  let a = asset(&name, ImageFormat::Png);
  let b = asset(&name, ImageFormat::Jpeg);
  s.config.default_user_quota_bytes = a.bytes.len() as u64;
  let plan =
    s.plan_assets(owner, &[a.clone(), b.clone()]).await?;
  assert_eq!(plan.warnings.len(), 1);
  let mut batch = Batch::default();
  let e = s
    .stage_assets(owner, &plan, &all(&plan), &mut batch)
    .await
    .unwrap_err();
  assert!(matches!(e.downcast_ref(), Some(AssetError::Quota)));
  assert!(s.db.scan("images/").await?.is_empty());
  assert!(batch.writes.is_empty() && batch.checks.is_empty());

  let key = plan.keys[&a.key];
  let used = BTreeSet::from([key]);
  let staged =
    s.stage_assets(owner, &plan, &used, &mut batch).await?;
  assert_eq!(usage(&s, owner).await, (0, a.bytes.len() as u64));
  let backend = s.backend("local")?;
  assert!(backend.get(owner, key, None, false).await.is_ok());
  assert!(
    backend
      .get(owner, plan.keys[&b.key], None, false)
      .await
      .is_err()
  );
  let stale = batch.clone();
  batch.checks.push(("document".into(), Some(vec![9])));
  batch.writes.push(("document".into(), Some(vec![1])));
  assert!(!s.db.commit(batch).await?);
  s.abort_assets(staged).await?;
  assert_eq!(usage(&s, owner).await, (0, 0));
  assert!(backend.get(owner, key, None, false).await.is_err());
  assert!(s.db.get("document").await?.is_none());
  assert!(s.db.get(&id(owner, &name)).await?.is_none());
  let mut retry = Batch::default();
  let staged =
    s.stage_assets(owner, &plan, &used, &mut retry).await?;
  assert!(!s.db.commit(stale).await?);
  assert!(s.db.commit(retry).await?);
  drop(staged);
  assert_eq!(s.db.scan(&items(owner)).await?.len(), 1);
  Ok(())
}

#[tokio::test]
async fn failed_second_put_releases_all_reservations_and_preserves_other_bytes()
-> Result<()> {
  let dir = tempfile::tempdir()?;
  let s = service(&dir);
  let owner = Uuid::now_v7();
  let plan = s
    .plan_assets(
      owner,
      &[
        asset("a", ImageFormat::Gif),
        asset("b", ImageFormat::Png),
        asset("c", ImageFormat::Jpeg),
      ],
    )
    .await?;
  let used = all(&plan);
  let keys: Vec<_> = used.iter().copied().collect();
  let backend = s.backend("local")?;
  let prior = Bytes::from_static(b"existing");
  backend.put(owner, keys[1], prior.clone()).await?;
  let mut batch = Batch::default();
  assert!(
    s.stage_assets(owner, &plan, &used, &mut batch)
      .await
      .is_err()
  );
  assert!(batch.writes.is_empty() && batch.checks.is_empty());
  assert!(
    backend.get(owner, keys[0], None, false).await.is_err()
  );
  assert_eq!(
    backend.get_bytes(owner, keys[1], prior.len()).await?,
    prior
  );
  assert!(
    backend.get(owner, keys[2], None, false).await.is_err()
  );
  assert_eq!(usage(&s, owner).await, (0, 0));
  assert!(s.db.scan("images/jobs/").await?.is_empty());
  assert!(
    s.db
      .scan(&format!("images/{owner}/id/"))
      .await?
      .is_empty()
  );
  Ok(())
}

#[tokio::test]
async fn recovery_fences_an_abandoned_import() -> Result<()> {
  let dir = tempfile::tempdir()?;
  let s = service(&dir);
  let owner = Uuid::now_v7();
  let a = asset("a", ImageFormat::Png);
  let plan = s.plan_assets(owner, &[a]).await?;
  let mut batch = Batch::default();
  let staged = s
    .stage_assets(owner, &plan, &all(&plan), &mut batch)
    .await?;
  s.recover().await?;
  let mut job = staged.0.into_iter().next().unwrap();
  assert!(
    s.backend("local")?
      .get(owner, job.key, None, false)
      .await
      .is_ok()
  );
  if let Phase::Importing { deadline, .. } = &mut job.phase {
    *deadline = 0;
  }
  assert!(
    s.db
      .commit(Batch {
        checks: vec![],
        writes: vec![(
          job.path(),
          Some(serde_json::to_vec(&job)?)
        )],
      })
      .await?
  );
  s.recover().await?;
  assert!(!s.db.commit(batch).await?);
  assert!(
    s.backend("local")?
      .get(owner, job.key, None, false)
      .await
      .is_err()
  );
  assert_eq!(usage(&s, owner).await, (0, 0));
  assert!(s.db.scan("images/jobs/").await?.is_empty());
  assert!(s.db.get(&id(owner, "a")).await?.is_none());
  Ok(())
}

#[tokio::test]
async fn stale_cleanup_cannot_delete_a_retried_original()
-> Result<()> {
  let dir = tempfile::tempdir()?;
  let mut s = service(&dir);
  let owner = Uuid::now_v7();
  let a = asset("a", ImageFormat::Png);
  let size = a.bytes.len() as u64;
  let plan = s.plan_assets(owner, &[a]).await?;
  let used = all(&plan);
  let mut batch = Batch::default();
  let staged =
    s.stage_assets(owner, &plan, &used, &mut batch).await?;
  let backend = s.storage.remove("local").unwrap();
  assert!(s.abort_assets(staged).await.is_err());
  assert!(!s.db.commit(batch).await?);
  assert_eq!(usage(&s, owner).await, (0, size));
  let jobs = s.db.scan("images/jobs/").await?;
  let stale: Job = serde_json::from_slice(&jobs[0].1)?;
  assert!(matches!(stale.phase, Phase::Discarding { .. }));
  s.storage.insert("local".into(), backend);
  s.recover().await?;
  assert_eq!(usage(&s, owner).await, (0, 0));

  let mut retry = Batch::default();
  let staged =
    s.stage_assets(owner, &plan, &used, &mut retry).await?;
  s.finish_cleanup(&stale).await?;
  assert!(s.db.commit(retry).await?);
  drop(staged);
  assert!(
    s.backend("local")?
      .get(owner, stale.key, None, false)
      .await
      .is_ok()
  );
  assert_eq!(usage(&s, owner).await, (size, 0));
  Ok(())
}

#[tokio::test]
async fn conflicting_reuse_rolls_back_only_the_new_original()
-> Result<()> {
  let dir = tempfile::tempdir()?;
  let s = service(&dir);
  let owner = Uuid::now_v7();
  let name = "x".repeat(32);
  let mut a = asset(&name, ImageFormat::Png);
  let b = asset(&name, ImageFormat::Gif);
  a.key = import(&s, owner, &a).await;
  let plan =
    s.plan_assets(owner, &[a.clone(), b.clone()]).await?;
  let used = all(&plan);
  assert_eq!(used.len(), 2);
  let new = plan.keys[&b.key];
  let mut batch = Batch::default();
  let staged =
    s.stage_assets(owner, &plan, &used, &mut batch).await?;
  assert_eq!(staged.0.len(), 1);
  assert_eq!(staged.0[0].id, format!("{}-2", &name[..30]));
  let mut competing = Batch::default();
  let e = s
    .stage_assets(owner, &plan, &used, &mut competing)
    .await
    .unwrap_err();
  assert!(matches!(
    e.downcast_ref(),
    Some(AssetError::Conflict)
  ));
  assert!(
    competing.checks.is_empty() && competing.writes.is_empty()
  );
  let mut m = s.read(owner, a.key).await?.metadata;
  m.fields.display_name = "新しい名前".into();
  s.update(owner, a.key, m.revision, m.fields).await?;
  assert!(!s.db.commit(batch).await?);
  s.abort_assets(staged).await?;
  let backend = s.backend("local")?;
  assert!(backend.get(owner, a.key, None, false).await.is_ok());
  assert!(backend.get(owner, new, None, false).await.is_err());
  assert_eq!(usage(&s, owner).await, (a.bytes.len() as u64, 0));
  Ok(())
}
