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

use super::{DocumentEvent, EventType, Handler};
use crate::catalog::{decode, encode};
use crate::observe;
use sousarc_logging::{
  Code, Event, Level, LogContext, Operation, Outcome, Stage,
};
use std::num::NonZeroU16;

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
  let mut last_invalid = 0u32;
  let mut scan_failed = false;
  loop {
    observe::independent(async {
      let start = std::time::Instant::now();
      while let Some(result) = jobs.try_join_next() {
        if result.is_err() {
          observe::job(
            Operation::HookDelivery,
            Stage::Stop,
            Level::Warn,
            Outcome::Failure,
            Some(Code::HookFailed),
            start,
            0,
          );
        }
      }
      active.retain(|_, job| !job.is_finished());
      match store.scan(&prefix).await {
        Ok(rows) => {
          let mut claims = HashMap::new();
          let mut invalid = 0u32;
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
                invalid = invalid.saturating_add(1);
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
            let job = jobs.spawn(LogContext::bind(drain(
              store.clone(),
              handler.clone(),
              group.to_vec(),
            )));
            active.insert(document.to_owned(), job);
          }
          last_scan = claims;
          scan_failed = false;
          if invalid > 0 && last_invalid != invalid {
            observe::job(
              Operation::HookDelivery,
              Stage::Decode,
              Level::Warn,
              Outcome::Failure,
              Some(Code::InvalidResponse),
              start,
              invalid,
            );
          }
          last_invalid = invalid;
        }
        Err(_) => {
          if !scan_failed {
            observe::job(
              Operation::HookDelivery,
              Stage::Read,
              Level::Warn,
              Outcome::Failure,
              Some(Code::JobFailed),
              start,
              0,
            );
            scan_failed = true;
          }
        }
      }
    })
    .await;
    sleep(POLL).await;
  }
}

