use super::{Snapshot, Status, health::ClosedDrops};
use crate::{
  Category, Code, EmitFailure, Level, Prepared, Service, Sink,
};
use std::{
  collections::VecDeque,
  sync::{Arc, Condvar, Mutex, MutexGuard},
  time::{Duration, Instant},
};
use tokio::sync::{Notify, oneshot};

const MIB: usize = 1024 * 1024;
const MAX_OPS: usize = 4096;
const MAX_OP_BYTES: usize = 16 * MIB;
const ERROR_SLOTS: usize = 256;
const ERROR_BYTES: usize = MIB;
const MAX_AUDIT: usize = 512;
const MAX_AUDIT_BYTES: usize = 4 * MIB;
const AUDIT_BURST: usize = 16;
const OBSERVE_WAIT: Duration = Duration::from_millis(100);

pub(super) type Receipt =
  oneshot::Sender<Result<(), EmitFailure>>;

pub(super) struct Item {
  pub data: Prepared,
  pub receipt: Option<Receipt>,
}

#[derive(Default)]
struct Lane {
  items: VecDeque<Item>,
  bytes: usize,
}

impl Lane {
  fn push(&mut self, item: Item) -> Result<(), EmitFailure> {
    let row = item.data.record();
    let (slots, bytes) = if row.category.is_audit() {
      (MAX_AUDIT, MAX_AUDIT_BYTES)
    } else if row.level == Level::Error {
      (MAX_OPS, MAX_OP_BYTES)
    } else {
      (MAX_OPS - ERROR_SLOTS, MAX_OP_BYTES - ERROR_BYTES)
    };
    let next = self.bytes + item.data.encoded_len();
    if self.items.len() >= slots || next > bytes {
      return Err(EmitFailure::Full);
    }
    self.items.push_back(item);
    self.bytes = next;
    Ok(())
  }

  fn pop(&mut self) -> Option<Item> {
    let item = self.items.pop_front()?;
    self.bytes -= item.data.encoded_len();
    Some(item)
  }
}

pub(super) struct SnapshotRequest {
  pub audit: bool,
  pub reply: oneshot::Sender<Result<Snapshot, EmitFailure>>,
  ops_left: usize,
  audit_left: usize,
}

pub(super) enum Work {
  Item(Item),
  Snapshot(SnapshotRequest),
  Tick,
  Stop,
}

#[derive(Default)]
struct Pending {
  audit: Lane,
  ops: Lane,
  burst: usize,
  closed: bool,
  snapshot: Option<SnapshotRequest>,
}

impl Pending {
  fn next(&mut self) -> Option<Work> {
    if self.closed
      && self.audit.items.is_empty()
      && self.ops.items.is_empty()
    {
      return Some(Work::Stop);
    }
    // A snapshot is a barrier for the two FIFO prefixes
    // present when it was requested. Later submissions
    // cannot starve it, even under continuous load.
    if self
      .snapshot
      .as_ref()
      .is_some_and(|s| s.ops_left == 0 && s.audit_left == 0)
      && let Some(request) = self.snapshot.take()
    {
      return Some(Work::Snapshot(request));
    }
    let audit = self
      .snapshot
      .as_ref()
      .map_or(self.audit.items.len(), |s| s.audit_left);
    let ops = self
      .snapshot
      .as_ref()
      .map_or(self.ops.items.len(), |s| s.ops_left);
    if audit > 0 && (self.burst < AUDIT_BURST || ops == 0) {
      self.burst = (self.burst + 1).min(AUDIT_BURST);
      if let Some(request) = &mut self.snapshot {
        request.audit_left -= 1;
      }
      return self.audit.pop().map(Work::Item);
    }
    self.burst = 0;
    if let Some(request) = &mut self.snapshot {
      request.ops_left -= 1;
    }
    self.ops.pop().map(Work::Item)
  }
}

#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct Rejections {
  attempts: u64,
  lines: u64,
}

pub(super) struct Queue {
  service: Service,
  maintenance: bool,
  pending: Mutex<Pending>,
  wake: Condvar,
  space: Notify,
  closed_drops: ClosedDrops,
  pub status: Arc<Mutex<Status>>,
}

impl Queue {
  pub fn new(service: Service, maintenance: bool) -> Self {
    Self {
      service,
      maintenance,
      pending: Mutex::default(),
      wake: Condvar::new(),
      space: Notify::new(),
      closed_drops: ClosedDrops::default(),
      status: Default::default(),
    }
  }

