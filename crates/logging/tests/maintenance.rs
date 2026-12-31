#![cfg(any(target_os = "linux", target_os = "macos"))]

use sousarc_logging::{writer::Writer, *};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::{
  fs,
  os::unix::fs::{PermissionsExt, symlink},
  path::Path,
  process::Command,
  time::Duration,
};

const STOP: Duration = Duration::from_secs(5);

fn start(root: &Path, service: Service) -> Writer {
  let log = root.join("log");
  let data = root.join("data");
  for path in [&log, &data] {
    fs::create_dir(path).unwrap();
    fs::set_permissions(
      path,
      fs::Permissions::from_mode(0o700),
    )
    .unwrap();
  }
  let mut settings = LoggingSettings::for_service(service);
  settings.level = Level::Error;
  settings.db_level = Level::Error;
  Writer::open(service, settings, &log, &data).unwrap()
}

fn jobs(root: &Path, name: &str) -> Vec<Record> {
  fs::read(root.join("log").join(name))
    .unwrap()
    .split_inclusive(|b| *b == b'\n')
    .map(|line| {
      let row = Record::from_line(line).unwrap();
      row.check_source(Service::Authority, name).unwrap();
      row
    })
    .filter(|row| row.event == Event::JobRun)
    .collect()
}

#[tokio::test]
async fn only_maintenance_boundaries_bypass_the_level_filter() {
  let root = tempfile::tempdir().unwrap();
  let writer = start(root.path(), Service::Authority);
  let ctx = writer.logger().root().unwrap();
  assert_eq!(
    ctx.clone().restrict().sync_scope(|| {
      ctx
        .event(Event::JobRun, Level::Info)
        .operation(Operation::AdminSeed)
        .stage(Stage::Start)
        .emit()
    }),
    Err(EmitFailure::Restricted)
  );
  assert_eq!(
    ctx
      .clone()
      .restrict()
      .event(Event::JobRun, Level::Info)
      .operation(Operation::AdminSeed)
      .stage(Stage::Start)
      .emit(),
    Err(EmitFailure::Restricted)
  );
  assert_eq!(
    ctx
      .event(Event::JobRun, Level::Info)
      .operation(Operation::HookDelivery)
      .stage(Stage::Start)
      .emit(),
    Err(EmitFailure::Disabled)
  );
  assert_eq!(
    ctx
      .event(Event::JobRun, Level::Info)
      .operation(Operation::AdminSeed)
      .emit(),
    Err(EmitFailure::Disabled)
  );
  assert_eq!(
    ctx
      .event(Event::JobRun, Level::Debug)
      .operation(Operation::AdminSeed)
      .stage(Stage::Start)
      .emit(),
    Err(EmitFailure::Disabled)
  );
  assert_eq!(
    ctx
      .event(Event::DbOpen, Level::Info)
      .driver(Driver::Fjall)
      .emit(),
    Err(EmitFailure::Disabled)
  );
  assert_eq!(
    ctx
      .clone()
      .quiet_db()
      .event(Event::DbOpen, Level::Error)
      .code(Code::DbUnavailable)
      .emit(),
    Err(EmitFailure::Restricted)
  );
  writer.shutdown(STOP).await.unwrap();
  let root = tempfile::tempdir().unwrap();
  let writer = start(root.path(), Service::Content);
  let ctx = writer.logger().root().unwrap();
  assert_eq!(
    ctx
      .event(Event::JobRun, Level::Info)
      .operation(Operation::AdminReindex)
      .stage(Stage::Start)
      .emit(),
    Err(EmitFailure::Disabled)
  );
  writer.shutdown(STOP).await.unwrap();
}

#[test]
fn invalid_child_does_not_block_operations_or_handoff_recovery()
{
  const MARKER: &str = "private-child.ready";
  if std::env::var_os("SOUSARC_MAINTENANCE_CAPTURE").is_none() {
    let output = Command::new(std::env::current_exe().unwrap())
      .args(["--exact", "invalid_child_does_not_block_operations_or_handoff_recovery", "--nocapture"])
      .env("SOUSARC_MAINTENANCE_CAPTURE", "1")
      .output().unwrap();
    assert!(output.status.success());
    let stderr = std::str::from_utf8(&output.stderr).unwrap();
    assert!(stderr.contains("LOG_INVALID"));
    assert!(!stderr.contains(MARKER));
    assert!(!stderr.contains("LOG_DROPPED"));
    return;
  }
  tokio::runtime::Builder::new_current_thread()
    .enable_all()
    .build()
    .unwrap()
    .block_on(async {
      let root = tempfile::tempdir().unwrap();
      let path = root.path();
      let writer = start(path, Service::Authority);
      let cli = Writer::maintenance(
        *writer.logger().settings(),
        &path.join("log"),
        &path.join("data"),
      )
      .unwrap();
      let staged = cli
        .logger()
        .root()
        .unwrap()
        .event(Event::JobRun, Level::Info)
        .operation(Operation::AdminReindex)
        .stage(Stage::Start)
        .emit()
        .unwrap();
      cli.shutdown(STOP).await.unwrap();
      let child =
        path.join("data/log-state/maintenance").join(MARKER);
      fs::create_dir(&child).unwrap();
      fs::set_permissions(
        &child,
        fs::Permissions::from_mode(0o700),
      )
      .unwrap();
      let normal = writer
        .logger()
        .root()
        .unwrap()
        .event(Event::JobRun, Level::Error)
        .operation(Operation::HookDelivery)
        .outcome(Outcome::Failure)
        .code(Code::HookFailed)
        .emit()
        .unwrap();
      let handle = writer.handle();
      writer.shutdown(STOP).await.unwrap();
      assert_eq!(handle.status().lost_lines, 0);
      assert_eq!(
        handle.status().maintenance_bytes,
        fs::metadata(&child).unwrap().len()
      );
      let app = jobs(path, "application.log");
      assert_eq!(app.len(), 2);
      for id in [normal.id(), staged.id()] {
        assert!(app.iter().any(|r| r.log_event_id == id));
      }
      let errors = jobs(path, "error.log");
      assert_eq!(errors.len(), 1);
      assert_eq!(errors[0].log_event_id, normal.id());
      assert!(child.is_dir());
    });
}

#[tokio::test]
async fn uncountable_or_unsafe_entries_fail_closed() {
  for case in ["nested", "link", "permissions"] {
    let root = tempfile::tempdir().unwrap();
    let path = root.path();
    let writer = start(path, Service::Authority);
    let child =
      path.join("data/log-state/maintenance/invalid.ready");
    match case {
      "nested" => {
        fs::create_dir(&child).unwrap();
        fs::set_permissions(
          &child,
          fs::Permissions::from_mode(0o700),
        )
        .unwrap();
        fs::File::create(child.join("unaccounted"))
          .unwrap()
          .set_len(8 << 20)
          .unwrap();
      }
      "link" => symlink(path.join("log"), &child).unwrap(),
      _ => {
        fs::create_dir(&child).unwrap();
        fs::set_permissions(
          &child,
          fs::Permissions::from_mode(0o777),
        )
        .unwrap();
      }
    }
    let ctx = writer.logger().root().unwrap();
    ctx
      .event(Event::JobRun, Level::Error)
      .code(Code::JobFailed)
      .emit()
      .unwrap();
    assert_eq!(
      writer.shutdown(STOP).await,
      Err(EmitFailure::Io)
    );
    assert!(jobs(path, "application.log").is_empty());
    assert!(jobs(path, "error.log").is_empty());
    assert!(child.symlink_metadata().is_ok());
  }
}
