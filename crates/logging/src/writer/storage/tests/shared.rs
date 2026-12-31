use super::*;
use crate::Stage;
use nix::unistd::{self, Gid};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::{
  os::unix::fs::{MetadataExt, symlink},
  process::Command,
};

fn mode(path: &Path, bits: u32) {
  fs::set_permissions(path, fs::Permissions::from_mode(bits))
    .unwrap();
}

fn share(log: &Path) -> u32 {
  let current = fs::metadata(log).unwrap().gid();
  let group = unistd::getgroups()
    .unwrap()
    .into_iter()
    .find(|g| g.as_raw() != 0 && g.as_raw() != current)
    .unwrap_or_else(|| {
      if current == 0 {
        Gid::from_raw(4000)
      } else {
        Gid::from_raw(current)
      }
    });
  let dir = File::open(log).unwrap();
  unistd::fchown(&dir, None, Some(group)).unwrap();
  mode(log, 0o2750);
  group.as_raw()
}

fn permissions(path: &Path, bits: u32) -> fs::Metadata {
  let info = fs::metadata(path).unwrap();
  assert_eq!(info.mode() & 0o7777, bits);
  assert_eq!(info.uid(), unistd::geteuid().as_raw());
  info
}

fn start(
  root: &TempDir,
  service: Service,
  maintenance: bool,
) -> Result<Backend> {
  Backend::open(
    service,
    LoggingSettings::for_service(service),
    &root.path().join("log"),
    &root.path().join("data"),
    maintenance,
    Health::new(service, Default::default()),
  )
}

#[test]
fn both_roles_inherit_the_group_and_keep_private_generations() {
  for &service in Service::ALL {
    let root = paths();
    let log = root.path().join("log");
    let old = log.join("db.log");
    File::create(&old).unwrap();
    mode(&old, 0o600);
    let private = permissions(&old, 0o600);
    let gid = share(&log);
    let mut backend = start(&root, service, false).unwrap();
    let disk = backend.disk.as_mut().unwrap();
    let at = disk.state.high;
    for dest in destinations(service) {
      let path = log.join(dest.file_name());
      let previous = disk.state.active(dest).unwrap();
      let before = if path == old {
        permissions(&path, 0o600)
      } else {
        let info = permissions(&path, 0o640);
        assert_eq!(info.gid(), gid);
        info
      };
      disk.prepare(dest, at, u64::MAX).unwrap();
      let archived =
        log.join(disk.state.entries[previous].name());
      let saved =
        permissions(&archived, before.mode() & 0o7777);
      assert_eq!(saved.ino(), before.ino());
      assert_eq!(saved.gid(), before.gid());
      if path == old {
        assert_eq!(saved.ino(), private.ino());
        assert_eq!(saved.gid(), private.gid());
      }
      assert_eq!(permissions(&path, 0o640).gid(), gid);
    }
    drop(backend);
    let mut restarted = start(&root, service, false).unwrap();
    let disk = restarted.disk.as_mut().unwrap();
    assert!(!disk.state.incomplete);
    assert!(disk.snapshot(false).is_ok());
    for segment in &disk.state.entries {
      let path = log.join(segment.name());
      if segment.dest.file_name() == "db.log"
        && segment.closed.is_some()
      {
        assert_eq!(
          permissions(&path, 0o600).ino(),
          private.ino()
        );
      } else {
        assert_eq!(permissions(&path, 0o640).gid(), gid);
      }
    }
    let state = root.path().join("data/log-state");
    permissions(&state, 0o700);
    permissions(&state.join("maintenance"), 0o700);
    permissions(&state.join("segments.json"), 0o600);
  }
}

#[test]
fn maintenance_keeps_the_handoff_private_and_replays_to_shared_logs()
 {
  let root = paths();
  let log = root.path().join("log");
  let gid = share(&log);
  let service = Service::Authority;
  let mut server = start(&root, service, false).unwrap();
  let cli = start(&root, service, true).unwrap();
  let spool = cli.spool.as_ref().unwrap();
  let logger = Logger::new(
    service,
    LoggingSettings::for_service(service),
    Arc::new(Queue::new(service, true)),
  )
  .unwrap();
  let row = logger
    .root()
    .unwrap()
    .event(Event::JobRun, Level::Error)
    .operation(Operation::AdminReindex)
    .stage(Stage::Stop)
    .outcome(Outcome::Failure)
    .code(Code::JobFailed)
    .build()
    .unwrap();
  let item = Prepared::from_record(row).unwrap();
  spool.stage(&item).unwrap();
  let pending = root.path().join("data/log-state/maintenance");
  let path = fs::read_dir(&pending)
    .unwrap()
    .next()
    .unwrap()
    .unwrap()
    .path();
  permissions(&path, 0o600);
  let disk = server.disk.as_mut().unwrap();
  disk.collect(&mut server.health).unwrap();
  assert!(!path.exists());
  for line in item.lines() {
    let path = log.join(line.destination().file_name());
    assert_eq!(permissions(&path, 0o640).gid(), gid);
    assert_eq!(fs::read(path).unwrap(), line.bytes());
  }
  drop(cli);
  drop(server);
  let standalone = start(&root, service, true).unwrap();
  assert!(standalone.disk.is_some());
}

