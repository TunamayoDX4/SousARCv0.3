#![cfg(target_os = "linux")]

use sousarc_log_reader::*;
use sousarc_log_schema::*;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::{
  fs::{self, OpenOptions},
  io::Write,
  os::unix::fs::{PermissionsExt, symlink},
  path::PathBuf,
};
use tempfile::TempDir;

const APP: LogFile = LogFile::Category(Category::Application);
const CONN: LogFile =
  LogFile::Category(Category::ConnAuthority);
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
fn deployment_selection_and_missing_targets() {
  let tree = Tree::new();
  let deployment = tree.deployment();
  assert_eq!(deployment.targets().count(), 12);
  for service in Service::ALL {
    assert_eq!(
      deployment
        .targets()
        .filter(|t| t.service == *service)
        .count(),
      6
    );
  }
  assert!(matches!(Deployment::open(""), Err(Error::Denied)));
  assert!(matches!(
    Deployment::open(tree.0.path().join("..")),
    Err(Error::Denied)
  ));
  let link = tree.0.path().join("link");
  symlink(tree.0.path(), &link).unwrap();
  assert!(matches!(
    Deployment::open(&link),
    Err(Error::Denied)
  ));
  let inner = tree.0.path().join("var");
  let moved = tree.0.path().join("moved");
  fs::rename(&inner, &moved).unwrap();
  symlink(&moved, &inner).unwrap();
  assert!(matches!(
    Deployment::open(tree.0.path()),
    Err(Error::Denied)
  ));
  fs::remove_file(&inner).unwrap();
  fs::rename(&moved, &inner).unwrap();
  for path in [
    tree.0.path().to_path_buf(),
    inner,
    tree.0.path().join("var/log"),
    tree.0.path().join("var/log/sousarc"),
  ] {
    chmod(path, 0o111);
  }
  let deployment =
    Deployment::open(tree.0.path().join(".")).unwrap();
  assert_eq!(deployment.targets().count(), 12);
  for path in [
    tree.0.path().to_path_buf(),
    tree.0.path().join("var"),
    tree.0.path().join("var/log"),
    tree.0.path().join("var/log/sousarc"),
  ] {
    chmod(path, 0o700);
  }
  fs::remove_dir_all(tree.dir(Service::Authority)).unwrap();
  let deployment = tree.deployment();
  assert_eq!(deployment.targets().count(), 6);
  assert_eq!(
    deployment.role_state(Service::Authority),
    FileState::NotDeployed
  );
  assert!(matches!(
    Reader::open(
      deployment,
      Query {
        services: vec![Service::Authority],
        ..Query::default()
      },
      Mode::Snapshot
    ),
    Err(Error::NotDeployed)
  ));
  fs::remove_dir_all(tree.dir(Service::Content)).unwrap();
  assert!(matches!(
    Deployment::open(tree.0.path()),
    Err(Error::NotDeployed)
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
  for create in [0, 1, 2, 3] {
    match create {
      0 => symlink(&other, &path).unwrap(),
      1 => fs::hard_link(&other, &path).unwrap(),
      2 => nix::unistd::mkfifo(
        &path,
        nix::sys::stat::Mode::S_IRUSR,
      )
      .unwrap(),
      _ => fs::create_dir(&path).unwrap(),
    }
    assert_eq!(reader.scan(), Err(Error::Denied));
    if create == 3 {
      fs::remove_dir(&path).unwrap();
    } else {
      fs::remove_file(&path).unwrap();
    }
  }
  let dir = tree.dir(Service::Content);
  let outside = tree.0.path().join("outside");
  fs::rename(&dir, &outside).unwrap();
  symlink(&outside, &dir).unwrap();
  assert_eq!(reader.scan(), Err(Error::Denied));
  let mut both = tree.all(Mode::Snapshot);
  assert!(
    both
      .scan()
      .unwrap()
      .files
      .iter()
      .filter(|f| f.position.target.service == Service::Content)
      .all(|f| f.state == FileState::Unreadable)
  );
}

#[test]
fn revocation_clears_every_access_path() {
  let tree = Tree::new();
  let rows = examples();
  for row in &rows[..4] {
    tree.write(row);
  }
  tree.write(&rows[5]);
  let mut reader = tree.all(Mode::Follow);
  reader.scan().unwrap();
  reader.select(rows[2].log_event_id).unwrap();
  reader.visit(rows[0].log_event_id).unwrap();
  let access = reader.access();
  chmod(tree.dir(Service::Content), 0o755);
  assert!(!access.current());
  assert_eq!(reader.back(), Err(Error::Incomplete));
  assert!(matches!(reader.page(0, 1), Err(Error::Incomplete)));
  let report = reader.resume().unwrap();
  assert_eq!(report.matches, 1);
  assert!(reader.history().unwrap().is_empty());
  assert!(matches!(reader.selected(), Err(Error::Absent)));
  assert!(
    report
      .files
      .iter()
      .filter(|f| f.position.target.service == Service::Content)
      .all(|f| f.state == FileState::Unreadable)
  );
  assert!(reader.access().current());
  chmod(tree.dir(Service::Content), 0o700);
  assert!(!access.current());
  assert_eq!(reader.poll().unwrap().matches, 3);
  let access = reader.access();
  chmod(tree.app(), 0o666);
  assert!(!access.current());
  assert_eq!(reader.poll().unwrap().matches, 3);
  let page = reader.page(0, 3).unwrap();
  let summary = page
    .rows
    .iter()
    .find(|e| e.record.log_event_id == rows[2].log_event_id)
    .unwrap();
  assert!(summary.incomplete);
  assert_eq!(summary.record.projection, Projection::Error);
  assert!(reader.access().current());
  assert!(matches!(
    Reader::open(
      tree.deployment(),
      Query {
        services: vec![Service::Content],
        files: vec![APP],
        ..Query::default()
      },
      Mode::Snapshot
    ),
    Err(Error::Denied)
  ));
  chmod(tree.dir(Service::Authority), 0o755);
  chmod(tree.dir(Service::Content), 0o755);
  assert_eq!(reader.poll(), Err(Error::Denied));
  assert!(matches!(reader.page(0, 1), Err(Error::Incomplete)));
}

#[test]
fn midway_revocation_and_cancellation_preserve_no_raw_diagnostics()
 {
  let tree = Tree::new();
  tree.write(&event(1));
  let path = tree.app();
  let mut revoked =
    tree.open(Mode::Snapshot).with_order(move |_| {
      chmod(&path, 0o644);
      None
    });
  assert_eq!(revoked.scan(), Err(Error::Incomplete));
  assert!(!revoked.access().current());
  assert!(matches!(revoked.page(0, 1), Err(Error::Incomplete)));
  chmod(tree.app(), 0o600);
  let mut reader = tree.open(Mode::Snapshot);
  reader.interrupt().cancel();
  let paused = reader.scan().unwrap();
  assert_eq!(paused.stop, Stop::Cancelled);
  assert_eq!(reader.resume().unwrap().matches, 1);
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
  let mut reader = tree
    .scoped(Mode::Snapshot, Scope::All)
    .with_limits(limits)
    .unwrap();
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
  let mut reader = tree
    .scoped(Mode::Snapshot, Scope::All)
    .with_limits(limits)
    .unwrap();
  assert_eq!(reader.scan().unwrap().stop, Stop::Lines);
  assert_eq!(reader.resume().unwrap().matches, 4);
  let limits = Limits {
    events: 2,
    ..Limits::default()
  };
  let mut reader = tree
    .scoped(Mode::Snapshot, Scope::All)
    .with_limits(limits)
    .unwrap();
  assert_eq!(reader.scan().unwrap().stop, Stop::Events);
  let last = reader.resume().unwrap();
  assert_eq!(
    (last.stop, last.matches, last.lines),
    (Stop::Complete, 2, 4)
  );
  let mut reader = tree
    .scoped(Mode::Follow, Scope::All)
    .with_limits(limits)
    .unwrap();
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

fn chmod(path: impl AsRef<std::path::Path>, mode: u32) {
  fs::set_permissions(path, fs::Permissions::from_mode(mode))
    .unwrap();
}

struct Tree(TempDir);

impl Tree {
  fn new() -> Self {
    Self::at(tempfile::tempdir().unwrap())
  }

  fn at(root: TempDir) -> Self {
    let tree = Self(root);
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

  fn deployment(&self) -> Deployment {
    Deployment::open(self.0.path()).unwrap()
  }

  fn all(&self, mode: Mode) -> Reader {
    Reader::open(self.deployment(), Query::default(), mode)
      .unwrap()
  }

  fn content(&self, mode: Mode) -> Reader {
    Reader::open(
      self.deployment(),
      Query {
        services: vec![Service::Content],
        ..Query::default()
      },
      mode,
    )
    .unwrap()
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
    self.scoped(mode, Scope::Recent)
  }

  fn scoped(&self, mode: Mode, scope: Scope) -> Reader {
    Reader::open(
      self.deployment(),
      Query {
        services: vec![Service::Content],
        files: vec![APP],
        scope,
        ..Query::default()
      },
      mode,
    )
    .unwrap()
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
  let mut reader = tree.content(Mode::Snapshot);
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
  let mut reader = tree.content(Mode::Snapshot);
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
  let mut reader = tree.all(Mode::Snapshot);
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
  let mut reader = tree.all(Mode::Snapshot);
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
  let mut reader = tree.all(Mode::Snapshot);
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
  let mut reader = tree.scoped(Mode::Snapshot, Scope::All);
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
  let mut reader = tree.scoped(Mode::Snapshot, Scope::All);
  let first = reader.scan().unwrap();
  assert_eq!(
    (first.stop, first.matches),
    (Stop::Events, MAX_EVENTS)
  );
  assert_eq!(
    first.cursor.unwrap().line,
    Some(MAX_EVENTS as u64 + 1)
  );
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
  let mut reader = tree.scoped(Mode::Snapshot, Scope::All);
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
fn follow_can_resume_when_conflicting_ids_fill_the_window() {
  let tree = Tree::new();
  let mut reader = tree
    .open(Mode::Follow)
    .with_limits(Limits {
      events: 1,
      ..Limits::default()
    })
    .unwrap();
  reader.scan().unwrap();
  let mut collision = event(2);
  collision.log_event_id = id(1);
  for row in [event(1), collision, event(3)] {
    tree.write(&row);
  }
  let full = reader.poll().unwrap();
  assert_eq!((full.stop, full.matches), (Stop::Events, 0));
  assert_eq!(full.issues[0].reason, IssueKind::Collision);
  let next = reader.resume().unwrap();
  assert_eq!(
    (next.stop, next.lines, next.matches, next.issue_count),
    (Stop::Waiting, 3, 1, 1)
  );
  assert_eq!(
    reader.page(0, 1).unwrap().rows[0].record.log_event_id,
    id(3)
  );
  assert_eq!(reader.poll().unwrap(), next);
}

#[test]
fn follow_window_preserves_selection_and_duplicate_locations() {
  let tree = Tree::new();
  tree.write(&event(2));
  let mut reader = tree.scoped(Mode::Snapshot, Scope::All);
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
  let mut reader = tree
    .scoped(Mode::Snapshot, Scope::All)
    .with_limits(limits)
    .unwrap();
  assert_eq!(reader.scan().unwrap().stop, Stop::Memory);
  assert_eq!(reader.resume().unwrap().matches, 1);
}

#[test]
fn actor_key_replays_and_summaries_are_compared_before_redaction()
 {
  let rows = examples();
  for change in 0..3 {
    let tree = Tree::new();
    let original = &rows[11];
    let mut replay = original.clone();
    let mut summary = rows[12].clone();
    match change {
      0 => {
        replay.actor_hash =
          Some("0".repeat(64).parse().unwrap())
      }
      1 => {
        replay.key_id = Some("b".repeat(16).parse().unwrap())
      }
      _ => summary.code = Some(Code::InternalError),
    }
    tree.write(original);
    tree.write(&replay);
    tree.write(&summary);
    tree.write(original);
    let mut reader = tree.all(Mode::Snapshot);
    let report = reader.scan().unwrap();
    assert_eq!(
      (report.matches, report.lines, report.issue_count),
      (0, 4, 1)
    );
    assert_eq!(report.issues[0].reason, IssueKind::Collision);
    assert_eq!(
      reader.select(original.log_event_id),
      Err(Error::Absent)
    );
    assert!(!report.no_matches());
  }
}

#[test]
fn recent_is_fair_across_targets_and_skips_the_oldest_generations()
 {
  let tree = Tree::new();
  let line = event(1).to_line().unwrap();
  tree.write(&event(1));
  tree.rotate("20261230", 1);
  let mut bytes = Vec::new();
  for n in 2..=MAX_EVENTS + 1 {
    bytes.extend(event(n).to_line().unwrap());
  }
  fs::write(tree.app(), &bytes).unwrap();
  tree.rotate("20261230", 2);
  tree.write(&event(MAX_EVENTS + 2));
  for n in 1..=5 {
    let mut authority = event(MAX_EVENTS + 2 + n);
    authority.service = Service::Authority;
    tree.write(&authority);
  }
  let mut reader = tree.all(Mode::Snapshot);
  let report = reader.scan().unwrap();
  assert_eq!(
    (report.stop, report.matches, report.lines),
    (Stop::Events, MAX_EVENTS, MAX_EVENTS as u64)
  );
  let content: Vec<_> = report
    .files
    .iter()
    .filter(|f| {
      f.position.target.service == Service::Content
        && f.position.target.file == APP
    })
    .collect();
  assert_eq!(content.len(), 3);
  assert_eq!(content[0].skipped, Some(0..line.len() as u64));
  assert_eq!(
    content[0].scanned,
    line.len() as u64..line.len() as u64
  );
  assert_eq!(
    content[1].skipped,
    Some(0..6 * line.len() as u64)
  );
  assert_eq!(content[2].skipped, None);
  let page = reader.page(0, MAX_EVENTS).unwrap();
  assert_eq!(
    page.rows[0].record.log_event_id,
    id(MAX_EVENTS + 7)
  );
  let last = page.rows.last().unwrap();
  assert_eq!(last.record.log_event_id, id(8));
  assert_eq!(last.locations[0].line, None);
  assert_eq!(last.locations[0].byte, 6 * line.len() as u64);
  assert_eq!(
    reader.page(MAX_EVENTS - 1, 2).unwrap().rows.len(),
    1
  );
  let rest = reader.resume().unwrap();
  assert_eq!(
    (rest.stop, rest.matches, rest.lines),
    (Stop::Complete, 7, MAX_EVENTS as u64 + 7)
  );
  assert_eq!(
    reader.page(0, 10).unwrap().rows[0].record.log_event_id,
    id(7)
  );
  let restricted = reader
    .search(Query {
      period: Some(event(1).timestamp..event(2).timestamp),
      ..Query::default()
    })
    .unwrap();
  assert_eq!(
    (restricted.stop, restricted.matches),
    (Stop::Complete, 1)
  );
  assert_eq!(
    reader.page(0, 1).unwrap().rows[0].locations[0].line,
    Some(1)
  );
  assert!(restricted.files.iter().all(|f| f.skipped.is_none()));
}

#[test]
fn recent_divides_scan_limits_and_resumes_partway_through_a_row()
 {
  let tree = Tree::new();
  for n in 1..=10 {
    tree.write(&event(n));
    let mut authority = event(n + 10);
    authority.service = Service::Authority;
    tree.write(&authority);
  }
  let mut reader = tree
    .all(Mode::Snapshot)
    .with_limits(Limits {
      lines: 4,
      ..Limits::default()
    })
    .unwrap();
  let result = reader.scan().unwrap();
  assert_eq!((result.stop, result.lines), (Stop::Lines, 4));
  let page = reader.page(0, 4).unwrap();
  assert_eq!(
    page
      .rows
      .iter()
      .map(|e| e.record.log_event_id)
      .collect::<Vec<_>>(),
    [id(20), id(19), id(10), id(9)]
  );
  for n in 2..=5 {
    let next = reader.resume().unwrap();
    assert_eq!(next.matches, n * 4);
  }
  let mut reader = tree
    .open(Mode::Snapshot)
    .with_limits(Limits {
      bytes: 73,
      ..Limits::default()
    })
    .unwrap();
  let result = reader.scan().unwrap();
  assert_eq!(result.stop, Stop::Bytes);
  assert!(result.files[0].pending);
  assert_eq!(result.matches, 0);
  for _ in 0..100 {
    if reader.resume().unwrap().stop == Stop::Complete {
      break;
    }
  }
  let report = reader.progress().unwrap();
  assert_eq!(
    (report.stop, report.matches, report.lines),
    (Stop::Complete, 10, 10)
  );
  assert_eq!(report.files[0].skipped, None);
  assert_eq!(report.issue_count, 0);
}

#[test]
fn recent_follow_does_not_reimport_skipped_rows_on_append_or_rotation()
 {
  let tree = Tree::new();
  for n in 1..=10 {
    tree.write(&event(n));
  }
  let mut reader = tree
    .open(Mode::Follow)
    .with_limits(Limits {
      events: 3,
      ..Limits::default()
    })
    .unwrap();
  let initial = reader.scan().unwrap();
  assert_eq!(
    (initial.stop, initial.lines, initial.matches),
    (Stop::Waiting, 3, 3)
  );
  let skipped = initial.files[0].skipped.clone().unwrap();
  assert_eq!(
    skipped.end,
    7 * event(1).to_line().unwrap().len() as u64
  );
  assert!(reader.access().current());
  tree.write(&event(11));
  let next = reader.poll().unwrap();
  assert_eq!(
    (next.lines, next.matches, next.evicted),
    (4, 3, 1)
  );
  assert_eq!(next.files[0].skipped, Some(skipped.clone()));
  tree.rotate("20261231", 1);
  tree.write(&event(12));
  let after = reader.poll().unwrap();
  assert_eq!(
    (after.lines, after.matches, after.evicted),
    (5, 3, 2)
  );
  assert_eq!(after.files[0].skipped, Some(skipped));
  assert_eq!(reader.poll().unwrap(), after);
  assert_eq!(
    reader.page(0, 3).unwrap().rows[0].record.log_event_id,
    id(12)
  );
  fs::remove_file(
    tree
      .dir(Service::Content)
      .join("application.20261231.000001.log"),
  )
  .unwrap();
  assert_eq!(reader.poll(), Err(Error::Incomplete));
  assert!(!reader.access().current());
  assert_eq!(reader.resume().unwrap().matches, 1);
}

#[test]
fn unfinished_tail_has_the_same_size_limit_in_both_directions()
{
  let tree = Tree::new();
  let good = event(1).to_line().unwrap();
  for size in [MAX_LINE - 1, MAX_LINE, MAX_LINE + 1] {
    let mut raw = good.clone();
    raw.resize(good.len() + size, b'x');
    fs::write(tree.app(), raw).unwrap();
    for scope in [Scope::All, Scope::Recent] {
      let mut reader = tree
        .scoped(Mode::Snapshot, scope)
        .with_limits(Limits {
          bytes: 8191,
          ..Limits::default()
        })
        .unwrap();
      let mut report = reader.scan().unwrap();
      for _ in 0..3 {
        if report.stop == Stop::Complete {
          break;
        }
        report = reader.resume().unwrap();
      }
      assert_eq!(report.stop, Stop::Complete);
      assert_eq!((report.matches, report.issue_count), (1, 1));
      assert_eq!(
        report.issues[0].position.byte,
        good.len() as u64
      );
      assert_eq!(
        report.issues[0].reason,
        if size < MAX_LINE {
          IssueKind::Unfinished
        } else {
          IssueKind::OversizedUnfinished
        }
      );
    }
  }
}

#[test]
fn recent_corruption_and_pending_lines_preserve_real_offsets() {
  let tree = Tree::new();
  let mut raw = event(1).to_line().unwrap();
  raw.extend(vec![b'x'; MAX_LINE + 1]);
  raw.extend(b"\n\n");
  let start = raw.len() as u64;
  raw.extend(event(2).to_line().unwrap());
  raw.extend(b"{");
  fs::write(tree.app(), raw).unwrap();
  let mut reader = tree.open(Mode::Follow);
  let report = reader.scan().unwrap();
  assert_eq!((report.matches, report.issue_count), (2, 2));
  assert!(report.files[0].pending);
  assert_eq!(
    reader.page(0, 2).unwrap().rows[0].locations[0].byte,
    start
  );
  assert!(
    report
      .issues
      .iter()
      .any(|i| i.reason == IssueKind::Invalid(Invalid::Size))
  );
  let mut input = OpenOptions::new()
    .append(true)
    .open(tree.app())
    .unwrap();
  input.write_all(b"}\n").unwrap();
  let next = reader.poll().unwrap();
  assert_eq!((next.matches, next.issue_count), (2, 3));
  assert!(!next.files[0].pending);
  assert_eq!(reader.poll().unwrap(), next);
}

#[test]
fn private_and_delegated_permissions_are_checked_on_the_open_file()
 {
  let tree = Tree::new();
  let dir = tree.dir(Service::Content);
  tree.write(&event(1));
  let mut reader = tree.content(Mode::Follow);
  assert_eq!(reader.scan().unwrap().matches, 1);
  chmod(tree.app(), 0o640);
  assert!(!reader.access().current());
  let denied = reader.poll().unwrap();
  assert_eq!(denied.matches, 0);
  assert_eq!(denied.files[0].state, FileState::Unreadable);
  chmod(&dir, 0o2750);
  if nix::unistd::getegid().as_raw() == 0 {
    assert_eq!(reader.poll(), Err(Error::Denied));
    return;
  }
  let shared = reader.poll().unwrap();
  assert_eq!(shared.matches, 1);
  assert!(
    shared
      .files
      .iter()
      .all(|f| f.state != FileState::Unreadable)
  );
  let access = reader.access();
  chmod(tree.app(), 0o600);
  assert!(!access.current());
  assert_eq!(reader.poll().unwrap().matches, 1);
  assert!(!access.current());
  let set = |entry: &str, path: &std::path::Path| {
    std::process::Command::new("setfacl")
      .args(["-m", entry])
      .arg(path)
      .output()
      .is_ok_and(|result| result.status.success())
  };
  if set("u:27112:r--,m:---", &tree.app()) {
    assert!(!reader.access().current());
    assert_eq!(
      reader.poll().unwrap().files[0].state,
      FileState::Unreadable
    );
    assert!(set("d:u:27112:r-x", &dir));
    assert_eq!(reader.poll(), Err(Error::Denied));
  }
}

#[test]
fn missing_active_can_appear_and_selected_rights_are_scoped() {
  let tree = Tree::new();
  fs::remove_file(tree.app()).unwrap();
  let mut reader = tree.open(Mode::Follow);
  let report = reader.scan().unwrap();
  assert_eq!(report.files[0].state, FileState::Missing);
  let access = reader.access();
  chmod(tree.dir(Service::Authority), 0o755);
  assert!(access.current());
  fs::write(tree.app(), event(1).to_line().unwrap()).unwrap();
  chmod(tree.app(), 0o600);
  assert_eq!(reader.poll().unwrap().matches, 1);
  assert!(reader.access().current());
  chmod(tree.app(), 0o644);
  assert!(!reader.access().current());
  assert_eq!(reader.poll(), Err(Error::Denied));
}

#[test]
fn relative_deployment_with_partial_selection_and_newly_missing_role()
 {
  let tree = Tree::at(tempfile::tempdir_in(".").unwrap());
  let cwd = std::env::current_dir().unwrap();
  let path = tree
    .0
    .path()
    .strip_prefix(&cwd)
    .unwrap_or(tree.0.path());
  let deployment =
    Deployment::open(std::path::Path::new(".").join(path))
      .unwrap();
  let mut reader = Reader::open(
    deployment.clone(),
    Query::default(),
    Mode::Follow,
  )
  .unwrap();
  tree.write(&event(1));
  assert_eq!(reader.scan().unwrap().matches, 1);
  fs::remove_dir_all(tree.dir(Service::Authority)).unwrap();
  let result = reader.poll().unwrap();
  assert_eq!(result.matches, 1);
  assert!(
    result
      .files
      .iter()
      .filter(
        |f| f.position.target.service == Service::Authority
      )
      .all(|f| f.state == FileState::NotDeployed)
  );
  let mut reader = Reader::open(
    tree.deployment(),
    Query {
      services: Service::ALL.to_vec(),
      ..Query::default()
    },
    Mode::Snapshot,
  )
  .unwrap();
  assert_eq!(reader.scan().unwrap().files.len(), 6);
}

#[test]
fn restored_permissions_cannot_reactivate_old_notifications_or_history()
 {
  let tree = Tree::new();
  let rows = examples();
  for row in &rows[..4] {
    tree.write(row);
  }
  let mut reader = tree.content(Mode::Follow);
  reader.scan().unwrap();
  reader.select(rows[2].log_event_id).unwrap();
  reader.visit(rows[0].log_event_id).unwrap();
  let older = reader.access();
  reader.poll().unwrap();
  let latest = reader.access();
  chmod(tree.dir(Service::Content), 0o750);
  assert!(!older.current());
  chmod(tree.dir(Service::Content), 0o700);
  assert!(!latest.current());
  assert_eq!(reader.poll().unwrap().matches, 2);
  assert!(reader.history().unwrap().is_empty());
  assert!(matches!(reader.selected(), Err(Error::Absent)));
  assert!(reader.access().current());
  assert!(!older.current());
  assert!(!latest.current());
}

#[test]
fn earlier_bytes_are_not_read_again_and_rewrites_of_the_tail_are_detected()
 {
  let tree = Tree::new();
  for n in 1..=8 {
    tree.write(&event(n));
  }
  let mut reader = tree
    .open(Mode::Follow)
    .with_limits(Limits {
      events: 2,
      ..Limits::default()
    })
    .unwrap();
  let report = reader.scan().unwrap();
  let skipped = report.files[0].skipped.clone().unwrap();
  let mut file =
    OpenOptions::new().write(true).open(tree.app()).unwrap();
  file.write_all(&event(99).to_line().unwrap()).unwrap();
  tree.write(&event(9));
  let next = reader.poll().unwrap();
  assert_eq!(next.lines, 3);
  assert_eq!(next.files[0].skipped, Some(skipped.clone()));
  assert_eq!(reader.select(id(99)), Err(Error::Absent));
  std::os::unix::fs::FileExt::write_all_at(
    &file,
    &event(44).to_line().unwrap(),
    skipped.end,
  )
  .unwrap();
  tree.write(&event(10));
  assert_eq!(reader.poll(), Err(Error::Incomplete));
  assert!(matches!(reader.page(0, 2), Err(Error::Incomplete)));
  assert_eq!(reader.resume().unwrap().matches, 2);
}

#[test]
fn initial_boundary_inside_a_partial_line_never_joins_a_skipped_prefix()
 {
  let tree = Tree::new();
  let row = event(1).to_line().unwrap();
  fs::write(tree.app(), &row[..row.len() - 1]).unwrap();
  let mut reader = tree
    .open(Mode::Follow)
    .with_limits(Limits {
      bytes: 32,
      ..Limits::default()
    })
    .unwrap();
  let report = reader.scan().unwrap();
  assert_eq!(report.stop, Stop::Waiting);
  assert!(report.files[0].pending);
  assert_eq!(report.matches, 0);
  OpenOptions::new()
    .append(true)
    .open(tree.app())
    .unwrap()
    .write_all(b"\n")
    .unwrap();
  let report = reader.poll().unwrap();
  assert_eq!(report.matches, 0);
  assert!(!report.files[0].pending);
  assert_eq!(
    report.files[0].skipped,
    Some(0..row.len() as u64 - 1)
  );
  assert_eq!(report.issue_count, 1);
  assert_eq!(report.issues[0].reason, IssueKind::Unfinished);
  assert_eq!(reader.poll().unwrap(), report);
}

#[test]
fn inventory_changes_during_rotation_do_not_mix_generations() {
  let tree = Tree::new();
  tree.write(&event(1));
  let active = tree.app();
  let archive = tree
    .dir(Service::Content)
    .join("application.20261231.000001.log");
  let mut reader =
    tree.open(Mode::Snapshot).with_order(move |_| {
      if active.exists() {
        fs::rename(&active, &archive).unwrap();
      }
      None
    });
  assert_eq!(reader.scan(), Err(Error::Incomplete));
  assert!(matches!(reader.page(0, 1), Err(Error::Incomplete)));
  let progress = reader.resume().unwrap();
  assert_eq!((progress.matches, progress.files.len()), (1, 2));
  assert_eq!(progress.files[1].state, FileState::Missing);
}
