use super::*;
use crate::RollingPolicy;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

fn closed(disk: &Disk, dest: Destination) -> Vec<String> {
  disk
    .state
    .entries
    .iter()
    .filter(|s| s.dest == dest && s.closed.is_some())
    .map(catalog::Segment::name)
    .collect()
}

fn authority_logger(cfg: LoggingSettings) -> Logger {
  let service = Service::Authority;
  Logger::new(
    service,
    cfg,
    Arc::new(Queue::new(service, false)),
  )
  .unwrap()
}

#[test]
fn time_windows_and_counts_are_local_to_each_role_and_destination()
 {
  for &service in Service::ALL {
    let root = paths();
    let mut settings = LoggingSettings::for_service(service);
    settings.rolling = RollingPolicy {
      interval_seconds: 10,
      max_files: 2,
    };
    let mut backend = open_with(&root, service, settings);
    let disk = backend.disk.as_mut().unwrap();
    // Starting halfway through a UTC window must not shift the
    // boundary. Cross midnight before writing the first record.
    let base =
      (disk.state.high.millis().div_euclid(86_400_000) + 1)
        * 86_400_000;
    let at = |ms| Timestamp::from_millis(base + ms).unwrap();
    for n in 0..4 {
      let start = at(10_000 * n + 5000);
      let last = at(10_000 * (n + 1) - 1);
      let boundary = at(10_000 * (n + 1));
      disk.clock(start, &mut backend.health);
      for dest in destinations(service) {
        disk
          .append(
            LogLine::fixture(dest, &[n as u8]),
            start,
            false,
            &mut backend.health,
          )
          .unwrap();
        let index = disk.prepare(dest, last, 0).unwrap();
        assert_eq!(disk.state.entries[index].length, 1);
      }
      disk.clock(boundary, &mut backend.health);
      for dest in destinations(service) {
        let index = disk.prepare(dest, boundary, 0).unwrap();
        assert_eq!(disk.state.entries[index].length, 0);
      }
      disk.prune(boundary, &mut backend.health).unwrap();
    }
    let idle = at(120_000);
    disk.clock(idle, &mut backend.health);
    for dest in destinations(service) {
      disk.prepare(dest, idle, 0).unwrap();
      let archives = closed(disk, dest);
      let expected: &[u8] =
        if dest.audit() { &[0, 1, 2, 3] } else { &[2, 3] };
      assert_eq!(archives.len(), expected.len());
      for (name, &value) in archives.iter().zip(expected) {
        assert!(name.contains(&format!(".{:08}.", day(idle))));
        assert_eq!(
          disk.log.read_bytes(name, 1).unwrap(),
          [value]
        );
      }
    }
    // Six live files, four pairs of operational archives and
    // two sets of four audit originals still under retention.
    assert_eq!(disk.log.names().unwrap().len(), 22);
    assert_eq!(disk.used(false), 8);
    assert_eq!(disk.used(true), 8);
    assert!(backend.health.take_notices().is_empty());
    disk
      .prune(
        catalog::deadline(idle, settings.audit_days).unwrap(),
        &mut backend.health,
      )
      .unwrap();
    assert_eq!(disk.used(true), 0);
  }
}

#[test]
fn a_clock_rollback_across_intervals_blocks_count_cleanup() {
  let root = paths();
  let mut cfg = settings();
  cfg.rolling.interval_seconds = 10;
  cfg.rolling.max_files = 1;
  let mut backend = open_with(&root, Service::Authority, cfg);
  let disk = backend.disk.as_mut().unwrap();
  let dest = Destination::Error;
  let tomorrow =
    (disk.state.high.millis().div_euclid(86_400_000) + 1)
      * 86_400_000;
  let at = Timestamp::from_millis(tomorrow + 10_000).unwrap();
  let before =
    Timestamp::from_millis(tomorrow + 9_999).unwrap();
  disk.clock(at, &mut backend.health);
  for _ in 0..2 {
    disk.prepare(dest, at, MIB + 1).unwrap();
  }
  disk.clock(before, &mut backend.health);
  assert_eq!(
    disk.prepare(dest, before, 1),
    Err(Failure::Rotation)
  );
  disk.prune(before, &mut backend.health).unwrap();
  assert!(disk.state.incomplete);
  assert_eq!(closed(disk, dest).len(), 2);
}

#[test]
fn size_rolls_enforce_the_limit_before_the_next_tick() {
  let root = paths();
  let mut backend = open_backend(&root);
  let disk = backend.disk.as_mut().unwrap();
  let dest = Destination::Full(Category::Application);
  disk.settings.rolling.max_files = 1;
  for n in 1..=3 {
    let i = disk.state.active(dest).unwrap();
    let previous = disk.state.entries[i].id;
    disk.files[&dest].set_len(MIB).unwrap();
    disk.state.entries[i].length = MIB;
    disk
      .append(
        LogLine::fixture(dest, &[n]),
        disk.state.high,
        true,
        &mut backend.health,
      )
      .unwrap();
    let archives = closed(disk, dest);
    assert_eq!(archives.len(), 1);
    disk.log.verify(&archives[0], previous, MIB).unwrap();
    assert_eq!(
      disk.log.read_bytes(dest.file_name(), 1).unwrap(),
      [n]
    );
  }
  assert!(backend.health.take_notices().is_empty());
  assert_eq!(
    backend.health.status.lock().unwrap().early_removals,
    0
  );
}

