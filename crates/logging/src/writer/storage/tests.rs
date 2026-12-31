use super::*;
#[cfg(not(feature = "authority-audit"))]
use crate::Sink;
use crate::{Category, Event, Logger, Operation, Outcome};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::{fs, io, os::unix::fs::PermissionsExt};
use tempfile::TempDir;

mod interruption;
mod rolling;
#[cfg(target_os = "linux")]
mod shared;

#[test]
fn only_large_audit_snapshots_receive_a_larger_bounded_lease() {
  let seconds =
    |bytes| crate::writer::snapshot_limit(bytes).as_secs();
  assert_eq!(seconds(None), 30);
  assert_eq!(seconds(Some(0)), 30);
  assert_eq!(seconds(Some(30 * 64 * MIB)), 30);
  assert_eq!(seconds(Some(30 * 64 * MIB + 1)), 31);
  assert_eq!(seconds(Some(4096 * MIB)), 64);
  assert_eq!(seconds(Some(u64::MAX)), 180);
}

fn paths() -> TempDir {
  let root = tempfile::tempdir().unwrap();
  for name in ["log", "data"] {
    let path = root.path().join(name);
    fs::create_dir(&path).unwrap();
    fs::set_permissions(
      path,
      fs::Permissions::from_mode(0o700),
    )
    .unwrap();
  }
  root
}

fn settings() -> LoggingSettings {
  let mut settings =
    LoggingSettings::for_service(Service::Authority);
  settings.segment_mib = 1;
  settings.operational_cap_mib = 4;
  settings.audit_cap_mib = 2;
  settings
}

fn open_backend(root: &TempDir) -> Backend {
  open_with(root, Service::Authority, settings())
}

fn open_with(
  root: &TempDir,
  service: Service,
  settings: LoggingSettings,
) -> Backend {
  Backend::open(
    service,
    settings,
    &root.path().join("log"),
    &root.path().join("data"),
    false,
    Health::new(service, Default::default()),
  )
  .unwrap()
}

fn audit(logger: &Logger) -> Prepared {
  let mut row = logger
    .root()
    .unwrap()
    .event(Event::SecurityOperation, Level::Error)
    .operation(Operation::LoginFinish)
    .outcome(Outcome::Failure)
    .code(Code::DbUnavailable)
    .build()
    .unwrap();
  row.actor_hash = Some("a".repeat(64).parse().unwrap());
  row.key_id = Some("b".repeat(16).parse().unwrap());
  Prepared::from_record(row).unwrap()
}

