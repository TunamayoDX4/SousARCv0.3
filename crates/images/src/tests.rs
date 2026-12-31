use super::*;
use axum::{
  Extension,
  body::{Body, Bytes, to_bytes},
  http::{Request, StatusCode, header},
};
use serde_json::{Value, json};
use sousarc_model::{User, external::images::ImageVariant};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use tower::ServiceExt;

#[derive(Default)]
struct Capture(std::sync::Mutex<Vec<sousarc_logging::Record>>);

impl sousarc_logging::Sink for Capture {
  fn try_submit(
    &self,
    item: sousarc_logging::Prepared,
  ) -> Result<(), sousarc_logging::EmitFailure> {
    let mut records = self.0.lock().unwrap();
    for bytes in [Some(item.full()), item.summary()]
      .into_iter()
      .flatten()
    {
      assert!(
        !bytes
          .windows(11)
          .any(|window| window == b"K09_PRIVATE")
      );
      let row =
        sousarc_logging::Record::from_line(bytes).unwrap();
      assert!(row.actor_hash.is_none());
      records.push(row);
    }
    Ok(())
  }
}

fn capture() -> (sousarc_logging::LogContext, Arc<Capture>) {
  use sousarc_logging::*;
  let sink = Arc::new(Capture::default());
  let mut settings =
    LoggingSettings::for_service(Service::Authority);
  settings.level = Level::Trace;
  let logger =
    Logger::new(Service::Authority, settings, sink.clone())
      .unwrap();
  (logger.root().unwrap(), sink)
}

#[tokio::test]
async fn logged_upload_and_cleanup_are_independent_of_the_response()
 {
  use sousarc_logging::{Code, Operation, Outcome, Stage};
  let dir = tempfile::tempdir().unwrap();
  let db = sousarc_fjall::open(&dir.path().join("db")).unwrap();
  let service = Arc::new(
    ImageConfig::default()
      .prepare(&dir.path().join("images"))
      .unwrap()
      .open(db),
  );
  let user = account();
  let owner = user.key.parse().unwrap();
  let app = service.router().layer(Extension(user));
  let data = png();
  let (ctx, sink) = capture();
  let request = upload(&data);
  let (parts, body) = request.into_parts();
  let bytes = to_bytes(body, 4096).await.unwrap();
  let make_request = || {
    let mut request = Request::post("/images")
      .body(Body::from(bytes.clone()))
      .unwrap();
    *request.headers_mut() = parts.headers.clone();
    request
  };
  let result = ctx
    .clone()
    .scope(async {
      let first =
        app.clone().oneshot(make_request()).await.unwrap();
      assert_eq!(first.status(), StatusCode::CREATED);
      let saved: Metadata = serde_json::from_slice(
        &to_bytes(first.into_body(), 4096).await.unwrap(),
      )
      .unwrap();
      let second =
        app.clone().oneshot(make_request()).await.unwrap();
      assert_eq!(second.status(), StatusCode::CREATED);
      let replay: Metadata = serde_json::from_slice(
        &to_bytes(second.into_body(), 4096).await.unwrap(),
      )
      .unwrap();
      assert_eq!(replay.key, saved.key);
      let duplicate =
        app.clone().oneshot(upload(&data)).await.unwrap();
      assert_eq!(duplicate.status(), StatusCode::CONFLICT);
      let invalid = app
        .clone()
        .oneshot(upload(b"K09_PRIVATE_invalid_image"))
        .await
        .unwrap();
      assert_eq!(
        invalid.status(),
        StatusCode::UNSUPPORTED_MEDIA_TYPE
      );
      let backend = service.backend("local").unwrap();
      let stream = backend
        .get(owner, saved.key, Some(saved.size_bytes), false)
        .await
        .unwrap();
      let wrong_size = backend
        .get_bytes(owner, saved.key, data.len() + 1)
        .await;
      assert!(wrong_size.is_err());
      let path = dir
        .path()
        .join("images")
        .join(owner.to_string())
        .join(saved.key.to_string());
      std::fs::remove_file(&path).unwrap();
      std::fs::create_dir(&path).unwrap();
      service
        .remove(owner, saved.key, saved.revision)
        .await
        .unwrap();
      assert!(matches!(
        service.read(owner, saved.key).await,
        Err(Error::NotFound)
      ));
      service.recover().await.unwrap();
      std::fs::remove_dir(&path).unwrap();
      service.recover().await.unwrap();
      service.recover().await.unwrap();
      stream
    })
    .await;
  drop(result);
  let rows = sink.0.lock().unwrap();
  let count = |op, stage| {
    rows
      .iter()
      .filter(|row| {
        row.operation == Some(op) && row.stage == Some(stage)
      })
      .count()
  };
  assert_eq!(count(Operation::ImageWrite, Stage::Commit), 2);
  assert_eq!(count(Operation::ImageWrite, Stage::Reused), 1);
  assert_eq!(count(Operation::ImageDelete, Stage::Commit), 1);
  assert_eq!(
    count(Operation::ImagesCleanup, Stage::Released),
    1
  );
  assert_eq!(
    count(Operation::ImagesRecover, Stage::Incomplete),
    1
  );
  assert_eq!(
    count(Operation::ImagesRecover, Stage::Recover),
    1
  );
  assert!(
    rows
      .iter()
      .any(|row| row.code == Some(Code::BodyInterrupted))
  );
  assert!(
    rows
      .iter()
      .any(|row| row.code == Some(Code::InvalidResponse))
  );
  assert!(
    rows.iter().any(|row| row.code == Some(Code::JobRetry))
  );
  assert!(rows.iter().any(|row| row.operation
    == Some(Operation::ImageWrite)
    && row.stage == Some(Stage::Commit)
    && row.outcome == Some(Outcome::Success)
    && row.parent_span_id == Some(ctx.span_id())
    && row.trace_id == ctx.trace_id()));
}

