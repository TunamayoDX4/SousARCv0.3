#![cfg(target_os = "linux")]

use sousarc_log_reader::*;
use sousarc_log_schema::*;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::{
  fs::{self, OpenOptions},
  io::Write,
  os::unix::fs::{PermissionsExt, symlink},
  path::PathBuf,
  sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
  },
};
use tempfile::TempDir;

const APP: LogFile = LogFile::Category(Category::Application);
const CONN: LogFile =
  LogFile::Category(Category::ConnAuthority);
const AUDIT: LogFile =
  LogFile::Category(Category::UserSecurityOps);
const EXAMPLES: &str = include_str!(
  "../../../doc/research/server-logging/spec/fixtures.md"
);

fn examples() -> Vec<Record> {
  EXAMPLES
    .split("```jsonl\n")
    .skip(1)
    .flat_map(|s| {
      s.split("```").next().unwrap().split_inclusive('\n')
    })
    .map(|s| Record::from_line(s.as_bytes()).unwrap())
    .collect()
}

#[test]
fn permissions_are_checked_before_opening_and_on_refresh() {
  let tree = Tree::new();
  let content = tree.source(Service::Content);
  let authority = tree.source(Service::Authority);
  assert_eq!(content.targets().count(), 4);
  assert_eq!(authority.targets().count(), 3);
  for file in [
    AUDIT,
    LogFile::Category(Category::UserImportantOps),
    LogFile::Error,
  ] {
    let invalid = grant(authority.clone().with_files([file]));
    assert!(matches!(
      Reader::open(
        move || Some(invalid.clone()),
        Query::default(),
        Mode::Snapshot
      ),
      Err(Error::Denied)
    ));
  }
  let invalid = grant(
    content
      .clone()
      .with_files([LogFile::Category(Category::ConnContent)]),
  );
  assert!(matches!(
    Reader::open(
      move || Some(invalid.clone()),
      Query::default(),
      Mode::Snapshot
    ),
    Err(Error::Denied)
  ));
  let mut reader = tree.open(Mode::Follow);
  assert_eq!(
    reader.scan().unwrap().files[0].state,
    FileState::Empty
  );
  tree.write(&event(1));
  assert_eq!(reader.poll().unwrap().matches, 1);
  let denied = Query {
    files: vec![AUDIT],
    ..Query::default()
  };
  assert_eq!(reader.search(denied), Err(Error::Denied));
  let before = reader.progress().unwrap();
  fs::write(tree.path(Service::Content, AUDIT), b"PRIVATE\n")
    .unwrap();
  assert_eq!(reader.poll().unwrap(), before);
  fs::set_permissions(
    tree.app(),
    fs::Permissions::from_mode(0o666),
  )
  .unwrap();
  assert_eq!(reader.poll(), Err(Error::Incomplete));
  assert_eq!(reader.page(0, 20).unwrap().total, 0);
  assert_eq!(
    reader.scan().unwrap().files[0].state,
    FileState::Unreadable
  );
  let other =
    Source::new(1, tree.0.path(), Service::Content, u32::MAX)
      .with_files([APP]);
  let mut other = crate::reader(
    grant(other),
    Query::default(),
    Mode::Snapshot,
  );
  assert_eq!(
    other.scan().unwrap().files[0].state,
    FileState::Unreadable
  );
  let invalid = grant(Source::new(
    1,
    tree.0.path().join(".."),
    Service::Content,
    0,
  ));
  assert!(matches!(
    Reader::open(
      move || Some(invalid.clone()),
      Query::default(),
      Mode::Snapshot
    ),
    Err(Error::Denied)
  ));
}

#[test]
fn rejects_unsafe_file_types_and_component_links() {
  let tree = Tree::new();
  let mut reader = tree.open(Mode::Snapshot);
  assert!(reader.scan().unwrap().no_matches());
  let path = tree.app();
  let other = tree.path(Service::Content, CONN);
  fs::remove_file(&path).unwrap();
  let report = reader.scan().unwrap();
  assert_eq!(report.files[0].state, FileState::Missing);
  assert!(!report.no_matches());
  symlink(&other, &path).unwrap();
  assert_eq!(
    reader.scan().unwrap().files[0].state,
    FileState::Unreadable
  );
  fs::remove_file(&path).unwrap();
  fs::hard_link(&other, &path).unwrap();
  assert_eq!(
    reader.scan().unwrap().files[0].state,
    FileState::Unreadable
  );
  fs::remove_file(&path).unwrap();
  nix::unistd::mkfifo(&path, nix::sys::stat::Mode::S_IRUSR)
    .unwrap();
  assert_eq!(
    reader.scan().unwrap().files[0].state,
    FileState::Unreadable
  );
  fs::remove_file(&path).unwrap();
  fs::create_dir(&path).unwrap();
  assert_eq!(
    reader.scan().unwrap().files[0].state,
    FileState::Unreadable
  );
  let dir = tree.dir(Service::Content);
  let outside = tree.0.path().join("outside");
  fs::rename(&dir, &outside).unwrap();
  symlink(&outside, &dir).unwrap();
  assert_eq!(
    reader.scan().unwrap().files[0].state,
    FileState::Unreadable
  );
}

