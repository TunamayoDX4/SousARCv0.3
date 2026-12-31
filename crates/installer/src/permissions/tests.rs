use super::*;
use nix::unistd::{Gid, Uid, getegid, geteuid};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::{
  fs,
  os::unix::fs::{MetadataExt, PermissionsExt, symlink},
};

fn temp_root() -> (tempfile::TempDir, std::path::PathBuf) {
  let dir = tempfile::tempdir().unwrap();
  let root = dir.path().canonicalize().unwrap();
  (dir, root)
}

fn create(
  root: &Path,
  relative: &str,
  directory: bool,
) -> std::path::PathBuf {
  let path = root.join(relative);
  if directory {
    fs::create_dir_all(&path).unwrap();
  } else {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, b"fixture").unwrap();
  }
  path
}

fn chmod(path: &Path, mode: u32) {
  fs::set_permissions(path, fs::Permissions::from_mode(mode))
    .unwrap();
}

#[test]
fn applies_and_checks_every_permission_class() {
  let (_dir, root) = temp_root();
  let policy = Policy::new(false, &Role::ALL).unwrap();
  let fixtures = [
    ("usr/bin", true, 0o755),
    ("etc/sousarc", true, 0o755),
    ("var/cache/sousarc", true, 0o755),
    ("usr/bin/sousarc-authority-server", false, 0o755),
    ("usr/bin/sousarc-content-server", false, 0o755),
    (LogsPaths::EXECUTABLE, false, 0o755),
    (LogsPaths::BUILD_INFO, false, 0o644),
    (LogsPaths::MANIFEST, false, 0o644),
    (LogsPaths::SIGNATURE, false, 0o644),
    (
      "usr/share/sousarc/info/build-info-authority.json",
      false,
      0o644,
    ),
    (
      "usr/share/sousarc/info/build-info-web.json",
      false,
      0o644,
    ),
    (
      "usr/share/sousarc/info/manifest-content.json.sig",
      false,
      0o644,
    ),
    (
      "usr/share/sousarc/keys/private/signature-priv.pem",
      false,
      0o400,
    ),
    (
      "usr/share/sousarc/keys/authority/private/as_product-priv.pem",
      false,
      0o400,
    ),
    (
      "usr/share/sousarc/keys/content/public/cs_product.pem.sig",
      false,
      0o644,
    ),
    (
      "usr/share/sousarc/keys/public/signature.pem",
      false,
      0o644,
    ),
    ("usr/share/sousarc/keys/private", true, 0o500),
    ("usr/share/sousarc/keys/authority/private", true, 0o500),
    ("usr/share/sousarc/frontend", true, 0o755),
    (
      "usr/share/sousarc/frontend/assets/index.js",
      false,
      0o644,
    ),
    (
      "usr/share/sousarc/dictionaries/version/terms",
      false,
      0o644,
    ),
    ("usr/share/sousarc/assets/default.css", false, 0o644),
    ("etc/sousarc/authority", true, 0o750),
    ("etc/sousarc/content/content-server.toml", false, 0o640),
    ("etc/sousarc/authority/tls", true, 0o750),
    ("etc/sousarc/authority/tls/authority.key", false, 0o640),
    ("etc/sousarc/content/tls/custom/ca.pem", false, 0o640),
    ("var/lib/sousarc/authority", true, 0o700),
    ("var/lib/sousarc/authority/db", true, 0o700),
    ("var/lib/sousarc/authority/db/part/data", false, 0o600),
    (
      "var/lib/sousarc/authority/images/source.jpg",
      false,
      0o600,
    ),
    (
      "var/lib/sousarc/content/connect-keys/private",
      true,
      0o700,
    ),
    (
      "var/lib/sousarc/content/connect-keys/private/client.key",
      false,
      0o600,
    ),
    (
      "var/lib/sousarc/content/connect-keys/public/client.pem",
      false,
      0o600,
    ),
    ("var/log/sousarc/authority/2026/log", false, 0o600),
    ("var/cache/sousarc/content", true, 0o700),
    ("var/cache/sousarc/content/cache", false, 0o600),
  ];
  for (relative, directory, _) in fixtures {
    create(&root, relative, directory);
  }
  // Do the file entries before making their signing key directories read-only.
  for (relative, directory, expected) in fixtures {
    let path = root.join(relative);
    chmod(&path, if directory { 0o777 } else { 0o666 });
    assert!(policy.check(&root, &path).is_err());
    policy.apply(&root, &path).unwrap();
    policy.check(&root, &path).unwrap();
    policy.apply(&root, &path).unwrap();
    let meta = path.metadata().unwrap();
    assert_eq!(meta.mode() & 0o7777, expected);
    assert_eq!(meta.uid(), geteuid().as_raw());
    assert_eq!(meta.gid(), getegid().as_raw());
  }
  for (relative, directory, mode) in fixtures {
    if directory && mode == 0o500 {
      chmod(&root.join(relative), 0o700);
    }
  }
}

