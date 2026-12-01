//! Durable, at-least-once notifications for committed document revisions.
//!
//! Configure the same stable subscribers on each authority before cloning
//! the registry for the writer and the delivery worker. The writer must
//! serialize revisions and deduplicate requests in the batch passed to
//! `enqueue`. A newly registered subscriber receives subsequent commits.

use std::{
  collections::BTreeMap, future::Future, pin::Pin, sync::Arc,
};

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use sousarc_model::Kind;
use sousarc_store::{Batch, SharedStore};
use tokio::task::JoinHandle;

use crate::catalog::encode;

mod delivery;
#[cfg(test)]
mod tests;

#[derive(
  Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize,
)]
pub enum EventType {
  PageCreated,
  DocumentUpdated,
}

#[derive(
  Clone, Debug, Eq, PartialEq, Serialize, Deserialize,
)]
pub struct DocumentEvent {
  pub event_id: String,
  pub request_id: String,
  pub owner: String,
  pub workshop: String,
  pub document: String,
  pub parent: Option<String>,
  pub kind: Kind,
  pub revision: u64,
  pub event_type: EventType,
}

type Response =
  Pin<Box<dyn Future<Output = Result<()>> + Send>>;
type Handler =
  Arc<dyn Fn(DocumentEvent) -> Response + Send + Sync>;

#[derive(Clone, Default)]
pub struct DocumentHooks {
  subscribers: BTreeMap<String, Handler>,
}

impl DocumentHooks {
  /// The built-in consumer logs only identifiers.
  pub fn standard() -> Self {
    let mut hooks = Self::default();
    hooks.register("sousarc.trace.v1", |event| async move {
      tracing::info!(
        event_id = %event.event_id, request_id = %event.request_id,
        owner = %event.owner, workshop = %event.workshop,
        document = %event.document, parent = ?event.parent,
        revision = event.revision, kind = ?event.kind,
        event_type = ?event.event_type,
        "document committed"
      );
      Ok(())
    }).expect("unique built-in subscriber ID");
    hooks
  }

  /// Return success after the effect completes. Use `event_id` to
  /// deduplicate effects across a crash or lost acknowledgement. The
  /// future must allow cancellation on worker shutdown or loss of its
  /// lease and must not detach work that can outlive the callback.
  pub fn register<F, Fut>(
    &mut self,
    id: impl Into<String>,
    handler: F,
  ) -> Result<()>
  where
    F: Fn(DocumentEvent) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<()>> + Send + 'static,
  {
    let id = id.into();
    ensure!(!id.is_empty(), "empty document subscriber ID");
    ensure!(
      !self.subscribers.contains_key(&id),
      "duplicate document subscriber ID"
    );
    self.subscribers.insert(
      id,
      Arc::new(move |event| Box::pin(handler(event))),
    );
    Ok(())
  }

  /// Append one pending delivery per subscriber to the document's
  /// existing atomic batch. A failed document CAS publishes nothing.
  pub fn enqueue(
    &self,
    batch: &mut Batch,
    event: &DocumentEvent,
  ) -> Result<()> {
    if self.subscribers.is_empty() {
      return Ok(());
    }
    let row = encode(&delivery::Pending::new(event.clone()))?;
    for id in self.subscribers.keys() {
      // Length-framing identifies each component even if it contains '/'.
      // The last component sorts numerically in the store's byte order.
      let key = format!(
        "{}{}:{}/{}:{}/{:016x}",
        queued_prefix(id),
        event.owner.len(),
        event.owner,
        event.document.len(),
        event.document,
        event.revision
      );
      batch.checks.push((key.clone(), None));
      batch.writes.push((key, Some(row.clone())));
    }
    Ok(())
  }

  /// Start delivery of both pending and future commits. Aborting this
  /// task cancels its workers. An unfinished claim expires in the store.
  pub fn spawn(&self, store: SharedStore) -> JoinHandle<()> {
    let subscribers = self.subscribers.clone();
    tokio::spawn(async move {
      let mut workers = tokio::task::JoinSet::new();
      for (id, handler) in subscribers {
        workers.spawn(delivery::run(
          store.clone(),
          queued_prefix(&id),
          handler,
        ));
      }
      while workers.join_next().await.is_some() {}
    })
  }
}

fn queued_prefix(id: &str) -> String {
  format!("documents/hooks/queued/v1/{}:{id}/", id.len())
}
