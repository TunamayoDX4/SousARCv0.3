use axum::body::to_bytes;
use serde_json::json;

use super::*;

#[test]
fn storage_config_uses_tagged_filesystem_and_s3_settings() {
  let filesystem =
    serde_json::from_value::<StorageConfig>(json!({
      "kind": "filesystem", "root": "resources/images"
    }))
    .unwrap();
  assert!(
    matches!(filesystem, StorageConfig::Filesystem { root } if root == Path::new("resources/images"))
  );

  let s3 = serde_json::from_value::<StorageConfig>(json!({
    "kind": "s3", "endpoint": "https://s3.example.com", "region": "local",
    "bucket": "images", "prefix": "private/originals", "access_key_env": "IMAGE_S3_ID",
    "secret_key_env": "IMAGE_S3_KEY"
  })).unwrap();
  assert!(
    matches!(s3, StorageConfig::S3 { prefix, access_key_env, secret_key_env, .. }
    if prefix == "private/originals" && access_key_env == "IMAGE_S3_ID" && secret_key_env == "IMAGE_S3_KEY")
  );
  assert!(
    serde_json::from_value::<StorageConfig>(
      json!({ "kind": "local", "root": "images" })
    )
    .is_err()
  );
  let error =
    credential("INVALID=ENVIRONMENT=VARIABLE").unwrap_err();
  assert!(
    error
      .to_string()
      .contains("INVALID=ENVIRONMENT=VARIABLE")
  );
}

#[test]
fn http_endpoints_require_loopback_hosts() {
  for endpoint in [
    "http://127.0.0.1:9000",
    "http://127.2.3.4",
    "http://[::1]:9000",
    "http://localhost:9000/s3",
  ] {
    assert!(validate_endpoint(endpoint).unwrap(), "{endpoint}");
  }
  assert!(
    !validate_endpoint("https://s3.example.com").unwrap()
  );

  for endpoint in [
    "http://0.0.0.0:9000",
    "http://192.168.0.1",
    "http://localhost.example.com",
    "http://[::2]",
    "http://127.0.0.1@evil.example",
    "http://evil.example@127.0.0.1",
    "https://127.0.0.1/a?b=1",
    "https://127.0.0.1/a#b",
    "https://127.0.0.1:99999",
    "file:///tmp/images",
    "s3.example.com",
  ] {
    assert!(validate_endpoint(endpoint).is_err(), "{endpoint}");
  }
}

#[tokio::test]
async fn filesystem_persists_original_bytes_and_isolates_owners()
 {
  let dir = tempfile::tempdir().unwrap();
  let config_file = dir.path().join("settings/authority.toml");
  let config = StorageConfig::Filesystem {
    root: "resources/images".into(),
  };
  let store = Storage::open(&config, &config_file).unwrap();
  let owner = Uuid::now_v7();
  let other = Uuid::now_v7();
  let key = Uuid::now_v7();
  let original =
    Bytes::from_static(b"original\x00image\xffbytes");

  store.put(owner, key, original.clone()).await.unwrap();
  let path = dir
    .path()
    .join("settings/resources/images")
    .join(owner.to_string())
    .join(key.to_string());
  assert_eq!(std::fs::read(&path).unwrap(), original);
  store.delete(other, key).await.unwrap();
  assert!(store.get(other, key).await.is_err());
  store
    .put(other, key, Bytes::from_static(b"other image"))
    .await
    .unwrap();
  let error = store
    .put(owner, key, Bytes::from_static(b"replacement"))
    .await
    .unwrap_err();
  assert!(matches!(
    error.downcast_ref::<object_store::Error>(),
    Some(object_store::Error::AlreadyExists { .. })
  ));

  let store = Storage::open(&config, &config_file).unwrap();
  let body = store.get(owner, key).await.unwrap();
  assert_eq!(
    to_bytes(body, original.len()).await.unwrap(),
    original
  );
  store.delete(owner, key).await.unwrap();
  store.delete(owner, key).await.unwrap();
  assert!(!path.exists());
  assert!(store.get(owner, key).await.is_err());
  assert!(store.get(other, key).await.is_ok());
}

#[tokio::test]
async fn concurrent_filesystem_puts_have_one_winner() {
  let dir = tempfile::tempdir().unwrap();
  let config = StorageConfig::Filesystem {
    root: dir.path().join("originals"),
  };
  let store =
    Storage::open(&config, Path::new("elsewhere/config.toml"))
      .unwrap();
  let owner = Uuid::now_v7();
  let key = Uuid::now_v7();
  let first = Bytes::from_static(b"first");
  let second = Bytes::from_static(b"second");

  let (a, b) = tokio::join!(
    store.put(owner, key, first.clone()),
    store.put(owner, key, second.clone())
  );
  assert_ne!(a.is_ok(), b.is_ok());
  let stored =
    to_bytes(store.get(owner, key).await.unwrap(), 6)
      .await
      .unwrap();
  assert_eq!(stored, if a.is_ok() { first } else { second });
}
