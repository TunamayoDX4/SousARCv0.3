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

#[tokio::test]
async fn follows_closed_fixed_and_consecutive_generations_in_order()
 {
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
  let ctx = writer.logger().root().unwrap();
  let mut ids = Vec::new();
  let mut lines = Vec::new();
  for _ in 0..4 {
    let event = ctx
      .event(Event::JobRun, Level::Info)
      .operation(Operation::HookDelivery)
      .outcome(Outcome::Success);
    let record = event.build().unwrap();
    ids.push(record.log_event_id);
    lines.push(record.to_line().unwrap());
  }
  writer.shutdown(Duration::from_secs(5)).await.unwrap();
  let mut source =
    Source::open(SERVICE, settings, &log, &data, &view)
      .unwrap();
  let path = log.join(DEST.file_name());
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
    .add(DEST, id, state.high, settings.application_days, 0)
    .unwrap();
  state.save(&source.state_dir).unwrap();
  fs::write(&path, &lines[1]).unwrap();
  rotate(&source, false);
  fs::write(&path, &lines[2]).unwrap();
  rotate(&source, false);
  fs::write(&path, &lines[3]).unwrap();
  let before =
    fs::read(data.join("log-state/segments.json")).unwrap();
  let export = source.refresh(&session).unwrap().unwrap();
  source.verify().unwrap();
  assert_eq!(export.lines.len(), 4);
  for (row, id) in export.lines.iter().zip(ids) {
    assert_eq!(
      crate::Record::from_line(&row.line)
        .unwrap()
        .log_event_id,
      id
    );
  }
  assert_eq!(
    fs::read(data.join("log-state/segments.json")).unwrap(),
    before
  );
  let first =
    &source.catalog.as_ref().unwrap().state.entries[0];
  fs::remove_file(log.join(first.name())).unwrap();
  assert!(matches!(
    source.refresh(&session),
    Err(Code::LogRotation)
  ));
}
