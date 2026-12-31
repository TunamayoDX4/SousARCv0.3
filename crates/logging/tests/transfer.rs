#![cfg(all(target_os = "linux", feature = "log-view"))]

use sousarc_log_reader::{
  Error, Limits, MAX_EVENTS, Manifest, Mode, Permission, Query,
  Reader, Stop,
};
use sousarc_logging::{
  writer::{Writer, transfer::serve_view},
  *,
};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use std::{
  fs::{self, OpenOptions, Permissions},
  io::Write,
  os::unix::fs::{MetadataExt, PermissionsExt, symlink},
  path::{Path, PathBuf},
  process::{Command, Stdio},
  time::Duration,
};
use tempfile::TempDir;
use tokio::{
  task::JoinHandle,
  time::{sleep, timeout},
};

const STOP: Duration = Duration::from_secs(5);
const EXAMPLES: &str = include_str!(
  "../../../doc/research/server-logging/spec/fixtures.md"
);

struct Layout {
  root: TempDir,
  service: Service,
  settings: LoggingSettings,
  data: PathBuf,
  log: PathBuf,
  view: PathBuf,
}

impl Layout {
  fn new(service: Service) -> Self {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("data");
    let log = root.path().join("log");
    let view = root.path().join("view");
    for dir in [&data, &log, &view] {
      fs::create_dir(dir).unwrap();
      fs::set_permissions(dir, Permissions::from_mode(0o700))
        .unwrap();
    }
    fs::set_permissions(&view, Permissions::from_mode(0o750))
      .unwrap();
    let settings = LoggingSettings::for_service(service);
    Self {
      root,
      service,
      settings,
      data,
      log,
      view,
    }
  }

  fn writer(&self) -> Writer {
    Writer::open(
      self.service,
      self.settings,
      &self.log,
      &self.data,
    )
    .unwrap()
  }

  fn catalog(&self) -> PathBuf {
    self.data.join("log-state/segments.json")
  }

  fn published(&self) -> PathBuf {
    self
      .view
      .join("var/log/sousarc")
      .join(self.service.as_str())
  }

  fn policy(
    &self,
    audit: bool,
    files: &[&str],
  ) -> serde_json::Value {
    serde_json::json!({
      "version": 1, "revision": 1, "audit": audit,
      "expires": "2099-01-01T00:00:00.000Z",
      "start": "2000-01-01T00:00:00.000Z",
      "end": "2099-01-01T00:00:00.000Z",
      "inputs": [{ "service": self.service, "files": files }],
      "fields": "all",
    })
  }

  fn grant(&self, policy: &serde_json::Value) {
    let path = self.view.join("new");
    fs::write(&path, serde_json::to_vec(policy).unwrap())
      .unwrap();
    fs::set_permissions(&path, Permissions::from_mode(0o440))
      .unwrap();
    fs::rename(path, self.view.join("grant.json")).unwrap();
  }

  fn start(&self) -> JoinHandle<Result<(), Code>> {
    let (service, settings) = (self.service, self.settings);
    let (log, data, view) =
      (self.log.clone(), self.data.clone(), self.view.clone());
    tokio::spawn(async move {
      serve_view(service, settings, &log, &data, &view).await
    })
  }

  async fn rejected(&self) -> Code {
    timeout(STOP, self.start())
      .await
      .unwrap()
      .unwrap()
      .unwrap_err()
  }

  async fn revoke(&self, job: JoinHandle<Result<(), Code>>) {
    fs::remove_file(self.view.join("grant.json")).unwrap();
    assert_eq!(
      timeout(STOP, job).await.unwrap().unwrap(),
      Err(Code::AuditLookupDenied)
    );
    assert!(!self.published().exists());
    assert!(!self.view.join("var").exists());
  }
}

async fn wait_for(
  path: &Path,
  predicate: impl Fn(&[u8]) -> bool,
) -> Vec<u8> {
  wait_for_with_limit(path, STOP, predicate).await
}

async fn wait_for_with_limit(
  path: &Path,
  limit: Duration,
  predicate: impl Fn(&[u8]) -> bool,
) -> Vec<u8> {
  timeout(limit, async {
    loop {
      if let Ok(bytes) = fs::read(path)
        && predicate(&bytes)
      {
        return bytes;
      }
      sleep(Duration::from_millis(10)).await;
    }
  })
  .await
  .unwrap()
}

async fn published(
  path: &Path,
  job: &mut JoinHandle<Result<(), Code>>,
) -> Vec<u8> {
  tokio::select! {
    _ = job => panic!("publisher stopped before publication"),
    bytes = wait_for(path, |b| !b.is_empty()) => bytes,
  }
}

