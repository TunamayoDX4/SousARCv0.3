use super::*;
use crate::{
  Event, Level, LoggingSettings, Operation, Record, Service,
  Stage, writer::Writer,
};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use std::{
  fs::{self, OpenOptions},
  io::{Seek, SeekFrom, Write},
  mem::size_of_val,
  os::windows::{
    ffi::OsStrExt,
    fs::{OpenOptionsExt, symlink_dir, symlink_file},
    io::AsRawHandle,
  },
  path::PathBuf,
  ptr::null_mut,
  time::Duration,
};
use windows_sys::Win32::{
  Foundation::ERROR_SUCCESS,
  Security::{
    ACL, ACL_REVISION, AddAccessAllowedAce,
    Authorization::{SE_FILE_OBJECT, SetSecurityInfo},
    CreateWellKnownSid, DACL_SECURITY_INFORMATION,
    InitializeAcl, PROTECTED_DACL_SECURITY_INFORMATION,
    SECURITY_ATTRIBUTES, SECURITY_MAX_SID_SIZE, WinWorldSid,
  },
  Storage::FileSystem::{
    CreateDirectoryW, FILE_ALL_ACCESS,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_SHARE_READ,
    FILE_SHARE_WRITE, WRITE_DAC,
  },
};

pub(super) struct Fixture {
  _temp: tempfile::TempDir,
  path: PathBuf,
}

impl Fixture {
  pub(super) fn new() -> Self {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("収集 ログ");
    let mut wide: Vec<_> =
      path.as_os_str().encode_wide().collect();
    wide.push(0);
    security::create(true, |sd| {
      let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd.cast_mut().cast(),
        bInheritHandle: 0,
      };
      // SAFETY: the fixture path is NUL terminated. The
      // private descriptor is live throughout this call.
      if unsafe { CreateDirectoryW(wide.as_ptr(), &attributes) }
        == 0
      {
        return Err(Failure::Io);
      }
      Ok(())
    })
    .unwrap();
    Self { _temp: temp, path }
  }

  pub(super) fn open(&self) -> Directory {
    Directory::open(&self.path).unwrap()
  }
}

fn put(file: &mut File, bytes: &[u8]) {
  file.write_all(bytes).unwrap();
  file.sync_all().unwrap();
}

#[test]
fn accepts_inheritance_only_inside_a_private_tree() {
  let root = Fixture::new();
  let path = root.path.join("legacy");
  fs::create_dir(&path).unwrap();
  drop(File::create(path.join("db.log")).unwrap());
  let legacy = Directory::open(&path).unwrap();
  assert!(!security::check(&legacy.file, true).unwrap());
  let mut file = legacy.append("db.log").unwrap();
  put(&mut file, b"row\n");
  drop(file);
  let child = legacy.child("log-keys").unwrap();
  assert!(security::check(&child.file, true).unwrap());
  let mut key = child.create("actor-test").unwrap();
  assert!(security::check(&key, false).unwrap());
  put(&mut key, &[0; 64]);
  drop(key);
  child.sync().unwrap();
  let read = child.read_bytes("actor-test", 64).unwrap();
  assert_eq!(read.len(), 64);
  child
    .rename("actor-test", "isolated-actor-test")
    .unwrap();
  child.remove("isolated-actor-test").unwrap();
}

#[test]
fn enumeration_uses_independent_directory_cursors() {
  let root = Fixture::new();
  let dir = root.open();
  let long = "x".repeat(255);
  drop(dir.create(&long).unwrap());
  drop(dir.create("db.log").unwrap());
  let mut expected = vec![long, "db.log".to_owned()];
  expected.sort();
  for _ in 0..2 {
    let mut actual = dir.names().unwrap();
    actual.sort();
    assert!(actual == expected);
  }
}

#[test]
fn handoff_only_counts_empty_directories_including_hidden_locks()
 {
  let root = Fixture::new();
  let dir = root.open();
  let mut child = dir.child("unexpected.ready").unwrap();
  let used =
    crate::writer::maintenance::usage(&dir, false).unwrap();
  assert_eq!(used.count, 1);
  assert_eq!(used.damaged, 1);
  assert_eq!(
    used.bytes,
    native::check(&child.file, true).unwrap().len
  );
  assert!(used.ready.is_empty());
  assert!(child.try_lock().unwrap());
  // Directory::names intentionally omits the lock. An empty
  // view is insufficient evidence that the child is empty.
  assert!(child.names().unwrap().is_empty());
  assert!(
    crate::writer::maintenance::usage(&dir, false).is_err()
  );
  assert!(
    crate::writer::maintenance::usage(&dir, true).is_err()
  );
}