#[tokio::test]
async fn either_failed_side_withholds_the_receipt_and_retry_keeps_the_id()
 {
  for dest in [
    Destination::Full(Category::UserSecurityOps),
    Destination::Error,
  ] {
    let root = paths();
    let log = root.path().join("log");
    let writer = super::super::Writer::open(
      Service::Authority,
      settings(),
      &log,
      &root.path().join("data"),
    )
    .unwrap();
    let logger = writer.logger();
    let item = audit(&logger);
    let path = log.join(dest.file_name());
    fs::set_permissions(
      &path,
      fs::Permissions::from_mode(0o644),
    )
    .unwrap();
    #[cfg(feature = "authority-audit")]
    let first = logger.deliver(item.clone()).await;
    #[cfg(not(feature = "authority-audit"))]
    let first = writer.handle.queue.deliver(item.clone()).await;
    assert_eq!(first, Err(EmitFailure::Io));
    assert_eq!(writer.status().unhealthy, [dest]);
    assert_eq!(writer.status().lost_lines, 0);
    assert_eq!(fs::metadata(&path).unwrap().len(), 0);
    let healthy = if dest == Destination::Error {
      item.record().file_name()
    } else {
      "error.log"
    };
    let written = fs::read(log.join(healthy)).unwrap();
    assert_eq!(
      Record::from_line(&written).unwrap().log_event_id,
      item.record().log_event_id
    );
    fs::set_permissions(
      &path,
      fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    #[cfg(feature = "authority-audit")]
    logger.deliver(item.clone()).await.unwrap();
    #[cfg(not(feature = "authority-audit"))]
    writer.handle.queue.deliver(item.clone()).await.unwrap();
    assert!(writer.status().unhealthy.is_empty());
    assert_eq!(
      Record::from_line(&fs::read(&path).unwrap())
        .unwrap()
        .log_event_id,
      item.record().log_event_id
    );
    assert_eq!(
      fs::read(log.join(healthy)).unwrap(),
      written.repeat(2)
    );
    let summary = fs::read(log.join("error.log")).unwrap();
    let projected = Record::from_line(
      summary.split_inclusive(|b| *b == b'\n').next().unwrap(),
    )
    .unwrap();
    assert!(
      projected.actor_hash.is_none()
        && projected.key_id.is_none()
    );
    writer.shutdown(Duration::from_secs(5)).await.unwrap();
  }
}

#[test]
fn rotation_reconciles_a_crash_before_and_after_rename() {
  for renamed in [false, true] {
    let root = paths();
    let mut backend = open_backend(&root);
    let disk = backend.disk.as_mut().unwrap();
    let dest = Destination::Full(Category::Db);
    let at = disk.state.high;
    let i = disk.state.active(dest).unwrap();
    let old = disk.state.entries[i].id;
    disk.sync(dest).unwrap();
    disk.files.remove(&dest);
    disk.state.entries[i].closed = Some(at);
    let path = disk.state.entries[i].name();
    disk.save().unwrap();
    if renamed {
      disk.finish_rotation(dest).unwrap();
    }
    drop(backend);
    let mut restarted = open_backend(&root);
    let disk = restarted.disk.as_mut().unwrap();
    assert!(disk.log.entry(&path).unwrap().unwrap().id == old);
    let index = disk.state.active(dest).unwrap();
    assert!(disk.state.entries[index].id != old);
    assert_eq!(disk.state.entries[index].serial, 2);
    assert!(!disk.state.incomplete);
  }
}

#[test]
fn no_replace_protects_a_collision_and_other_destinations_continue()
 {
  let root = paths();
  let mut backend = open_backend(&root);
  let disk = backend.disk.as_mut().unwrap();
  let dest = Destination::Full(Category::Db);
  let index = disk.state.active(dest).unwrap();
  let at = disk.state.high;
  disk.state.entries[index].closed = Some(at);
  let name = disk.state.entries[index].name();
  disk.state.entries[index].closed = None;
  let mut collision = disk.log.create(&name).unwrap();
  collision.write_all(b"protected").unwrap();
  assert_eq!(
    disk.prepare(dest, at, MIB + 1),
    Err(Failure::Rotation)
  );
  assert_eq!(
    disk.log.read_bytes(&name, 50).unwrap(),
    b"protected"
  );
  assert!(disk.prepare(Destination::Error, at, 1).is_ok());
  assert_eq!(disk.prepare(dest, at, 1), Err(Failure::Rotation));
}

#[test]
fn day_rotation_preserves_leases_and_retention_extensions() {
  let root = paths();
  let mut backend = open_backend(&root);
  let disk = backend.disk.as_mut().unwrap();
  let dest = Destination::Full(Category::Db);
  let at = disk.state.high;
  let next =
    Timestamp::from_millis(at.millis() + 86_400_000).unwrap();
  let snapshot = disk.snapshot(false).unwrap();
  disk.clock(next, &mut backend.health);
  let i = disk.prepare(dest, next, 1).unwrap();
  assert_eq!(disk.state.entries[i].serial, 1);
  let old = disk
    .state
    .entries
    .iter_mut()
    .find(|s| s.dest == dest && s.closed.is_some())
    .unwrap();
  let path = old.name();
  old.retain(next, 20).unwrap();
  let expires = old.expires;
  old.retain(next, 1).unwrap();
  assert_eq!(old.expires, expires);
  disk.prune(expires, &mut backend.health).unwrap();
  assert!(disk.log.entry(&path).unwrap().is_some());
  drop(snapshot);
  disk
    .prune(
      Timestamp::from_millis(expires.millis() - 1).unwrap(),
      &mut backend.health,
    )
    .unwrap();
  assert!(disk.log.entry(&path).unwrap().is_some());
  disk.prune(expires, &mut backend.health).unwrap();
  assert!(disk.log.entry(&path).unwrap().is_none());
}

#[test]
fn backward_clock_and_missing_metadata_disable_deletion() {
  let root = paths();
  let mut backend = open_backend(&root);
  let disk = backend.disk.as_mut().unwrap();
  let earlier =
    Timestamp::from_millis(disk.state.high.millis() - 1)
      .unwrap();
  disk.clock(earlier, &mut backend.health);
  assert!(!disk.can_prune());
  disk.save().unwrap();
  drop(backend);
  let mut restarted = open_backend(&root);
  assert!(restarted.disk.as_ref().unwrap().state.incomplete);
  let disk = restarted.disk.as_mut().unwrap();
  let dest = Destination::Full(Category::Db);
  let index = disk.state.active(dest).unwrap();
  disk.state.entries[index].damaged = true;
  disk.prepare(dest, disk.state.high, 0).unwrap();
  let old = disk.state.entries[index].name();
  drop(restarted);
  fs::remove_file(
    root.path().join("data/log-state/segments.json"),
  )
  .unwrap();
  let mut reopened = open_backend(&root);
  let disk = reopened.disk.as_mut().unwrap();
  assert!(!disk.can_prune());
  assert!(disk.log.entry(&old).unwrap().is_some());
  let i = disk.state.active(dest).unwrap();
  assert_eq!(disk.state.entries[i].serial, 2);
}

#[test]
fn a_health_report_never_recurses_or_evicts_another_record() {
  let root = paths();
  let mut backend = open_backend(&root);
  let service = Service::Authority;
  let logger = Logger::new(
    service,
    settings(),
    Arc::new(Queue::new(service, false)),
  )
  .unwrap();
  let disk = backend.disk.as_mut().unwrap();
  let dest = Destination::Full(Category::Application);
  let at = disk.state.high;
  // A closed operational segment would be eligible for eviction on
  // ordinary writes. The writer's own error must never evict it.
  for _ in 0..4 {
    let i = disk.state.active(dest).unwrap();
    disk.files[&dest].set_len(MIB).unwrap();
    disk.state.entries[i].length = MIB;
    disk.prepare(dest, at, 1).unwrap();
  }
  backend.health.notice(None, Code::LogIo, 1);
  backend.tick(false, &logger);
  backend.tick(true, &logger);
  let status = backend.health.status.lock().unwrap();
  assert_eq!(status.health_failures, 1);
  assert_eq!(status.early_removals, 0);
  assert_eq!(status.operational_bytes, 4 * MIB);
  assert_eq!(status.lost_lines, 0);
  drop(status);
  assert!(backend.health.take_notices().is_empty());
}

#[test]
fn a_health_report_coalesces_drops_and_separates_recovery() {
  let root = paths();
  let mut backend = open_backend(&root);
  let service = Service::Authority;
  let logger = Logger::new(
    service,
    settings(),
    Arc::new(Queue::new(service, false)),
  )
  .unwrap();
  let dest = Destination::Full(Category::Db);
  for _ in 0..5 {
    backend.health.failed(dest, Failure::Io, true);
  }
  backend.tick(false, &logger);
  backend.health.success(dest);
  backend.tick(true, &logger);
  let status = backend.health.status.lock().unwrap();
  assert_eq!(status.health_failures, 0);
  assert_eq!(status.lost_lines, 5);
  assert!(status.unhealthy.is_empty());
  let read = |name| {
    fs::read(root.path().join("log").join(name)).unwrap()
  };
  let application = read("application.log");
  let errors = read("error.log");
  assert_eq!(
    status.operational_bytes,
    (application.len() + errors.len()) as u64
  );
  let parse = |b: &[u8]| {
    b.split_inclusive(|c| *c == b'\n')
      .map(|line| Record::from_line(line).unwrap())
      .collect::<Vec<_>>()
  };
  let app = parse(&application);
  let summaries = parse(&errors);
  assert_eq!(app.len(), 3);
  assert_eq!(summaries.len(), 2);
  assert!(app.iter().all(|row| row.event == Event::LogHealth
    && row.actor_hash.is_none()
    && row.key_id.is_none()));
  for code in [Code::LogIo, Code::LogDropped] {
    let row =
      app.iter().find(|row| row.code == Some(code)).unwrap();
    assert_eq!(row.count, Some(5));
    assert_eq!(row.outcome, Some(Outcome::Failure));
    assert!(summaries.contains(&row.summary().unwrap()));
  }
  assert_eq!(app[2].level, Level::Info);
  assert_eq!(app[2].code, Some(Code::LogRecovered));
  assert_eq!(app[2].outcome, Some(Outcome::Success));
}

#[test]
fn capacity_never_evicts_unexpired_audit_and_only_drops_closed_operations()
 {
  let root = paths();
  let mut backend = open_backend(&root);
  let disk = backend.disk.as_mut().unwrap();
  let at = disk.state.high;
  let audit = Destination::Full(Category::UserImportantOps);
  let ops = Destination::Full(Category::Application);
  for dest in [audit, audit, ops, ops, ops, ops] {
    let i = disk.state.active(dest).unwrap();
    disk.files[&dest].set_len(MIB).unwrap();
    disk.state.entries[i].length = MIB;
    disk.prepare(dest, at, 1).unwrap();
  }
  disk.publish(&mut backend.health);
  assert!(backend.health.status.lock().unwrap().audit_warning);
  assert_eq!(
    disk.append(
      LogLine::fixture(audit, b"x"),
      at,
      true,
      &mut backend.health
    ),
    Err(Failure::Capacity)
  );
  assert_eq!(disk.used(true), 2 * MIB);
  disk
    .append(
      LogLine::fixture(ops, b"x"),
      at,
      true,
      &mut backend.health,
    )
    .unwrap();
  assert_eq!(disk.used(false), 3 * MIB + 1);
  assert_eq!(
    backend.health.status.lock().unwrap().early_removals,
    1
  );
}

enum Fault {
  Short,
  Flush,
  Sync,
}

struct Injected<'a> {
  file: &'a mut File,
  fault: Fault,
  wrote: bool,
}

