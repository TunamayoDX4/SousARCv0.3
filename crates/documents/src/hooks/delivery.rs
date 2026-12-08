use std::{
  collections::HashMap,
  time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use sousarc_store::{Batch, Record, SharedStore};
use tokio::{
  task::{AbortHandle, JoinSet},
  time::{Instant, sleep, sleep_until, timeout_at},
};
use uuid::Uuid;

use super::{DocumentEvent, Handler};
use crate::catalog::{decode, encode};

const POLL: Duration = Duration::from_millis(250);
const LEASE_SECONDS: u64 = 15;
const RENEW: Duration = Duration::from_secs(LEASE_SECONDS / 3);
// Drop the effect ahead of takeover if renewal cannot reach the store.
const EFFECT_WINDOW: Duration =
  Duration::from_secs(LEASE_SECONDS - 1);

#[derive(Serialize, Deserialize)]
pub(super) struct Pending {
  event: DocumentEvent,
  failures: u32,
  ready_at_ms: u64,
  // A fresh token fences late acknowledgements, even when two workers
  // acquire this revision in the same clock tick.
  claim: Option<String>,
}

impl Pending {
  pub(super) fn new(event: DocumentEvent) -> Self {
    Self {
      event,
      failures: 0,
      ready_at_ms: 0,
      claim: None,
    }
  }

  fn renew(&mut self) {
    self.claim = Some(Uuid::now_v7().to_string());
    // Store::commit_before checks an exclusive deadline in whole seconds.
    self.ready_at_ms =
      (now_ms().div_ceil(1000) + LEASE_SECONDS) * 1000;
  }
}

fn now_ms() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap_or_default()
    .as_millis() as u64
}

fn lane(key: &str) -> &str {
  key.rsplit_once('/').map_or(key, |(prefix, _)| prefix)
}

pub(super) async fn run(
  store: SharedStore,
  prefix: String,
  handler: Handler,
) {
  let mut jobs = JoinSet::new();
  let mut active = HashMap::<String, AbortHandle>::new();
  let mut last_scan = HashMap::new();
  loop {
    while let Some(result) = jobs.try_join_next() {
      if result.is_err() {
        tracing::warn!("document delivery task stopped");
      }
    }
    active.retain(|_, job| !job.is_finished());
    match store.scan(&prefix).await {
      Ok(rows) => {
        let mut claims = HashMap::new();
        // A consistent, ordered snapshot. Writers CAS the document's
        // revision, so no earlier revision can appear after this scan.
        for group in
          rows.chunk_by(|a, b| lane(&a.0) == lane(&b.0))
        {
          let (key, value) = &group[0];
          let document = lane(key);
          if active.contains_key(document) {
            continue;
          }
          let head = match decode::<Pending>(value) {
            Ok(head) => head,
            Err(_) => {
              tracing::warn!(queue_key = %key, "invalid document hook record");
              continue;
            }
          };
          if let Some(token) = head.claim {
            // Measure an unchanged heartbeat on our own monotonic clock.
            // A peer with a faster wall clock cannot steal a live claim.
            let heartbeat = (token, head.ready_at_ms);
            let since = last_scan
              .remove(&heartbeat)
              .unwrap_or_else(Instant::now);
            claims.insert(heartbeat, since);
            if since.elapsed()
              < Duration::from_secs(LEASE_SECONDS)
            {
              continue;
            }
          } else if head.ready_at_ms > now_ms() {
            continue;
          }
          let job = jobs.spawn(drain(
            store.clone(),
            handler.clone(),
            group.to_vec(),
          ));
          active.insert(document.to_owned(), job);
        }
        last_scan = claims;
      }
      Err(_) => {
        tracing::warn!("could not scan pending document hooks")
      }
    }
    sleep(POLL).await;
  }
}

async fn drain(
  store: SharedStore,
  handler: Handler,
  rows: Vec<Record>,
) {
  for (key, value) in rows {
    match deliver(&store, &handler, &key, value).await {
      Ok(true) => {}
      Ok(false) => break,
      Err(_) => {
        tracing::warn!(queue_key = %key, "could not deliver document hook");
        break;
      }
    }
  }
}

async fn replace(
  store: &SharedStore,
  key: &str,
  previous: Vec<u8>,
  next: Option<Vec<u8>>,
  deadline_ms: u64,
) -> Result<bool> {
  store
    .commit_before(
      Batch {
        checks: vec![(key.into(), Some(previous))],
        writes: vec![(key.into(), next)],
      },
      Some(deadline_ms / 1000),
    )
    .await
}

/// Only a successful, durably acknowledged head permits draining the tail.
async fn deliver(
  store: &SharedStore,
  handler: &Handler,
  key: &str,
  previous: Vec<u8>,
) -> Result<bool> {
  let mut row: Pending = decode(&previous)?;
  if row.claim.is_none() && row.ready_at_ms > now_ms() {
    return Ok(false);
  }
  // A delayed claim reply cannot extend the callback's lifetime beyond
  // a peer's observation window.
  let mut stop_by = Instant::now() + EFFECT_WINDOW;
  row.renew();
  let mut claimed = encode(&row)?;
  if !replace(
    store,
    key,
    previous,
    Some(claimed.clone()),
    row.ready_at_ms,
  )
  .await?
  {
    return Ok(false);
  }

  // Construct and poll the callback only with a live claim. On a delayed
  // renewal, stop polling it until the store confirms ownership again.
  let event = row.event.clone();
  let effect = async move { handler(event).await };
  tokio::pin!(effect);
  let outcome = loop {
    if Instant::now() >= stop_by {
      return Ok(false);
    }
    tokio::select! {
      biased;
      () = sleep_until(stop_by) => return Ok(false),
      () = sleep(RENEW) => {
        let next_stop = Instant::now() + EFFECT_WINDOW;
        let old_deadline = row.ready_at_ms;
        row.renew();
        let renewed = encode(&row)?;
        let renewal = replace(store, key, claimed, Some(renewed.clone()), old_deadline);
        let Ok(result) = timeout_at(stop_by, renewal).await else {
          return Ok(false);
        };
        if !result? {
          return Ok(false);
        }
        claimed = renewed;
        stop_by = next_stop;
      }
      result = &mut effect => break result,
    }
  };

  let deadline = row.ready_at_ms;
  if outcome.is_err() {
    // Persist backoff so another authority or a restart observes it too.
    let backoff_ms =
      (1000u64 << row.failures.min(6)).min(60_000);
    row.failures = row.failures.saturating_add(1);
    row.ready_at_ms = now_ms() + backoff_ms;
    row.claim = None;
    tracing::warn!(event_id = %row.event.event_id, "document hook will retry");
    replace(store, key, claimed, Some(encode(&row)?), deadline)
      .await?;
    return Ok(false);
  }
  replace(store, key, claimed, None, deadline).await
}