fn fields(id: &str) -> Fields {
  Fields {
    id: id.into(),
    display_name: "月影".into(),
    description: "説明".into(),
  }
}

fn metadata(id: &str, size: u64) -> Metadata {
  Metadata {
    key: Uuid::now_v7(),
    fields: fields(id),
    media_type: "image/png".into(),
    size_bytes: size,
    width: 1,
    height: 1,
    created_at: now(),
    revision: Uuid::now_v7(),
  }
}

#[test]
fn id_and_display_unit_boundaries() {
  let mut f = fields(&"x".repeat(32));
  f.display_name = "日".repeat(30);
  f.description = "日".repeat(300);
  assert!(f.valid());
  f.description.push('x');
  assert!(!f.valid());
  f.description.clear();
  f.display_name.push('x');
  assert!(!f.valid());
  f.display_name = "a".into();
  for id in ["", "a.b", "/", "../a", "日本語", &"x".repeat(33)]
  {
    assert!(!fields(id).valid());
  }
  assert!(fields("aZ0_-").valid());
}

async fn db_contract(db: SharedStore) {
  let dir = tempfile::tempdir().unwrap();
  let images_root = dir.path().join("images");
  let owner = Uuid::now_v7();
  let other = Uuid::now_v7();
  let config = ImageConfig(sousarc_config::ImageConfig {
    default_user_quota_bytes: 6,
    ..Default::default()
  });
  let service =
    config.prepare(&images_root).unwrap().open(db.clone());
  let a = Uuid::now_v7();
  let b = Uuid::now_v7();
  let bytes = Bytes::from_static(b"123456");
  let (first, second) = tokio::join!(
    service.register(owner, a, metadata("a", 6), bytes.clone()),
    service.register(owner, b, metadata("b", 6), bytes.clone())
  );
  let (receipt, id, token) = match (first, second) {
    (Ok(r), Err(Error::Quota)) => (r, "a", a),
    (Err(Error::Quota), Ok(r)) => (r, "b", b),
    _ => panic!("unexpected concurrent results"),
  };
  let key = receipt.key;
  assert_eq!(
    service
      .register(owner, token, metadata(id, 6), bytes.clone())
      .await
      .unwrap()
      .key,
    key
  );
  assert!(matches!(
    service
      .register(
        owner,
        token,
        metadata(id, 6),
        Bytes::from_static(b"123457")
      )
      .await,
    Err(Error::Conflict)
  ));
  assert!(matches!(
    service
      .register(
        owner,
        Uuid::now_v7(),
        metadata(id, 6),
        bytes.clone()
      )
      .await,
    Err(Error::Duplicate)
  ));
  assert!(matches!(
    service.read(other, key).await,
    Err(Error::NotFound)
  ));
  assert!(
    !check_references(
      &db,
      other,
      &BTreeSet::from([key]),
      &mut Batch::default()
    )
    .await
    .unwrap()
  );
  let edited = service
    .update(owner, key, receipt.revision, fields("new"))
    .await
    .unwrap();
  assert!(matches!(
    service.remove(owner, key, receipt.revision).await,
    Err(Error::Conflict)
  ));
  let mut pending = Batch::default();
  assert!(
    check_references(
      &db,
      owner,
      &BTreeSet::from([key]),
      &mut pending
    )
    .await
    .unwrap()
  );
  let usage = service
    .usage(owner, &mut Batch::default())
    .await
    .unwrap();
  assert_eq!((usage.used, usage.reserved), (6, 0));
  service
    .remove(owner, key, edited.revision)
    .await
    .unwrap();
  assert!(!db.commit(pending).await.unwrap());
  let new = service
    .register(owner, Uuid::now_v7(), metadata("new", 6), bytes)
    .await
    .unwrap();
  assert_ne!(new.key, key);
  assert!(matches!(
    service.read(owner, key).await,
    Err(Error::NotFound)
  ));
  assert!(db.scan("images/jobs/").await.unwrap().is_empty());
}