#[test]
fn revocation_clears_every_access_path() {
  let tree = Tree::new();
  for r in &examples()[..4] {
    tree.write(r);
  }
  let grant = grant(tree.source(Service::Content));
  let version = Arc::new(AtomicUsize::new(1));
  let flag = version.clone();
  let mut reader = Reader::open(
    move || {
      if flag.load(Ordering::Relaxed) == 1 {
        Some(grant.clone())
      } else {
        None
      }
    },
    Query::default(),
    Mode::Follow,
  )
  .unwrap();
  reader.scan().unwrap();
  let rows = examples();
  reader.select(rows[2].log_event_id).unwrap();
  reader.visit(rows[0].log_event_id).unwrap();
  version.store(0, Ordering::Relaxed);
  assert_eq!(reader.back(), Err(Error::Revoked));
  version.store(1, Ordering::Relaxed);
  assert!(matches!(reader.page(0, 1), Err(Error::Revoked)));
  assert_eq!(reader.resume(), Err(Error::Revoked));
  assert_eq!(reader.poll(), Err(Error::Revoked));
  assert_eq!(reader.progress(), Err(Error::Revoked));
  let old = Timestamp::from_millis(1).unwrap();
  let expired = Grant::operational(
    1,
    old,
    old..expiry(),
    vec![tree.source(Service::Content)],
  );
  assert!(matches!(
    Reader::open(
      move || Some(expired.clone()),
      Query::default(),
      Mode::Snapshot
    ),
    Err(Error::Revoked)
  ));
}

#[test]
fn midway_revocation_and_cancellation_preserve_no_raw_diagnostics()
 {
  let tree = Tree::new();
  let mut bytes = Vec::new();
  for n in 1..=100 {
    bytes.extend(event(n).to_line().unwrap());
  }
  fs::write(tree.app(), bytes).unwrap();
  let grant =
    grant(tree.source(Service::Content).with_files([APP]));
  let count = Arc::new(AtomicUsize::new(0));
  let calls = count.clone();
  let mut revoked = Reader::open(
    move || {
      (calls.fetch_add(1, Ordering::Relaxed) < 40)
        .then(|| grant.clone())
    },
    Query::default(),
    Mode::Snapshot,
  )
  .unwrap();
  assert_eq!(revoked.scan(), Err(Error::Revoked));
  assert!(matches!(revoked.page(0, 1), Err(Error::Revoked)));
  let grant = crate::grant(
    tree.source(Service::Content).with_files([APP]),
  );
  let handle =
    Arc::new(std::sync::OnceLock::<Interrupt>::new());
  let interrupt = handle.clone();
  let calls = Arc::new(AtomicUsize::new(0));
  let mut reader = Reader::open(
    move || {
      if calls.fetch_add(1, Ordering::Relaxed) == 40 {
        interrupt.get().unwrap().cancel();
      }
      Some(grant.clone())
    },
    Query::default(),
    Mode::Snapshot,
  )
  .unwrap();
  assert!(handle.set(reader.interrupt()).is_ok());
  let paused = reader.scan().unwrap();
  assert_eq!(paused.stop, Stop::Cancelled);
  assert!(paused.lines > 0 && paused.lines < 100);
  assert!(paused.cursor.is_some());
  assert_eq!(reader.resume().unwrap().matches, 100);
}