fn example(index: usize) -> Record {
  let line = EXAMPLES
    .lines()
    .filter(|s| s.starts_with('{'))
    .nth(index)
    .unwrap();
  let mut row =
    Record::from_line(format!("{line}\n").as_bytes()).unwrap();
  row.timestamp = Timestamp::now().unwrap();
  row
}

fn append_bytes(file: &mut fs::File, bytes: Vec<u8>) {
  file.write_all(&bytes).unwrap();
}

fn append(layout: &Layout, row: &Record) {
  let mut file = OpenOptions::new()
    .append(true)
    .open(layout.log.join(row.file_name()))
    .unwrap();
  append_bytes(&mut file, row.to_line().unwrap());
}

#[tokio::test]
async fn live_writer_and_stopped_writer_feed_the_real_reader() {
  for &service in Service::ALL {
    let layout = Layout::new(service);
    let writer = layout.writer();
    let ctx = writer.logger().root().unwrap();
    let policy =
      layout.policy(true, &["application.log", "error.log"]);
    layout.grant(&policy);
    let catalog = fs::read(layout.catalog()).unwrap();
    let job = layout.start();
    let app = layout.published().join("application.log");
    wait_for(&app, |b| b.is_empty()).await;
    assert_eq!(fs::read(layout.catalog()).unwrap(), catalog);
    assert_eq!(layout.rejected().await, Code::LogIo);
    let event = ctx
      .event(Event::JobRun, Level::Error)
      .operation(Operation::HookDelivery)
      .outcome(Outcome::Failure)
      .code(Code::HookFailed)
      .observe()
      .await
      .unwrap();
    let bytes = wait_for(&app, |b| !b.is_empty()).await;
    assert_eq!(
      Record::from_line(&bytes).unwrap().log_event_id,
      event.id()
    );
    assert_eq!(
      fs::read(layout.log.join("application.log")).unwrap(),
      bytes
    );
    let meta = fs::metadata(&app).unwrap();
    assert_eq!(meta.mode() & 0o7777, 0o440);
    assert_eq!(
      meta.gid(),
      fs::metadata(&layout.view).unwrap().gid()
    );
    assert_eq!(
      fs::metadata(layout.published()).unwrap().mode() & 0o7777,
      0o750
    );
    assert_eq!(
      fs::read_dir(layout.published()).unwrap().count(),
      3
    );
    let permit = Permission::open(&layout.view).unwrap();
    let mut reader = Reader::open(
      move || permit.current(),
      Query::default(),
      Mode::Snapshot,
    )
    .unwrap();
    let progress = reader.scan().unwrap();
    assert_eq!((progress.lines, progress.matches), (2, 1));
    let inode = meta.ino();
    let hidden = ctx
      .event(Event::SecurityOperation, Level::Info)
      .operation(Operation::LoginFinish)
      .outcome(Outcome::Unknown)
      .observe()
      .await
      .unwrap();
    assert_ne!(hidden.id(), event.id());
    sleep(Duration::from_millis(450)).await;
    assert_eq!(fs::metadata(&app).unwrap().ino(), inode);
    layout.revoke(job).await;
    assert!(reader.check().is_err());
    writer.shutdown(STOP).await.unwrap();
    let catalog = fs::read(layout.catalog()).unwrap();
    layout.grant(&policy);
    let job = layout.start();
    assert_eq!(wait_for(&app, |b| !b.is_empty()).await, bytes);
    layout.grant(&policy);
    assert_eq!(
      timeout(STOP, job).await.unwrap().unwrap(),
      Err(Code::AuditLookupDenied)
    );
    assert!(!layout.published().exists());
    assert_eq!(fs::read(layout.catalog()).unwrap(), catalog);
  }
}

#[tokio::test]
async fn idle_ticks_roll_real_jsonl_and_withdraw_the_old_generation()
 {
  let mut layout = Layout::new(Service::Content);
  layout.settings.rolling = RollingPolicy {
    interval_seconds: 1,
    max_files: 1,
  };
  let writer = layout.writer();
  let ctx = writer.logger().root().unwrap();
  layout.grant(&layout.policy(false, &["application.log"]));
  let app = layout.published().join("application.log");
  let job = layout.start();
  wait_for(&app, |b| b.is_empty()).await;
  let mut previous = None;
  for event in [Event::ServiceStart, Event::ServiceStop] {
    let id = ctx.event(event, Level::Info).emit().unwrap().id();
    // No further writes, shutdown or manual cleanup to force a roll.
    let archive = timeout(STOP, async {
      loop {
        let paths: Vec<_> = fs::read_dir(&layout.log)
          .unwrap()
          .map(|e| e.unwrap().path())
          .filter(|p| {
            p.file_name()
              .unwrap()
              .to_string_lossy()
              .starts_with("application.")
          })
          .filter(|p| !p.ends_with("application.log"))
          .collect();
        if let [path] = &paths[..]
          && let Ok(bytes) = fs::read(path)
          && Record::from_line(&bytes)
            .is_ok_and(|row| row.log_event_id == id)
        {
          break path.clone();
        }
        sleep(Duration::from_millis(20)).await;
      }
    })
    .await
    .unwrap();
    if let Some(old) = previous.replace(archive.clone()) {
      assert!(!old.exists());
    }
    let expected = fs::read(archive).unwrap();
    wait_for(&app, |b| b == expected).await;
  }
  assert_eq!(writer.status().early_removals, 0);
  assert_eq!(writer.status().lost_lines, 0);
  layout.revoke(job).await;
  writer.shutdown(STOP).await.unwrap();
}