#[tokio::test]
async fn fjall_quota_retry_and_delete() {
  let dir = tempfile::tempdir().unwrap();
  db_contract(
    sousarc_fjall::open(&dir.path().join("db")).unwrap(),
  )
  .await;
}

#[tokio::test]
#[ignore = "requires a dedicated SOUSARC_TEST_POSTGRES_URL schema"]
async fn postgres_quota_retry_and_delete() {
  let url = std::env::var("SOUSARC_TEST_POSTGRES_URL").unwrap();
  db_contract(sousarc_postgres::open(&url).await.unwrap())
    .await;
}

fn png() -> Vec<u8> {
  let mut buf = std::io::Cursor::new(Vec::new());
  image::DynamicImage::new_rgb8(23, 11)
    .write_to(&mut buf, image::ImageFormat::Png)
    .unwrap();
  buf.into_inner()
}

fn upload(file: &[u8]) -> Request<Body> {
  let token = Uuid::now_v7().to_string();
  let mut raw = Vec::new();
  for (name, value) in [
    ("request_id", token.as_str()),
    ("id", "sample"),
    ("display_name", "名前"),
    ("description", ""),
  ] {
    raw.extend(format!("--abc\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes());
  }
  raw.extend(b"--abc\r\nContent-Disposition: form-data; name=\"file\"; filename=\"x.png\"\r\nContent-Type: image/png\r\n\r\n");
  raw.extend(file);
  raw.extend(b"\r\n--abc--\r\n");
  Request::post("/images")
    .header(
      header::CONTENT_TYPE,
      "multipart/form-data; boundary=abc",
    )
    .body(Body::from(raw))
    .unwrap()
}

fn account() -> User {
  User {
    key: Uuid::now_v7().to_string(),
    id: "test".into(),
    display_name: "user".into(),
  }
}

#[tokio::test]
async fn upload_boundaries_and_account_isolation() {
  let dir = tempfile::tempdir().unwrap();
  let db = sousarc_fjall::open(&dir.path().join("db")).unwrap();
  let data = png();
  let config = ImageConfig(sousarc_config::ImageConfig {
    max_upload_bytes: data.len(),
    ..Default::default()
  });
  let service = ImageService::start(
    db.clone(),
    config,
    &dir.path().join("images"),
  )
  .unwrap();
  let app = service.router();
  let user_account = account();
  let owner = user_account.key.parse().unwrap();
  let user = app.clone().layer(Extension(user_account));
  for (file, status) in [
    (vec![0; data.len() + 1], StatusCode::PAYLOAD_TOO_LARGE),
    (b"fake PNG".to_vec(), StatusCode::UNSUPPORTED_MEDIA_TYPE),
  ] {
    assert_eq!(
      user
        .clone()
        .oneshot(upload(&file))
        .await
        .unwrap()
        .status(),
      status
    );
  }
  let response =
    user.clone().oneshot(upload(&data)).await.unwrap();
  assert_eq!(response.status(), StatusCode::CREATED);
  let m: Value = serde_json::from_slice(
    &to_bytes(response.into_body(), 4000).await.unwrap(),
  )
  .unwrap();
  assert_eq!(m["width"], 23);
  assert_eq!(m["height"], 11);
  let get = || {
    Request::get(format!(
      "/images/{}",
      m["key"].as_str().unwrap()
    ))
    .body(Body::empty())
    .unwrap()
  };
  let other = app.layer(Extension(account()));
  assert_eq!(
    other.oneshot(get()).await.unwrap().status(),
    StatusCode::NOT_FOUND
  );
  let response = user.oneshot(get()).await.unwrap();
  assert_eq!(
    response.headers()[header::CONTENT_TYPE],
    "image/png"
  );
  assert_eq!(
    to_bytes(response.into_body(), data.len())
      .await
      .unwrap()
      .as_ref(),
    &data
  );
  let key = m["key"].as_str().unwrap().parse().unwrap();
  let mut batch = Batch::default();
  assert!(
    service.exists(owner, key, &mut batch).await.unwrap()
  );
  assert!(db.commit(batch).await.unwrap());
  let stored = service
    .read_image(
      owner,
      key,
      ImageVariant::Stored,
      &mut Batch::default(),
    )
    .await
    .unwrap();
  assert_eq!(stored.mime_type, "image/png");
  assert_eq!(stored.bytes, data);
}

#[tokio::test]
async fn document_reads_pin_catalog_and_distinguish_errors() {
  let dir = tempfile::tempdir().unwrap();
  let db = sousarc_fjall::open(&dir.path().join("db")).unwrap();
  let data = Bytes::from(png());
  let config = ImageConfig(sousarc_config::ImageConfig {
    max_upload_bytes: data.len(),
    ..Default::default()
  });
  let s = config
    .prepare(&dir.path().join("images"))
    .unwrap()
    .open(db.clone());
  let owner = Uuid::now_v7();
  let other = Uuid::now_v7();
  let m = s
    .register(
      owner,
      Uuid::now_v7(),
      metadata("sample", data.len() as u64),
      data.clone(),
    )
    .await
    .unwrap();
  let mut missing = Batch::default();
  assert!(!s.exists(other, m.key, &mut missing).await.unwrap());
  assert_eq!(
    missing.checks,
    vec![(catalog::item(other, m.key), None)]
  );
  assert!(matches!(
    s.read_image(
      other,
      m.key,
      ImageVariant::Stored,
      &mut Batch::default()
    )
    .await,
    Err(ImageReadError::NotFound)
  ));
  let mut batch = Batch::default();
  let vision = s
    .read_image(owner, m.key, ImageVariant::Vision, &mut batch)
    .await
    .unwrap();
  assert_eq!(vision.mime_type, "image/jpeg");
  assert_eq!(s.processing.available_permits(), 1);
  let clone = vision.bytes.clone();
  drop(vision);
  assert_eq!(s.processing.available_permits(), 1);
  drop(clone);
  assert_eq!(s.processing.available_permits(), 2);
  assert_eq!(
    batch.checks,
    vec![(
      catalog::item(owner, m.key),
      db.get(&catalog::item(owner, m.key)).await.unwrap()
    )]
  );
  let edited = s
    .update(owner, m.key, m.revision, fields("edited"))
    .await
    .unwrap();
  assert!(!db.commit(batch).await.unwrap());

  let mut batch = Batch::default();
  assert!(s.exists(owner, m.key, &mut batch).await.unwrap());
  // A ledger-only availability check never accesses the original.
  s.backend("local")
    .unwrap()
    .delete(owner, m.key)
    .await
    .unwrap();
  assert!(
    s.exists(owner, m.key, &mut Batch::default())
      .await
      .unwrap()
  );
  assert!(matches!(
    s.read_image(
      owner,
      m.key,
      ImageVariant::Vision,
      &mut Batch::default()
    )
    .await,
    Err(ImageReadError::NotFound)
  ));
  s.remove(owner, m.key, edited.revision).await.unwrap();
  assert!(!db.commit(batch).await.unwrap());
  assert!(
    !s.exists(owner, m.key, &mut Batch::default())
      .await
      .unwrap()
  );

  let invalid = s
    .register(
      owner,
      Uuid::now_v7(),
      metadata("invalid", 3),
      Bytes::from_static(b"bad"),
    )
    .await
    .unwrap();
  assert!(matches!(
    s.read_image(
      owner,
      invalid.key,
      ImageVariant::Vision,
      &mut Batch::default()
    )
    .await,
    Err(ImageReadError::Conversion)
  ));
  // Simulate an inconsistent object store.
  s.backend("local")
    .unwrap()
    .delete(owner, invalid.key)
    .await
    .unwrap();
  s.backend("local")
    .unwrap()
    .put(owner, invalid.key, Bytes::from_static(b"longer"))
    .await
    .unwrap();
  assert!(matches!(
    s.read_image(
      owner,
      invalid.key,
      ImageVariant::Stored,
      &mut Batch::default()
    )
    .await,
    Err(ImageReadError::Unavailable(_))
  ));
  let oversized = s
    .register(
      owner,
      Uuid::now_v7(),
      metadata("oversized", data.len() as u64 + 1),
      Bytes::from(vec![0; data.len() + 1]),
    )
    .await
    .unwrap();
  assert!(matches!(
    s.read_image(
      owner,
      oversized.key,
      ImageVariant::Stored,
      &mut Batch::default()
    )
    .await,
    Err(ImageReadError::TooLarge)
  ));
}

#[tokio::test]
#[ignore = "requires a local S3-compatible endpoint"]
async fn switching_storage_keeps_originals_readable() {
  let dir = tempfile::tempdir().unwrap();
  let db = sousarc_fjall::open(&dir.path().join("db")).unwrap();
  let images_root = dir.path().join("images");
  let endpoint =
    std::env::var("SOUSARC_TEST_S3_ENDPOINT").unwrap();
  let cfg = |active: &str| -> ImageConfig {
    serde_json::from_value(json!({
    "active_storage":active,"storages":{
      "local":{"kind":"filesystem"},
      "remote":{"kind":"s3","endpoint":endpoint,"bucket":"sousarc-test","region":"us-east-1",
        "prefix":"switch-test","access_key_env":"AWS_ACCESS_KEY_ID","secret_key_env":"AWS_SECRET_ACCESS_KEY"}
    }
  })).unwrap()
  };
  let owner = Uuid::now_v7();
  let bytes = Bytes::from(png());
  let mut saved = Vec::new();
  for active in ["local", "remote"] {
    let s = cfg(active)
      .prepare(&images_root)
      .unwrap()
      .open(db.clone());
    saved.push(
      s.register(
        owner,
        Uuid::now_v7(),
        metadata(active, bytes.len() as u64),
        bytes.clone(),
      )
      .await
      .unwrap(),
    );
  }
  let s = cfg("local").prepare(&images_root).unwrap().open(db);
  for m in saved {
    let record = s.read(owner, m.key).await.unwrap();
    assert_eq!(record.storage, m.fields.id);
    let body = s
      .backend(&record.storage)
      .unwrap()
      .get(owner, m.key, None, false)
      .await
      .unwrap();
    assert_eq!(
      to_bytes(body, bytes.len()).await.unwrap(),
      bytes
    );
    let mut batch = Batch::default();
    let original = s
      .read_image(
        owner,
        m.key,
        ImageVariant::Stored,
        &mut batch,
      )
      .await
      .unwrap();
    assert_eq!(original.bytes, bytes);
    assert_eq!(original.mime_type, "image/png");
    assert!(s.db.commit(batch).await.unwrap());
    let vision = s
      .read_image(
        owner,
        m.key,
        ImageVariant::Vision,
        &mut Batch::default(),
      )
      .await
      .unwrap();
    assert_eq!(vision.mime_type, "image/jpeg");
    s.remove(owner, m.key, m.revision).await.unwrap();
  }
}

#[tokio::test]
async fn deployed_filesystem_storages_keep_distinct_originals()
{
  let dir = tempfile::tempdir().unwrap();
  let root = dir.path().join("images");
  let owner = Uuid::now_v7();
  let key = Uuid::now_v7();

  // An image created using the omitted [images] table keeps its location
  // when a named filesystem backend is configured.
  let original = ImageConfig::default().prepare(&root).unwrap();
  original.storage["local"]
    .put(owner, key, Bytes::from_static(b"local"))
    .await
    .unwrap();
  let config: ImageConfig = serde_json::from_value(json!({
    "active_storage": "archive",
    "storages": {
      "archive": {"kind": "filesystem"},
      "backup": {"kind": "filesystem"}
    }
  }))
  .unwrap();
  let prepared = config.prepare(&root).unwrap();
  assert_eq!(prepared.config.active_storage, "archive");
  for name in ["archive", "backup"] {
    let store = &prepared.storage[name];
    store
      .put(owner, key, Bytes::from_static(name.as_bytes()))
      .await
      .unwrap();
    assert_eq!(
      std::fs::read(
        root
          .join(".storages")
          .join(format!("storage-{name}"))
          .join(owner.to_string())
          .join(key.to_string())
      )
      .unwrap(),
      name.as_bytes()
    );
  }
  assert_eq!(
    std::fs::read(
      root.join(owner.to_string()).join(key.to_string())
    )
    .unwrap(),
    b"local"
  );
  assert_eq!(
    to_bytes(
      prepared.storage["local"]
        .get(owner, key, None, false)
        .await
        .unwrap(),
      8
    )
    .await
    .unwrap(),
    Bytes::from_static(b"local")
  );
  // The explicit local configuration uses the exact same location.
  let config: ImageConfig = serde_json::from_value(json!({
    "storages": {"local": {"kind": "filesystem"}}
  }))
  .unwrap();
  let reopened = config.prepare(&root).unwrap();
  assert_eq!(
    to_bytes(
      reopened.storage["local"]
        .get(owner, key, None, false)
        .await
        .unwrap(),
      8
    )
    .await
    .unwrap(),
    Bytes::from_static(b"local")
  );
  prepared.storage["archive"]
    .delete(owner, key)
    .await
    .unwrap();
  assert!(
    prepared.storage["backup"]
      .get(owner, key, None, false)
      .await
      .is_ok()
  );
  assert!(
    reopened.storage["local"]
      .get(owner, key, None, false)
      .await
      .is_ok()
  );
}

#[test]
fn filesystem_paths_cannot_override_or_alias_deployed_storage()
{
  let dir = tempfile::tempdir().unwrap();
  let root = dir.path().join("images");
  let outside = dir.path().join("outside");
  for storage in [
    json!({"local": {"kind": "filesystem", "root": outside}}),
    json!({"local": {"kind": "filesystem", "root": "../outside"}}),
    json!({"archive": {"kind": "filesystem", "root": "../outside"}}),
    json!({"../outside": {"kind": "filesystem"}}),
    json!({"Archive": {"kind": "filesystem"}, "archive": {"kind": "filesystem"}}),
    json!({"local": {
      "kind": "s3", "endpoint": "https://example.test", "region": "test",
      "bucket": "images", "access_key_env": "IMAGE_S3_ID", "secret_key_env": "IMAGE_S3_KEY"
    }}),
  ] {
    let config: ImageConfig =
      serde_json::from_value(json!({"storages": storage}))
        .unwrap();
    assert!(config.prepare(&root).is_err());
    assert!(!outside.exists());
  }
}

#[cfg(unix)]
#[test]
fn additional_filesystem_storage_rejects_links() {
  use std::os::unix::fs::symlink;
  let dir = tempfile::tempdir().unwrap();
  let root = dir.path().join("images");
  std::fs::create_dir(&root).unwrap();
  let outside = dir.path().join("outside");
  std::fs::create_dir(&outside).unwrap();
  let extra = root.join(".storages");
  let config = || -> ImageConfig {
    serde_json::from_value(json!({
      "storages": {"archive":{"kind":"filesystem"}}
    }))
    .unwrap()
  };
  symlink(&outside, &extra).unwrap();
  assert!(config().prepare(&root).is_err());
  std::fs::remove_file(&extra).unwrap();
  std::fs::create_dir(&extra).unwrap();
  symlink(&root, extra.join("storage-archive")).unwrap();
  assert!(config().prepare(&root).is_err());
  assert!(
    std::fs::read_dir(&outside).unwrap().next().is_none()
  );
}