#[test]
fn follow_handles_partial_lines_rotations_and_replacement() {
  let tree = Tree::new();
  let line = event(1).to_line().unwrap();
  fs::write(tree.app(), &line[..line.len() - 1]).unwrap();
  let mut reader = tree.open(Mode::Follow);
  let first = reader.scan().unwrap();
  assert_eq!(
    (first.stop, first.matches, first.issue_count),
    (Stop::Waiting, 0, 0)
  );
  assert!(first.files[0].pending);
  OpenOptions::new()
    .append(true)
    .open(tree.app())
    .unwrap()
    .write_all(b"\n")
    .unwrap();
  assert_eq!(reader.poll().unwrap().matches, 1);
  reader.select(id(1)).unwrap();
  OpenOptions::new()
    .append(true)
    .open(tree.app())
    .unwrap()
    .write_all(b"{")
    .unwrap();
  assert!(reader.poll().unwrap().files[0].pending);
  tree.rotate("20261231", 1);
  tree.write(&event(2));
  tree.rotate("20261230", 1);
  tree.write(&event(3));
  tree.rotate("20261230", 2);
  tree.write(&event(4));
  let progress = reader.poll().unwrap();
  assert_eq!(
    (progress.matches, progress.lines, progress.files.len()),
    (4, 4, 4)
  );
  let original =
    Generation::parse(APP, "application.20261231.000001.log")
      .unwrap();
  assert_eq!(
    reader.selected().unwrap().locations[0].generation,
    original
  );
  assert!(
    progress
      .issues
      .iter()
      .any(|i| i.reason == IssueKind::Unfinished)
  );
  assert_eq!(
    reader.selected().unwrap().record.log_event_id,
    id(1)
  );
  assert_eq!(reader.poll().unwrap().lines, 4);
  tree.rotate("20261230", 3);
  fs::remove_file(tree.app()).unwrap();
  let progress = reader.poll().unwrap();
  assert_eq!(
    progress.files.last().unwrap().state,
    FileState::Missing
  );
  fs::write(tree.app(), event(5).to_line().unwrap()).unwrap();
  fs::set_permissions(
    tree.app(),
    fs::Permissions::from_mode(0o600),
  )
  .unwrap();
  assert_eq!(reader.poll().unwrap().matches, 5);
  let mut next = event(6).to_line().unwrap();
  next.extend(event(7).to_line().unwrap());
  fs::write(tree.app(), next).unwrap();
  assert_eq!(reader.poll(), Err(Error::Incomplete));
  assert_eq!(reader.scan().unwrap().matches, 6);
  fs::write(tree.app(), []).unwrap();
  assert_eq!(reader.poll(), Err(Error::Incomplete));
}

#[test]
fn generation_order_and_gaps_use_only_exact_names() {
  let tree = Tree::new();
  tree.write(&event(1));
  tree.rotate("20261231", 1);
  tree.write(&event(2));
  tree.rotate("20261230", 1);
  tree.write(&event(3));
  tree.rotate("20261230", 3);
  for filename in [
    "application.20260229.000001.log",
    "application.20261230.000000.log",
    "application.20261230.000002.log.gz",
    "application.20261230.2.log",
    "other.20261230.000002.log",
  ] {
    fs::write(
      tree.dir(Service::Content).join(filename),
      b"SECRET",
    )
    .unwrap();
  }
  let order =
    ["20261231.000001", "20261230.000001", "20261230.000003"]
      .map(|g| {
        Generation::parse(APP, &format!("application.{g}.log"))
          .unwrap()
      });
  let mut reader = tree
    .open(Mode::Snapshot)
    .with_order(move |_| Some(order.to_vec()));
  let report = reader.scan().unwrap();
  assert_eq!(report.files.len(), 4);
  assert_eq!(report.files[0].position.generation, order[0]);
  assert_eq!(report.issues.len(), 1);
  assert_eq!(report.issues[0].reason, IssueKind::Gap);
  assert_eq!(report.matches, 3);
}

#[test]
fn scan_limits_resume_and_follow_eviction() {
  let tree = Tree::new();
  for n in 1..=4 {
    tree.write(&event(n));
  }
  let length = event(1).to_line().unwrap().len() as u64;
  let limits = Limits {
    bytes: length + 1,
    ..Limits::default()
  };
  let mut reader =
    tree.open(Mode::Snapshot).with_limits(limits).unwrap();
  let progress = reader.scan().unwrap();
  assert_eq!(progress.stop, Stop::Bytes);
  assert_eq!(progress.cursor.unwrap().byte, length);
  assert_eq!(
    progress.files[0].remaining,
    Some(length..length * 4)
  );
  assert_eq!(reader.resume().unwrap().matches, 2);
  assert_eq!(reader.resume().unwrap().matches, 3);
  assert_eq!(reader.resume().unwrap().matches, 4);
  let limits = Limits {
    lines: 2,
    ..Limits::default()
  };
  let mut reader =
    tree.open(Mode::Snapshot).with_limits(limits).unwrap();
  assert_eq!(reader.scan().unwrap().stop, Stop::Lines);
  assert_eq!(reader.resume().unwrap().matches, 4);
  let limits = Limits {
    events: 2,
    ..Limits::default()
  };
  let mut reader =
    tree.open(Mode::Snapshot).with_limits(limits).unwrap();
  assert_eq!(reader.scan().unwrap().stop, Stop::Events);
  let last = reader.resume().unwrap();
  assert_eq!(
    (last.stop, last.matches, last.lines),
    (Stop::Complete, 2, 4)
  );
  let mut reader =
    tree.open(Mode::Follow).with_limits(limits).unwrap();
  assert_eq!(reader.scan().unwrap().evicted, 2);
  reader.select(id(3)).unwrap();
  tree.write(&event(5));
  let report = reader.poll().unwrap();
  assert!(report.selection_lost);
  assert_eq!(report.matches, 2);
  assert_eq!(
    reader.page(0, 2).unwrap().rows[0].record.log_event_id,
    id(5)
  );
}