#[tokio::test]
async fn roles_share_the_view_without_overwriting_or_withdrawing_each_other()
 {
  let authority = Layout::new(Service::Authority);
  let mut content = Layout::new(Service::Content);
  content.view = authority.view.clone();
  let mut policy =
    authority.policy(false, &["application.log"]);
  policy["inputs"].as_array_mut().unwrap().push(
    content.policy(false, &["application.log"])["inputs"][0]
      .clone(),
  );
  authority.grant(&policy);
  for layout in [&authority, &content] {
    let writer = layout.writer();
    writer
      .logger()
      .root()
      .unwrap()
      .event(Event::ServiceStart, Level::Info)
      .stage(Stage::Start)
      .observe()
      .await
      .unwrap();
    writer.shutdown(STOP).await.unwrap();
  }
  let a = authority.start();
  let c = content.start();
  for layout in [&authority, &content] {
    let bytes = wait_for(
      &layout.published().join("application.log"),
      |b| !b.is_empty(),
    )
    .await;
    assert_eq!(
      Record::from_line(&bytes).unwrap().service,
      layout.service
    );
  }
  let permit = Permission::open(&authority.view).unwrap();
  let mut reader = Reader::open(
    move || permit.current(),
    Query::default(),
    Mode::Follow,
  )
  .unwrap();
  assert_eq!(reader.scan().unwrap().matches, 2);
  let id = reader
    .page(0, 2)
    .unwrap()
    .rows
    .iter()
    .find(|e| e.record.service == Service::Authority)
    .unwrap()
    .record
    .log_event_id;
  reader.select(id).unwrap();
  append(&content, &example(2));
  wait_for(&content.published().join("application.log"), |b| {
    b.iter().filter(|&&v| v == b'\n').count() == 2
  })
  .await;
  assert_eq!(reader.poll().unwrap().matches, 3);
  assert_eq!(
    reader.selected().unwrap().record.log_event_id,
    id
  );
  fs::remove_file(authority.view.join("grant.json")).unwrap();
  assert!(matches!(reader.page(0, 1), Err(Error::Revoked)));
  for job in [a, c] {
    assert_eq!(
      timeout(STOP, job).await.unwrap().unwrap(),
      Err(Code::AuditLookupDenied)
    );
  }
  assert!(!authority.published().exists());
  assert!(!content.published().exists());
}

#[tokio::test]
async fn masked_actor_collision_and_hidden_summary_are_checked_before_projection()
 {
  let layout = Layout::new(Service::Authority);
  layout.writer().shutdown(STOP).await.unwrap();
  let original = example(11);
  let mut collision = original.clone();
  collision.actor_hash = Some("0".repeat(64).parse().unwrap());
  let mut valid = original.clone();
  valid.log_event_id =
    "1234567890abcdef1234567890abcdef".parse().unwrap();
  let mut inconsistent = valid.clone();
  inconsistent.log_event_id =
    "11223344556677881122334455667788".parse().unwrap();
  let mut wrong = inconsistent.summary().unwrap();
  wrong.code = Some(Code::InternalError);
  for row in
    [&original, &collision, &valid, &inconsistent, &wrong]
  {
    append(&layout, row);
  }
  layout
    .grant(&layout.policy(true, &["user_important_ops.log"]));
  let job = layout.start();
  let bytes = wait_for(
    &layout.published().join(valid.file_name()),
    |b| !b.is_empty(),
  )
  .await;
  assert_eq!(bytes, valid.without_actor().to_line().unwrap());
  assert!(!layout.published().join("error.log").exists());
  layout.revoke(job).await;
}