impl Write for Injected<'_> {
  fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
    if matches!(self.fault, Fault::Short) {
      if self.wrote {
        return Err(io::ErrorKind::StorageFull.into());
      }
      self.wrote = true;
      return self.file.write(&bytes[..1]);
    }
    self.file.write(bytes)
  }
  fn flush(&mut self) -> io::Result<()> {
    if matches!(self.fault, Fault::Flush) {
      return Err(io::ErrorKind::Other.into());
    }
    self.file.flush()
  }
}
impl Output for Injected<'_> {
  fn sync(&self) -> io::Result<()> {
    if matches!(self.fault, Fault::Sync) {
      return Err(io::ErrorKind::Other.into());
    }
    self.file.sync_all()
  }
}

#[test]
fn short_write_poisons_only_that_segment_and_sync_failures_are_unconfirmed()
 {
  for fault in [Fault::Short, Fault::Flush, Fault::Sync] {
    let root = paths();
    let mut backend = open_backend(&root);
    let disk = backend.disk.as_mut().unwrap();
    let dest = Destination::Error;
    let at = disk.state.high;
    let i = disk.state.active(dest).unwrap();
    let segment = &mut disk.state.entries[i];
    let file = disk.files.get_mut(&dest).unwrap();
    let mut output = Injected {
      file,
      fault,
      wrote: false,
    };
    let result = write_line(
      &mut output,
      segment,
      LogLine::fixture(dest, b"abc\n"),
      true,
    );
    if matches!(output.fault, Fault::Short) {
      assert_eq!(result, Err(Failure::Fragment));
      assert!(segment.damaged);
      segment.length = 1;
      disk.prepare(dest, at, 4).unwrap();
      let old = disk.state.entries[i].name();
      assert_eq!(disk.log.read_bytes(&old, 4).unwrap(), b"a");
      assert_eq!(
        disk.log.read_bytes("error.log", 4).unwrap(),
        b""
      );
    } else {
      assert_eq!(result, Err(Failure::Sync));
      assert_eq!(segment.length, 4);
    }
  }
}