#[test]
fn refuses_ambiguous_names_and_nonlocal_roots() {
  for name in [
    "",
    ".",
    "..",
    "x.",
    "x ",
    "x/y",
    "x\\y",
    "x:stream",
    "x\0y",
    "x\n",
    "CON",
    "prn.log",
    "Aux .log",
    "nul",
    "COM1.log",
    "Lpt0",
    "lpt²",
    "COM³.test",
    "CONIN$",
    "CONOUT$",
    "CLOCK$",
    "a?b",
    "a*b",
    "a|b",
    "x<y",
    "x>y",
  ] {
    assert!(component(name).is_err());
  }
  for name in [LOCK, ".SOUSARC.LOCK", "APPLIC~1.LOG", "a b"] {
    assert!(managed(name).is_err());
  }
  assert!(managed(&"x".repeat(256)).is_err());
  assert!(managed(&"x".repeat(255)).is_ok());
  for path in [
    r"\\host\share\log",
    r"\\?\UNC\host\share\log",
    r"\\.\C:\log",
    r"C:relative",
    r"\log",
    r"C:\log\..\other",
    r"C:\",
  ] {
    assert!(Directory::open(Path::new(path)).is_err());
  }
}

#[test]
fn appends_only_and_keeps_files_and_ancestors_pinned() {
  let root = Fixture::new();
  let log = root.open();
  log.check_space().unwrap();
  let mut active = log.create("application.log").unwrap();
  put(&mut active, b"old\n");
  let before = log.entry("application.log").unwrap().unwrap();
  assert!(log.create("application.log").is_err());
  assert!(log.append("application.log").is_err());
  assert!(log.entry("APPLICATION.LOG").is_err());
  assert!(log.rename("application.log", "other.log").is_err());
  assert!(log.remove("application.log").is_err());
  assert!(
    fs::rename(&root.path, root.path.with_extension("other"))
      .is_err()
  );
  assert!(
    fs::rename(
      root._temp.path(),
      root._temp.path().with_extension("other")
    )
    .is_err()
  );
  assert_eq!(
    log.read_bytes("application.log", 4).unwrap(),
    b"old\n"
  );
  assert!(log.read_bytes("application.log", 3).is_err());
  drop(active);
  let mut append = log.append("application.log").unwrap();
  append.seek(SeekFrom::Start(0)).unwrap();
  put(&mut append, b"new\n");
  drop(append);
  log.verify("application.log", before.id, 8).unwrap();
  assert_eq!(
    log.read_bytes("application.log", 8).unwrap(),
    b"old\nnew\n"
  );
  assert!(log.verify("application.log", before.id, 4).is_err());
  let encoded = serde_json::to_vec(&before.id).unwrap();
  let restored: Identity =
    serde_json::from_slice(&encoded).unwrap();
  assert!(restored == before.id);
  log
    .rename(
      "application.log",
      "application.20261230.000001.log",
    )
    .unwrap();
  log
    .verify("application.20261230.000001.log", restored, 8)
    .unwrap();
  drop(log.create("application.log").unwrap());
  assert!(log.verify("application.log", restored, 0).is_err());
  assert!(
    log
      .rename(
        "application.log",
        "application.20261230.000001.log"
      )
      .is_err()
  );
  log
    .verify("application.20261230.000001.log", restored, 8)
    .unwrap();
  log.remove("application.log").unwrap();
  assert!(log.entry("application.log").unwrap().is_none());
}

#[test]
fn state_replacement_requires_the_lock_and_preserves_the_old_file_on_failure()
 {
  let root = Fixture::new();
  let mut state = root.open().child("log-state").unwrap();
  put(&mut state.create("segments.json").unwrap(), b"old");
  put(&mut state.create("segments.tmp").unwrap(), b"new");
  let next = state.entry("segments.tmp").unwrap().unwrap();
  assert!(
    state
      .replace_state("segments.tmp", "segments.json")
      .is_err()
  );
  assert!(state.try_lock().unwrap());
  assert!(
    state
      .replace_state("segments.tmp", "application.log")
      .is_err()
  );
  let reader = state.read("segments.json").unwrap();
  assert!(
    state
      .replace_state("segments.tmp", "segments.json")
      .is_err()
  );
  assert_eq!(
    state.read_bytes("segments.json", 3).unwrap(),
    b"old"
  );
  drop(reader);
  state
    .replace_state("segments.tmp", "segments.json")
    .unwrap();
  state
    .verify("segments.json", next.id, next.len)
    .unwrap();
  assert!(state.entry("segments.tmp").unwrap().is_none());
  assert_eq!(state.names().unwrap(), ["segments.json"]);
}