async fn drain(
  store: SharedStore,
  handler: Handler,
  rows: Vec<Record>,
) {
  for (key, value) in rows {
    if !matches!(
      LogContext::bind(deliver(&store, &handler, &key, value))
        .await,
      Ok(true)
    ) {
      break;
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

struct Attempt {
  context: Option<LogContext>,
  start: Instant,
  stage: Stage,
  number: Option<NonZeroU16>,
}

impl Attempt {
  fn finish(
    &mut self,
    level: Level,
    outcome: Outcome,
    code: Option<Code>,
  ) {
    let Some(ctx) = self.context.take() else {
      return;
    };
    let mut event = ctx
      .event(Event::JobRun, level)
      .operation(Operation::HookDelivery)
      .stage(self.stage)
      .outcome(outcome)
      .duration(self.start.elapsed());
    if let Some(attempt) = self.number {
      event = event.attempt(attempt);
    }
    if let Some(code) = code {
      event = event.code(code);
    }
    let _ = event.emit();
  }
}

impl Drop for Attempt {
  fn drop(&mut self) {
    self.finish(
      Level::Warn,
      Outcome::Unknown,
      Some(Code::HookFailed),
    );
  }
}

/// Only a successful, durably acknowledged head permits draining the tail.
async fn deliver(
  store: &SharedStore,
  handler: &Handler,
  key: &str,
  previous: Vec<u8>,
) -> Result<bool> {
  let mut attempt = Attempt {
    context: LogContext::current(),
    start: Instant::now(),
    stage: Stage::Decode,
    number: None,
  };
  let result =
    deliver_head(store, handler, key, previous, &mut attempt)
      .await;
  match &result {
    Ok(true) => {
      attempt.finish(Level::Info, Outcome::Success, None)
    }
    Ok(false) => attempt.finish(
      Level::Debug,
      Outcome::Denied,
      Some(Code::DbNotApplied),
    ),
    Err(_) => {
      let (outcome, code) = match attempt.stage {
        Stage::Decode => {
          (Outcome::Failure, Code::InvalidResponse)
        }
        Stage::Persist | Stage::Commit => {
          (Outcome::Unknown, Code::DbResultUnknown)
        }
        _ => (Outcome::Failure, Code::HookFailed),
      };
      attempt.finish(Level::Warn, outcome, Some(code));
    }
  }
  result
}

async fn deliver_head(
  store: &SharedStore,
  handler: &Handler,
  key: &str,
  previous: Vec<u8>,
  attempt: &mut Attempt,
) -> Result<bool> {
  let mut row: Pending = decode(&previous)?;
  attempt.number = NonZeroU16::new(
    row.failures.saturating_add(1).min(u16::MAX.into()) as u16,
  );
  attempt.stage = Stage::Acquire;
  if row.claim.is_none() && row.ready_at_ms > now_ms() {
    attempt.stage = Stage::Pending;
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
  attempt.stage = Stage::Dispatch;
  if let Some(ctx) = &attempt.context {
    let stage = match row.event.event_type {
      EventType::PageCreated => Stage::Created,
      EventType::DocumentUpdated => Stage::Updated,
    };
    let _ = ctx
      .event(Event::JobRun, Level::Debug)
      .operation(Operation::HookDelivery)
      .stage(stage)
      .emit();
  }
  let event = row.event.clone();
  let effect = async move { handler(event).await };
  tokio::pin!(effect);
  let outcome = loop {
    if Instant::now() >= stop_by {
      attempt.stage = Stage::Expired;
      return Ok(false);
    }
    tokio::select! {
      biased;
      () = sleep_until(stop_by) => {
        attempt.stage = Stage::Expired;
        return Ok(false);
      },
      () = sleep(RENEW) => {
        attempt.stage = Stage::Verify;
        let next_stop = Instant::now() + EFFECT_WINDOW;
        let old_deadline = row.ready_at_ms;
        row.renew();
        let renewed = encode(&row)?;
        let renewal = replace(store, key, claimed, Some(renewed.clone()), old_deadline);
        let Ok(result) = timeout_at(stop_by, renewal).await else {
          attempt.stage = Stage::Expired;
          return Ok(false);
        };
        if !result? {
          return Ok(false);
        }
        claimed = renewed;
        stop_by = next_stop;
        attempt.stage = Stage::Dispatch;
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
    attempt.stage = Stage::Persist;
    if replace(
      store,
      key,
      claimed,
      Some(encode(&row)?),
      deadline,
    )
    .await?
    {
      attempt.stage = Stage::Retry;
      attempt.finish(
        Level::Warn,
        Outcome::Failure,
        Some(Code::JobRetry),
      );
    } else {
      attempt.finish(
        Level::Warn,
        Outcome::Failure,
        Some(Code::HookFailed),
      );
    }
    return Ok(false);
  }
  attempt.stage = Stage::Commit;
  replace(store, key, claimed, None, deadline).await
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::hooks::DocumentHooks;
  use crate::hooks::tests::{Memory, contract};
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;
  use std::sync::Arc;

  #[tokio::test]
  async fn logged_retry_requires_a_saved_delay_and_success_requires_removal()
   {
    let store: SharedStore = Arc::new(Memory::default());
    let mut hooks = DocumentHooks::default();
    hooks
      .register("K09_PRIVATE_subscriber", |_| async {
        anyhow::bail!("K09_PRIVATE_callback_failure")
      })
      .unwrap();
    let event = contract::event("K09_PRIVATE_document", 1);
    assert!(
      store
        .commit(
          contract::document_batch(&hooks, &event).unwrap()
        )
        .await
        .unwrap()
    );
    let (key, value) = store
      .scan("documents/hooks/queued/")
      .await
      .unwrap()
      .pop()
      .unwrap();
    let handler = hooks.subscribers.values().next().unwrap();
    let (ctx, sink) = crate::observe::tests::capture();
    ctx
      .scope(async {
        assert!(
          !deliver(&store, handler, &key, value).await.unwrap()
        );
        let mut row: Pending =
          decode(&store.get(&key).await.unwrap().unwrap())
            .unwrap();
        assert_eq!(row.failures, 1);
        assert!(row.ready_at_ms > now_ms());
        row.ready_at_ms = 0;
        let value = encode(&row).unwrap();
        assert!(
          store
            .commit(Batch {
              writes: vec![(key.clone(), Some(value.clone()))],
              ..Default::default()
            })
            .await
            .unwrap()
        );
        let good = DocumentHooks::standard();
        let handler = good.subscribers.values().next().unwrap();
        assert!(
          deliver(&store, handler, &key, value.clone())
            .await
            .unwrap()
        );
        assert!(
          !deliver(&store, handler, &key, value).await.unwrap()
        );
        assert!(
          deliver(
            &store,
            handler,
            &key,
            b"K09_PRIVATE_corrupt".to_vec()
          )
          .await
          .is_err()
        );
      })
      .await;
    assert!(store.get(&key).await.unwrap().is_none());
    let rows = sink.rows(Operation::HookDelivery);
    let results = rows
      .iter()
      .filter(|row| row.outcome.is_some())
      .collect::<Vec<_>>();
    assert_eq!(results.len(), 4);
    assert_eq!(results[0].code, Some(Code::JobRetry));
    assert_eq!(results[0].attempt, Some(1));
    assert_eq!(results[1].stage, Some(Stage::Commit));
    assert_eq!(results[1].attempt, Some(2));
    assert_eq!(results[1].outcome, Some(Outcome::Success));
    assert_eq!(results[2].outcome, Some(Outcome::Denied));
    assert_eq!(results[3].code, Some(Code::InvalidResponse));
  }
}