fn id(n: usize) -> LogEventId {
  format!("{n:032x}").parse().unwrap()
}

fn event(n: usize) -> Record {
  Record::new(
    Timestamp::from_millis(n as i64).unwrap(),
    Service::Content,
    Level::Info,
    Event::ServiceStart,
    id(n),
    format!("{n:032x}").parse().unwrap(),
    format!("{n:016x}").parse().unwrap(),
  )
}

fn expiry() -> Timestamp {
  "2099-01-01T00:00:00.000Z".parse().unwrap()
}

fn grant(source: Source) -> Grant {
  Grant::operational(
    1,
    expiry(),
    Timestamp::from_millis(0).unwrap()..expiry(),
    vec![source],
  )
}

fn reader(grant: Grant, query: Query, mode: Mode) -> Reader {
  Reader::open(move || Some(grant.clone()), query, mode)
    .unwrap()
}

struct Tree(TempDir);

impl Tree {
  fn new() -> Self {
    let tree = Self(tempfile::tempdir().unwrap());
    for service in Service::ALL {
      fs::create_dir_all(tree.dir(*service)).unwrap();
      fs::set_permissions(
        tree.dir(*service),
        fs::Permissions::from_mode(0o700),
      )
      .unwrap();
      for file in LogFile::all(*service) {
        fs::write(tree.path(*service, file), []).unwrap();
        fs::set_permissions(
          tree.path(*service, file),
          fs::Permissions::from_mode(0o600),
        )
        .unwrap();
      }
    }
    tree
  }

  fn dir(&self, role: Service) -> PathBuf {
    self
      .0
      .path()
      .join("var/log/sousarc")
      .join(role.as_str())
  }

  fn path(&self, role: Service, file: LogFile) -> PathBuf {
    self.dir(role).join(file.name())
  }

  fn source(&self, role: Service) -> Source {
    Source::new(
      1,
      self.0.path(),
      role,
      nix::unistd::Uid::current().as_raw(),
    )
  }

  fn all(&self) -> Grant {
    let sources = Service::ALL
      .iter()
      .map(|&s| self.source(s).with_files(LogFile::all(s)))
      .collect();
    Grant::audit(
      1,
      expiry(),
      Timestamp::from_millis(0).unwrap()..expiry(),
      sources,
    )
  }

  fn write(&self, row: &Record) {
    let path = self.dir(row.service).join(row.file_name());
    OpenOptions::new()
      .append(true)
      .open(path)
      .unwrap()
      .write_all(&row.to_line().unwrap())
      .unwrap();
  }

  fn app(&self) -> PathBuf {
    self.path(Service::Content, APP)
  }

  fn open(&self, mode: Mode) -> Reader {
    reader(
      grant(self.source(Service::Content).with_files([APP])),
      Query::default(),
      mode,
    )
  }

  fn rotate(&self, day: &str, number: u32) {
    let name = format!("application.{day}.{number:06}.log");
    fs::rename(
      self.app(),
      self.dir(Service::Content).join(name),
    )
    .unwrap();
    fs::write(self.app(), []).unwrap();
    fs::set_permissions(
      self.app(),
      fs::Permissions::from_mode(0o600),
    )
    .unwrap();
  }
}

fn term(
  field: Option<Field>,
  mode: Match,
  text: &str,
) -> Query {
  Query {
    term: Some(Term {
      field,
      mode,
      text: text.to_owned(),
    }),
    ..Query::default()
  }
}

