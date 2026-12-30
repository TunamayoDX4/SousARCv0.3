//! Backend-independent scenarios. Each run uses its own empty store.
use super::{DocumentEvent, DocumentHooks, EventType};
use anyhow::{Result, bail};
use async_trait::async_trait;
use sousarc_model::Kind;
use sousarc_store::{Batch, Record, SharedStore, Store};
use std::{
  sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
  },
  time::Duration,
};
use tokio::{
  sync::{Notify, Semaphore, mpsc},
  time::{Instant, sleep, timeout},
};
use uuid::Uuid;

pub(in crate::hooks) fn event(
  document: &str,
  revision: u64,
) -> DocumentEvent {
  DocumentEvent {
    event_id: Uuid::now_v7().to_string(),
    request_id: Uuid::now_v7().to_string(),
    owner: "test/owner".into(),
    workshop: "test/shop".into(),
    document: document.into(),
    parent: Some("parent".into()),
    kind: Kind::Page,
    revision,
    event_type: if revision == 1 {
      EventType::PageCreated
    } else {
      EventType::DocumentUpdated
    },
  }
}

pub(in crate::hooks) fn document_batch(
  hooks: &DocumentHooks,
  event: &DocumentEvent,
) -> Result<Batch> {
  let key = format!("fixture/doc/{}", event.document);
  let mut batch = Batch {
    checks: vec![(
      key.clone(),
      (event.revision > 1)
        .then(|| (event.revision - 1).to_be_bytes().to_vec()),
    )],
    writes: vec![(
      key,
      Some(event.revision.to_be_bytes().to_vec()),
    )],
  };
  hooks.enqueue(&mut batch, event)?;
  Ok(batch)
}

pub(super) async fn wait_empty(
  store: &SharedStore,
  prefix: &str,
) -> Result<()> {
  while !store.scan(prefix).await?.is_empty() {
    sleep(Duration::from_millis(20)).await;
  }
  Ok(())
}

pub async fn competing_consumers(
  writer: SharedStore,
  peer: SharedStore,
) -> Result<()> {
  timeout(Duration::from_secs(50), async {
    let name = "a/文書";
    let mut hooks = DocumentHooks::default();
    let (seen, mut deliveries) = mpsc::unbounded_channel();
    let attempts = Arc::new(AtomicUsize::new(0));
    let gate = Arc::new(Semaphore::new(0));
    let hold = gate.clone();
    hooks.register("slow/worker", move |event| {
      let (seen, attempts, hold) =
        (seen.clone(), attempts.clone(), hold.clone());
      async move {
        seen.send((event.clone(), Instant::now()))?;
        if event.document == name && event.revision == 1 {
          if attempts.fetch_add(1, Ordering::SeqCst) == 0 {
            bail!("first attempt fails");
          }
          hold.acquire().await?.forget();
        }
        Ok(())
      }
    })?;
    let (audit, mut audited) = mpsc::unbounded_channel();
    hooks.register("audit", move |event| {
      let result = audit.send(event);
      async move {
        result?;
        Ok(())
      }
    })?;
    let events: Vec<_> =
      (1..=18).map(|r| event(name, r)).collect();
    // Failed document CAS must leave neither metadata nor notifications.
    assert!(
      !writer
        .commit(document_batch(&hooks, &events[1])?)
        .await?
    );
    assert!(peer.scan("").await?.is_empty());
    for e in &events {
      assert!(writer.commit(document_batch(&hooks, e)?).await?);
    }

    let first = hooks.spawn(writer.clone());
    let second = hooks.spawn(peer.clone());
    let (failed, started) = deliveries.recv().await.unwrap();
    let (retried, retry_time) =
      deliveries.recv().await.unwrap();
    assert_eq!((&failed, &retried), (&events[0], &events[0]));
    assert!(
      retry_time.duration_since(started)
        >= Duration::from_millis(990)
    );
    // Both a different subscriber on this document and a different
    // document on the blocked subscriber must finish independently.
    for expected in &events {
      assert_eq!(audited.recv().await.as_ref(), Some(expected));
    }
    let other = event("a", 1);
    assert!(
      peer.commit(document_batch(&hooks, &other)?).await?
    );
    assert_eq!(audited.recv().await.as_ref(), Some(&other));
    assert_eq!(deliveries.recv().await.unwrap().0, other);
    // Keep the effect open beyond the initial 15-second lease. A peer
    // must neither start a duplicate nor advance to the next revision.
    assert!(
      timeout(Duration::from_secs(17), deliveries.recv())
        .await
        .is_err()
    );
    gate.add_permits(1);
    for expected in &events[1..] {
      assert_eq!(&deliveries.recv().await.unwrap().0, expected);
    }
    wait_empty(&writer, "documents/hooks/").await?;
    // A replay rejected by the authoritative revision check stays silent
    // even after the last queue record has been removed.
    assert!(
      !peer.commit(document_batch(&hooks, &events[0])?).await?
    );
    assert!(writer.scan("documents/hooks/").await?.is_empty());
    assert!(
      deliveries.try_recv().is_err()
        && audited.try_recv().is_err()
    );
    first.abort();
    second.abort();
    Ok(())
  })
  .await?
}

