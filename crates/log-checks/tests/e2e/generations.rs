//! Exercise the real size roll and the Reader's default event limit.
use super::*;
use sousarc_log_reader::{
  Generation, MAX_EVENTS, Progress, Scope, Stop,
};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::collections::BTreeSet;

const EXTRA: usize = 64;

async fn write_jobs(paths: &Paths) -> Vec<LogEventId> {
  let mut settings =
    LoggingSettings::for_service(paths.service);
  settings.segment_mib = 1;
  let writer = Writer::open(
    paths.service,
    settings,
    &paths.log,
    &paths.data,
  )
  .unwrap();
  let ctx = writer.logger().root().unwrap();
  let mut ids = Vec::new();
  for _ in 0..MAX_EVENTS + EXTRA {
    let event = ctx
      .event(Event::JobRun, Level::Info)
      .operation(Operation::HookDelivery)
      .outcome(Outcome::Unknown)
      .observe()
      .await
      .unwrap();
    ids.push(event.id());
  }
  writer.shutdown(STOP).await.unwrap();
  ids
}

fn check_window(
  reader: &mut Reader,
  progress: &Progress,
  expected: &[LogEventId],
) {
  assert_eq!(progress.issue_count, 0);
  assert_eq!(progress.matches, expected.len());
  assert!(reader.access().current());
  let page = reader.page(0, MAX_EVENTS).unwrap();
  assert_eq!(page.total, expected.len());
  assert!(page.rows.windows(2).all(|pair| {
    pair[0].record.timestamp >= pair[1].record.timestamp
  }));
  let mut ids: BTreeSet<_> = expected.iter().copied().collect();
  for entry in page.rows {
    assert!(ids.remove(&entry.record.log_event_id));
    assert!(!entry.incomplete);
    assert_eq!(entry.locations.len(), 1);
  }
  assert!(ids.is_empty());
}

#[tokio::test]
async fn both_roles_resume_recent_and_all_across_size_rolls() {
  assert_eq!(MAX_EVENTS, 4096);
  let root = tempfile::tempdir().unwrap();
  for &service in Service::ALL {
    let paths = Paths::new(root.path(), service);
    let ids = write_jobs(&paths).await;
    let file = LogFile::Category(Category::Application);
    let selection = || Query {
      services: vec![service],
      files: vec![file],
      ..Query::default()
    };
    let mut reader = reader(root.path(), selection());
    let recent = reader.scan().unwrap();
    assert_eq!(recent.stop, Stop::Events);
    assert_eq!(recent.lines, MAX_EVENTS as u64);
    check_window(&mut reader, &recent, &ids[EXTRA..]);
    assert!(matches!(
      recent.files[0].position.generation,
      Generation::Dated { .. }
    ));
    assert_eq!(
      recent.files.last().unwrap().position.generation,
      Generation::Active
    );
    let page = reader.page(0, MAX_EVENTS).unwrap();
    let entries: BTreeMap<_, _> = page
      .rows
      .iter()
      .map(|e| (e.record.log_event_id, e))
      .collect();
    let mut index = 0;
    for coverage in &recent.files {
      let generation = coverage.position.generation;
      let bytes =
        fs::read(paths.log.join(generation.name(file)))
          .unwrap();
      let mut offset = 0;
      let mut skipped = 0;
      for line in bytes.split_inclusive(|b| *b == b'\n') {
        let original = Record::from_line(line).unwrap();
        assert_eq!(original.log_event_id, ids[index]);
        if index < EXTRA {
          skipped += line.len() as u64;
        } else {
          let entry = entries[&original.log_event_id];
          assert_eq!(entry.record, original);
          let position = entry.locations[0];
          assert_eq!(position.target.service, service);
          assert_eq!(position.generation, generation);
          assert_eq!(position.byte, offset);
          assert_eq!(position.line, (offset == 0).then_some(1));
        }
        offset += line.len() as u64;
        index += 1;
      }
      assert_eq!(
        coverage.skipped,
        (skipped > 0).then_some(0..skipped)
      );
      assert_eq!(coverage.scanned, skipped..offset);
    }
    assert_eq!(index, ids.len());

    let older = reader.resume().unwrap();
    assert_eq!(older.stop, Stop::Complete);
    assert_eq!(older.lines, ids.len() as u64);
    assert!(older.files.iter().all(|f| f.skipped.is_none()));
    check_window(&mut reader, &older, &ids[..EXTRA]);

    let all = reader
      .search(Query {
        scope: Scope::All,
        ..selection()
      })
      .unwrap();
    assert_eq!(all.stop, Stop::Events);
    assert_eq!(all.lines, MAX_EVENTS as u64);
    assert!(all.files.iter().all(|f| f.skipped.is_none()));
    assert!(all.files.iter().any(|f| f.remaining.is_some()));
    check_window(&mut reader, &all, &ids[..MAX_EVENTS]);
    let rest = reader.resume().unwrap();
    assert_eq!(rest.stop, Stop::Complete);
    assert_eq!(rest.lines, ids.len() as u64);
    assert!(rest.files.iter().all(|f| f.remaining.is_none()));
    check_window(&mut reader, &rest, &ids[MAX_EVENTS..]);
  }
}