#[test]
fn a_final_health_notice_can_also_roll_the_file() {
  let root = paths();
  let mut cfg = settings();
  cfg.rolling.max_files = 1;
  let mut backend = open_with(&root, Service::Authority, cfg);
  let disk = backend.disk.as_mut().unwrap();
  let dest = Destination::Full(Category::Application);
  let index =
    disk.prepare(dest, disk.state.high, MIB + 1).unwrap();
  let old = closed(disk, dest).remove(0);
  disk.files[&dest].set_len(MIB).unwrap();
  disk.state.entries[index].length = MIB;
  backend.health.notice(None, Code::LogIo, 1);
  backend.tick(true, &authority_logger(cfg));
  let disk = backend.disk.as_ref().unwrap();
  assert!(!backend.failed);
  assert_eq!(closed(disk, dest).len(), 1);
  assert!(disk.log.entry(&old).unwrap().is_none());
  assert_eq!(
    Record::from_line(
      &disk
        .log
        .read_bytes(dest.file_name(), MAX_LINE as u64)
        .unwrap()
    )
    .unwrap()
    .event,
    Event::LogHealth
  );
}

#[test]
fn cleanup_waits_for_a_successful_replacement_and_retries() {
  let root = paths();
  let mut backend = open_backend(&root);
  let disk = backend.disk.as_mut().unwrap();
  let dest = Destination::Full(Category::Db);
  disk.settings.rolling.max_files = 1;
  let at = disk.state.high;
  let index = disk.prepare(dest, at, MIB + 1).unwrap();
  let old = closed(disk, dest).remove(0);
  disk.state.entries[index].closed = Some(at);
  let collision = disk.state.entries[index].name();
  disk.state.entries[index].closed = None;
  drop(disk.log.create(&collision).unwrap());
  assert_eq!(
    disk.prepare(dest, at, MIB + 1),
    Err(Failure::Rotation)
  );
  assert!(disk.maintain(false, &mut backend.health).is_err());
  assert!(disk.log.entry(&old).unwrap().is_some());
  let log = root.path().join("log");
  fs::rename(log.join(&collision), log.join("unrelated"))
    .unwrap();
  disk.maintain(false, &mut backend.health).unwrap();
  assert_eq!(closed(disk, dest), [collision]);
  assert!(disk.log.entry(&old).unwrap().is_none());
  assert!(log.join("unrelated").is_file());
}

#[test]
fn release_of_a_snapshot_retries_count_cleanup_on_the_next_tick()
 {
  let root = paths();
  let mut backend = open_backend(&root);
  let disk = backend.disk.as_mut().unwrap();
  let dest = Destination::Full(Category::Db);
  disk.settings.rolling.max_files = 1;
  let snapshot = disk.snapshot(false).unwrap();
  for _ in 0..2 {
    disk.prepare(dest, disk.state.high, MIB + 1).unwrap();
  }
  let archives = closed(disk, dest);
  assert_eq!(archives.len(), 2);
  disk.maintain(false, &mut backend.health).unwrap();
  assert_eq!(closed(disk, dest), archives);
  drop(snapshot);
  disk.maintain(false, &mut backend.health).unwrap();
  assert_eq!(closed(disk, dest), archives[1..]);
  assert!(disk.log.entry(&archives[0]).unwrap().is_none());
}

#[test]
fn lowering_the_limit_reclaims_size_rolls_on_reopen_without_reusing_names()
 {
  let root = paths();
  let mut backend = open_backend(&root);
  let disk = backend.disk.as_mut().unwrap();
  let dest = Destination::Error;
  let security = Destination::Full(Category::UserSecurityOps);
  let logger = authority_logger(settings());
  for _ in 0..4 {
    for line in audit(&logger).lines() {
      let target = line.destination();
      disk
        .append(
          line,
          disk.state.high,
          true,
          &mut backend.health,
        )
        .unwrap();
      disk.prepare(target, disk.state.high, MIB + 1).unwrap();
    }
  }
  let archives = closed(disk, dest);
  let originals = closed(disk, security);
  assert_eq!(originals.len(), 4);
  assert_eq!(archives.len(), 4);
  let backup = "error.20251201.000001.log.bak";
  let private =
    Directory::open(&root.path().join("log")).unwrap();
  let _file = private.create(backup).unwrap();
  let id = private.entry(backup).unwrap().unwrap().id;
  drop(backend);
  let service = Service::Authority;
  let mut cfg = settings();
  cfg.rolling.max_files = 2;
  let mut backend = open_with(&root, service, cfg);
  let disk = backend.disk.as_mut().unwrap();
  assert_eq!(closed(disk, dest), archives[2..]);
  assert_eq!(closed(disk, security), originals);
  assert!(disk.snapshot(true).is_ok());
  for name in &archives[..2] {
    assert!(disk.log.entry(name).unwrap().is_none());
  }
  disk.prepare(dest, disk.state.high, MIB + 1).unwrap();
  disk
    .prune(disk.state.high, &mut backend.health)
    .unwrap();
  let after = closed(disk, dest);
  assert_eq!(after.len(), 2);
  assert_eq!(after[0], archives[3]);
  assert!(!archives.contains(&after[1]));
  assert!(disk.log.entry(dest.file_name()).unwrap().is_some());
  private.verify(backup, id, 0).unwrap();
}