#[test]
fn invalid_names_links_and_permissions_fail_closed() {
  let root = paths();
  let log = root.path().join("log");
  let data = root.path().join("data");
  let service = Service::Authority;
  let open = || start(&root, service, false);
  for bits in [0o750, 0o2700, 0o2751, 0o2770] {
    mode(&log, bits);
    assert!(open().is_err());
  }
  let gid = share(&log);
  for name in [
    "conn_authority.log",
    "db.20260229.000001.log",
    "db.20260301.000000.log",
    "db.20260301.00001.log",
    "db.00000101.000001.log",
    "db.log.bak",
  ] {
    let path = log.join(name);
    File::create(&path).unwrap();
    mode(&path, 0o640);
    assert!(open().is_err());
    fs::remove_file(path).unwrap();
  }
  let path = log.join("db.log");
  let outside = data.join("outside");
  File::create(&outside).unwrap();
  mode(&outside, 0o600);
  symlink(&outside, &path).unwrap();
  assert!(open().is_err());
  fs::remove_file(&path).unwrap();
  fs::hard_link(&outside, &path).unwrap();
  assert!(open().is_err());
  fs::remove_file(&path).unwrap();
  if fs::metadata(&outside).unwrap().gid() != gid {
    fs::rename(&outside, &path).unwrap();
    mode(&path, 0o640);
    assert!(open().is_err());
    fs::remove_file(&path).unwrap();
  }
  unistd::mkfifo(&path, nix::sys::stat::Mode::S_IRUSR).unwrap();
  assert!(open().is_err());
  fs::remove_file(&path).unwrap();
  drop(open().unwrap());
  for bits in [0o604, 0o644, 0o660, 0o4640] {
    mode(&path, bits);
    assert!(open().is_err());
  }
  mode(&path, 0o640);
  mode(&log, 0o700);
  assert!(open().is_err());
  mode(&log, 0o2750);
  for dir in [
    data.clone(),
    data.join("log-state"),
    data.join("log-state/maintenance"),
  ] {
    mode(&dir, 0o2750);
    assert!(open().is_err());
    mode(&dir, 0o700);
  }
  let state = data.join("log-state/segments.json");
  mode(&state, 0o640);
  assert!(open().is_err());
  mode(&state, 0o600);
  assert!(open().is_ok());
  let private = Directory::open(&data).unwrap();
  for name in ["log-admin", "log-keys"] {
    let dir = private.child(name).unwrap();
    dir.create("db.log").unwrap();
    mode(&data.join(name).join("db.log"), 0o640);
    assert!(dir.read("db.log").is_err());
    mode(&data.join(name), 0o2750);
    assert!(private.existing(name).is_err());
  }
}

#[test]
fn active_descriptors_reject_policy_changes_and_masked_acls() {
  let root = paths();
  let log = root.path().join("log");
  let path = log.join("db.log");
  let service = Service::Authority;
  let open = || start(&root, service, false);
  share(&log);
  let mut backend = open().unwrap();
  let disk = backend.disk.as_mut().unwrap();
  let dest = Destination::Full(Category::Db);
  let at = disk.state.high;
  let mut append = || {
    disk.append(
      LogLine::fixture(dest, b"x"),
      at,
      true,
      &mut backend.health,
    )
  };
  mode(&log, 0o700);
  assert!(append().is_err());
  mode(&log, 0o2750);
  let acl = |path: &Path, rule: &str| {
    Command::new("setfacl")
      .args(["-m", rule])
      .arg(path)
      .output()
      .is_ok_and(|result| result.status.success())
  };
  if !acl(&log, "d:u:27112:r-x") {
    return;
  }
  assert!(append().is_err());
  assert!(open().is_err());
  let clear = |path: &Path| {
    assert!(
      Command::new("setfacl")
        .arg("-b")
        .arg(path)
        .output()
        .unwrap()
        .status
        .success()
    );
  };
  clear(&log);
  mode(&log, 0o2750);
  assert!(acl(&log, "u:27112:r-x,m:r-x"));
  assert!(append().is_err());
  clear(&log);
  mode(&log, 0o2750);
  assert!(acl(&path, "u:27112:r--,m:r--"));
  assert_eq!(permissions(&path, 0o640).len(), 0);
  assert!(append().is_err());
  assert!(disk.snapshot(false).is_err());
  assert!(disk.log.log_bytes("db.log").is_err());
  assert_eq!(permissions(&path, 0o640).len(), 0);
  clear(&path);
  mode(&path, 0o640);
  let index = disk.state.active(dest).unwrap();
  disk.prepare(dest, at, u64::MAX).unwrap();
  let archived = log.join(disk.state.entries[index].name());
  assert!(acl(&archived, "u:27112:r--,m:r--"));
  assert!(disk.remove(&[index]).is_err());
  assert!(archived.exists());
  drop(backend);
  assert!(open().is_err());
  mode(&archived, 0o600);
  assert!(open().is_err());
  clear(&archived);
  assert!(open().is_ok());
}