#[test]
fn sixteen_searches_and_reference_scope() {
  let tree = Tree::new();
  let rows = examples();
  for row in &rows[..4] {
    tree.write(row);
  }
  let mut reader = reader(
    grant(tree.source(Service::Content)),
    Query::default(),
    Mode::Snapshot,
  );
  assert_eq!(reader.scan().unwrap().lines, 4);
  for files in [vec![CONN], vec![APP, CONN, LogFile::Error]] {
    for field in [None, Some(Field::Code)] {
      for (mode, text) in [
        (Match::Prefix, "TLS_"),
        (Match::Contains, "NAME_MISMATCH"),
        (Match::Exact, "TLS_SERVER_NAME_MISMATCH"),
        (Match::Regex, "^TLS_.*MISMATCH$"),
      ] {
        let mut q = term(field, mode, text);
        q.files = files.clone();
        assert_eq!(reader.search(q).unwrap().matches, 1);
        let page = reader.page(0, 5).unwrap();
        assert_eq!(page.rows[0].record, rows[0]);
        assert_eq!(
          page.rows[0].locations.len(),
          if files.len() == 1 { 1 } else { 2 }
        );
      }
    }
  }
  let cause = rows[0].log_event_id;
  let response = rows[2].log_event_id;
  let all = reader.search(Query::default()).unwrap();
  assert_eq!(all.matches, 2);
  assert_eq!(
    reader.page(0, 1).unwrap().rows[0].record,
    rows[2]
  );
  reader.select(response).unwrap();
  reader.visit(cause).unwrap();
  let code = reader.selected().unwrap().record.code.unwrap();
  assert_eq!(code.meaning(), "証明書の対象名が一致しない");
  assert!(code.remedy().contains("content.authority_url"));
  assert_eq!(
    reader.references(cause).unwrap()[0].direction,
    Direction::Incoming
  );
  reader.back().unwrap();
  assert_eq!(
    reader.selected().unwrap().record.log_event_id,
    response
  );
  let q = Query {
    files: vec![APP],
    ..Query::default()
  };
  assert_eq!(reader.search(q).unwrap().matches, 1);
  assert_eq!(
    reader.references(response).unwrap()[0].target,
    None
  );
  assert_eq!(reader.visit(cause), Err(Error::Absent));
  let before = reader.progress().unwrap();
  tree.write(&rows[0]);
  tree.write(&rows[1]);
  assert_eq!(reader.scan().unwrap(), before);
}

#[test]
fn filters_use_visible_scalars_only_and_invalid_regex_keeps_results()
 {
  let tree = Tree::new();
  let rows = examples();
  for row in &rows[..4] {
    tree.write(row);
  }
  let mut reader = reader(
    grant(tree.source(Service::Content)),
    Query::default(),
    Mode::Snapshot,
  );
  let mut q = term(Some(Field::Status), Match::Exact, "502");
  q.period = Some(
    rows[2].timestamp
      ..Timestamp::from_millis(rows[2].timestamp.millis() + 1)
        .unwrap(),
  );
  q.levels = vec![Level::Debug, Level::Error];
  q.outcomes = vec![Outcome::Failure];
  q.events = vec![Event::HttpResponse];
  q.codes = vec![Code::Http5xx];
  assert_eq!(reader.search(q).unwrap().matches, 1);
  assert_eq!(
    reader
      .search(Query {
        period: Some(rows[0].timestamp..rows[2].timestamp),
        ..Query::default()
      })
      .unwrap()
      .matches,
    1
  );
  let before = reader.progress().unwrap();
  for text in [
    "[",
    "(?=a)",
    &"(".repeat(33),
    &"a".repeat(257),
    r"\w{1000000}",
    "secret\u{202e}",
  ] {
    assert_eq!(
      reader.search(term(None, Match::Regex, text)),
      Err(Error::InvalidQuery)
    );
    assert_eq!(reader.progress().unwrap(), before);
  }
  for (field, mode, text, matches) in [
    (Field::Code, Match::WholeRegex, "TLS_", 0),
    (Field::Code, Match::Regex, "TLS_", 1),
    (Field::Code, Match::Prefix, "tls_", 0),
    (Field::RefRelation, Match::Exact, "caused_by", 1),
    (
      Field::RefEventId,
      Match::Exact,
      rows[0].log_event_id.as_str(),
      1,
    ),
    (Field::DurationMs, Match::Exact, "3", 1),
    (Field::Status, Match::Exact, "", 2),
  ] {
    assert_eq!(
      reader
        .search(term(Some(field), mode, text))
        .unwrap()
        .matches,
      matches
    );
  }
  let mut masked = reader_with_fields(&tree);
  masked.scan().unwrap();
  assert!(
    masked
      .trace(rows[0].trace_id)
      .unwrap()
      .iter()
      .all(|span| span.parent == Parent::Withheld)
  );
  let report = masked
    .search(term(None, Match::Contains, "TLS_"))
    .unwrap();
  assert_eq!(report.matches, 0);
  let report = masked
    .search(term(Some(Field::Status), Match::Exact, "502"))
    .unwrap();
  assert_eq!(report.matches, 1);
  let page = masked.page(0, 1).unwrap();
  assert_eq!(page.rows[0].record.code, None);
  assert_eq!(page.rows[0].record.refs, None);
}

fn reader_with_fields(tree: &Tree) -> Reader {
  reader(
    grant(tree.source(Service::Content))
      .with_fields([Field::Status]),
    Query::default(),
    Mode::Snapshot,
  )
}