#[tokio::test]
async fn time_fields_references_and_partial_tail_are_filtered()
{
  let layout = Layout::new(Service::Content);
  layout.writer().shutdown(STOP).await.unwrap();
  let mut row = example(2);
  row.parent_span_id =
    Some("5555555555555555".parse().unwrap());
  let mut old = example(0);
  old.timestamp =
    Timestamp::from_millis(row.timestamp.millis() - 1).unwrap();
  append(&layout, &old);
  let mut expired = row.clone();
  expired.timestamp = Timestamp::from_millis(
    row.timestamp.millis() - 100 * 86_400_000,
  )
  .unwrap();
  expired.log_event_id =
    "1234567890abcdef1234567890abcdef".parse().unwrap();
  append(&layout, &expired);
  let mut end = example(9);
  end.timestamp =
    Timestamp::from_millis(row.timestamp.millis() + 1).unwrap();
  append(&layout, &end);
  let line = row.to_line().unwrap();
  let mut file = OpenOptions::new()
    .append(true)
    .open(layout.log.join(row.file_name()))
    .unwrap();
  append_bytes(&mut file, line[..line.len() - 1].to_vec());
  let mut policy = layout
    .policy(false, &["application.log", "conn_authority.log"]);
  policy["start"] = serde_json::json!(row.timestamp);
  policy["end"] = serde_json::json!(end.timestamp);
  policy["fields"] = serde_json::json!([
    "method",
    "route",
    "status",
    "duration_ms",
    "outcome",
    "code",
    "refs.relation",
    "refs.log_event_id"
  ]);
  layout.grant(&policy);
  let job = layout.start();
  let app = layout.published().join("application.log");
  wait_for(&app, |b| b.is_empty()).await;
  assert!(
    fs::read(layout.published().join(old.file_name()))
      .unwrap()
      .is_empty()
  );
  append_bytes(&mut file, b"\n".to_vec());
  row.refs = None;
  row.parent_span_id = None;
  assert_eq!(
    wait_for(&app, |b| !b.is_empty()).await,
    row.to_line().unwrap()
  );
  layout.revoke(job).await;
  policy["start"] = serde_json::json!(expired.timestamp);
  layout.grant(&policy);
  let job = layout.start();
  row.refs = example(2).refs;
  assert_eq!(
    wait_for(&app, |b| !b.is_empty()).await,
    row.to_line().unwrap()
  );
  layout.revoke(job).await;
}

#[tokio::test]
async fn published_events_resume_beyond_the_reader_window() {
  let layout = Layout::new(Service::Content);
  layout.writer().shutdown(STOP).await.unwrap();
  layout.grant(&layout.policy(false, &["application.log"]));
  let mut row = example(2);
  row.refs = None;
  let mut bytes = Vec::new();
  for n in 1..=MAX_EVENTS + 1 {
    row.log_event_id = format!("{n:032x}").parse().unwrap();
    bytes.extend(row.to_line().unwrap());
  }
  let mut file = OpenOptions::new()
    .append(true)
    .open(layout.log.join(row.file_name()))
    .unwrap();
  append_bytes(&mut file, bytes.clone());
  let mut job = layout.start();
  let path = layout.published().join(row.file_name());
  assert!(published(&path, &mut job).await == bytes);
  let permit = Permission::open(&layout.view).unwrap();
  let mut reader = Reader::open(
    move || permit.current(),
    Query::default(),
    Mode::Snapshot,
  )
  .unwrap();
  let first = reader.scan().unwrap();
  assert_eq!(
    (first.stop, first.matches),
    (Stop::Events, MAX_EVENTS)
  );
  assert_eq!(first.cursor.unwrap().line, MAX_EVENTS as u64 + 1);
  let last = reader.resume().unwrap();
  assert_eq!((last.stop, last.matches), (Stop::Complete, 1));
  assert_eq!(
    reader.page(0, 1).unwrap().rows[0].record.log_event_id,
    row.log_event_id
  );
  layout.revoke(job).await;
}

#[tokio::test]
async fn large_history_is_checked_before_narrow_publication() {
  check_history(64, MAX_LINE, STOP).await;
}

#[tokio::test]
#[ignore = "generates 256 MiB plus one generation and decodes over 262,144 lines per pass"]
async fn long_history_exceeds_both_reader_limits() {
  check_history(256, 1024, Duration::from_secs(180)).await;
}

#[tokio::test]
#[ignore = "generates more than 256 MiB in fewer than 20,000 lines"]
async fn long_history_exceeds_only_reader_bytes() {
  check_history(256, MAX_LINE, Duration::from_secs(180)).await;
}