#[test]
fn clears_inherited_group_and_setgid() {
  let (_dir, root) = temp_root();
  let policy = Policy::new(false, &Role::ALL).unwrap();
  let parent = create(&root, "etc/sousarc", true);
  // Use a supplementary group when available to exercise an actual GID
  // change, without making any changes to the user's account.
  // nix does not expose getgroups on Apple targets. Exercise the same
  // setgid cleanup there with the effective group.
  #[cfg(target_vendor = "apple")]
  let inherited = getegid();
  #[cfg(not(target_vendor = "apple"))]
  let inherited = nix::unistd::getgroups()
    .unwrap()
    .into_iter()
    .find(|gid| *gid != getegid())
    .unwrap_or_else(getegid);
  nix::unistd::chown(&parent, None, Some(inherited)).unwrap();
  chmod(&parent, 0o2770);
  let config_dir = create(&root, "etc/sousarc/content", true);
  let config = create(
    &root,
    "etc/sousarc/content/content-server.toml",
    false,
  );
  assert_eq!(
    config_dir.metadata().unwrap().gid(),
    inherited.as_raw()
  );
  assert_eq!(
    config_dir.metadata().unwrap().mode() & 0o2000,
    0o2000
  );
  assert!(policy.check(&root, &config_dir).is_err());
  policy.apply(&root, &config_dir).unwrap();
  policy.apply(&root, &config).unwrap();
  assert_eq!(
    config_dir.metadata().unwrap().mode() & 0o7777,
    0o750
  );
  assert_eq!(
    config_dir.metadata().unwrap().gid(),
    getegid().as_raw()
  );
  assert_eq!(
    config.metadata().unwrap().gid(),
    getegid().as_raw()
  );
}

#[test]
fn rejects_paths_outside_the_selected_layout() {
  let (_dir, root) = temp_root();
  let policy = Policy::new(false, &[Role::Authority]).unwrap();
  let paths = [
    "usr/bin/other-command",
    "usr/bin/sousarc-content-server",
    "usr/share/sousarc/info/build-info-web.json",
    "usr/share/sousarc/info/extra.json",
    "usr/share/sousarc/keys/private/extra.pem",
    "usr/share/sousarc/keys/content/private/cs_product-priv.pem",
    "var/lib/sousarc/content/db/file",
    "var/lib/sousarc/authority/extra-file",
    "etc/sousarc/authority/extra.toml",
  ];
  for relative in paths {
    let path = create(&root, relative, false);
    chmod(&path, 0o666);
    assert!(policy.apply(&root, &path).is_err());
    assert!(policy.check(&root, &path).is_err());
    assert_eq!(path.metadata().unwrap().mode() & 0o7777, 0o666);
  }
  let (_other_dir, other_root) = temp_root();
  let outside = create(
    &other_root,
    "usr/bin/sousarc-authority-server",
    false,
  );
  assert!(policy.apply(&root, &outside).is_err());
  assert!(policy.apply(&root, &root).is_err());
  assert!(
    policy.apply(Path::new("relative"), &outside).is_err()
  );
  assert!(policy.apply(&root, Path::new("relative")).is_err());
  assert!(
    policy
      .apply(
        &root,
        &root.join("usr/bin/../bin/sousarc-authority-server")
      )
      .is_err()
  );
}