#[test]
fn cross_role_q04_and_redaction() {
  let tree = Tree::new();
  let actor = examples()[5].clone();
  let mut n = 0;
  for &role in Service::ALL {
    for kind in [
      Event::ServiceStart,
      Event::DbOpen,
      Event::ConnectionTls,
      Event::AccountOperation,
      Event::SecurityOperation,
    ] {
      for &level in Level::ALL {
        n += 1;
        let mut row = event(n);
        row.service = role;
        row.level = level;
        row.event = kind;
        row.category = kind.category(role);
        row.outcome = Some(Outcome::Success);
        if level <= Level::Warn {
          row.code = Some(Code::InternalError);
          row.outcome = Some(Outcome::Failure);
        }
        row.operation = match kind {
          Event::SecurityOperation => {
            Some(Operation::LoginFinish)
          }
          Event::AccountOperation => {
            Some(Operation::AccountProfile)
          }
          _ => None,
        };
        if kind == Event::DbOpen {
          row.driver = Some(Driver::Fjall);
        }
        if role == Service::Authority && row.category.is_audit()
        {
          row.actor_hash = actor.actor_hash;
          row.key_id = actor.key_id;
        }
        tree.write(&row);
        if let Some(summary) = row.summary() {
          tree.write(&summary);
        }
      }
    }
  }
  let mut reader =
    reader(tree.all(), Query::default(), Mode::Snapshot);
  let report = reader.scan().unwrap();
  assert_eq!(
    (
      report.files.len(),
      report.lines,
      report.matches,
      report.issue_count
    ),
    (12, 58, 50, 0)
  );
  let query = Query {
    levels: vec![Level::Error],
    ..Query::default()
  };
  assert_eq!(reader.search(query).unwrap().matches, 10);
  let page = reader.page(0, 20).unwrap();
  assert_eq!(
    page
      .rows
      .iter()
      .map(|e| e.locations.len())
      .sum::<usize>(),
    18
  );
  for e in page.rows {
    assert!(
      e.record.actor_hash.is_none()
        && e.record.key_id.is_none()
        && !e.incomplete
    );
  }
  let actor_value = actor.actor_hash.unwrap();
  assert_eq!(
    reader
      .search(term(None, Match::Exact, actor_value.as_str()))
      .unwrap()
      .matches,
    0
  );
  let key = actor.key_id.unwrap();
  assert_eq!(
    reader
      .search(term(None, Match::Exact, key.as_str()))
      .unwrap()
      .matches,
    0
  );
}

#[test]
fn original_conflict_and_summary_only() {
  let tree = Tree::new();
  let rows = examples();
  let mut different = rows[5].clone();
  different.actor_hash = Some("0".repeat(64).parse().unwrap());
  tree.write(&rows[5]);
  tree.write(&different);
  tree.write(&rows[1]);
  tree.write(&rows[2]);
  let mut reader =
    reader(tree.all(), Query::default(), Mode::Snapshot);
  let report = reader.scan().unwrap();
  assert_eq!(report.matches, 2);
  assert_eq!(report.issues[0].reason, IssueKind::Collision);
  assert_eq!(
    reader.select(different.log_event_id),
    Err(Error::Absent)
  );
  assert!(
    reader
      .page(0, 10)
      .unwrap()
      .rows
      .iter()
      .all(|e| e.incomplete)
  );
  let mut summary = rows[3].clone();
  summary.code = Some(Code::InternalError);
  tree.write(&summary);
  assert_eq!(reader.scan().unwrap().matches, 1);
  assert_eq!(
    reader.references(rows[0].log_event_id).unwrap().len(),
    0
  );
}

#[test]
fn trace_and_reference_cycles() {
  let tree = Tree::new();
  let rows = examples();
  for row in &rows[4..11] {
    tree.write(row);
  }
  let mut other = event(33);
  other.timestamp = rows[4].timestamp;
  other.span_id = rows[5].span_id;
  other.parent_span_id = rows[6].parent_span_id;
  tree.write(&other);
  for n in 1..=12 {
    let mut row = event(n);
    row.refs = Some(vec![Link {
      relation: Relation::RetryOf,
      log_event_id: id(if n == 12 { 1 } else { n + 1 }),
    }]);
    tree.write(&row);
  }
  let mut reader =
    reader(tree.all(), Query::default(), Mode::Snapshot);
  reader.scan().unwrap();
  let trace = reader.trace(rows[4].trace_id).unwrap();
  assert_eq!(trace.len(), 5);
  assert_eq!(trace[0].parent, Parent::Present(rows[5].span_id));
  assert_eq!(
    reader.trace(other.trace_id).unwrap()[0].parent,
    Parent::Missing
  );
  let walk = reader.walk(id(1)).unwrap();
  assert_eq!(walk.events.len(), 9);
  assert!(walk.truncated);
  reader.select(id(1)).unwrap();
  reader.visit(id(2)).unwrap();
  assert_eq!(reader.visit(id(1)), Err(Error::Limit));
  reader.back().unwrap();
}