#[test]
fn detects_hard_links_and_rejects_the_lock_as_a_payload() {
  let root = Fixture::new();
  let log = root.open();
  let keys = log.child("log-keys").unwrap();
  drop(keys.create("actor-test").unwrap());
  let path = root.path.join("log-keys");
  fs::hard_link(
    path.join("actor-test"),
    path.join("mapping-test"),
  )
  .unwrap();
  assert!(keys.entry("actor-test").is_err());
  assert!(keys.read("actor-test").is_err());
  assert!(keys.append("actor-test").is_err());
  assert!(keys.remove("mapping-test").is_err());
  assert!(
    keys
      .rename("actor-test", "isolated-actor-test")
      .is_err()
  );
  assert!(keys.create(LOCK).is_err());
  assert!(keys.entry(LOCK).is_err());
  let mut owner = root.open();
  assert!(owner.try_lock().unwrap());
  drop(owner);
  fs::hard_link(root.path.join(LOCK), root.path.join("alias"))
    .unwrap();
  assert!(root.open().try_lock().is_err());
}

#[test]
fn locks_release_on_drop_and_serialize_handoff() {
  let root = Fixture::new();
  let mut owner = root.open();
  assert!(owner.try_lock().unwrap());
  let duplicate =
    owner.lock.as_ref().unwrap().try_clone().unwrap();
  assert!(!root.open().try_lock().unwrap());
  assert!(owner.names().unwrap().is_empty());
  drop(owner);
  let mut next = root.open();
  assert!(next.try_lock().unwrap());
  drop(duplicate);
  assert!(!root.open().try_lock().unwrap());
  drop(next);
  let spool = root.open().child("maintenance").unwrap();
  let held = spool.locked().unwrap();
  let mut other = root.open().existing("maintenance").unwrap();
  assert!(!other.try_lock().unwrap());
  let (tx, rx) = std::sync::mpsc::channel();
  let thread = std::thread::spawn(move || {
    let _lock = other.locked().unwrap();
    tx.send(()).unwrap();
  });
  assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
  drop(held);
  rx.recv_timeout(Duration::from_secs(5)).unwrap();
  thread.join().unwrap();
  let mut other = root.open().existing("maintenance").unwrap();
  assert!(other.try_lock().unwrap());
}

#[test]
fn another_process_sees_only_real_lock_contention() {
  let root = Fixture::new();
  let mut owner = root.open();
  let run = |expect: &str| {
    let result = std::process::Command::new(
      std::env::current_exe().unwrap(),
    )
    .args([
      "--ignored",
      "--exact",
      "writer::fs::tests::lock_probe",
    ])
    .current_dir(&root.path)
    .env("SOUSARC_TEST_LOCK_PROBE", expect)
    .output()
    .unwrap();
    assert!(result.status.success());
    root.open().remove("probed").unwrap();
  };
  assert!(owner.try_lock().unwrap());
  run("busy");
  drop(owner);
  run("free");
}

#[test]
#[ignore = "child of another_process_sees_only_real_lock_contention"]
fn lock_probe() {
  let Ok(expect) = std::env::var("SOUSARC_TEST_LOCK_PROBE")
  else {
    return;
  };
  let mut dir = Directory::open(Path::new(".")).unwrap();
  assert!(dir.try_lock().unwrap() == (expect == "free"));
  drop(dir.create("probed").unwrap());
}

// Only empty files/directories in this disposable tree are
// used to exercise Windows ACL changes. Open WRITE_DAC before
// the change, so even an empty ACL can be restored safely.
fn reject_acl(path: &Path, dir: bool, acl: *const ACL) {
  let file = OpenOptions::new()
    .access_mode(WRITE_DAC)
    .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
    .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
    .open(path)
    .unwrap();
  let set = |dacl: *const ACL| {
    // SAFETY: file is the fixture's WRITE_DAC handle. Each
    // non-null ACL is valid for the duration of this call.
    assert_eq!(
      unsafe {
        SetSecurityInfo(
          file.as_raw_handle(),
          SE_FILE_OBJECT,
          DACL_SECURITY_INFORMATION
            | PROTECTED_DACL_SECURITY_INFORMATION,
          null_mut(),
          null_mut(),
          dacl,
          null_mut(),
        )
      },
      ERROR_SUCCESS
    );
  };
  set(acl);
  let rejected = if dir {
    Directory::open(path).is_err()
  } else {
    let parent =
      Directory::open(path.parent().unwrap()).unwrap();
    parent.entry("empty").is_err()
      && parent.append("empty").is_err()
      && parent.remove("empty").is_err()
  };
  security::create(dir, |sd| {
    // SAFETY: the descriptor and its DACL are live here.
    set(unsafe { (*sd).Dacl });
    Ok(())
  })
  .unwrap();
  assert!(rejected);
}