#[test]
fn rejects_links_and_special_files() {
  let (_dir, root) = temp_root();
  let (_other_dir, outside) = temp_root();
  let target =
    create(&outside, "usr/bin/sousarc-authority-server", false);
  chmod(&target, 0o600);
  let policy = Policy::new(false, &[Role::Authority]).unwrap();
  let link = root.join("usr");
  symlink(outside.join("usr"), &link).unwrap();
  let executable =
    root.join("usr/bin/sousarc-authority-server");
  assert!(policy.apply(&root, &executable).is_err());
  assert!(policy.check(&root, &executable).is_err());
  fs::remove_file(&link).unwrap();
  fs::create_dir_all(executable.parent().unwrap()).unwrap();
  symlink(&target, &executable).unwrap();
  assert!(policy.apply(&root, &executable).is_err());
  assert!(policy.check(&root, &executable).is_err());
  fs::remove_file(&executable).unwrap();
  fs::hard_link(&target, &executable).unwrap();
  assert!(policy.apply(&root, &executable).is_err());
  assert!(policy.check(&root, &executable).is_err());
  assert_eq!(target.metadata().unwrap().mode() & 0o7777, 0o600);
  fs::remove_file(&executable).unwrap();
  nix::unistd::mkfifo(
    &executable,
    nix::sys::stat::Mode::S_IRUSR,
  )
  .unwrap();
  assert!(policy.apply(&root, &executable).is_err());
  assert!(policy.check(&root, &executable).is_err());
  fs::remove_file(&executable).unwrap();
  fs::create_dir(&executable).unwrap();
  assert!(policy.apply(&root, &executable).is_err());
  assert!(policy.check(&root, &executable).is_err());
  let bin = root.join("usr/bin");
  fs::remove_dir_all(&bin).unwrap();
  fs::write(&bin, "not a directory").unwrap();
  assert!(policy.apply(&root, &bin).is_err());
  assert!(policy.check(&root, &bin).is_err());
  let root_link = outside.join("linked-root");
  symlink(&root, &root_link).unwrap();
  assert!(
    policy
      .apply(&root_link, &root_link.join("usr/bin"))
      .is_err()
  );
}

#[test]
fn service_ids_must_be_nonzero_and_distinct() {
  use super::unix::{Account, validate_account};
  let account = |uid, gid| Account {
    uid: Uid::from_raw(uid),
    gid: Gid::from_raw(gid),
  };
  assert!(validate_account(account(1, 1), []).is_ok());
  assert!(validate_account(account(0, 1), []).is_err());
  assert!(validate_account(account(1, 0), []).is_err());
  assert!(
    validate_account(account(1, 1), [account(1, 2)]).is_err()
  );
  assert!(
    validate_account(account(1, 1), [account(2, 1)]).is_err()
  );
  assert!(
    validate_account(account(1, 1), [account(2, 2)]).is_ok()
  );
  if !geteuid().is_root() {
    assert!(Policy::new(true, &Role::ALL).is_err());
  }
}

#[cfg(target_os = "linux")]
#[test]
fn permission_change_uses_the_opened_inode() {
  let (_dir, root) = temp_root();
  let (_other_dir, outside) = temp_root();
  let target = create(&outside, "different-file", false);
  let executable =
    create(&root, "usr/bin/sousarc-authority-server", false);
  let policy = Policy::new(false, &[Role::Authority]).unwrap();
  // O_PATH can operate on an unreadable file and safely retain it when
  // the original directory entry is replaced.
  chmod(&executable, 0o000);
  chmod(&target, 0o600);
  let rule = policy.rule(&root, &executable).unwrap();
  let entry = super::unix::Entry::open(&executable).unwrap();
  let moved = root.join("usr/bin/moved");
  fs::rename(&executable, &moved).unwrap();
  symlink(&target, &executable).unwrap();
  entry
    .apply(rule, policy.accounts.owner(rule.owner).unwrap())
    .unwrap();
  assert_eq!(moved.metadata().unwrap().mode() & 0o7777, 0o755);
  assert_eq!(target.metadata().unwrap().mode() & 0o7777, 0o600);
  assert!(policy.apply(&root, &executable).is_err());
}

