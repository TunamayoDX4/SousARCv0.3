use super::*;
use axum::Extension;
use sousarc_images::{ImageConfig, ImageService};
use sousarc_model::external::images::IMAGE_NODE_BATCH;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::{
  fs,
  path::PathBuf,
  sync::{Mutex, atomic::AtomicUsize},
};

const BLOCK: &str = "AAAAAAAAAAI";
const INLINE: &str = "AAAAAAAAAAQ";
const PARAGRAPH: &str = "AAAAAAAAAAM";
const FOREIGN: &str = "AAAAAAAAAAU";
const GIF: &[u8] = b"GIF89a\x01\0\x01\0\x80\0\0\0\0\0\xff\xff\xff\x2c\0\0\0\0\x01\0\x01\0\0\x02\x02\x44\x01\0\x3b";

// Inject a concurrent write after the response is built, just before
// checking the grant. No timing assumptions or live services are needed.
struct Probe {
  inner: SharedStore,
  item: String,
  reads: AtomicUsize,
  change: Mutex<Option<Batch>>,
}

#[async_trait]
impl Store for Probe {
  async fn get(
    &self,
    key: &str,
  ) -> anyhow::Result<Option<Vec<u8>>> {
    if key == self.item {
      self.reads.fetch_add(1, Ordering::SeqCst);
    }
    self.inner.get(key).await
  }

  async fn scan(
    &self,
    prefix: &str,
  ) -> anyhow::Result<Vec<Record>> {
    self.inner.scan(prefix).await
  }

  async fn commit_before(
    &self,
    batch: Batch,
    deadline: Option<u64>,
  ) -> anyhow::Result<bool> {
    if batch.checks.iter().any(|(key, _)| key == GRANT_RECORD) {
      let change = self.change.lock().unwrap().take();
      if let Some(change) = change {
        assert!(
          batch.checks.iter().any(|(k, _)| k == &self.item)
        );
        assert!(
          batch
            .checks
            .iter()
            .any(|(k, _)| k == &Namespace::Global.revision())
        );
        assert_eq!(deadline, Some(u64::MAX));
        assert!(self.inner.commit(change).await?);
      }
    }
    self.inner.commit_before(batch, deadline).await
  }
}

struct Images {
  f: Fixture,
  app: Router,
  grant: ExternalAccess,
  probe: Arc<Probe>,
  file: PathBuf,
}

impl Images {
  async fn new() -> Self {
    let f = Fixture::new().await;
    let owner = owner_key(&f.owner).unwrap();
    let key = Uuid::now_v7();
    let foreign = Uuid::now_v7();
    let image = |kind, node, key| {
      json!({
        "type": kind, "key": node, "image_key": key,
        "viewer_enabled": true, "alt": "", "element_description": ""
      })
    };
    let doc: Document = serde_json::from_value(json!({
      "schema_version": 9,
      "doc-root": {"type":"section","anchor":"AAAAAAAAAAE",
        "heading":{"level":1,"title":"Images"}, "children":[
          image("image", BLOCK, key),
          {"type":"paragraph","key":PARAGRAPH,"children":[
            image("inline_image", INLINE, key)
          ]},
          image("image", FOREIGN, foreign)
        ]}
    }))
    .unwrap();
    let record = |owner, key| {
      let data = json!({
        "storage":"local", "metadata":{
          "key":key, "id":"asset", "display_name":"private", "description":"",
          "media_type":"image/gif", "size_bytes":GIF.len(), "width":1,
          "height":1, "created_at":1, "revision":Uuid::now_v7()
        }
      });
      (
        format!("images/{owner}/item/{key}"),
        Some(serde_json::to_vec(&data).unwrap()),
      )
    };
    let item = record(owner, key);
    let probe = Arc::new(Probe {
      inner: f.store.clone(),
      item: item.0.clone(),
      reads: AtomicUsize::new(0),
      change: Mutex::new(None),
    });
    let mut batch = Batch::default();
    batch.writes.extend([
      item,
      record(Uuid::now_v7(), foreign),
      (
        f.ns().body(id(&f.page)),
        Some(sousarc_ssdf::pack(&doc).unwrap()),
      ),
    ]);
    advance(&mut batch, f.ns());
    assert!(f.store.commit(batch).await.unwrap());
    let images = f._directory.path().join("images");
    let service = ImageService::start(
      probe.clone(),
      ImageConfig::default(),
      &images,
    )
    .unwrap();
    let dir = images.join(owner.to_string());
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join(key.to_string());
    fs::write(&file, GIF).unwrap();
    let app =
      external_read_router(probe.clone(), MAX_BYTES, None)
        .layer(Extension(service));
    let mut grant = f.grant(TargetKind::Book);
    grant.images = true;
    Self {
      f,
      app,
      grant,
      probe,
      file,
    }
  }

  async fn get(&self, node: &str, query: &str) -> Response {
    request(
      &self.app,
      Some(&self.grant),
      &format!(
        "/documents/{}/images/{node}?{query}",
        self.f.page.key
      ),
      None,
    )
    .await
  }