#[test]
fn rejects_null_empty_and_public_dacls() {
  let root = Fixture::new();
  drop(root.open().create("empty").unwrap());
  let file = root.path.join("empty");
  let mut buffer = [0u32; 32];
  let acl = buffer.as_mut_ptr().cast::<ACL>();
  let mut world = [0u32; 17];
  let mut len = SECURITY_MAX_SID_SIZE;
  // SAFETY: both aligned buffers fit their respective objects.
  assert_ne!(
    unsafe {
      InitializeAcl(
        acl,
        size_of_val(&buffer) as u32,
        ACL_REVISION,
      )
    },
    0
  );
  for dacl in [std::ptr::null(), acl.cast_const()] {
    reject_acl(&file, false, dacl);
  }
  // SAFETY: the SID and ACL storage remain live across both calls.
  assert_ne!(
    unsafe {
      CreateWellKnownSid(
        WinWorldSid,
        null_mut(),
        world.as_mut_ptr().cast(),
        &mut len,
      )
    },
    0
  );
  assert_ne!(
    unsafe {
      AddAccessAllowedAce(
        acl,
        ACL_REVISION,
        FILE_ALL_ACCESS,
        world.as_mut_ptr().cast(),
      )
    },
    0
  );
  reject_acl(&file, false, acl);
  let dir = root.open().child("state").unwrap();
  drop(dir);
  reject_acl(&root.path.join("state"), true, acl);
  assert!(root.open().existing("state").is_ok());
}

#[test]
#[ignore = "requires symlink permission on the test volume"]
fn rejects_reparse_points_in_ancestors_and_leaves() {
  let root = Fixture::new();
  let dir = root.open();
  drop(dir.child("real").unwrap().child("log").unwrap());
  drop(dir.create("original").unwrap());
  symlink_dir(root.path.join("real"), root.path.join("link"))
    .unwrap();
  symlink_file(
    root.path.join("original"),
    root.path.join("leaf"),
  )
  .unwrap();
  assert!(
    Directory::open(&root.path.join("link/log")).is_err()
  );
  assert!(dir.existing("link").is_err());
  assert!(dir.child("link").is_err());
  assert!(dir.entry("leaf").is_err());
  assert!(dir.read("leaf").is_err());
  assert!(dir.append("leaf").is_err());
  assert!(dir.remove("leaf").is_err());
  assert!(dir.rename("leaf", "moved").is_err());
  assert!(dir.rename("original", "leaf").is_err());
  assert!(dir.entry("original").unwrap().is_some());
}

#[tokio::test]
async fn both_roles_restart_and_authority_replays_maintenance()
{
  let stop = Duration::from_secs(10);
  for &role in Service::ALL {
    let root = Fixture::new();
    let dir = root.open();
    drop(dir.child("log").unwrap());
    drop(dir.child("data").unwrap());
    let log = root.path.join("log");
    let data = root.path.join("data");
    let settings = LoggingSettings::for_service(role);
    let open = || Writer::open(role, settings, &log, &data);
    let writer = open().unwrap();
    assert!(open().is_err());
    let entries = dir.existing("log").unwrap().names().unwrap();
    assert_eq!(entries.len(), 6);
    let id = writer
      .logger()
      .root()
      .unwrap()
      .event(Event::ServiceStart, Level::Info)
      .stage(Stage::Start)
      .emit()
      .unwrap();
    let cli = Writer::maintenance(settings, &log, &data);
    let maintenance_id = if role == Service::Authority {
      let cli = cli.unwrap();
      let id = cli
        .logger()
        .root()
        .unwrap()
        .event(Event::JobRun, Level::Info)
        .operation(Operation::AdminSeed)
        .stage(Stage::Start)
        .emit()
        .unwrap();
      cli.shutdown(stop).await.unwrap();
      Some(id)
    } else {
      assert!(cli.is_err());
      None
    };
    writer.shutdown(stop).await.unwrap();
    open().unwrap().shutdown(stop).await.unwrap();
    let bytes = dir
      .existing("log")
      .unwrap()
      .read_bytes("application.log", 65536)
      .unwrap();
    let rows: Vec<_> = bytes
      .split_inclusive(|b| *b == b'\n')
      .map(|line| Record::from_line(line).unwrap())
      .collect();
    assert_eq!(
      rows.len(),
      1 + usize::from(maintenance_id.is_some())
    );
    assert_eq!(
      rows
        .iter()
        .filter(|row| row.log_event_id == id.id())
        .count(),
      1
    );
    if let Some(id) = maintenance_id {
      assert_eq!(
        rows
          .iter()
          .filter(|row| row.log_event_id == id.id())
          .count(),
        1
      );
    }
  }
}
