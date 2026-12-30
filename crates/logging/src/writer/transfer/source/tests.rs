use super::super::view::View;
use super::*;
use crate::{
  Category, Event, Level, Operation, Outcome, writer::Writer,
};
use sousarc_log_reader::Permission;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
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
    started: std::time::Instant::now().into(),
    published_until: None.into(),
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
async fn opening_a_live_file_pins_a_prefix_while_it_grows() {
  let (_root, _session, source, writer) = fixture();
  writer.shutdown(Duration::from_secs(5)).await.unwrap();
  let name = DEST.file_name();
  let file = source.log.append(name).unwrap();
  std::thread::scope(|scope| {
    scope.spawn(|| {
      for len in 1..=16_384 {
        file.set_len(len).unwrap();
      }
    });
    let mut previous = 0;
    for _ in 0..2048 {
      let (pinned, stamp) =
        Stamp::read(&source.log, name).unwrap();
      assert!(stamp.len >= previous);
      assert!(pinned.metadata().unwrap().len() >= stamp.len);
      previous = stamp.len;
    }
  });
}

#[tokio::test]
async fn a_changed_timestamp_requires_matching_bytes_even_at_the_same_length()
 {
  for closed in [false, true] {
    let (_root, session, mut source, writer) = fixture();
    writer
      .logger()
      .root()
      .unwrap()
      .event(Event::ServiceStart, Level::Info)
      .emit()
      .unwrap();
    writer.shutdown(Duration::from_secs(5)).await.unwrap();
    let name = DEST.file_name();
    if closed {
      rotate(&source, true);
    }
    let file = source.log.append(name).unwrap();
    let (_, before) = Stamp::read(&source.log, name).unwrap();
    assert!(before.len > 0);
    source.refresh(&session).unwrap().unwrap();
    // The metadata change of an append can precede the new length.
    tokio::time::sleep(Duration::from_millis(12)).await;
    file
      .set_modified(std::time::SystemTime::UNIX_EPOCH)
      .unwrap();
    let (_, after) = Stamp::read(&source.log, name).unwrap();
    assert!(before.changed != after.changed);
    if closed {
      assert_eq!(
        source.verify(&session),
        Err(Code::LogRotation)
      );
      continue;
    }
    source.verify(&session).unwrap();
    file.set_len(0).unwrap();
    file.set_len(before.len).unwrap();
    assert_eq!(source.verify(&session), Err(Code::LogRotation));
  }
}

#[tokio::test]
async fn reread_and_publish_reject_a_rewritten_growing_prefix()
{
  for streaming in [false, true] {
    check_rewritten_prefix(streaming).await;
  }
}

async fn check_rewritten_prefix(streaming: bool) {
  let (_root, session, mut source, writer) = fixture();
  if streaming {
    source.index = None;
  }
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
      source.index.as_ref(),
      source.now,
      source.candidates.as_ref().unwrap(),
    ),
    Err(Code::LogRotation)
  ));
  assert_eq!(source.verify(&session), Err(Code::LogRotation));
}

#[tokio::test]
async fn a_row_written_during_the_scan_is_published_on_the_next_poll()
 {
  for streaming in [false, true] {
    let (_root, session, mut source, writer) = fixture();
    if streaming {
      source.index = None;
    }
    source.now = Timestamp::now().unwrap();
    source.load(source.checkpoint().unwrap()).unwrap();
    // A later destination can already have new rows when the
    // publisher reaches it. They are newer than this poll's cutoff.
    tokio::time::sleep(Duration::from_millis(3)).await;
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
    drop(writer.handle().snapshot().await.unwrap());
    let changed = source.scan(&session).unwrap();
    let initial =
      source.prepare(&session, changed).unwrap().unwrap();
    assert!(initial.lines.is_empty());
    source.verify(&session).unwrap();
    let next = source.refresh(&session).unwrap().unwrap();
    assert_eq!(next.lines.len(), 1);
    source.verify(&session).unwrap();
    assert!(source.refresh(&session).unwrap().is_none());
    source.expires = Timestamp::now().unwrap();
    assert_eq!(source.verify(&session), Err(Code::LogRotation));
    writer.shutdown(Duration::from_secs(5)).await.unwrap();
  }
}

