//! Writer, real stores, durable audit, and the same Reader used by the TUI.
#![cfg(target_os = "linux")]

use sousarc_log_checks::{
  Canaries, Capture, JsonEvent, Secrets,
};
use sousarc_log_reader::{
  Deployment, LogFile, Mode, Query, Reader,
};
use sousarc_logging::{writer::Writer, *};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::{
  collections::BTreeMap,
  fs,
  os::unix::fs::{DirBuilderExt, MetadataExt},
  path::{Path, PathBuf},
  time::Duration,
};

const STOP: Duration = Duration::from_secs(5);

struct Paths {
  service: Service,
  log: PathBuf,
  data: PathBuf,
}

impl Paths {
  fn new(root: &Path, service: Service) -> Self {
    let dir = |base: &str| {
      let path = root.join(base).join(service.as_str());
      fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&path)
        .unwrap();
      path
    };
    Self {
      service,
      log: dir("var/log/sousarc"),
      data: dir("var/lib/sousarc"),
    }
  }

  fn writer(&self) -> Writer {
    let mut settings =
      LoggingSettings::for_service(self.service);
    settings.level = Level::Trace;
    settings.connection_level = Level::Trace;
    settings.db_level = Level::Trace;
    Writer::open(self.service, settings, &self.log, &self.data)
      .unwrap()
  }

  fn capture(&self, secrets: &Secrets) -> Capture {
    let mut captured = Capture::default();
    let files = LogFile::all(self.service).map(LogFile::name);
    assert_eq!(
      fs::read_dir(&self.log).unwrap().count(),
      files.len()
    );
    for file in files {
      let path = self.log.join(file);
      let meta = fs::symlink_metadata(&path).unwrap();
      assert!(
        meta.is_file()
          && meta.nlink() == 1
          && meta.mode() & 0o7777 == 0o600
      );
      captured.file(file, &path, 2 << 20).unwrap();
    }
    captured.check(&files, secrets, &[]).unwrap();
    captured
  }

  fn records(
    &self,
    capture: &Capture,
    secrets: &Secrets,
  ) -> Vec<Record> {
    let mut rows = Vec::new();
    let mut expected = Vec::new();
    for file in LogFile::all(self.service) {
      let name = file.name();
      let bytes = capture.bytes(name).unwrap();
      let lines = bytes.split_inclusive(|b| *b == b'\n');
      capture
        .jsonl(name, secrets, lines.clone().count(), &[])
        .unwrap();
      for line in lines {
        let row = Record::from_line(line).unwrap();
        row.check_source(self.service, name).unwrap();
        if file == LogFile::Error {
          let index = expected
            .iter()
            .position(|item| item == &row)
            .expect("unmatched summary");
          expected.swap_remove(index);
        } else if let Some(summary) = row.summary() {
          expected.push(summary);
        }
        rows.push(row);
      }
    }
    assert!(expected.is_empty());
    rows
  }
}

fn reader(root: &Path, query: Query) -> Reader {
  Reader::open(
    Deployment::open(root).unwrap(),
    query,
    Mode::Snapshot,
  )
  .unwrap()
}

#[tokio::test]
async fn both_roles_preserve_error_identity_and_cross_file_references()
 {
  let root = tempfile::tempdir().unwrap();
  let canaries = Canaries::new(41);
  let mut chains = Vec::new();
  let mut originals = BTreeMap::new();
  for &service in Service::ALL {
    let paths = Paths::new(root.path(), service);
    let writer = paths.writer();
    let ctx = writer.logger().root().unwrap();
    for &level in Level::ALL {
      let mut previous = None;
      let mut chain = Vec::new();
      for (event, op) in [
        (Event::JobRun, Operation::HookDelivery),
        (Event::DbOperation, Operation::Get),
        (Event::ConnectionTls, Operation::PeerTls),
        (Event::AccountOperation, Operation::AccountProfile),
        (Event::SecurityOperation, Operation::LoginFinish),
      ] {
        let mut row = ctx
          .event(event, level)
          .operation(op)
          .outcome(Outcome::Unknown);
        if level <= Level::Warn {
          row = row.code(Code::UnknownFailure);
        }
        if op == Operation::Get {
          row = row
            .driver(Driver::Fjall)
            .duration(Duration::from_millis(1));
        }
        if let Some(prior) = previous {
          row = row.reference(Relation::RelatedTo, prior);
        }
        let accepted = row.observe().await.unwrap();
        previous = Some(accepted);
        chain.insert(0, accepted.id());
      }
      chains.push(chain);
    }
    writer.shutdown(STOP).await.unwrap();
    let captured = paths.capture(canaries.secrets());
    let rows = paths.records(&captured, canaries.secrets());
    let summaries =
      if service == Service::Authority { 5 } else { 3 };
    assert_eq!(rows.len(), 25 + summaries);
    for row in rows {
      if row.projection == Projection::Full {
        assert!(
          originals.insert(row.log_event_id, row).is_none()
        );
      }
    }
    for file in LogFile::all(service) {
      let errors =
        if file == LogFile::Error { summaries } else { 1 };
      captured
        .jsonl(
          file.name(),
          canaries.secrets(),
          if file == LogFile::Error { summaries } else { 5 },
          &[JsonEvent {
            fields: &[("level", "ERROR".into())],
            count: errors,
          }],
        )
        .unwrap();
    }
  }
  let mut all = reader(root.path(), Query::default());
  assert_eq!(all.targets().unwrap().len(), 12);
  let progress = all.scan().unwrap();
  assert_eq!(
    (progress.lines, progress.matches, progress.issue_count),
    (58, 50, 0)
  );
  for entry in all.page(0, 50).unwrap().rows {
    let original =
      originals.remove(&entry.record.log_event_id).unwrap();
    assert_eq!(entry.record, original);
    assert!(!entry.incomplete);
    let mut files = vec![original.file_name()];
    if let Some(summary) = original.summary() {
      files.push(summary.file_name());
    }
    let mut actual: Vec<_> = entry
      .locations
      .iter()
      .map(|position| {
        assert_eq!(position.target.service, original.service);
        position.target.file.name()
      })
      .collect();
    files.sort_unstable();
    actual.sort_unstable();
    assert_eq!(actual, files);
  }
  assert!(originals.is_empty());
  for chain in chains {
    let walk = all.walk(chain[0]).unwrap();
    assert!(!walk.truncated && walk.events == chain);
  }
  let mut errors = reader(
    root.path(),
    Query {
      levels: vec![Level::Error],
      ..Query::default()
    },
  );
  let progress = errors.scan().unwrap();
  assert_eq!(progress.matches, 10);
  let page = errors.page(0, 50).unwrap();
  assert_eq!(
    page
      .rows
      .iter()
      .map(|entry| entry.locations.len())
      .sum::<usize>(),
    18
  );
  assert!(page.rows.iter().all(|entry| !entry.incomplete
    && entry.record.level == Level::Error));
}

#[path = "e2e/audit.rs"]
mod audit_e2e;

#[path = "e2e/generations.rs"]
mod generations;
