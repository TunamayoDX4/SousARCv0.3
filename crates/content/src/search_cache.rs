//! Private Book projections. The authority approves every hit, including its generation.
use axum::{
  body::Bytes,
  http::{HeaderMap, header},
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
  collections::VecDeque,
  sync::{Arc, Mutex},
  time::{Duration, Instant},
};
use uuid::Uuid;

pub(super) const MAX_SNAPSHOT: u64 = 8 * 1024 * 1024;
const CACHE_BYTES: usize = 32 * 1024 * 1024;
const RETENTION: Duration = Duration::from_secs(120);

#[derive(Clone, Eq, PartialEq)]
pub(super) struct Key {
  pub book: Uuid,
  session: [u8; 32],
}

impl Key {
  pub fn for_snapshot(
    path: &str,
    headers: &HeaderMap,
  ) -> Option<Self> {
    let book = path
      .strip_prefix("/api/v1/search/books/")?
      .strip_suffix("/snapshot")?
      .parse()
      .ok()?;
    let cookies = headers.get_all(header::COOKIE);
    let mut values = cookies.iter();
    let cookie = values.next()?;
    if values.next().is_some() {
      return None;
    }
    Some(Self {
      book,
      session: Sha256::digest(cookie.as_bytes()).into(),
    })
  }
}

#[derive(Clone, Deserialize)]
pub(super) struct Version {
  pub revision: String,
}

#[derive(Clone)]
pub(super) struct Snapshot {
  pub revision: String,
  pub bytes: Bytes,
}

#[derive(Clone, Default)]
pub(super) struct SnapshotCache(
  Arc<Mutex<VecDeque<(Key, Instant, Snapshot)>>>,
);

impl SnapshotCache {
  pub fn lookup(&self, key: &Key) -> Option<Snapshot> {
    self
      .0
      .lock()
      .unwrap()
      .iter()
      .find(|(candidate, created, _)| {
        candidate == key && created.elapsed() < RETENTION
      })
      .map(|(_, _, snapshot)| snapshot.clone())
  }

  pub fn remove(&self, key: &Key) {
    self
      .0
      .lock()
      .unwrap()
      .retain(|(candidate, _, _)| candidate != key);
  }

  pub fn insert(&self, key: Key, bytes: Bytes) {
    if bytes.len() as u64 > MAX_SNAPSHOT {
      return;
    }
    let Ok(version) = serde_json::from_slice::<Version>(&bytes)
    else {
      crate::operations::cache(
        sousarc_logging::Operation::SearchSnapshot,
        sousarc_logging::Stage::Decode,
      );
      return;
    };
    let mut entries = self.0.lock().unwrap();
    entries.retain(|(candidate, created, _)| {
      candidate != &key && created.elapsed() < RETENTION
    });
    let mut total = bytes.len()
      + entries
        .iter()
        .map(|(_, _, s)| s.bytes.len())
        .sum::<usize>();
    while total > CACHE_BYTES || entries.len() >= 64 {
      if let Some((_, _, old)) = entries.pop_front() {
        total -= old.bytes.len();
      }
    }
    entries.push_back((
      key,
      Instant::now(),
      Snapshot {
        revision: version.revision,
        bytes,
      },
    ));
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{Upstream, proxy};
  use axum::{
    Json, Router,
    body::{Body, to_bytes},
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
  };
  use sousarc_test_assertions::{
    assert_eq_redacted as assert_eq,
    assert_ne_redacted as assert_ne,
  };
  use std::sync::atomic::{AtomicUsize, Ordering};

  #[derive(Clone, Default)]
  struct Authority {
    generation: Arc<AtomicUsize>,
    reads: Arc<AtomicUsize>,
  }
  fn generation(
    state: &Authority,
    headers: &HeaderMap,
  ) -> Result<usize, StatusCode> {
    if headers
      .get(header::COOKIE)
      .is_none_or(|value| value != "session=owner")
    {
      return Err(StatusCode::UNAUTHORIZED);
    }
    let g = state.generation.load(Ordering::SeqCst);
    if g == 0 {
      return Err(StatusCode::NOT_FOUND);
    }
    Ok(g)
  }
  async fn version(
    State(a): State<Authority>,
    headers: HeaderMap,
  ) -> Response {
    generation(&a, &headers)
      .map(|g| {
        Json(serde_json::json!({"revision":g.to_string()}))
      })
      .into_response()
  }
  async fn snapshot(
    State(a): State<Authority>,
    headers: HeaderMap,
  ) -> Response {
    generation(&a,&headers).map(|g|{
      a.reads.fetch_add(1,Ordering::SeqCst);
      Json(serde_json::json!({"revision":g.to_string(),"documents":[g]}))
    }).into_response()
  }
  async fn read(
    up: &Upstream,
    cookie: &str,
  ) -> (StatusCode, Bytes) {
    let req=Request::builder().uri("/api/v1/search/books/018eeff1-39c3-7001-aaf2-03cd27945b02/snapshot").header(header::COOKIE,cookie).body(Body::empty()).unwrap();
    let reply = proxy(State(up.clone()), req).await;
    (
      reply.status(),
      to_bytes(reply.into_body(), 2048).await.unwrap(),
    )
  }
  #[tokio::test]
  async fn each_cache_hit_requires_current_authority_version() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
      .await
      .unwrap();
    let origin =
      format!("http://{}", listener.local_addr().unwrap());
    let a = Authority::default();
    a.generation.store(1, Ordering::SeqCst);
    let app = Router::new()
      .route(
        "/api/v1/search/books/{key}/revision",
        get(version),
      )
      .route(
        "/api/v1/search/books/{key}/snapshot",
        get(snapshot),
      )
      .with_state(a.clone());
    let server = tokio::spawn(async move {
      axum::serve(listener, app).await.unwrap()
    });
    let up = Upstream {
      origin,
      public_path: Default::default(),
      client: reqwest::Client::builder()
        .no_proxy()
        .build()
        .unwrap(),
      document_limit: 2048,
      image_request_limit: 2048,
      max_relation_hops:
        sousarc_model::external::default_max_relation_hops(),
      snapshots: SnapshotCache::default(),
      dictionary: None,
      handles: crate::external::HandleStore::temporary(),
    };
    let (ok, first) = read(&up, "session=owner").await;
    assert_eq!(ok, StatusCode::OK);
    assert_eq!(read(&up, "session=owner").await.1, first);
    assert_eq!(a.reads.load(Ordering::SeqCst), 1);
    assert_eq!(
      read(&up, "session=outsider").await.0,
      StatusCode::UNAUTHORIZED
    );
    a.generation.store(2, Ordering::SeqCst);
    assert_ne!(read(&up, "session=owner").await.1, first);
    assert_eq!(a.reads.load(Ordering::SeqCst), 2);
    a.generation.store(0, Ordering::SeqCst);
    assert_eq!(
      read(&up, "session=owner").await.0,
      StatusCode::NOT_FOUND
    );
    a.generation.store(3, Ordering::SeqCst);
    assert_eq!(
      read(&up, "session=owner").await.0,
      StatusCode::OK
    );
    server.abort();
    server.await.unwrap_err();
    assert_eq!(
      read(&up, "session=owner").await.0,
      StatusCode::BAD_GATEWAY
    );
  }
}
