use super::Destination;
#[cfg(any(
  target_os = "linux",
  target_os = "macos",
  windows
))]
use super::Failure;
#[cfg(any(
  target_os = "linux",
  target_os = "macos",
  windows
))]
use crate::{
  Category, Code, Level, LogWrapperDiagnostic, Service,
};
#[cfg(any(
  target_os = "linux",
  target_os = "macos",
  windows
))]
use std::{
  collections::{BTreeMap, HashMap},
  sync::{Arc, Mutex},
  time::{Duration, Instant},
};

/// Cumulative counters and the last published storage state.
/// A rejected reservation remains with the delivery owner.
#[derive(Clone, Default, Debug)]
pub struct Status {
  pub closed: bool,
  pub operational_queued: usize,
  pub operational_queue_bytes: usize,
  pub audit_queued: usize,
  pub audit_queue_bytes: usize,
  pub operational_bytes: u64,
  pub audit_bytes: u64,
  pub maintenance_bytes: u64,
  pub audit_warning: bool,
  pub retention_blocked: bool,
  pub rejected_full: u64,
  pub rejected_closed: u64,
  pub observation_timeouts: u64,
  /// Non-reserved physical lines lost to queue pressure, included in
  /// lost_lines. Reserved deliveries are still waiting in their outbox.
  pub overflow_lines: u64,
  pub lost_lines: u64,
  pub failed_writes: u64,
  pub fragments: u64,
  pub sync_failures: u64,
  pub early_removals: u64,
  pub stderr_failures: u64,
  /// Health summaries that could not be stored. Never enqueue an
  /// additional notification about a failed notification.
  pub health_failures: u64,
  pub unhealthy: Vec<Destination>,
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct Issue(Option<Destination>, Code);

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
struct History {
  last: Instant,
  count: u32,
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl History {
  fn new() -> Self {
    Self {
      last: Instant::now(),
      count: 0,
    }
  }

  fn increment_due(&mut self, count: u32) -> Option<u32> {
    let now = Instant::now();
    let due = self.count == 0
      || now.duration_since(self.last)
        >= Duration::from_secs(60);
    self.count = self.count.saturating_add(count);
    if due {
      self.last = now;
      Some(self.count)
    } else {
      None
    }
  }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn emergency(
  service: Service,
  status: &Mutex<Status>,
  dest: Option<Destination>,
  code: Code,
  count: u32,
) {
  let mut diagnostic = LogWrapperDiagnostic::new(code)
    .service(service)
    .count(count);
  if let Some(Destination::Full(category)) = dest {
    diagnostic = diagnostic.category(category);
  }
  if crate::diagnostic::write_diagnostic(diagnostic).is_err() {
    let mut state =
      status.lock().unwrap_or_else(|e| e.into_inner());
    state.stderr_failures =
      state.stderr_failures.saturating_add(1);
  }
}

// The consumer may have exited. Keep the throttle with the last
// producers, independent of the queue and of all storage locks.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[derive(Default)]
pub(super) struct ClosedDrops(
  Mutex<HashMap<Category, History>>,
);

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl ClosedDrops {
  pub(super) fn add(
    &self,
    service: Service,
    status: &Mutex<Status>,
    category: Category,
    lines: u32,
  ) {
    let due = self
      .0
      .lock()
      .unwrap_or_else(|e| e.into_inner())
      .entry(category)
      .or_insert_with(History::new)
      .increment_due(lines);
    if let Some(count) = due {
      emergency(
        service,
        status,
        Some(Destination::Full(category)),
        Code::LogDropped,
        count,
      );
    }
  }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub(super) struct Health {
  pub status: Arc<Mutex<Status>>,
  service: Service,
  issues: HashMap<Issue, History>,
  // Bounded by the fixed set of diagnostic codes and levels.
  pending: BTreeMap<(Level, Code), u32>,
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl Health {
  pub fn new(
    service: Service,
    status: Arc<Mutex<Status>>,
  ) -> Self {
    Self {
      service,
      status,
      issues: HashMap::new(),
      pending: BTreeMap::new(),
    }
  }

  fn level(dest: Option<Destination>, code: Code) -> Level {
    match (code, dest) {
      (Code::LogRecovered, _) => Level::Info,
      (Code::LogCapacity, None) | (Code::LogQueueFull, _) => {
        Level::Warn
      }
      _ => Level::Error,
    }
  }

  fn notify(
    &mut self,
    dest: Option<Destination>,
    code: Code,
    count: u32,
  ) {
    emergency(self.service, &self.status, dest, code, count);
    let total = self
      .pending
      .entry((Self::level(dest, code), code))
      .or_default();
    *total = total.saturating_add(count);
  }

  pub fn take_notices(
    &mut self,
  ) -> BTreeMap<(Level, Code), u32> {
    std::mem::take(&mut self.pending)
  }

  pub fn notice_failed(&self) {
    let mut state =
      self.status.lock().unwrap_or_else(|e| e.into_inner());
    state.health_failures =
      state.health_failures.saturating_add(1);
  }

  pub fn notice(
    &mut self,
    dest: Option<Destination>,
    code: Code,
    count: u32,
  ) {
    let due = self
      .issues
      .entry(Issue(dest, code))
      .or_insert_with(History::new)
      .increment_due(count);
    if let Some(count) = due {
      self.notify(dest, code, count);
    } else if let Some(total) =
      self.pending.get_mut(&(Self::level(dest, code), code))
    {
      // Coalesce a burst up to the next flush even though stderr
      // has already emitted the first immediate notification.
      *total = total.saturating_add(count);
    }
  }

  pub fn recovered(
    &mut self,
    dest: Option<Destination>,
    code: Code,
  ) {
    if let Some(history) =
      self.issues.remove(&Issue(dest, code))
    {
      self.notify(dest, Code::LogRecovered, history.count);
    }
  }

  pub fn failed(
    &mut self,
    dest: Destination,
    failure: Failure,
    lost: bool,
  ) {
    {
      let mut state =
        self.status.lock().unwrap_or_else(|e| e.into_inner());
      if !state.unhealthy.contains(&dest) {
        state.unhealthy.push(dest);
      }
      state.failed_writes =
        state.failed_writes.saturating_add(1);
      if lost {
        state.lost_lines = state.lost_lines.saturating_add(1);
      }
      if failure == Failure::Fragment {
        state.fragments = state.fragments.saturating_add(1);
      }
      if failure == Failure::Sync {
        state.sync_failures =
          state.sync_failures.saturating_add(1);
      }
    }
    self.notice(Some(dest), failure.code(), 1);
    if lost {
      self.notice(Some(dest), Code::LogDropped, 1);
    }
  }

  pub fn success(&mut self, dest: Destination) {
    self
      .status
      .lock()
      .unwrap_or_else(|e| e.into_inner())
      .unhealthy
      .retain(|d| *d != dest);
    for code in [
      Code::LogCapacity,
      Code::LogIo,
      Code::LogRotation,
      Code::LogDropped,
    ] {
      self.recovered(Some(dest), code);
    }
  }
}

#[cfg(all(
  test,
  any(target_os = "linux", target_os = "macos", windows)
))]
mod tests {
  use super::*;

  #[test]
  fn throttling_uses_a_monotonic_clock_and_accumulates() {
    let mut health =
      Health::new(Service::Content, Default::default());
    let key = Issue(None, Code::LogQueueFull);
    health.notice(None, key.1, 1);
    let first = health.issues[&key].last;
    health.notice(None, key.1, 4);
    assert_eq!(first, health.issues[&key].last);
    health.issues.get_mut(&key).unwrap().last -=
      Duration::from_secs(60);
    health.notice(None, key.1, 1);
    assert_eq!(health.issues[&key].count, 6);
    assert!(health.issues[&key].last >= first);
    health.recovered(None, key.1);
    assert!(health.issues.is_empty());
  }
}