#[test]
fn logging_rejects_wrong_owner_mode_and_special_files_without_repair()
 {
  let (_dir, root) = temp_root();
  let policy = Policy::new(false, &Role::ALL).unwrap();
  for role in Role::ALL {
    let layout = Layout::new(&root, role);
    for dir in [layout.data(), layout.log()] {
      fs::create_dir_all(&dir).unwrap();
      policy.apply(&root, &dir).unwrap();
    }
    policy.prepare_logging(&layout).unwrap();
    let state = layout.log_state();
    let dir = layout.log_maintenance();
    chmod(&dir, 0o750);
    assert!(policy.prepare_logging(&layout).is_err());
    assert_eq!(dir.metadata().unwrap().mode() & 0o777, 0o750);
    chmod(&dir, 0o700);
    let pipe = state.join("pending");
    nix::unistd::mkfifo(&pipe, nix::sys::stat::Mode::S_IRUSR)
      .unwrap();
    assert!(policy.check_logging(&layout, false).is_err());
    fs::remove_file(pipe).unwrap();
    if geteuid().is_root() {
      nix::unistd::chown(
        &dir,
        Some(Uid::from_raw(10001)),
        None,
      )
      .unwrap();
      assert!(policy.prepare_logging(&layout).is_err());
      assert_eq!(dir.metadata().unwrap().uid(), 10001);
      nix::unistd::chown(&dir, Some(geteuid()), None).unwrap();
    }
    policy.check_logging(&layout, false).unwrap();
  }
}

#[cfg(target_os = "linux")]
#[test]
fn log_inspection_uses_the_open_directory_and_service_account()
{
  use super::unix::{Account, Entry};

  let (_dir, root) = temp_root();
  let log = create(&root, "log", true);
  chmod(&log, 0o700);
  let file = create(&log, "error.log", false);
  chmod(&file, 0o600);
  let entry = Entry::open(&log).unwrap();
  let owner = Account {
    uid: geteuid(),
    gid: getegid(),
  };
  let check = |owner| entry.check_logs(Role::Content, owner);
  let wrong_gid = Account {
    gid: Gid::from_raw(owner.gid.as_raw() ^ 1),
    ..owner
  };
  assert!(check(owner).is_ok());
  assert!(check(wrong_gid).is_err());
  chmod(&file, 0o640);
  assert!(check(owner).is_err());
  chmod(&file, 0o600);

  if owner.gid.as_raw() == 0 {
    chmod(&log, 0o2750);
    assert!(check(owner).is_err());
    nix::unistd::chown(&log, None, Some(Gid::from_raw(4000)))
      .unwrap();
  }
  chmod(&log, 0o2750);
  assert!(check(wrong_gid).is_ok());
  let wrong_uid = Account {
    uid: Uid::from_raw(owner.uid.as_raw() ^ 1),
    ..owner
  };
  assert!(check(wrong_uid).is_err());

  let moved = root.join("moved");
  fs::rename(&log, &moved).unwrap();
  symlink(&root, &log).unwrap();
  assert!(check(owner).is_ok());
  assert!(
    Entry::open(&log)
      .unwrap()
      .check_logs(Role::Content, owner)
      .is_err()
  );
  chmod(&moved.join("error.log"), 0o644);
  assert!(check(owner).is_err());
}