#[test]
fn malformed_lines_are_isolated_and_bounded() {
  let tree = Tree::new();
  let good = event(1).to_line().unwrap();
  let mut data = vec![b' '; MAX_LINE - good.len()];
  data.extend(&good);
  data.extend(vec![b' '; MAX_LINE + 1 - good.len()]);
  data.extend(&good);
  let mut row = event(2);
  row.refs = Some(
    (3..=10)
      .map(|n| Link {
        relation: Relation::CausedBy,
        log_event_id: id(n),
      })
      .collect(),
  );
  data.extend(row.to_line().unwrap());
  let mut nine = row.to_line().unwrap();
  let idx = nine.iter().position(|&b| b == b']').unwrap();
  let extra = format!(
    ",{{\"relation\":\"retry_of\",\"log_event_id\":\"{:032x}\"}}",
    15
  );
  nine.splice(idx..idx, extra.bytes());
  data.extend(nine);
  data.extend(b"\n\xff\n\xef\xbb\xbf{}\n{}\r\n");
  let raw = std::str::from_utf8(&good).unwrap();
  for bad in [
    raw.replace("version\":1", "version\":2"),
    raw.replace("version\":1", "version\":0"),
    raw.replace(
      "version\":1",
      "version\":1,\"schema_version\":1",
    ),
    raw.replace("1970-01-01", "1970-02-30"),
    raw.replace(".001Z", ".0010Z"),
    raw.replace("\"INFO\"", "\"\\u001bSECRET\""),
    raw.replace("\"INFO\"", "\"\\u202eSECRET\""),
    raw.replace("\"INFO\"", "\"SECRET\""),
    raw.replace("\"INFO\"", "\"INFO\",\"code\":\"SECRET\""),
    raw.replace("\"INFO\"", "\"INFO\",\"refs\":null"),
    raw.replace("\"INFO\"", "\"INFO\",\"refs\":[[]]"),
    raw.replace("\"content\"", "\"authority\""),
  ] {
    data.extend(bad.bytes());
  }
  let pad = (8191 + 8192 - data.len() % 8192) % 8192;
  data.extend(vec![b' '; pad]);
  data.extend("日本語\n".bytes());
  let valid_start = data.len();
  data.extend(event(20).to_line().unwrap());
  data.extend(vec![b'x'; 2 << 20]);
  fs::write(tree.app(), data).unwrap();
  let mut reader = tree.open(Mode::Snapshot);
  let report = reader.scan().unwrap();
  assert_eq!(
    (report.matches, report.lines, report.issue_count),
    (3, 3, 20)
  );
  assert_eq!(report.issues[0].position.byte, MAX_LINE as u64);
  assert_eq!(
    report.issues[0].reason,
    IssueKind::Invalid(Invalid::Size)
  );
  assert_eq!(
    report.issues.last().unwrap().reason,
    IssueKind::OversizedUnfinished
  );
  assert_eq!(report.files[0].state, FileState::Damaged);
  assert_eq!(
    reader.page(0, 1).unwrap().rows[0].locations[0].byte,
    valid_start as u64
  );
  assert!(!format!("{report:?}").contains("SECRET"));
  assert!(report.issues.iter().any(|i|i.reason==IssueKind::Invalid(Invalid::Version)));
}

#[test]
fn event_budget_and_last_deferred_row_are_resumable() {
  let tree = Tree::new();
  let mut bytes = Vec::new();
  for n in 1..=MAX_EVENTS + 1 {
    bytes.extend(event(n).to_line().unwrap());
  }
  fs::write(tree.app(), bytes).unwrap();
  let mut reader = tree.open(Mode::Snapshot);
  let first = reader.scan().unwrap();
  assert_eq!(
    (first.stop, first.matches),
    (Stop::Events, MAX_EVENTS)
  );
  assert_eq!(first.cursor.unwrap().line, MAX_EVENTS as u64 + 1);
  let last = reader.resume().unwrap();
  assert_eq!(
    (last.stop, last.matches, last.evicted),
    (Stop::Complete, 1, MAX_EVENTS as u64)
  );
  assert_eq!(
    reader.page(0, 1).unwrap().rows[0].record.log_event_id,
    id(MAX_EVENTS + 1)
  );
  assert_eq!(reader.resume().unwrap(), last);
}