#[tokio::test]
async fn full_audit_on_restart_keeps_reservations_and_operations_available()
 {
  let root = paths();
  let log = root.path().join("log");
  let data = root.path().join("data");
  let start = || {
    super::super::Writer::open(
      Service::Authority,
      settings(),
      &log,
      &data,
    )
    .unwrap()
  };
  let writer = start();
  let logger = writer.logger();
  let item = audit(&logger);
  writer.shutdown(Duration::from_secs(5)).await.unwrap();
  // Supply only valid, LF-terminated records, including
  // the possible duplicate IDs from a restarted delivery.
  let path = log.join(item.record().file_name());
  let count = (2 * MIB as usize).div_ceil(item.full().len());
  fs::write(&path, item.full().repeat(count)).unwrap();
  let writer = start();
  assert!(writer.status().audit_warning);
  #[cfg(feature = "authority-audit")]
  let result = writer.logger().deliver(item.clone()).await;
  #[cfg(not(feature = "authority-audit"))]
  let result = writer.handle.queue.deliver(item.clone()).await;
  assert_eq!(result, Err(EmitFailure::Full));
  assert_eq!(writer.status().lost_lines, 0);
  writer
    .logger()
    .root()
    .unwrap()
    .event(Event::ServiceStart, Level::Info)
    .emit()
    .unwrap();
  writer.shutdown(Duration::from_secs(5)).await.unwrap();
  let errors = fs::read(log.join("error.log")).unwrap();
  let mut summaries = errors.split_inclusive(|b| *b == b'\n');
  assert!(summaries.next() == item.summary());
  let alert =
    Record::from_line(summaries.next().unwrap()).unwrap();
  assert_eq!(alert.event, Event::LogHealth);
  assert_eq!(alert.code, Some(Code::LogCapacity));
  assert!(summaries.next().is_none());
  assert_eq!(
    fs::read_dir(&log)
      .unwrap()
      .map(|f| f.unwrap().metadata().unwrap().len())
      .sum::<u64>(),
    item.full().len() as u64 * count as u64
      + errors.len() as u64
      + fs::metadata(log.join("application.log"))
        .unwrap()
        .len()
  );
  assert!(
    fs::metadata(log.join("application.log")).unwrap().len()
      > 0
  );
}