#[test]
fn an_interrupted_batch_reconciles_removed_and_surviving_files()
{
  let root = paths();
  let mut backend = open_backend(&root);
  let disk = backend.disk.as_mut().unwrap();
  let dest = Destination::Full(Category::Db);
  for _ in 0..4 {
    disk.prepare(dest, disk.state.high, MIB + 1).unwrap();
  }
  let archives = closed(disk, dest);
  for segment in disk
    .state
    .entries
    .iter_mut()
    .filter(|s| s.dest == dest && s.closed.is_some())
    .take(3)
  {
    segment.removing = true;
  }
  disk.save().unwrap();
  disk.log.remove(&archives[0]).unwrap();
  drop(backend);
  let mut cfg = settings();
  cfg.rolling.max_files = 1;
  let mut recovered = open_with(&root, Service::Authority, cfg);
  let disk = recovered.disk.as_mut().unwrap();
  assert_eq!(closed(disk, dest), archives[3..]);
  assert!(!disk.state.incomplete);
  assert!(disk.snapshot(false).is_ok());
  assert_eq!(disk.log.names().unwrap().len(), 7);
}

#[test]
fn replacement_stops_the_batch_before_any_file_is_unlinked() {
  let root = paths();
  let mut backend = open_backend(&root);
  let disk = backend.disk.as_mut().unwrap();
  let dest = Destination::Full(Category::Application);
  for _ in 0..3 {
    disk.prepare(dest, disk.state.high, MIB + 1).unwrap();
  }
  disk.settings.rolling.max_files = 1;
  let archives = closed(disk, dest);
  let log = root.path().join("log");
  fs::rename(log.join(&archives[1]), log.join("backup"))
    .unwrap();
  let _replacement = disk.log.create(&archives[1]).unwrap();
  assert_eq!(
    disk.prune(disk.state.high, &mut backend.health),
    Err(Failure::Io)
  );
  for name in archives {
    assert!(disk.log.entry(&name).unwrap().is_some());
  }
  assert!(disk.state.entries.iter().all(|s| !s.removing));
}

#[test]
fn a_long_window_can_span_midnight_but_not_the_retention_period()
 {
  let root = paths();
  let mut cfg = settings();
  cfg.rolling.interval_seconds = 3 * 86_400;
  cfg.db_days = 1;
  let mut backend = open_with(&root, Service::Authority, cfg);
  let disk = backend.disk.as_mut().unwrap();
  let period = i64::from(cfg.rolling.interval_seconds) * 1000;
  let start =
    (disk.state.high.millis().div_euclid(period) + 1) * period;
  let hour = |h| {
    Timestamp::from_millis(start + h * 3_600_000_i64).unwrap()
  };
  let db = Destination::Full(Category::Db);
  let app = Destination::Full(Category::Application);
  for h in [12, 25, 36, 72] {
    disk.clock(hour(h), &mut backend.health);
    for dest in [app, db] {
      disk
        .append(
          LogLine::fixture(dest, b"x"),
          hour(h),
          false,
          &mut backend.health,
        )
        .unwrap();
    }
    assert_eq!(closed(disk, app).len(), usize::from(h == 72));
    assert_eq!(
      closed(disk, db).len(),
      usize::from(h >= 36) + usize::from(h == 72)
    );
  }
}

#[cfg(feature = "authority-audit")]
#[test]
fn delayed_reservations_keep_their_original_deadline_across_restarts()
 {
  let root = paths();
  let cfg = settings();
  let logger = authority_logger(cfg);
  let mut backend = open_backend(&root);
  let disk = backend.disk.as_mut().unwrap();
  let deadline =
    catalog::deadline(disk.state.high, 365).unwrap();
  let item = audit(&logger).retain_until(deadline);
  disk.write(&item, true, &mut backend.health).unwrap();
  let dest = Destination::Full(Category::UserSecurityOps);
  drop(backend);
  let mut backend = open_backend(&root);
  let disk = backend.disk.as_mut().unwrap();
  let i = disk.state.active(dest).unwrap();
  assert_eq!(disk.state.entries[i].expires, deadline);
  disk.prepare(dest, disk.state.high, MIB + 1).unwrap();
  let name = disk.state.entries[i].name();
  disk
    .prune(
      catalog::deadline(disk.state.high, 220).unwrap(),
      &mut backend.health,
    )
    .unwrap();
  assert!(disk.log.entry(&name).unwrap().is_some());
  disk.prune(deadline, &mut backend.health).unwrap();
  assert!(disk.log.entry(&name).unwrap().is_none());
}