#[tokio::test]
async fn a_roll_during_final_verification_discards_the_staged_view()
 {
  for continuous in [false, true] {
    let (root, session, mut source, writer) = fixture();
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
    let expected =
      fs::read(source.log_path.join(DEST.file_name())).unwrap();
    let mut view = View::open(&session, SERVICE).unwrap();
    let parent = root.path().join("view/var/log/sousarc");
    let file = parent.join("content/application.log");
    let mut attempts = 0;
    let result =
      source.refresh_with(&session, |source, export| {
        attempts += 1;
        assert!(!file.exists());
        assert!(!parent.join(".content/next").exists());
        view.publish(&session, export, source.expires(), || {
          if attempts == 1 || continuous {
            rotate(source, false);
          }
          source.verify(&session)
        })
      });
    if continuous {
      assert_eq!(result, Err(Code::LogRotation));
      assert_eq!(attempts, 3);
      assert!(!file.exists());
    } else {
      assert_eq!(result, Ok(Some(())));
      assert_eq!(attempts, 2);
      assert_eq!(fs::read(file).unwrap(), expected);
    }
    assert!(!parent.join(".content/next").exists());
    view.close().unwrap();
  }
}

#[tokio::test]
async fn a_rename_can_finish_before_the_next_catalog_save() {
  let (_root, session, mut source, writer) = fixture();
  writer.shutdown(Duration::from_secs(5)).await.unwrap();
  rotate(&source, true);
  let mut attempts = 0;
  let result = source.refresh_with(&session, |source, _| {
    attempts += 1;
    if attempts == 1 {
      let state = &source.catalog.as_ref().unwrap().state;
      let closed =
        state.entries.iter().find(|s| s.dest == DEST).unwrap();
      source
        .log
        .rename(DEST.file_name(), &closed.name())
        .unwrap();
    }
    source.verify(&session)
  });
  assert_eq!(result, Ok(Some(())));
  assert_eq!(attempts, 2);
}

#[tokio::test]
async fn old_publication_deadline_interrupts_a_streaming_replacement()
 {
  let (root, session, mut source, writer) = fixture();
  source.index = None;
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
  let mut output = View::open(&session, SERVICE).unwrap();
  let first = source.refresh(&session).unwrap().unwrap();
  output
    .publish(&session, first, source.expires(), || {
      source.verify(&session)
    })
    .unwrap();
  let path = root.path().join("view/var/log/sousarc");
  let published = path.join("content/application.log");
  assert!(published.exists());
  session.published_until.set(Some(source.expires()));

  // Simulate the old cutoff reaching equality during the last
  // verification. The new snapshot itself is still valid.
  source.candidates = None;
  let replacement = source.refresh(&session).unwrap().unwrap();
  let result = output.publish(
    &session,
    replacement,
    source.expires(),
    || {
      session
        .published_until
        .set(Some(Timestamp::now().unwrap()));
      source.verify(&session)
    },
  );
  assert_eq!(result, Err(Code::LogRotation));
  assert!(!path.join(".content/next").exists());
  output.close().unwrap();
  assert!(!published.exists());
}

#[tokio::test]
async fn follows_closed_fixed_and_consecutive_generations_in_order()
 {
  // Exercise the same branch as a history that has discarded
  // its row index, with only four synthetic records.
  for streaming in [false, true] {
    let (_root, session, mut source, writer) = fixture();
    if streaming {
      source.index = None;
    }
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
    fs::remove_file(source.log_path.join(first.name()))
      .unwrap();
    assert!(matches!(
      source.refresh(&session),
      Err(Code::LogRotation)
    ));
  }
}