async fn check_history(
  segment_mib: u32,
  width: usize,
  limit: Duration,
) {
  let mut layout = Layout::new(Service::Authority);
  layout.settings.segment_mib = segment_mib;
  layout.writer().shutdown(STOP).await.unwrap();
  let mut visible = example(11);
  visible.timestamp =
    Timestamp::from_millis(visible.timestamp.millis() - 2000)
      .unwrap();
  let mut old = visible.clone();
  old.timestamp =
    Timestamp::from_millis(visible.timestamp.millis() - 1)
      .unwrap();
  let name = visible.file_name();
  let mut file = OpenOptions::new()
    .append(true)
    .open(layout.log.join(name))
    .unwrap();
  // Valid, padded records. The first copy is outside
  // the grant and precedes the candidate that conflicts with it.
  let mut padded = vec![b' '; width];
  let mut batch = Vec::new();
  let segment = (layout.settings.segment_mib as usize) << 20;
  for n in 0..segment / width {
    if n != 0 {
      old.log_event_id = format!("{n:032x}").parse().unwrap();
    }
    let line = old.to_line().unwrap();
    padded[width - line.len()..].copy_from_slice(&line);
    batch.extend_from_slice(&padded);
    if batch.len() >= 64 * 1024 {
      append_bytes(&mut file, std::mem::take(&mut batch));
    }
  }
  append_bytes(&mut file, batch);
  assert_eq!(file.metadata().unwrap().len(), segment as u64);
  drop(file);
  // Let the writer close and rename the full segment. Its next
  // event is outside the narrow interval, in the new fixed file.
  let writer = layout.writer();
  writer
    .logger()
    .root()
    .unwrap()
    .event(Event::AccountOperation, Level::Info)
    .operation(Operation::AccountProfile)
    .outcome(Outcome::Success)
    .observe()
    .await
    .unwrap();
  writer.shutdown(STOP).await.unwrap();
  assert!(
    fs::metadata(layout.log.join(name)).unwrap().len()
      < segment as u64
  );
  let mut hidden = visible.clone();
  hidden.log_event_id =
    "1234567890abcdef1234567890abcdef".parse().unwrap();
  let mut summary = hidden.summary().unwrap();
  summary.code = Some(Code::InternalError);
  append(&layout, &summary);
  let mut valid = visible.clone();
  valid.log_event_id =
    "11223344556677881122334455667788".parse().unwrap();
  let mut another = valid.clone();
  another.log_event_id =
    "22334455667788991122334455667788".parse().unwrap();
  for row in [&visible, &hidden, &valid, &another] {
    append(&layout, row);
  }
  let mut policy = layout.policy(true, &[name]);
  policy["start"] = serde_json::json!(visible.timestamp);
  policy["end"] = serde_json::json!(
    Timestamp::from_millis(visible.timestamp.millis() + 1000)
      .unwrap()
  );
  layout.grant(&policy);
  let mut job = layout.start();
  let path = layout.published().join(name);
  let expected = [
    valid.clone().without_actor().to_line().unwrap(),
    another.clone().without_actor().to_line().unwrap(),
  ]
  .concat();
  tokio::select! {
    _ = &mut job => panic!("publisher stopped before publication"),
    bytes = wait_for_with_limit(&path, limit, |b| !b.is_empty()) => {
      assert!(bytes == expected);
    }
  }
  assert!(!layout.published().join("error.log").exists());
  let permit = Permission::open(&layout.view).unwrap();
  let mut reader = Reader::open(
    move || permit.current(),
    Query::default(),
    Mode::Snapshot,
  )
  .unwrap();
  assert_eq!(reader.scan().unwrap().matches, 2);
  // A conflicting copy first seen during follow withdraws the ID.
  valid.actor_hash = Some("0".repeat(64).parse().unwrap());
  let mut file = OpenOptions::new()
    .append(true)
    .open(layout.log.join(name))
    .unwrap();
  let mut partial = valid.to_line().unwrap();
  assert_eq!(partial.pop(), Some(b'\n'));
  append_bytes(&mut file, partial);
  sleep(Duration::from_millis(350)).await;
  assert!(fs::read(&path).unwrap() == expected);
  append_bytes(&mut file, b"\n".to_vec());
  // This ID was not a candidate in the first publication. Its
  // earlier copy lies at the other end of the archived history.
  old.timestamp = visible.timestamp;
  append(&layout, &old);
  let expected = another.without_actor().to_line().unwrap();
  wait_for_with_limit(&path, limit, |b| b == expected).await;
  policy["revision"] = serde_json::json!(2);
  // Trigger another refresh, then replace the grant during follow.
  append(&layout, &valid);
  sleep(Duration::from_millis(350)).await;
  layout.grant(&policy);
  assert_eq!(
    timeout(STOP, job).await.unwrap().unwrap(),
    Err(Code::AuditLookupDenied)
  );
  assert!(!layout.published().exists());
  policy["start"] = serde_json::json!(
    Timestamp::from_millis(visible.timestamp.millis() - 1)
      .unwrap()
  );
  layout.grant(&policy);
  assert_eq!(layout.rejected().await, Code::LogCapacity);
  assert!(!layout.view.join("var").exists());
}