  fn pending(&self) -> MutexGuard<'_, Pending> {
    self.pending.lock().unwrap_or_else(|e| e.into_inner())
  }

  pub fn status(&self) -> Status {
    let pending = self.pending();
    let mut status = self
      .status
      .lock()
      .unwrap_or_else(|e| e.into_inner())
      .clone();
    status.closed = pending.closed;
    status.operational_queued = pending.ops.items.len();
    status.operational_queue_bytes = pending.ops.bytes;
    status.audit_queued = pending.audit.items.len();
    status.audit_queue_bytes = pending.audit.bytes;
    status
  }

  pub fn close(&self) {
    let mut pending = self.pending();
    pending.closed = true;
    pending.snapshot.take();
    self.wake.notify_one();
    self.space.notify_waiters();
  }

  pub fn next(&self, until: Instant) -> Work {
    let mut pending = self.pending();
    loop {
      if Instant::now() >= until {
        return Work::Tick;
      }
      if let Some(work) = pending.next() {
        if matches!(&work, Work::Item(item) if item.data.record().category.is_audit())
        {
          self.space.notify_waiters();
        }
        return work;
      }
      pending = self
        .wake
        .wait_timeout(
          pending,
          until.saturating_duration_since(Instant::now()),
        )
        .unwrap_or_else(|e| e.into_inner())
        .0;
    }
  }

  pub async fn snapshot(
    &self,
    audit: bool,
  ) -> Result<Snapshot, EmitFailure> {
    if audit && self.service != Service::Authority {
      return Err(EmitFailure::Invalid);
    }
    let (tx, rx) = oneshot::channel();
    {
      let mut pending = self.pending();
      if pending.closed {
        return Err(EmitFailure::Closed);
      }
      if pending.snapshot.is_some() || self.maintenance {
        return Err(EmitFailure::Full);
      }
      pending.snapshot = Some(SnapshotRequest {
        audit,
        reply: tx,
        ops_left: pending.ops.items.len(),
        audit_left: pending.audit.items.len(),
      });
      self.wake.notify_one();
    }
    rx.await.map_err(|_| EmitFailure::Closed)?
  }

  fn accept(
    &self,
    data: Prepared,
    receipt: Option<Receipt>,
  ) -> Result<(), EmitFailure> {
    let row = data.record();
    if row.service != self.service
      || (self.maintenance && !super::maintenance::allowed(row))
    {
      return Err(EmitFailure::Invalid);
    }
    let mut pending = self.pending();
    if pending.closed {
      return Err(EmitFailure::Closed);
    }
    let lane = if row.category.is_audit() {
      &mut pending.audit
    } else {
      &mut pending.ops
    };
    lane.push(Item { data, receipt })?;
    self.wake.notify_one();
    Ok(())
  }

  fn rejected(
    &self,
    failure: EmitFailure,
    lost: Option<(Category, u32)>,
  ) {
    let mut status =
      self.status.lock().unwrap_or_else(|e| e.into_inner());
    match failure {
      EmitFailure::Full => {
        status.rejected_full =
          status.rejected_full.saturating_add(1)
      }
      EmitFailure::Closed => {
        status.rejected_closed =
          status.rejected_closed.saturating_add(1)
      }
      EmitFailure::Timeout => {
        status.observation_timeouts =
          status.observation_timeouts.saturating_add(1)
      }
      _ => return,
    }
    let Some((category, lines)) = lost else {
      // A reserved item remains in the durable outbox.
      return;
    };
    status.lost_lines =
      status.lost_lines.saturating_add(u64::from(lines));
    if failure != EmitFailure::Closed {
      status.overflow_lines =
        status.overflow_lines.saturating_add(u64::from(lines));
    }
    drop(status);
    // If shutdown raced a full queue, the consumer may already have
    // drained the last notification. Never report via the closed sink.
    if failure == EmitFailure::Closed || self.pending().closed {
      self.closed_drops.add(
        self.service,
        &self.status,
        category,
        lines,
      );
    }
  }

  pub fn notify_rejections(
    &self,
    health: &mut super::health::Health,
    last: &mut Rejections,
  ) {
    let status =
      self.status.lock().unwrap_or_else(|e| e.into_inner());
    let total = status
      .rejected_full
      .saturating_add(status.observation_timeouts);
    let lines = status.overflow_lines;
    drop(status);
    for (code, current, previous) in [
      (Code::LogQueueFull, total, &mut last.attempts),
      (Code::LogDropped, lines, &mut last.lines),
    ] {
      if current > *previous {
        health.notice(
          None,
          code,
          (current - *previous).min(u32::MAX as u64) as u32,
        );
        *previous = current;
      } else {
        health.recovered(None, code);
      }
    }
  }
}

#[async_trait::async_trait]
impl Sink for Queue {
  fn try_submit(
    &self,
    item: Prepared,
  ) -> Result<(), EmitFailure> {
    if item.record().category.is_audit() {
      return Err(EmitFailure::Invalid);
    }
    let lost = Some((
      item.record().category,
      1 + u32::from(item.summary().is_some()),
    ));
    self
      .accept(item, None)
      .inspect_err(|e| self.rejected(*e, lost))
  }

  async fn submit_audit(
    &self,
    item: Prepared,
  ) -> Result<(), EmitFailure> {
    if !item.record().category.is_audit() {
      return Err(EmitFailure::Invalid);
    }
    let lost = Some((
      item.record().category,
      1 + u32::from(item.summary().is_some()),
    ));
    let deadline = tokio::time::Instant::now() + OBSERVE_WAIT;
    loop {
      // Register before checking capacity so a concurrent
      // pop or close cannot lose its notification.
      let space = self.space.notified();
      match self.accept(item.clone(), None) {
        Err(EmitFailure::Full) => (),
        result => {
          return result
            .inspect_err(|e| self.rejected(*e, lost));
        }
      }
      if tokio::time::timeout_at(deadline, space).await.is_err()
        || tokio::time::Instant::now() >= deadline
      {
        self.rejected(EmitFailure::Timeout, lost);
        return Err(EmitFailure::Timeout);
      }
    }
  }

  async fn deliver(
    &self,
    item: Prepared,
  ) -> Result<(), EmitFailure> {
    if self.service != Service::Authority
      || !item.record().category.is_audit()
    {
      return Err(EmitFailure::Invalid);
    }
    let (tx, rx) = oneshot::channel();
    self
      .accept(item, Some(tx))
      .inspect_err(|e| self.rejected(*e, None))?;
    rx.await.map_err(|_| EmitFailure::Closed)?
  }
}