#[tokio::test]
async fn closed_submissions_notify_once_even_after_shutdown() {
  use crate::Sink as _;
  const CHILD: &str = "SOUSARC_CLOSED_WRITER_FIXTURE";
  if std::env::var_os(CHILD).is_none() {
    let result = std::process::Command::new(std::env::current_exe().unwrap())
      .args(["--exact", "writer::storage::tests::closed_submissions_notify_once_even_after_shutdown", "--nocapture"])
      .env(CHILD, "1")
      .output()
      .unwrap();
    assert!(result.status.success());
    let stderr = std::str::from_utf8(&result.stderr).unwrap();
    let mut lines = stderr.lines();
    assert!(
      lines.next()
        == Some(
          "SousARC LOG_DROPPED service=content category=user_security_ops count=1"
        )
    );
    assert!(
      lines.next()
        == Some(
          "SousARC LOG_DROPPED service=content category=application count=2"
        )
    );
    assert!(lines.next().is_none());
    return;
  }
  let root = paths();
  let data = root.path().join("data");
  let writer = super::super::Writer::open(
    Service::Content,
    LoggingSettings::for_service(Service::Content),
    &root.path().join("log"),
    &data,
  )
  .unwrap();
  let ctx = writer.logger().root().unwrap();
  let handle = writer.handle();
  // The writer has stopped accepting and is still syncing its queues.
  let dir =
    Directory::open(&data.join("log-state/maintenance"))
      .unwrap();
  let held = dir.locked().unwrap();
  let shutdown =
    tokio::spawn(writer.shutdown(Duration::from_secs(5)));
  tokio::time::timeout(Duration::from_secs(2), async {
    while !handle.status().closed {
      tokio::task::yield_now().await;
    }
  })
  .await
  .unwrap();
  let direct = || {
    ctx
      .event(Event::SecurityOperation, Level::Error)
      .operation(Operation::LoginFinish)
      .outcome(Outcome::Failure)
      .code(Code::AuthUnavailable)
      .observe()
  };
  assert_eq!(direct().await, Err(EmitFailure::Closed));
  drop(held);
  shutdown.await.unwrap().unwrap();
  assert_eq!(direct().await, Err(EmitFailure::Closed));
  // The first rejection in another category happens after thread exit.
  for _ in 0..8 {
    assert_eq!(
      ctx
        .event(Event::JobRun, Level::Error)
        .code(Code::JobFailed)
        .emit(),
      Err(EmitFailure::Closed)
    );
  }
  assert_eq!(handle.status().rejected_closed, 10);
  assert_eq!(handle.status().lost_lines, 18);

  // A durable reservation still belongs to its owner for redelivery.
  let other = paths();
  let reserved = super::super::Writer::open(
    Service::Authority,
    settings(),
    &other.path().join("log"),
    &other.path().join("data"),
  )
  .unwrap();
  let handle = reserved.handle();
  let item = audit(&reserved.logger());
  reserved.shutdown(Duration::from_secs(5)).await.unwrap();
  assert_eq!(
    handle.queue.deliver(item).await,
    Err(EmitFailure::Closed)
  );
  assert_eq!(handle.status().lost_lines, 0);
}