#[tokio::test]
async fn hidden_copies_are_charged_before_publication() {
  let layout = Layout::new(Service::Authority);
  layout.writer().shutdown(STOP).await.unwrap();
  let row = example(11);
  let mut hidden = row.clone();
  hidden.timestamp =
    Timestamp::from_millis(row.timestamp.millis() - 1).unwrap();
  let line = hidden.to_line().unwrap();
  let mut padded = vec![b' '; MAX_LINE];
  padded[MAX_LINE - line.len()..].copy_from_slice(&line);
  let mut file = OpenOptions::new()
    .append(true)
    .open(layout.log.join(row.file_name()))
    .unwrap();
  // The sole eligible row fits. Its earlier copies alone exhaust
  // the 64 MiB estimate after accounting for every original.
  for _ in 0..sousarc_log_reader::MAX_MEMORY / (MAX_LINE * 2) {
    append_bytes(&mut file, padded.clone());
  }
  append(&layout, &row);
  let mut policy = layout.policy(true, &[row.file_name()]);
  policy["start"] = serde_json::json!(row.timestamp);
  layout.grant(&policy);
  assert_eq!(layout.rejected().await, Code::LogCapacity);
  assert!(!layout.view.join("var").exists());
}

#[tokio::test]
async fn rejects_unauthorized_files_untrusted_paths_and_capacity()
 {
  let layout = Layout::new(Service::Authority);
  layout.writer().shutdown(STOP).await.unwrap();
  for name in ["user_important_ops.log", "error.log"] {
    layout.grant(&layout.policy(false, &[name]));
    assert_eq!(
      layout.rejected().await,
      Code::AuditLookupDenied
    );
  }
  let policy = layout.policy(false, &["application.log"]);
  layout.grant(&policy);
  fs::set_permissions(
    &layout.view,
    Permissions::from_mode(0o770),
  )
  .unwrap();
  assert_eq!(layout.rejected().await, Code::AuditLookupDenied);
  fs::set_permissions(
    &layout.view,
    Permissions::from_mode(0o750),
  )
  .unwrap();
  let target = layout.log.join("application.log");
  let backup = layout.root.path().join("backup");
  fs::rename(&target, &backup).unwrap();
  symlink(&backup, &target).unwrap();
  assert_eq!(layout.rejected().await, Code::LogIo);
  fs::remove_file(&target).unwrap();
  fs::hard_link(&backup, &target).unwrap();
  assert_eq!(layout.rejected().await, Code::LogIo);
  fs::remove_file(&target).unwrap();
  nix::unistd::mkfifo(&target, nix::sys::stat::Mode::S_IRUSR)
    .unwrap();
  assert_eq!(layout.rejected().await, Code::LogIo);
  fs::remove_file(&target).unwrap();
  fs::rename(backup, &target).unwrap();
  let file =
    OpenOptions::new().write(true).open(&target).unwrap();
  file.set_len(64 << 20).unwrap();
  assert_eq!(layout.rejected().await, Code::LogInvalid);
  let limit = (u64::from(layout.settings.operational_cap_mib)
    + u64::from(layout.settings.audit_cap_mib))
    << 20;
  file.set_len(limit + 1).unwrap();
  assert_eq!(layout.rejected().await, Code::LogCapacity);
  assert!(!layout.view.join("var").exists());
  assert_eq!(file.metadata().unwrap().len(), limit + 1);
}

#[tokio::test]
async fn never_replaces_existing_or_foreign_files_and_withdraws_on_catalog_loss()
 {
  let layout = Layout::new(Service::Content);
  layout.writer().shutdown(STOP).await.unwrap();
  layout.grant(&layout.policy(false, &["application.log"]));
  let published = layout.published();
  let app = published.join("application.log");
  fs::create_dir_all(&published).unwrap();
  for path in [
    layout.view.join("var"),
    layout.view.join("var/log"),
    layout.view.join("var/log/sousarc"),
  ] {
    fs::set_permissions(path, Permissions::from_mode(0o750))
      .unwrap();
  }
  fs::write(&app, b"existing").unwrap();
  assert_eq!(layout.rejected().await, Code::LogIo);
  assert_eq!(fs::read(&app).unwrap(), b"existing");
  fs::remove_dir_all(layout.view.join("var")).unwrap();
  let job = layout.start();
  wait_for(&app, |b| b.is_empty()).await;
  fs::rename(
    layout.catalog(),
    layout.root.path().join("other"),
  )
  .unwrap();
  assert_eq!(
    timeout(STOP, job).await.unwrap().unwrap(),
    Err(Code::LogIo)
  );
  assert!(!published.exists());
  assert!(!layout.catalog().exists());
}

