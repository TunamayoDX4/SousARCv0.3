use super::*;
use crate::{
  Category, Event, Level, Operation, Outcome, writer::Writer,
};
use sousarc_log_reader::Permission;
use std::{
  fs, os::unix::fs::PermissionsExt, sync::Arc, time::Duration,
};

const SERVICE: Service = Service::Content;
const DEST: Destination =
  Destination::Full(Category::Application);

// Use the actual writer's generation allocator, checkpoints and
// renames to place several switches between two consecutive polls.
fn rotate(source: &Source, leave_fixed: bool) {
  let now = Timestamp::now().unwrap();
  let mut state = State::load(
    &source.state_dir,
    source.log.id().unwrap(),
    SERVICE,
    now,
  )
  .unwrap();
  let name = DEST.file_name();
  let old = state.active(DEST).unwrap();
  let segment = &mut state.entries[old];
  segment.length = source.log.entry(name).unwrap().unwrap().len;
  segment.closed = Some(now);
  segment.retain(now, segment.keep_days).unwrap();
  let archive = segment.name();
  state.high = now;
  state.save(&source.state_dir).unwrap();
  if leave_fixed {
    return;
  }
  source.log.rename(name, &archive).unwrap();
  source.log.create(name).unwrap();
  let id = source.log.entry(name).unwrap().unwrap().id;
  state
    .add(DEST, id, now, source.settings.application_days, 0)
    .unwrap();
  state.save(&source.state_dir).unwrap();
}

fn fixture() -> (tempfile::TempDir, Session, Source, Writer) {
  let root = tempfile::tempdir().unwrap();
  let log = root.path().join("log");
  let data = root.path().join("data");
  let view = root.path().join("view");
  for dir in [&log, &data, &view] {
    fs::create_dir(dir).unwrap();
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
      .unwrap();
  }
  let policy = view.join("grant.json");
  fs::write(&policy, br#"{
    "version":1,"revision":1,"audit":false,
    "expires":"2099-01-01T00:00:00.000Z",
    "start":"2000-01-01T00:00:00.000Z","end":"2099-01-01T00:00:00.000Z",
    "inputs":[{"service":"content","files":["application.log"]}],
    "fields":"all"
  }"#).unwrap();
  fs::set_permissions(
    &policy,
    fs::Permissions::from_mode(0o400),
  )
  .unwrap();
  let permit = Permission::open(&view).unwrap();
  let session = Session {
    grant: permit.current().unwrap(),
    permit,
    stop: Arc::default(),
  };
  let settings = LoggingSettings::for_service(SERVICE);
  let writer =
    Writer::open(SERVICE, settings, &log, &data).unwrap();
  let source =
    Source::open(SERVICE, settings, &log, &data, &view)
      .unwrap();
  (root, session, source, writer)
}

#[tokio::test]
async fn reread_and_publish_reject_a_rewritten_growing_prefix()
{
  let (_root, session, mut source, writer) = fixture();
  writer
    .logger()
    .root()
    .unwrap()
    .event(Event::JobRun, Level::Info)
    .operation(Operation::HookDelivery)
    .outcome(Outcome::Success)
    .observe()
    .await
    .unwrap();
  writer.shutdown(Duration::from_secs(5)).await.unwrap();
  source.refresh(&session).unwrap().unwrap();
  let file = source.log.append(DEST.file_name()).unwrap();
  let grown = file.metadata().unwrap().len() + 1;
  file.set_len(grown).unwrap();
  source.verify(&session).unwrap();
  // A replacement with the same inode and a larger length still
  // has to match both the indexed row and the published prefix.
  file.set_len(0).unwrap();
  file.set_len(grown).unwrap();
  assert!(matches!(
    rows::export(
      &session,
      &source.log,
      &source.blocks,
      source.now,
      &mut source.candidates,
    ),
    Err(Code::LogRotation)
  ));
  assert_eq!(source.verify(&session), Err(Code::LogRotation));
}

#[tokio::test]
async fn follows_closed_fixed_and_consecutive_generations_in_order()
 {
  let (_root, session, mut source, writer) = fixture();
  let ctx = writer.logger().root().unwrap();
  let mut lines = Vec::new();
  for _ in 0..4 {
    let event = ctx
      .event(Event::JobRun, Level::Info)
      .operation(Operation::HookDelivery)
      .outcome(Outcome::Success);
    let record = event.build().unwrap();
    lines.push(record.to_line().unwrap());
  }
  writer.shutdown(Duration::from_secs(5)).await.unwrap();
  let path = source.log_path.join(DEST.file_name());
  let catalog = source.state_path.join(catalog::STATE);
  fs::write(&path, &lines[0]).unwrap();
  source.refresh(&session).unwrap().unwrap();
  rotate(&source, true);
  assert!(source.refresh(&session).unwrap().is_none());
  let state = &source.catalog.as_ref().unwrap().state;
  let closed =
    state.entries.iter().find(|s| s.dest == DEST).unwrap();
  source
    .log
    .rename(DEST.file_name(), &closed.name())
    .unwrap();
  source.log.create(DEST.file_name()).unwrap();
  let mut state = State::load(
    &source.state_dir,
    source.log.id().unwrap(),
    SERVICE,
    source.now,
  )
  .unwrap();
  let id =
    source.log.entry(DEST.file_name()).unwrap().unwrap().id;
  state
    .add(
      DEST,
      id,
      state.high,
      source.settings.application_days,
      0,
    )
    .unwrap();
  state.save(&source.state_dir).unwrap();
  fs::write(&path, &lines[1]).unwrap();
  rotate(&source, false);
  fs::write(&path, &lines[2]).unwrap();
  rotate(&source, false);
  fs::write(&path, &lines[3]).unwrap();
  let before = fs::read(&catalog).unwrap();
  let export = source.refresh(&session).unwrap().unwrap();
  source.verify(&session).unwrap();
  assert_eq!(export.lines.len(), 4);
  for (row, original) in export.lines.iter().zip(lines) {
    assert!(row.line == original);
  }
  assert_eq!(fs::read(catalog).unwrap(), before);
  let first =
    &source.catalog.as_ref().unwrap().state.entries[0];
  fs::remove_file(source.log_path.join(first.name())).unwrap();
  assert!(matches!(
    source.refresh(&session),
    Err(Code::LogRotation)
  ));
}