  async fn links(&self, input: Value) -> Response {
    request(
      &self.app,
      Some(&self.grant),
      &format!("/documents/{}/image-links", self.f.page.key),
      Some(input),
    )
    .await
  }

  async fn read(&self, links: bool) -> Response {
    if links {
      self.links(query()).await
    } else {
      self.get(BLOCK, "revision=0").await
    }
  }

  fn on_commit(&self, batch: Batch) {
    *self.probe.change.lock().unwrap() = Some(batch);
  }
}

fn query() -> Value {
  json!({"revision":"0","nodes":[INLINE, BLOCK, PARAGRAPH, FOREIGN, "missing", INLINE]})
}

#[tokio::test]
async fn links_share_probes_and_never_load_originals() {
  let images = Images::new().await;
  fs::remove_file(&images.file).unwrap();
  let links: Value =
    read_json(images.links(query()).await).await;
  assert_eq!(
    links,
    json!({"revision":"0","nodes":[INLINE,BLOCK]})
  );
  assert_eq!(images.probe.reads.load(Ordering::SeqCst), 1);
  let subset: Value = read_json(
    images
      .links(json!({"revision":"0","nodes":[BLOCK]}))
      .await,
  )
  .await;
  assert_eq!(subset, json!({"revision":"0","nodes":[BLOCK]}));
  assert_eq!(
    images
      .get(BLOCK, "revision=0&variant=stored")
      .await
      .status(),
    StatusCode::NOT_FOUND
  );
}

#[tokio::test]
async fn image_nodes_serve_only_the_requested_representation() {
  let mut images = Images::new().await;
  let stored =
    images.get(INLINE, "revision=0&variant=stored").await;
  assert_eq!(stored.status(), StatusCode::OK);
  assert_eq!(
    stored.headers()[header::CONTENT_TYPE],
    "image/gif"
  );
  assert_eq!(
    stored.headers()[header::X_CONTENT_TYPE_OPTIONS],
    "nosniff"
  );
  assert_eq!(
    stored.headers()[header::CONTENT_LENGTH],
    GIF.len().to_string()
  );
  assert_eq!(
    to_bytes(stored.into_body(), MAX_BYTES)
      .await
      .unwrap()
      .as_ref(),
    GIF
  );

  images.grant = images.f.grant(TargetKind::Workshop);
  images.grant.images = true;
  let vision = images.get(BLOCK, "revision=0").await;
  assert_eq!(vision.status(), StatusCode::OK);
  assert_eq!(
    vision.headers()[header::CONTENT_TYPE],
    "image/jpeg"
  );
  let bytes =
    to_bytes(vision.into_body(), MAX_BYTES).await.unwrap();
  assert!(bytes.starts_with(b"\xff\xd8"));
  for node in [
    PARAGRAPH,
    FOREIGN,
    "AAAAAAAAAAY",
    "AAAAAAAAAAJ",
    &Uuid::now_v7().to_string(),
  ] {
    assert_eq!(
      images.get(node, "revision=0").await.status(),
      StatusCode::NOT_FOUND
    );
  }
}

#[tokio::test]
async fn permission_checks_precede_revision_conflicts() {
  let mut images = Images::new().await;
  let mut other = images.f.grant(TargetKind::Book);
  other.images = true;
  other.target.as_mut().unwrap().key =
    images.f.peer.key.clone();
  let mut outside = images.f.grant(TargetKind::Workshop);
  outside.images = true;
  outside.target.as_mut().unwrap().key =
    images.f.other_workshop.clone();
  for grant in [
    other,
    outside,
    images.f.grant(TargetKind::Book),
    ExternalAccess {
      read: false,
      ..images.grant.clone()
    },
    ExternalAccess {
      target: None,
      ..images.grant.clone()
    },
    ExternalAccess {
      user: user(),
      ..images.grant.clone()
    },
  ] {
    images.grant = grant;
    assert_eq!(
      images.get(BLOCK, "revision=1").await.status(),
      StatusCode::NOT_FOUND
    );
    assert_eq!(
      images
        .links(json!({"revision":"1","nodes":[BLOCK]}))
        .await
        .status(),
      StatusCode::NOT_FOUND
    );
  }
  assert_eq!(images.probe.reads.load(Ordering::SeqCst), 0);
  images.grant.expires_at = 0;
  assert_unauthorized(images.get(BLOCK, "revision=0").await)
    .await;
}

#[tokio::test]
async fn strict_image_arguments_and_limits() {
  let images = Images::new().await;
  for query in [
    "",
    "revision=0&revision=0",
    "revision=0&variant=original",
    "revision=0&extra=1",
  ] {
    assert_eq!(
      images.get(BLOCK, query).await.status(),
      StatusCode::BAD_REQUEST
    );
  }
  for revision in ["01", "+1", "18446744073709551616", ""] {
    assert_eq!(
      images
        .get(BLOCK, &format!("revision={revision}"))
        .await
        .status(),
      StatusCode::BAD_REQUEST
    );
    assert_eq!(
      images
        .links(json!({"revision":revision,"nodes":[INLINE]}))
        .await
        .status(),
      StatusCode::BAD_REQUEST
    );
  }
  for input in [
    json!({"revision":"0","nodes":vec![BLOCK; IMAGE_NODE_BATCH + 1]}),
    json!({"revision":"0","nodes":["a".repeat(128*1024)]}),
  ] {
    assert_eq!(
      images.links(input).await.status(),
      StatusCode::PAYLOAD_TOO_LARGE
    );
  }
  let full = json!({"revision":"0","nodes":vec![BLOCK; IMAGE_NODE_BATCH]});
  assert_eq!(images.links(full).await.status(), StatusCode::OK);
}