#[test]
fn line_limit_on_replayed_events() {
  let tree = Tree::new();
  let line = event(1).to_line().unwrap();
  let mut output = OpenOptions::new()
    .append(true)
    .open(tree.app())
    .unwrap();
  let batch = line.repeat(1000);
  for _ in 0..MAX_LINES / 1000 {
    output.write_all(&batch).unwrap();
  }
  output.write_all(&line).unwrap();
  drop(output);
  let mut reader = tree.open(Mode::Snapshot);
  let first = reader.scan().unwrap();
  assert_eq!(
    (first.stop, first.matches, first.lines),
    (Stop::Lines, 1, MAX_LINES)
  );
  assert_eq!(
    first.cursor.unwrap().byte,
    MAX_LINES * line.len() as u64
  );
  let complete = reader.resume().unwrap();
  assert_eq!(
    (complete.stop, complete.matches, complete.lines),
    (Stop::Complete, 1, MAX_LINES + 1)
  );
  assert_eq!(
    reader.page(0, 1).unwrap().rows[0].locations.len() as u64,
    MAX_LINES + 1
  );
}

#[test]
fn trace_isolation_and_interrupt_on_related_navigation() {
  let tree = Tree::new();
  let mut bytes = Vec::new();
  let connection = "a".repeat(32).parse().unwrap();
  for n in 1..=512 {
    let mut row = event(n);
    row.timestamp = Timestamp::from_millis(123).unwrap();
    row.event = Event::ClientTls;
    row.connection_id = Some(connection);
    row.span_id = "1".repeat(16).parse().unwrap();
    bytes.extend(row.to_line().unwrap());
  }
  fs::write(tree.app(), bytes).unwrap();
  let mut reader = tree.open(Mode::Snapshot);
  assert_eq!(reader.scan().unwrap().matches, 512);
  assert_eq!(reader.trace(event(1).trace_id).unwrap().len(), 1);
  assert_eq!(
    reader.page(0, 1).unwrap().rows[0].record.log_event_id,
    id(1)
  );
  reader.interrupt().cancel();
  assert!(matches!(reader.walk(id(1)), Err(Error::Cancelled)));
  assert!(matches!(
    reader.trace(event(1).trace_id),
    Err(Error::Cancelled)
  ));
  assert_eq!(reader.resume().unwrap().matches, 512);
  assert_eq!(reader.walk(id(1)).unwrap().events, vec![id(1)]);
}

#[test]
fn crossed_permissions_revoke_even_with_same_revision() {
  let tree = Tree::new();
  tree.write(&event(1));
  let grant = grant(tree.source(Service::Content));
  let changed =
    Arc::new(std::sync::atomic::AtomicBool::new(false));
  let flag = changed.clone();
  let mut reader = Reader::open(
    move || {
      if flag.load(Ordering::Relaxed) {
        Some(grant.clone().with_fields([]))
      } else {
        Some(grant.clone())
      }
    },
    Query::default(),
    Mode::Snapshot,
  )
  .unwrap();
  assert_eq!(reader.scan().unwrap().matches, 1);
  changed.store(true, Ordering::Relaxed);
  assert!(matches!(reader.page(0, 1), Err(Error::Revoked)));
  assert_eq!(reader.targets(), Err(Error::Revoked));
}

#[test]
fn late_older_row_cannot_displace_a_newer_selection() {
  let tree = Tree::new();
  for n in [2, 3] {
    tree.write(&event(n));
  }
  let mut reader = tree
    .open(Mode::Follow)
    .with_limits(Limits {
      events: 2,
      ..Limits::default()
    })
    .unwrap();
  reader.scan().unwrap();
  reader.select(id(2)).unwrap();
  tree.write(&event(1));
  let result = reader.poll().unwrap();
  assert_eq!(
    (result.lines, result.evicted, result.selection_lost),
    (3, 1, false)
  );
  let page = reader.page(0, 2).unwrap();
  assert_eq!(page.selected, Some(id(2)));
  assert_eq!(
    page
      .rows
      .iter()
      .map(|e| e.record.log_event_id)
      .collect::<Vec<_>>(),
    [id(3), id(2)]
  );
}

#[test]
fn follow_window_uses_authorized_rows_only() {
  let tree = Tree::new();
  tree.write(&event(2));
  let mut reader = tree.open(Mode::Snapshot);
  reader.scan().unwrap();
  reader.select(id(2)).unwrap();
  reader.set_mode(Mode::Follow).unwrap();
  tree.write(&event(2));
  let progress = reader.poll().unwrap();
  assert_eq!((progress.matches, progress.lines), (1, 2));
  assert_eq!(reader.selected().unwrap().locations.len(), 2);
  assert_eq!(
    reader.set_mode(Mode::Snapshot).unwrap().matches,
    1
  );
  let limits = Limits {
    memory: 16 * 1024 * 1024 + 4096 + 128,
    ..Limits::default()
  };
  let mut reader =
    tree.open(Mode::Snapshot).with_limits(limits).unwrap();
  assert_eq!(reader.scan().unwrap().stop, Stop::Memory);
  assert_eq!(reader.resume().unwrap().matches, 1);
}
