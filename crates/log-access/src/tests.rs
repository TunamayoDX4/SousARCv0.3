use super::*;
use nix::{
  fcntl::{OFlag, open},
  unistd::{Gid, fchown},
};
use std::{
  fs::{File, OpenOptions, hard_link},
  os::unix::fs::OpenOptionsExt,
  process::Command,
};

fn mode(file: &File, bits: u32) {
  fchmod(file, Mode::from_bits_truncate(bits)).unwrap();
}

fn private(root: &std::path::Path, name: &str) -> File {
  OpenOptions::new()
    .create_new(true)
    .write(true)
    .mode(0o600)
    .open(root.join(name))
    .unwrap()
}

#[test]
fn only_explicit_delegation_allows_group_read() {
  let root = tempfile::tempdir().unwrap();
  let dir = File::open(root.path()).unwrap();
  mode(&dir, 0o700);
  let old = private(root.path(), "old");
  let personal = Policy::from_dir(&dir).unwrap();
  assert!(!personal.shared());
  assert!(personal.initialize_file(&old).is_ok());
  mode(&old, 0o640);
  assert!(personal.check_file(&old).is_err());
  mode(&old, 0o600);
  for bad in [0o750, 0o755, 0o2700, 0o2770, 0o2751] {
    mode(&dir, bad);
    assert!(Policy::from_dir(&dir).is_err());
  }
  if personal.gid() == 0 {
    mode(&dir, 0o2750);
    assert!(Policy::from_dir(&dir).is_err());
    fchown(&dir, None, Some(Gid::from_raw(4000))).unwrap();
  }
  mode(&dir, 0o2750);
  let shared = Policy::from_dir(&dir).unwrap();
  assert!(shared.shared());
  assert!(shared.check_file(&old).is_ok());
  assert!(fstat(&old).unwrap().st_mode & 0o7777 == 0o600);
  // A private file is acceptable for reading after delegation. A newly
  // created file must inherit the expected group before chmod is allowed.
  let wrong = Policy {
    gid: shared.gid().wrapping_add(1).max(1),
    ..shared
  };
  let unshared = private(root.path(), "unshared");
  assert!(wrong.initialize_file(&unshared).is_err());
  assert!(fstat(&unshared).unwrap().st_mode & 0o7777 == 0o600);
  let fresh = private(root.path(), "fresh");
  let mut stat = shared.initialize_file(&fresh).unwrap();
  assert!(
    stat.st_gid == shared.gid()
      && stat.st_mode & 0o7777 == 0o640
  );
  stat.st_gid ^= 1;
  assert!(!shared.accepts(&stat));
  stat.st_gid = shared.gid();
  stat.st_uid ^= 1;
  assert!(!shared.accepts(&stat));
  let pinned = open(
    root.path(),
    OFlag::O_PATH | OFlag::O_DIRECTORY,
    Mode::empty(),
  )
  .unwrap();
  assert!(Policy::from_dir(&pinned).unwrap() == shared);
  for bad in [0o660, 0o604, 0o644, 0o444, 0o4640] {
    mode(&fresh, bad);
    assert!(shared.check_file(&fresh).is_err());
  }
  mode(&fresh, 0o640);
  hard_link(
    root.path().join("fresh"),
    root.path().join("alias"),
  )
  .unwrap();
  assert!(shared.check_file(&fresh).is_err());
}

#[test]
fn acl_masks_cannot_grant_access() {
  let root = tempfile::tempdir().unwrap();
  let dir = File::open(root.path()).unwrap();
  mode(&dir, 0o700);
  let policy = Policy::from_dir(&dir).unwrap();
  let file = private(root.path(), "log");
  // Exercise real ACLs on systems with acl(1) tools and ACL support.
  let set = |entry: &str, path: &std::path::Path| {
    Command::new("setfacl")
      .args(["-m", entry])
      .arg(path)
      .output()
      .is_ok_and(|output| output.status.success())
  };
  if !set("d:u:27112:r-x", root.path()) {
    return;
  }
  assert!(Policy::from_dir(&dir).is_err());
  let pinned = |path: &std::path::Path| {
    open(path, OFlag::O_PATH | OFlag::O_NOFOLLOW, Mode::empty())
      .unwrap()
  };
  assert!(Policy::from_dir(&pinned(root.path())).is_err());
  assert!(set("u:27112:r--,m:---", &root.path().join("log")));
  assert!(policy.accepts(&fstat(&file).unwrap()));
  assert!(policy.check_file(&file).is_err());
  let log = pinned(&root.path().join("log"));
  assert!(policy.check_file(&log).is_err());
  assert!(policy.initialize_file(&file).is_err());
}

#[test]
fn only_whitelisted_files_and_real_calendar_dates() {
  for role in ["authority", "content"] {
    assert!(is_log_name(role, "error.log"));
    assert!(is_log_name(
      role,
      "user_security_ops.20240229.000001.log"
    ));
    for bad in [
      "error.log.1",
      "application.20260229.000001.log",
      "db.20261231.000000.log",
      "db.00000101.000001.log",
      "error.20260401.00001.log",
      "app.log",
      "../db.log",
      "error.２０２６.000001.log",
    ] {
      assert!(!is_log_name(role, bad));
    }
  }
  assert!(is_log_name("authority", "conn_content.log"));
  assert!(!is_log_name("content", "conn_content.log"));
  assert!(is_log_name("content", "conn_authority.log"));
  assert!(!is_log_name("unknown", "error.log"));
}
