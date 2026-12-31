//! Leave the actual file at a write boundary without running destructors.
use super::*;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::process::Command;

const CHILD: &str = "SOUSARC_WRITER_INTERRUPTION_FIXTURE";
const PARTIAL: &str = "SOUSARC_WRITER_PARTIAL_TEST";
const TEST: &str = concat!(
  "writer::storage::tests::interruption::",
  "retry_after_partial_original_or_unsynced_summary"
);
const EXIT: i32 = 74;

struct StopAfterWrite<'a> {
  file: &'a mut File,
  prefix: bool,
}

impl Write for StopAfterWrite<'_> {
  fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
    let n = if self.prefix {
      bytes.len() / 2
    } else {
      bytes.len()
    };
    self.file.write_all(&bytes[..n])?;
    std::process::exit(EXIT)
  }
  fn flush(&mut self) -> io::Result<()> {
    unreachable!()
  }
}

impl Output for StopAfterWrite<'_> {
  fn sync(&self) -> io::Result<()> {
    unreachable!()
  }
}

fn interrupt(root: &std::path::Path) {
  let bytes = fs::read(root.join("data/pending")).unwrap();
  let item =
    Prepared::from_record(Record::from_line(&bytes).unwrap())
      .unwrap();
  let service = Service::Authority;
  let mut backend = Backend::open(
    service,
    settings(),
    &root.join("log"),
    &root.join("data"),
    false,
    Health::new(service, Default::default()),
  )
  .unwrap();
  let disk = backend.disk.as_mut().unwrap();
  let prefix = std::env::var_os(PARTIAL).is_some();
  for line in item.lines() {
    let dest = line.destination();
    if !prefix && dest != Destination::Error {
      disk
        .append(line, now().unwrap(), true, &mut backend.health)
        .unwrap();
      continue;
    }
    let index = disk.state.active(dest).unwrap();
    let file = disk.files.get_mut(&dest).unwrap();
    let mut stop = StopAfterWrite { file, prefix };
    write_line(
      &mut stop,
      &mut disk.state.entries[index],
      line,
      true,
    )
    .unwrap();
  }
  panic!("did not reach the write")
}

#[test]
fn retry_after_partial_original_or_unsynced_summary() {
  if let Some(dir) = std::env::var_os(CHILD) {
    return interrupt(std::path::Path::new(&dir));
  }
  let logger = Logger::new(
    Service::Authority,
    settings(),
    Arc::new(Queue::new(Service::Authority, false)),
  )
  .unwrap();
  for prefix in [true, false] {
    let root = paths();
    let item = audit(&logger);
    fs::write(root.path().join("data/pending"), item.full())
      .unwrap();
    let mut child =
      Command::new(std::env::current_exe().unwrap());
    child
      .args(["--exact", TEST])
      .env(CHILD, root.path())
      .env_remove(PARTIAL);
    if prefix {
      child.env(PARTIAL, "1");
    }
    let result = child.output().unwrap();
    assert_eq!(result.status.code(), Some(EXIT));
    let log = root.path().join("log");
    let primary = log.join(item.record().file_name());
    let summary = log.join("error.log");
    let raw = item.full();
    let projection = item.summary().unwrap();
    let before = fs::read(&primary).unwrap();
    if prefix {
      assert!(before == raw[..raw.len() / 2]);
      assert!(fs::read(&summary).unwrap().is_empty());
    } else {
      assert!(before == raw);
      assert!(fs::read(&summary).unwrap() == projection);
    }
    let mut backend = open_backend(&root);
    let disk = backend.disk.as_mut().unwrap();
    disk.write(&item, true, &mut backend.health).unwrap();
    if prefix {
      let old = disk
        .state
        .entries
        .iter()
        .find(|s| {
          s.dest.audit() && s.damaged && s.closed.is_some()
        })
        .unwrap();
      assert!(
        fs::read(log.join(old.name())).unwrap() == before
      );
      assert!(disk.snapshot(true).is_err());
    }
    let copies = if prefix { 1 } else { 2 };
    assert!(fs::read(primary).unwrap() == raw.repeat(copies));
    assert!(
      fs::read(summary).unwrap() == projection.repeat(copies)
    );
  }
}
