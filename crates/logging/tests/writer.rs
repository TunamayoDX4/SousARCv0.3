#![cfg(any(target_os = "linux", target_os = "macos"))]

use sousarc_logging::{
  writer::{Destination, Writer},
  *,
};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::{
  fs,
  io::Read,
  os::unix::fs::{PermissionsExt, symlink},
  path::{Path, PathBuf},
  process::Command,
  time::Duration,
};

const STOP: Duration = Duration::from_secs(5);

struct Layout {
  _root: tempfile::TempDir,
  log: PathBuf,
  data: PathBuf,
}

impl Layout {
  fn new() -> Self {
    let root = tempfile::tempdir().unwrap();
    let log = root.path().join("log");
    let data = root.path().join("data");
    for path in [&log, &data] {
      fs::create_dir(path).unwrap();
      fs::set_permissions(
        path,
        fs::Permissions::from_mode(0o700),
      )
      .unwrap();
    }
    Self {
      _root: root,
      log,
      data,
    }
  }

  fn open(
    &self,
    service: Service,
  ) -> Result<Writer, EmitFailure> {
    let mut settings = LoggingSettings::for_service(service);
    settings.level = Level::Trace;
    settings.db_level = Level::Trace;
    settings.connection_level = Level::Trace;
    Writer::open(service, settings, &self.log, &self.data)
  }

  fn maintenance(&self) -> Result<Writer, EmitFailure> {
    Writer::maintenance(
      LoggingSettings::for_service(Service::Authority),
      &self.log,
      &self.data,
    )
  }

  fn spool(&self) -> PathBuf {
    self.data.join("log-state/maintenance")
  }
}

fn rows(
  path: &Path,
  service: Service,
  name: &str,
) -> Vec<Record> {
  let bytes = fs::read(path).unwrap();
  assert_eq!(
    fs::metadata(path).unwrap().permissions().mode() & 0o777,
    0o600
  );
  bytes
    .split_inclusive(|b| *b == b'\n')
    .map(|line| {
      let row = Record::from_line(line).unwrap();
      row.check_source(service, name).unwrap();
      row
    })
    .collect()
}