#[tokio::test]
async fn retention_withdraws_expired_rows_and_republishes_survivors()
 {
  let mut layout = Layout::new(Service::Content);
  layout.settings.application_days = 1;
  layout.writer().shutdown(STOP).await.unwrap();
  let mut expiring = example(2);
  let mut remaining = example(9);
  expiring.refs = None;
  remaining.refs.as_mut().unwrap()[0].log_event_id =
    expiring.log_event_id;
  expiring.timestamp = Timestamp::from_millis(
    remaining.timestamp.millis()
      - i64::from(layout.settings.application_days)
        * 86_400_000
      + 1500,
  )
  .unwrap();
  append(&layout, &expiring);
  append(&layout, &remaining);
  layout.grant(&layout.policy(false, &["application.log"]));
  let job = layout.start();
  let path = layout.published().join("application.log");
  let both = [
    expiring.to_line().unwrap(),
    remaining.to_line().unwrap(),
  ]
  .concat();
  remaining.refs = None;
  let expected = remaining.to_line().unwrap();
  wait_for(&path, |b| b == both).await;
  let permit = Permission::open(&layout.view).unwrap();
  let mut reader = Reader::open(
    move || permit.current(),
    Query::default(),
    Mode::Snapshot,
  )
  .unwrap();
  assert_eq!(reader.scan().unwrap().matches, 2);
  reader.select(expiring.log_event_id).unwrap();
  let permit = Permission::open(&layout.view).unwrap();
  let mut related = Reader::open(
    move || permit.current(),
    Query::default(),
    Mode::Follow,
  )
  .unwrap();
  related.scan().unwrap();
  related.select(expiring.log_event_id).unwrap();
  related.visit(remaining.log_event_id).unwrap();
  let old = reader.publication();
  wait_for(&path, |b| b == expected).await;
  assert!(!old.current());
  assert_eq!(related.poll().unwrap().matches, 1);
  assert_eq!(
    related.selected().unwrap().record.log_event_id,
    remaining.log_event_id
  );
  assert_eq!(related.back(), Err(Error::Absent));
  assert!(
    related
      .references(remaining.log_event_id)
      .unwrap()
      .is_empty()
  );
  assert!(matches!(reader.selected(), Err(Error::Absent)));
  let page = reader.page(0, 2).unwrap();
  assert_eq!((page.total, page.selected), (1, None));
  assert_eq!(
    page.rows[0].record.log_event_id,
    remaining.log_event_id
  );
  assert!(reader.progress().unwrap().selection_lost);
  assert!(matches!(
    reader.references(expiring.log_event_id),
    Err(Error::Absent)
  ));
  assert!(matches!(
    reader.walk(expiring.log_event_id),
    Err(Error::Absent)
  ));
  assert!(
    reader
      .trace(expiring.trace_id)
      .unwrap()
      .iter()
      .all(|s| s.event != expiring.log_event_id)
  );
  layout.revoke(job).await;
}

#[tokio::test]
async fn atomic_append_keeps_the_cursor_selection_and_reference_history()
 {
  let layout = Layout::new(Service::Content);
  layout.writer().shutdown(STOP).await.unwrap();
  let source = example(2);
  let target = example(0);
  append(&layout, &source);
  append(&layout, &target);
  layout.grant(
    &layout.policy(
      false,
      &["application.log", "conn_authority.log"],
    ),
  );
  let job = layout.start();
  let path = layout.published().join("application.log");
  let initial = wait_for(&path, |b| !b.is_empty()).await;
  let permit = Permission::open(&layout.view).unwrap();
  let mut reader = Reader::open(
    move || permit.current(),
    Query::default(),
    Mode::Follow,
  )
  .unwrap()
  .with_limits(Limits {
    lines: 2,
    ..Limits::default()
  })
  .unwrap();
  assert_eq!(reader.scan().unwrap().matches, 2);
  reader.select(source.log_event_id).unwrap();
  reader.visit(target.log_event_id).unwrap();
  let previous = reader.publication();
  for i in 1..=3 {
    let mut row = source.clone();
    row.log_event_id = format!("{i:032x}").parse().unwrap();
    append(&layout, &row);
    wait_for(&path, |b| {
      b.len()
        == initial.len() + i * row.to_line().unwrap().len()
    })
    .await;
  }
  assert!(previous.current());
  let progress = reader.poll().unwrap();
  assert_eq!((progress.lines, progress.stop), (4, Stop::Lines));
  assert_eq!(
    reader.selected().unwrap().record.log_event_id,
    target.log_event_id
  );
  assert_eq!(reader.history().unwrap(), [source.log_event_id]);
  assert_eq!(reader.resume().unwrap().matches, 5);
  reader.back().unwrap();
  assert_eq!(
    reader.selected().unwrap().record.log_event_id,
    source.log_event_id
  );
  layout.revoke(job).await;
}