/// Suspend one kind of write, forwarding other operations to the backend.
struct PausedWrite {
  inner: SharedStore,
  pause: Box<dyn Fn(&Batch) -> bool + Send + Sync>,
  attempted: Arc<Notify>,
}

#[async_trait]
impl Store for PausedWrite {
  async fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
    self.inner.get(key).await
  }
  async fn scan(&self, prefix: &str) -> Result<Vec<Record>> {
    self.inner.scan(prefix).await
  }
  async fn commit_before(
    &self,
    batch: Batch,
    deadline: Option<u64>,
  ) -> Result<bool> {
    if (self.pause)(&batch) {
      self.attempted.notify_one();
      return std::future::pending().await;
    }
    self.inner.commit_before(batch, deadline).await
  }
}

fn subscribers(
  tx: mpsc::UnboundedSender<(&'static str, DocumentEvent)>,
) -> Result<DocumentHooks> {
  let mut hooks = DocumentHooks::default();
  for id in ["alpha", "bravo"] {
    let tx = tx.clone();
    hooks.register(id, move |event| {
      let effect = tx.send((id, event));
      async move {
        effect?;
        Ok(())
      }
    })?;
  }
  Ok(hooks)
}

pub async fn restart<
  F: Future<Output = Result<SharedStore>>,
>(
  open: impl Fn() -> F,
) -> Result<()> {
  timeout(Duration::from_secs(45), async {
    let e = event("after/restart", 1);
    let (tx, mut effects) = mpsc::unbounded_channel();
    let (interrupted, acknowledged) = {
      let store = open().await?;
      let hooks = subscribers(tx.clone())?;
      let batch = document_batch(&hooks, &e)?;
      let keys = batch
        .writes
        .iter()
        .skip(1)
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();
      assert_eq!(keys.len(), 2);
      assert!(store.commit(batch).await?);
      (keys[0].clone(), keys[1].clone())
    };
    // Reopen after the authoritative write, with a fresh registry.
    {
      let store = open().await?;
      assert_eq!(
        store.get("fixture/doc/after/restart").await?,
        Some(1u64.to_be_bytes().to_vec())
      );
      let attempted = Arc::new(Notify::new());
      let key = interrupted.clone();
      let gate = Arc::new(PausedWrite {
        inner: store.clone(),
        pause: Box::new(move |batch| {
          batch
            .writes
            .iter()
            .any(|(k, v)| k == &key && v.is_none())
        }),
        attempted: attempted.clone(),
      });
      let weak = Arc::downgrade(&gate);
      let worker = subscribers(tx.clone())?.spawn(gate);
      attempted.notified().await;
      wait_empty(&store, &acknowledged).await?;
      let mut delivered = vec![
        effects.recv().await.unwrap(),
        effects.recv().await.unwrap(),
      ];
      delivered.sort_by_key(|(id, _)| *id);
      assert_eq!(
        delivered,
        [("alpha", e.clone()), ("bravo", e.clone())]
      );
      assert!(store.get(&interrupted).await?.is_some());
      worker.abort();
      assert!(worker.await.unwrap_err().is_cancelled());
      while weak.upgrade().is_some() {
        tokio::task::yield_now().await;
      }
    }
    // The abandoned claim is retried with the same event ID. The
    // subscriber whose delete committed before shutdown stays silent.
    let store = open().await?;
    let worker = subscribers(tx)?.spawn(store.clone());
    assert_eq!(effects.recv().await.unwrap(), ("alpha", e));
    wait_empty(&store, "documents/hooks/").await?;
    assert!(effects.try_recv().is_err());
    worker.abort();
    Ok(())
  })
  .await?
}

pub async fn stalled_renewal(
  store: SharedStore,
  peer: SharedStore,
) -> Result<()> {
  timeout(Duration::from_secs(35), async {
    let exclusive = Arc::new(Semaphore::new(1));
    let hold = exclusive.clone();
    let mut initial = DocumentHooks::default();
    initial.register("renewal", move |_| {
      let hold = hold.clone();
      async move {
        let _permit = hold.acquire().await?;
        std::future::pending().await
      }
    })?;
    let e = event("stalled/renewal", 1);
    assert!(store.commit(document_batch(&initial, &e)?).await?);
    let attempted = Arc::new(Notify::new());
    let writes = AtomicUsize::new(0);
    let stalled = initial.spawn(Arc::new(PausedWrite {
      inner: store.clone(),
      // Allow the initial claim. Its renewal never receives a reply.
      pause: Box::new(move |_| {
        writes.fetch_add(1, Ordering::SeqCst) > 0
      }),
      attempted: attempted.clone(),
    }));
    attempted.notified().await;
    assert_eq!(exclusive.available_permits(), 0);
    let mut recovered = DocumentHooks::default();
    let (result, mut effects) = mpsc::unbounded_channel();
    recovered.register("renewal", move |event| {
      let result =
        result.send((event, exclusive.try_acquire().is_ok()));
      async move {
        result?;
        Ok(())
      }
    })?;
    let worker = recovered.spawn(peer);
    assert_eq!(
      effects.recv().await.unwrap(),
      (e, true),
      "old callback must drop before takeover"
    );
    wait_empty(&store, "documents/hooks/").await?;
    stalled.abort();
    worker.abort();
    Ok(())
  })
  .await?
}
