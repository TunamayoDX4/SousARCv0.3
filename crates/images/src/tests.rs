use super::*;
use axum::{
  Extension,
  body::{Body, Bytes, to_bytes},
  http::{Request, StatusCode, header},
};
use serde_json::{Value, json};
use sousarc_model::User;
use tower::ServiceExt;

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
  let file = dir.path().join("authority.toml");
  let owner = Uuid::now_v7();
  let other = Uuid::now_v7();
  let config = ImageConfig {
    default_user_quota_bytes: 6,
    ..Default::default()
  };
  let service =
    Service::open(db.clone(), config, &file).unwrap();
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
    other => panic!("unexpected concurrent results {other:?}"),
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
  let config = ImageConfig {
    max_upload_bytes: data.len(),
    ..Default::default()
  };
  let app = router(db, config, &dir.path().join("config.toml"))
    .unwrap();
  let user = app.clone().layer(Extension(account()));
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
}

#[tokio::test]
#[ignore = "requires a local S3-compatible endpoint"]
async fn switching_storage_keeps_originals_readable() {
  let dir = tempfile::tempdir().unwrap();
  let db = sousarc_fjall::open(&dir.path().join("db")).unwrap();
  let file = dir.path().join("images.toml");
  let endpoint =
    std::env::var("SOUSARC_TEST_S3_ENDPOINT").unwrap();
  let cfg = |active: &str| {
    serde_json::from_value(json!({
    "active_storage":active,"storages":{
      "local":{"kind":"filesystem","root":"resources/images"},
      "remote":{"kind":"s3","endpoint":endpoint,"bucket":"sousarc-test","region":"us-east-1",
        "prefix":"switch-test","access_key_env":"AWS_ACCESS_KEY_ID","secret_key_env":"AWS_SECRET_ACCESS_KEY"}
    }
  })).unwrap()
  };
  let owner = Uuid::now_v7();
  let bytes = Bytes::from(png());
  let mut saved = Vec::new();
  for active in ["local", "remote"] {
    let s =
      Service::open(db.clone(), cfg(active), &file).unwrap();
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
  let s = Service::open(db, cfg("local"), &file).unwrap();
  for m in saved {
    let record = s.read(owner, m.key).await.unwrap();
    assert_eq!(record.storage, m.fields.id);
    let body = s
      .backend(&record.storage)
      .unwrap()
      .get(owner, m.key)
      .await
      .unwrap();
    assert_eq!(
      to_bytes(body, bytes.len()).await.unwrap(),
      bytes
    );
    s.remove(owner, m.key, m.revision).await.unwrap();
  }
}