#[tokio::test]
async fn missing_manifest_or_foreign_file_invalidates_the_managed_copy()
 {
  for name in [Manifest::NAME, "application.log"] {
    let layout = Layout::new(Service::Content);
    layout.writer().shutdown(STOP).await.unwrap();
    append(&layout, &example(2));
    layout.grant(&layout.policy(false, &["application.log"]));
    let job = layout.start();
    let path = layout.published().join(name);
    let bytes = wait_for(&path, |b| !b.is_empty()).await;
    let permit = Permission::open(&layout.view).unwrap();
    let mut reader = Reader::open(
      move || permit.current(),
      Query::default(),
      Mode::Follow,
    )
    .unwrap();
    assert_eq!(reader.scan().unwrap().matches, 1);
    let old = reader.publication();
    if name == Manifest::NAME {
      fs::remove_file(&path).unwrap();
    } else {
      let other = layout.view.join("other");
      fs::write(&other, bytes).unwrap();
      fs::set_permissions(
        &other,
        Permissions::from_mode(0o440),
      )
      .unwrap();
      fs::rename(&other, &path).unwrap();
    }
    assert!(!old.current());
    assert!(matches!(reader.poll(), Err(Error::Incomplete)));
    assert_eq!(reader.page(0, 1).unwrap().total, 0);
    assert_eq!(
      timeout(STOP, job).await.unwrap().unwrap(),
      Err(Code::LogIo)
    );
  }
}

#[tokio::test]
async fn expiry_withdraws_a_private_view_without_a_new_record()
{
  let layout = Layout::new(Service::Content);
  layout.writer().shutdown(STOP).await.unwrap();
  fs::set_permissions(
    &layout.view,
    Permissions::from_mode(0o700),
  )
  .unwrap();
  let mut policy = layout.policy(false, &["application.log"]);
  let end = Timestamp::from_millis(
    Timestamp::now().unwrap().millis() + 900,
  )
  .unwrap();
  policy["end"] = serde_json::json!(end);
  policy["expires"] = serde_json::json!(end);
  layout.grant(&policy);
  let job = layout.start();
  let file = layout.published().join("application.log");
  wait_for(&file, |_| true).await;
  assert_eq!(
    fs::metadata(&file).unwrap().mode() & 0o7777,
    0o400
  );
  assert_eq!(
    timeout(STOP, job).await.unwrap().unwrap(),
    Err(Code::AuditLookupDenied)
  );
  assert!(!layout.view.join("var").exists());
  assert!(layout.view.join("grant.json").exists());
}

#[tokio::test]
async fn invalid_projection_and_rewritten_prefix_stop_publication()
 {
  let layout = Layout::new(Service::Content);
  layout.writer().shutdown(STOP).await.unwrap();
  let mut row = example(2);
  append(&layout, &row);
  let mut policy = layout.policy(false, &["application.log"]);
  policy["fields"] = serde_json::json!(["status"]);
  layout.grant(&policy);
  assert_eq!(layout.rejected().await, Code::AuditLookupDenied);
  assert!(!layout.view.join("var").exists());
  policy["fields"] = serde_json::json!("all");
  layout.grant(&policy);
  let job = layout.start();
  let file = layout.published().join("application.log");
  wait_for(&file, |b| !b.is_empty()).await;
  row.status = Some(503);
  fs::write(
    layout.log.join(row.file_name()),
    row.to_line().unwrap(),
  )
  .unwrap();
  append(&layout, &example(9));
  assert_eq!(
    timeout(STOP, job).await.unwrap().unwrap(),
    Err(Code::LogRotation)
  );
  assert!(!file.exists());
}

#[tokio::test]
async fn signal_withdraws_the_live_view() {
  if let Some(path) = std::env::var_os("SOUSARC_TRANSFER_CHILD")
  {
    let root = PathBuf::from(path);
    serve_view(
      Service::Content,
      LoggingSettings::for_service(Service::Content),
      &root.join("log"),
      &root.join("data"),
      &root.join("view"),
    )
    .await
    .unwrap();
    return;
  }
  let layout = Layout::new(Service::Content);
  layout.writer().shutdown(STOP).await.unwrap();
  layout.grant(&layout.policy(false, &["application.log"]));
  for signal in ["-TERM", "-INT", "-HUP"] {
    let child = Command::new(std::env::current_exe().unwrap())
      .args(["--exact", "signal_withdraws_the_live_view"])
      .env_clear()
      .env("SOUSARC_TRANSFER_CHILD", layout.root.path())
      .stdin(Stdio::null())
      .stdout(Stdio::null())
      .stderr(Stdio::piped())
      .spawn()
      .unwrap();
    wait_for(
      &layout.published().join("application.log"),
      |_| true,
    )
    .await;
    let pid = child.id().to_string();
    assert!(
      Command::new("kill")
        .args([signal, &pid])
        .output()
        .unwrap()
        .status
        .success()
    );
    let reply = child.wait_with_output().unwrap();
    assert!(reply.status.success() && reply.stderr.is_empty());
    assert!(!layout.view.join("var").exists());
    assert!(layout.view.join("grant.json").exists());
  }
}