#[tokio::test]
async fn routes_both_roles_and_all_levels_through_the_real_sink()
 {
  let mut full = 0;
  let mut projected = 0;
  for &service in Service::ALL {
    let layout = Layout::new();
    let writer = layout.open(service).unwrap();
    let logger = writer.logger();
    let ctx = logger.root().unwrap();
    for &level in Level::ALL {
      for (event, operation) in [
        (Event::JobRun, Operation::HookDelivery),
        (Event::DbOperation, Operation::Get),
        (Event::ConnectionTls, Operation::PeerTls),
        (Event::AccountOperation, Operation::AccountProfile),
        (Event::SecurityOperation, Operation::LoginFinish),
      ] {
        let mut event = ctx
          .event(event, level)
          .operation(operation)
          .outcome(Outcome::Unknown);
        if level <= Level::Warn {
          event = event.code(Code::UnknownFailure);
        }
        if operation == Operation::Get {
          event = event
            .driver(Driver::Fjall)
            .duration(Duration::from_millis(7));
        }
        event.observe().await.unwrap();
      }
    }
    writer.shutdown(STOP).await.unwrap();
    assert_eq!(fs::read_dir(&layout.log).unwrap().count(), 6);
    let mut expected = Vec::new();
    for category in service.categories() {
      let name = category.file_name();
      let records = rows(&layout.log.join(name), service, name);
      assert_eq!(records.len(), 5);
      assert!(records.iter().all(|r| r.category == category
        && r.projection == Projection::Full));
      full += records.len();
      expected
        .extend(records.iter().filter_map(Record::summary));
    }
    let summaries =
      rows(&layout.log.join("error.log"), service, "error.log");
    assert_eq!(
      summaries.len(),
      if service == Service::Content { 3 } else { 5 }
    );
    assert!(summaries.iter().all(|s| expected.contains(s)));
    projected += summaries.len();
    assert!(matches!(
      ctx.event(Event::ServiceStop, Level::Info).emit(),
      Err(EmitFailure::Closed)
    ));
  }
  assert_eq!((full, projected), (50, 8));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn parallel_scopes_and_bounded_snapshot_use_physical_offsets()
 {
  let layout = Layout::new();
  let writer = layout.open(Service::Content).unwrap();
  let logger = writer.logger();
  let mut jobs = tokio::task::JoinSet::new();
  for _ in 0..512 {
    let root = logger.root().unwrap();
    jobs.spawn(async move {
      let cause =
        root.event(Event::JobRun, Level::Info).emit().unwrap();
      let child = root.child().unwrap();
      child
        .scope(async move {
          LogContext::current()
            .unwrap()
            .event(Event::JobRun, Level::Info)
            .reference(Relation::CausedBy, cause)
            .emit()
            .unwrap();
        })
        .await;
    });
  }
  while let Some(job) = jobs.join_next().await {
    job.unwrap();
  }
  let handle = writer.handle();
  let mut snapshot = handle.snapshot().await.unwrap();
  let segment = snapshot
    .segments()
    .unwrap()
    .iter_mut()
    .find(|s| {
      s.destination == Destination::Full(Category::Application)
    })
    .unwrap();
  let end = segment.end();
  assert!(end > 0);
  logger
    .root()
    .unwrap()
    .event(Event::ServiceStop, Level::Info)
    .emit()
    .unwrap();
  writer.shutdown(STOP).await.unwrap();
  let mut bytes = Vec::new();
  segment.read_to_end(&mut bytes).unwrap();
  assert_eq!(segment.position(), end);
  segment.resume(0).unwrap();
  assert_eq!(segment.position(), 0);
  assert_eq!(
    segment.resume(end + 1),
    Err(EmitFailure::Invalid)
  );
  assert_eq!(bytes.len() as u64, end);
  assert_eq!(
    bytes.split_inclusive(|b| *b == b'\n').count(),
    1024
  );
  let records = rows(
    &layout.log.join("application.log"),
    Service::Content,
    "application.log",
  );
  assert_eq!(records.len(), 1025);
  for child in records.iter().filter(|r| r.refs.is_some()) {
    let reference =
      child.refs.as_ref().unwrap()[0].log_event_id;
    let parent = records
      .iter()
      .find(|r| r.log_event_id == reference)
      .unwrap();
    assert_eq!(child.trace_id, parent.trace_id);
    assert_eq!(child.parent_span_id, Some(parent.span_id));
  }
}

#[tokio::test]
async fn exclusion_and_role_binding_survive_restarts() {
  let layout = Layout::new();
  let writer = layout.open(Service::Content).unwrap();
  assert!(layout.open(Service::Content).is_err());
  assert!(layout.maintenance().is_err());
  writer.shutdown(STOP).await.unwrap();
  assert!(layout.open(Service::Authority).is_err());
  layout
    .open(Service::Content)
    .unwrap()
    .shutdown(STOP)
    .await
    .unwrap();
}

#[tokio::test]
async fn traverses_without_listing_ancestors() {
  let layout = Layout::new();
  let parent = layout._root.path();
  fs::set_permissions(
    parent,
    fs::Permissions::from_mode(0o100),
  )
  .unwrap();
  let writer = layout.open(Service::Content);
  fs::set_permissions(
    parent,
    fs::Permissions::from_mode(0o700),
  )
  .unwrap();
  writer.unwrap().shutdown(STOP).await.unwrap();
}

#[tokio::test]
async fn refuses_links_special_files_and_bad_permissions() {
  let layout = Layout::new();
  let file = layout.log.join("db.log");
  let outside = layout.data.join("outside");
  fs::write(&outside, b"private").unwrap();
  fs::set_permissions(
    &outside,
    fs::Permissions::from_mode(0o600),
  )
  .unwrap();
  symlink(&outside, &file).unwrap();
  assert!(layout.open(Service::Content).is_err());
  fs::remove_file(&file).unwrap();
  fs::hard_link(&outside, &file).unwrap();
  assert!(layout.open(Service::Content).is_err());
  fs::remove_file(&file).unwrap();
  nix::unistd::mkfifo(&file, nix::sys::stat::Mode::S_IRUSR)
    .unwrap();
  assert!(layout.open(Service::Content).is_err());
  fs::remove_file(&file).unwrap();
  fs::write(&file, []).unwrap();
  fs::set_permissions(&file, fs::Permissions::from_mode(0o644))
    .unwrap();
  assert!(layout.open(Service::Content).is_err());
  assert_eq!(fs::read(&outside).unwrap(), b"private");
  let alias = layout.data.join("alias");
  symlink(&layout.log, &alias).unwrap();
  assert!(
    Writer::open(
      Service::Content,
      LoggingSettings::for_service(Service::Content),
      &alias,
      &layout.data
    )
    .is_err()
  );
}

#[tokio::test]
async fn damaged_tail_is_preserved_and_never_extended() {
  let layout = Layout::new();
  let writer = layout.open(Service::Authority).unwrap();
  let ctx = writer.logger().root().unwrap();
  ctx
    .event(Event::ServiceStart, Level::Info)
    .emit()
    .unwrap();
  writer.shutdown(STOP).await.unwrap();
  let path = layout.log.join("application.log");
  let mut damaged = fs::read(&path).unwrap();
  damaged.extend_from_slice(b"{\"private\":\"unclosed");
  fs::write(&path, &damaged).unwrap();
  let writer = layout.open(Service::Authority).unwrap();
  writer
    .logger()
    .root()
    .unwrap()
    .event(Event::ServiceStop, Level::Info)
    .emit()
    .unwrap();
  assert!(writer.handle().snapshot().await.is_err());
  let mut audits =
    writer.handle().audit_snapshot().await.unwrap();
  assert_eq!(audits.segments().unwrap().len(), 2);
  writer.shutdown(STOP).await.unwrap();
  let old = fs::read_dir(&layout.log)
    .unwrap()
    .map(|e| e.unwrap().path())
    .find(|p| {
      p.file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("application.2")
    })
    .unwrap();
  assert_eq!(fs::read(old).unwrap(), damaged);
  let current =
    rows(&path, Service::Authority, "application.log");
  assert_eq!(current.len(), 2);
  assert_eq!(
    current
      .iter()
      .filter(|row| row.event == Event::ServiceStop)
      .count(),
    1
  );
  let notice = current
    .iter()
    .find(|row| row.event == Event::LogHealth)
    .unwrap();
  assert_eq!(notice.code, Some(Code::LogInvalid));
  assert_eq!(notice.level, Level::Error);
  let errors = rows(
    &layout.log.join("error.log"),
    Service::Authority,
    "error.log",
  );
  assert_eq!(errors.len(), 1);
  assert!(notice.summary().as_ref() == errors.first());
}

#[tokio::test]
async fn maintenance_stages_only_fixed_events_and_replays_the_same_ids()
 {
  let layout = Layout::new();
  let server = layout.open(Service::Authority).unwrap();
  let cli = layout.maintenance().unwrap();
  let root = cli.logger().root().unwrap();
  assert!(matches!(
    root
      .event(Event::SecurityOperation, Level::Info)
      .operation(Operation::LoginFinish)
      .outcome(Outcome::Success)
      .observe()
      .await,
    Err(EmitFailure::Invalid)
  ));
  let start = root
    .event(Event::JobRun, Level::Info)
    .operation(Operation::AdminSeed)
    .stage(Stage::Start)
    .emit()
    .unwrap();
  let end = root
    .event(Event::JobRun, Level::Error)
    .operation(Operation::AdminSeed)
    .stage(Stage::Stop)
    .outcome(Outcome::Failure)
    .code(Code::JobFailed)
    .emit()
    .unwrap();
  root
    .event(Event::DbOpen, Level::Info)
    .driver(Driver::Fjall)
    .emit()
    .unwrap();
  cli.shutdown(STOP).await.unwrap();
  server.shutdown(STOP).await.unwrap();
  let app = rows(
    &layout.log.join("application.log"),
    Service::Authority,
    "application.log",
  );
  assert_eq!(app.len(), 2);
  assert!(app.iter().all(|r| r.trace_id == root.trace_id()));
  assert!(app.iter().any(|r| r.log_event_id == start.id()));
  assert!(app.iter().any(|r| r.log_event_id == end.id()));
  let errors = rows(
    &layout.log.join("error.log"),
    Service::Authority,
    "error.log",
  );
  assert_eq!(errors.len(), 1);
  assert_eq!(errors[0].log_event_id, end.id());
  assert_eq!(
    rows(
      &layout.log.join("db.log"),
      Service::Authority,
      "db.log"
    )
    .len(),
    1
  );
  assert_eq!(fs::read_dir(layout.spool()).unwrap().count(), 0);
}

#[tokio::test]
async fn malformed_and_incomplete_handoffs_are_quarantined() {
  let layout = Layout::new();
  layout
    .maintenance()
    .unwrap()
    .shutdown(STOP)
    .await
    .unwrap();
  for suffix in ["tmp", "ready"] {
    let path = layout.spool().join(format!(
      "12345678123456781234567812345678.{suffix}"
    ));
    fs::write(&path, b"not a handoff").unwrap();
    fs::set_permissions(
      &path,
      fs::Permissions::from_mode(0o600),
    )
    .unwrap();
  }
  let writer = layout.open(Service::Authority).unwrap();
  writer.shutdown(STOP).await.unwrap();
  assert_eq!(fs::read_dir(layout.spool()).unwrap().count(), 2);
  assert!(fs::read_dir(layout.spool()).unwrap().all(|f| {
    f.unwrap().path().extension().unwrap() == "invalid"
  }));
  let notices = rows(
    &layout.log.join("application.log"),
    Service::Authority,
    "application.log",
  );
  assert_eq!(notices.len(), 1);
  assert_eq!(notices[0].event, Event::LogHealth);
  assert_eq!(notices[0].code, Some(Code::LogInvalid));
  assert_eq!(notices[0].count, Some(2));
}

#[test]
fn rejected_input_and_damaged_lines_never_escape_in_diagnostics()
 {
  const MARKER: &str = "private-test-marker-83d590";
  if std::env::var_os("SOUSARC_WRITER_CAPTURE").is_some() {
    let layout = Layout::new();
    let runtime = tokio::runtime::Builder::new_current_thread()
      .enable_all()
      .build()
      .unwrap();
    runtime.block_on(async {
      let file = layout.log.join("application.log");
      fs::write(&file, MARKER).unwrap();
      fs::set_permissions(
        &file,
        fs::Permissions::from_mode(0o600),
      )
      .unwrap();
      let writer = layout.open(Service::Content).unwrap();
      let context = writer.logger().root().unwrap();
      context
        .event(Event::JobRun, Level::Trace)
        .emit()
        .unwrap();
      writer.shutdown(STOP).await.unwrap();
      let written = fs::read(file).unwrap();
      assert!(
        !written
          .windows(MARKER.len())
          .any(|w| w == MARKER.as_bytes())
      );
    });
    return;
  }
  let output = Command::new(std::env::current_exe().unwrap())
    .args(["--exact", "rejected_input_and_damaged_lines_never_escape_in_diagnostics", "--nocapture"])
    .env("SOUSARC_WRITER_CAPTURE", "1").env("RUST_LOG", "trace").output().unwrap();
  assert!(output.status.success());
  assert!(
    output
      .stderr
      .windows(b"LOG_INVALID".len())
      .any(|w| w == b"LOG_INVALID")
  );
  for stream in [&output.stdout, &output.stderr] {
    assert!(
      !stream
        .windows(MARKER.len())
        .any(|w| w == MARKER.as_bytes())
    );
  }
}