#[tokio::test]
async fn shutdown_timeout_keeps_exclusion_until_the_thread_finishes()
 {
  let root = paths();
  let log = root.path().join("log");
  let data = root.path().join("data");
  let start = || {
    super::super::Writer::open(
      Service::Authority,
      settings(),
      &log,
      &data,
    )
  };
  let writer = start().unwrap();
  let handle = writer.handle();
  let dir =
    Directory::open(&data.join("log-state/maintenance"))
      .unwrap();
  let held = dir.locked().unwrap();
  writer
    .logger()
    .root()
    .unwrap()
    .event(Event::ServiceStop, Level::Info)
    .emit()
    .unwrap();
  assert_eq!(
    writer.shutdown(Duration::from_millis(10)).await,
    Err(EmitFailure::Timeout)
  );
  assert!(handle.status().closed);
  assert!(start().is_err());
  drop(held);
  let writer =
    tokio::time::timeout(Duration::from_secs(5), async {
      loop {
        if let Ok(writer) = start() {
          break writer;
        }
        tokio::task::yield_now().await;
      }
    })
    .await
    .unwrap();
  writer.shutdown(Duration::from_secs(5)).await.unwrap();
  let bytes = fs::read(log.join("application.log")).unwrap();
  assert_eq!(
    Record::from_line(&bytes).unwrap().event,
    Event::ServiceStop
  );
}

#[test]
fn missing_live_metadata_prevents_early_removal() {
  let root = paths();
  let mut backend = open_backend(&root);
  let disk = backend.disk.as_mut().unwrap();
  let at = disk.state.high;
  let dest = Destination::Full(Category::Application);
  let i = disk.state.active(dest).unwrap();
  disk.state.entries[i].damaged = true;
  disk.prepare(dest, at, 0).unwrap();
  let name = disk.state.entries[i].name();
  fs::remove_file(
    root.path().join("data/log-state/segments.json"),
  )
  .unwrap();
  assert_eq!(disk.evict(&mut backend.health), Err(Failure::Io));
  assert!(!disk.can_prune());
  assert!(disk.log.entry(&name).unwrap().is_some());
}

#[cfg(feature = "authority-audit")]
#[test]
fn abrupt_exit_after_sync_replays_the_same_audit_id() {
  use std::process::Command;
  const CHILD: &str = "SOUSARC_WRITER_CRASH_TEST";
  let runtime = tokio::runtime::Builder::new_current_thread()
    .enable_all()
    .build()
    .unwrap();
  if let Some(root) = std::env::var_os(CHILD) {
    let root = std::path::PathBuf::from(root);
    runtime.block_on(async {
      let writer = super::super::Writer::open(
        Service::Authority,
        settings(),
        &root.join("log"),
        &root.join("data"),
      )
      .unwrap();
      let logger = writer.logger();
      logger.deliver(audit(&logger)).await.unwrap();
      // Stop without running Drop, shutdown or a final checkpoint.
      std::process::exit(0);
    });
  }
  let root = paths();
  let status = Command::new(std::env::current_exe().unwrap())
    .args(["--exact", "writer::storage::tests::abrupt_exit_after_sync_replays_the_same_audit_id"])
    .env(CHILD, root.path()).output().unwrap();
  assert!(status.status.success());
  let log = root.path().join("log");
  let primary = log.join("user_security_ops.log");
  let before = fs::read(&primary).unwrap();
  let item =
    Prepared::from_record(Record::from_line(&before).unwrap())
      .unwrap();
  runtime.block_on(async {
    let writer = super::super::Writer::open(
      Service::Authority,
      settings(),
      &log,
      &root.path().join("data"),
    )
    .unwrap();
    writer.logger().deliver(item.clone()).await.unwrap();
    writer.shutdown(Duration::from_secs(5)).await.unwrap();
  });
  assert_eq!(fs::read(primary).unwrap(), before.repeat(2));
  assert_eq!(
    fs::read(log.join("error.log")).unwrap(),
    item.summary().unwrap().repeat(2)
  );
}