#[cfg(target_os = "linux")]
#[test]
fn log_inspection_rejects_unsafe_entries_without_repair() {
  use std::os::unix::ffi::OsStrExt;

  let (_dir, root) = temp_root();
  let policy = Policy::new(false, &Role::ALL).unwrap();
  let layout = Layout::new(&root, Role::Content);
  let dir = layout.log();
  for path in [layout.data(), dir.clone()] {
    fs::create_dir_all(&path).unwrap();
    policy.apply(&root, &path).unwrap();
  }
  policy.prepare_logging(&layout).unwrap();
  let reject = || {
    assert!(policy.check_logging(&layout, false).is_err());
    assert!(policy.prepare_logging(&layout).is_err());
  };
  for mode in [0o750, 0o2700, 0o2770, 0o2751] {
    chmod(&dir, mode);
    reject();
    assert_eq!(dir.metadata().unwrap().mode() & 0o7777, mode);
  }
  if getegid().as_raw() == 0 {
    nix::unistd::chown(&dir, None, Some(Gid::from_raw(4000)))
      .unwrap();
  }
  chmod(&dir, 0o2750);
  let file = create(&dir, "conn_authority.log", false);
  chmod(&file, 0o640);
  policy.check_logging(&layout, false).unwrap();
  if geteuid().is_root() {
    nix::unistd::chown(&file, Some(Uid::from_raw(10001)), None)
      .unwrap();
    reject();
    nix::unistd::chown(&file, Some(geteuid()), None).unwrap();
  }
  for mode in [0o644, 0o660, 0o4640] {
    chmod(&file, mode);
    reject();
    assert_eq!(file.metadata().unwrap().mode() & 0o7777, mode);
  }
  chmod(&file, 0o640);
  for name in [
    b"error.log.1".as_slice(),
    b"db.20260229.000001.log",
    b"\xff.log",
  ] {
    let invalid = dir.join(std::ffi::OsStr::from_bytes(name));
    fs::rename(&file, &invalid).unwrap();
    reject();
    chmod(&invalid, 0o600);
    policy.check_logging(&layout, false).unwrap();
    fs::rename(&invalid, &file).unwrap();
    chmod(&file, 0o640);
  }
  let alias = dir.join("error.log");
  fs::hard_link(&file, &alias).unwrap();
  reject();
  fs::remove_file(&alias).unwrap();
  symlink(&file, &alias).unwrap();
  reject();
  fs::remove_file(&alias).unwrap();
  nix::unistd::mkfifo(&alias, nix::sys::stat::Mode::S_IRUSR)
    .unwrap();
  reject();
  fs::remove_file(&alias).unwrap();

  for path in [
    layout.db(),
    layout.connect_keys().join("private"),
    layout.log_state(),
    layout.log_maintenance(),
  ] {
    fs::create_dir_all(&path).unwrap();
    chmod(&path, 0o2750);
    assert!(policy.check(&root, &path).is_err());
    chmod(&path, 0o700);
    let item = create(&path, "error.log", false);
    chmod(&item, 0o640);
    assert!(policy.check(&root, &item).is_err());
    if path.starts_with(layout.log_state()) {
      reject();
    }
    fs::remove_file(item).unwrap();
  }
  policy.check_logging(&layout, false).unwrap();
}

#[cfg(target_os = "linux")]
#[test]
fn log_inspection_rejects_access_and_default_acls() {
  use super::unix::{Account, Entry};

  let (_dir, root) = temp_root();
  let dir = create(&root, "log", true);
  let file = create(&dir, "error.log", false);
  chmod(&dir, 0o700);
  chmod(&file, 0o600);
  let entry = Entry::open(&dir).unwrap();
  let owner = Account {
    uid: geteuid(),
    gid: getegid(),
  };
  let check = || entry.check_logs(Role::Authority, owner);
  let set = |args: &[&str], path: &Path| {
    std::process::Command::new("setfacl")
      .args(args)
      .arg(path)
      .output()
      .is_ok_and(|output| output.status.success())
  };
  assert!(check().is_ok());
  // Exercise ACLs where the tool and filesystem support them.
  if !set(&["-m", "d:u:27112:r-x"], &dir) {
    return;
  }
  assert!(check().is_err());
  assert!(set(&["-k"], &dir));
  for path in [&dir, &file] {
    assert!(set(&["-m", "u:27112:r--,m:---"], path));
    assert!(check().is_err());
    assert!(set(&["-b"], path));
    assert!(check().is_ok());
  }
}