#[tokio::test]
async fn original_and_conversion_failures_are_distinct() {
  let images = Images::new().await;
  fs::write(&images.file, vec![0; GIF.len()]).unwrap();
  assert_eq!(
    images.get(BLOCK, "revision=0").await.status(),
    StatusCode::UNPROCESSABLE_ENTITY
  );
  fs::write(&images.file, b"wrong size").unwrap();
  assert_eq!(
    images
      .get(BLOCK, "revision=0&variant=stored")
      .await
      .status(),
    StatusCode::SERVICE_UNAVAILABLE
  );
}

#[tokio::test]
async fn stored_read_rejects_excess_size_and_invalid_mime() {
  let images = Images::new().await;
  let item = &images.probe.item;
  let raw = images.f.store.get(item).await.unwrap().unwrap();
  for (name, value, expected) in [
    (
      "size_bytes",
      json!(u64::MAX),
      StatusCode::PAYLOAD_TOO_LARGE,
    ),
    (
      "media_type",
      json!("text/html"),
      StatusCode::SERVICE_UNAVAILABLE,
    ),
  ] {
    let mut record: Value =
      serde_json::from_slice(&raw).unwrap();
    record["metadata"][name] = value;
    let mut change = Batch::default();
    change.writes.push((
      item.clone(),
      Some(serde_json::to_vec(&record).unwrap()),
    ));
    assert!(images.f.store.commit(change).await.unwrap());
    let response =
      images.get(BLOCK, "revision=0&variant=stored").await;
    assert_eq!(response.status(), expected);
  }
}

#[tokio::test]
async fn a_move_out_of_scope_invalidates_the_image() {
  let images = Images::new().await;
  let f = &images.f;
  let mut moved = f.page.clone();
  moved.parent = Some(f.peer.key.clone());
  let mut change = Batch::default();
  put_entry(&mut change, f.ns(), &moved);
  advance(&mut change, f.ns());
  images.on_commit(change);
  assert_eq!(
    images.get(BLOCK, "revision=0").await.status(),
    StatusCode::NOT_FOUND
  );
  assert_eq!(
    images.links(query()).await.status(),
    StatusCode::NOT_FOUND
  );
}

#[tokio::test]
async fn catalog_changes_invalidate_hits_and_misses() {
  let images = Images::new().await;
  let item = images.probe.item.clone();
  let raw = images.f.store.get(&item).await.unwrap().unwrap();
  images.on_commit(Batch {
    writes: vec![(item.clone(), None)],
    ..Batch::default()
  });
  assert_eq!(
    images
      .get(BLOCK, "revision=0&variant=stored")
      .await
      .status(),
    StatusCode::NOT_FOUND
  );
  let links: Value =
    read_json(images.links(query()).await).await;
  assert_eq!(links, json!({"revision":"0","nodes":[]}));
  images.on_commit(Batch {
    writes: vec![(item, Some(raw))],
    ..Batch::default()
  });
  let links: Value =
    read_json(images.links(query()).await).await;
  assert_eq!(
    links,
    json!({"revision":"0","nodes":[INLINE,BLOCK]})
  );
}

#[tokio::test]
async fn changed_revision_and_revocation_discard_results() {
  for links in [false, true] {
    let images = Images::new().await;
    let f = &images.f;
    let mut update = Batch::default();
    let working = WorkingEntry {
      row: entry_row(&f.page),
      version: WorkingVersion {
        revision: 1,
        has_working_body: true,
      },
    };
    update.writes.extend([
      (
        f.ns().working_entry(id(&f.page)),
        Some(encode(&working).unwrap()),
      ),
      (
        f.ns().working_body(id(&f.page)),
        Some(
          sousarc_ssdf::pack(&body(&f.page, "removed"))
            .unwrap(),
        ),
      ),
    ]);
    advance(&mut update, f.ns());
    images.on_commit(update);
    let response = images.read(links).await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    let bytes =
      to_bytes(response.into_body(), 256).await.unwrap();
    assert_eq!(
      serde_json::from_slice::<Value>(&bytes).unwrap(),
      json!({"error":"revision_conflict"})
    );
    assert_eq!(
      images.get(BLOCK, "revision=1").await.status(),
      StatusCode::NOT_FOUND
    );

    let images = Images::new().await;
    images.on_commit(Batch {
      writes: vec![(GRANT_RECORD.into(), None)],
      ..Batch::default()
    });
    assert_unauthorized(images.read(links).await).await;
  }
}
