use super::Destination;
#[cfg(target_os = "linux")]
use super::Failure;
#[cfg(target_os = "linux")]
use crate::{Code, LogWrapperDiagnostic, Service};
#[cfg(target_os = "linux")]
use std::{
  collections::HashMap,
  io::{self, Write},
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
  pub lost_lines: u64,
  pub failed_writes: u64,
  pub fragments: u64,
  pub sync_failures: u64,
  pub early_removals: u64,
  pub stderr_failures: u64,
  pub unhealthy: Vec<Destination>,
}

#[cfg(target_os = "linux")]
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct Issue(Option<Destination>, Code);

#[cfg(target_os = "linux")]
struct History {
  last: Instant,
  count: u32,
}

#[cfg(target_os = "linux")]
pub(super) struct Health {
  pub status: Arc<Mutex<Status>>,
  service: Service,
  issues: HashMap<Issue, History>,
}

#[cfg(target_os = "linux")]
impl Health {
  pub fn new(
    service: Service,
    status: Arc<Mutex<Status>>,
  ) -> Self {
    Self {
      service,
      status,
      issues: HashMap::new(),
    }
  }

  fn notify(
    &self,
    dest: Option<Destination>,
    code: Code,
    count: u32,
  ) {
    let mut diagnostic = LogWrapperDiagnostic::new(code)
      .service(self.service)
      .count(count);
    if let Some(Destination::Full(category)) = dest {
      diagnostic = diagnostic.category(category);
    }
    if writeln!(io::stderr().lock(), "{diagnostic}").is_err() {
      let mut state =
        self.status.lock().unwrap_or_else(|e| e.into_inner());
      state.stderr_failures =
        state.stderr_failures.saturating_add(1);
    }
  }

  pub fn report(
    &mut self,
    dest: Option<Destination>,
    code: Code,
    count: u32,
  ) {
    let now = Instant::now();
    let history =
      self.issues.entry(Issue(dest, code)).or_insert(History {
        last: now,
        count: 0,
      });
    let due = history.count == 0
      || now.duration_since(history.last)
        >= Duration::from_secs(60);
    history.count = history.count.saturating_add(count);
    if due {
      history.last = now;
      let count = history.count;
      self.notify(dest, code, count);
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
    self.report(Some(dest), failure.code(), 1);
    if lost {
      self.report(Some(dest), Code::LogDropped, 1);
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

#[cfg(all(test, target_os = "linux"))]
mod tests {
  use super::*;

  #[test]
  fn throttling_uses_a_monotonic_clock_and_accumulates() {
    let mut health =
      Health::new(Service::Content, Default::default());
    let key = Issue(None, Code::LogQueueFull);
    health.report(None, key.1, 1);
    let first = health.issues[&key].last;
    health.report(None, key.1, 4);
    assert_eq!(first, health.issues[&key].last);
    health.issues.get_mut(&key).unwrap().last -=
      Duration::from_secs(60);
    health.report(None, key.1, 1);
    assert_eq!(health.issues[&key].count, 6);
    assert!(health.issues[&key].last >= first);
    health.recovered(None, key.1);
    assert!(health.issues.is_empty());
  }
}
