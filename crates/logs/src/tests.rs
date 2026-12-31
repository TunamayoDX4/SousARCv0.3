use crate::{
  app::{App, Page},
  cli::Options,
};
use crossterm::event::{
  Event, KeyCode, KeyEvent, KeyModifiers,
};
use ratatui::{Terminal, backend::TestBackend, style::Color};
use sousarc_log_reader::{Deployment, MAX_EVENTS, Scope, Stop};
use sousarc_log_schema::{
  Code, Level, Outcome, Record, Service,
};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::{
  fs,
  os::unix::fs::PermissionsExt,
  time::{Duration, Instant},
};

const EXAMPLES: &str = include_str!(
  "../../../doc/research/server-logging/spec/fixtures.md"
);

fn fixture() -> (tempfile::TempDir, App) {
  let root = tempfile::tempdir().unwrap();
  let dir = root.path().join("var/log/sousarc/content");
  fs::create_dir_all(&dir).unwrap();
  chmod(&dir, 0o700);
  let mut rows =
    EXAMPLES.lines().filter(|line| line.starts_with('{'));
  let conn = rows.next().unwrap();
  let conn_error = rows.next().unwrap();
  let app = rows.next().unwrap();
  let app_error = rows.next().unwrap();
  let mut data = format!("{app}\n");
  for (i, &level) in Level::ALL.iter().enumerate().skip(1) {
    let mut row =
      Record::from_line(format!("{app}\n").as_bytes()).unwrap();
    row.log_event_id =
      format!("{:032x}", i + 10).parse().unwrap();
    row.timestamp = format!("2026-12-30T09:00:00.00{}Z", 5 - i)
      .parse()
      .unwrap();
    row.level = level;
    row.code =
      (level == Level::Warn).then_some(Code::InternalError);
    row.outcome = Some(Outcome::Success);
    row.status = Some(200);
    row.refs = None;
    data.push_str(
      std::str::from_utf8(&row.to_line().unwrap()).unwrap(),
    );
  }
  let application = dir.join("application.log");
  let connection = dir.join("conn_authority.log");
  let errors = dir.join("error.log");
  fs::write(&application, data).unwrap();
  fs::write(&connection, format!("{conn}\n")).unwrap();
  fs::write(&errors, format!("{conn_error}\n{app_error}\n"))
    .unwrap();
  for path in [application, connection, errors] {
    chmod(path, 0o600);
  }
  let app = open(&root, None);
  (root, app)
}

fn chmod(path: impl AsRef<std::path::Path>, mode: u32) {
  fs::set_permissions(path, fs::Permissions::from_mode(mode))
    .unwrap();
}

fn open(root: &tempfile::TempDir, file: Option<&str>) -> App {
  let args = Options {
    root: root.path().to_owned(),
    role: None,
    file: file.map(str::to_owned),
    no_color: false,
  };
  let deployment = Deployment::open(root.path()).unwrap();
  let mut app = App::new(deployment, &args, true).ok().unwrap();
  settle(&mut app);
  app
}

fn settle(app: &mut App) {
  let deadline = Instant::now() + Duration::from_secs(3);
  while app.busy() {
    assert!(Instant::now() < deadline);
    app.tick().ok().unwrap();
    std::thread::yield_now();
  }
}

fn key(app: &mut App, code: KeyCode) {
  let event =
    Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
  assert!(!app.input(event).ok().unwrap());
  settle(app);
}

fn draw(app: &mut App, width: u16, height: u16) -> TestBackend {
  app.check().ok().unwrap();
  let mut terminal =
    Terminal::new(TestBackend::new(width, height)).unwrap();
  terminal.draw(|frame| app.draw(frame)).unwrap();
  terminal.backend().clone()
}

fn screen(backend: &TestBackend) -> String {
  use unicode_width::UnicodeWidthStr;
  let mut text = String::new();
  let mut cells = backend.buffer().content().iter();
  while let Some(cell) = cells.next() {
    let value = cell.symbol();
    text.push_str(value);
    if value.width() == 2 {
      cells.next();
    }
  }
  text
}

#[test]
fn five_levels_monochrome_and_resize_preserve_selection() {
  let (_root, mut app) = fixture();
  assert_eq!(app.rows.len(), 6);
  let backend = draw(&mut app, 132, 15);
  let raw: String = backend
    .buffer()
    .content()
    .iter()
    .map(|cell| cell.symbol())
    .collect();
  for (label, color) in [
    ("ERROR", Color::Red),
    ("WARN", Color::Yellow),
    ("INFO", Color::Green),
    ("DEBUG", Color::Cyan),
    ("TRACE", Color::Magenta),
  ] {
    let index = raw.find(label).unwrap();
    let column = raw[..index].chars().count();
    assert_eq!(backend.buffer().content()[column].fg, color);
  }
  key(&mut app, KeyCode::End);
  let id = app.selected().unwrap().id;
  app.color = false;
  let small = draw(&mut app, 32, 5);
  assert!(screen(&small).contains("TRACE"));
  assert!(screen(&small).contains("> "));
  assert!(
    small
      .buffer()
      .content()
      .iter()
      .all(|c| c.fg == Color::Reset)
  );
  assert_eq!(app.selected().unwrap().id, id);
  for (w, h) in [(1, 1), (8, 3), (20, 5), (40, 10), (240, 100)]
  {
    let _ = draw(&mut app, w, h);
    assert_eq!(app.selected().unwrap().id, id);
  }
}

#[test]
fn related_detail_and_trace_can_return_to_filtered_row() {
  let (_root, mut app) = fixture();
  key(&mut app, KeyCode::Char('/'));
  app.input(Event::Paste("HTTP_5XX".into())).ok().unwrap();
  key(&mut app, KeyCode::Enter);
  assert_eq!(app.rows.len(), 1);
  let id = app.selected().unwrap().id;
  key(&mut app, KeyCode::Enter);
  assert!(
    screen(&draw(&mut app, 88, 18)).contains("caused_by")
  );
  key(&mut app, KeyCode::Enter);
  let text = screen(&draw(&mut app, 88, 18));
  assert!(text.contains("証明書の対象名が一致しない"));
  assert!(text.contains("content.authority_url"));
  assert!(text.contains("原本1 / 要約1"));
  let referenced =
    app.detail.as_ref().unwrap().record.log_event_id;
  key(&mut app, KeyCode::Char('f'));
  assert_eq!(
    app.detail.as_ref().unwrap().record.log_event_id,
    referenced
  );
  key(&mut app, KeyCode::Char('t'));
  let trace = screen(&draw(&mut app, 100, 18));
  assert!(trace.contains("根 → 1111111111111111"));
  assert!(
    trace.contains("1111111111111111 → 2222222222222222")
  );
  key(&mut app, KeyCode::Esc);
  key(&mut app, KeyCode::Esc);
  key(&mut app, KeyCode::Esc);
  assert_eq!(app.selected().unwrap().id, id);
  assert_eq!(app.rows.len(), 1);
}

#[test]
fn invalid_inputs_are_atomic_and_search_keeps_previous_page() {
  let (_root, mut app) = fixture();
  key(&mut app, KeyCode::Down);
  let id = app.selected().unwrap().id;
  key(&mut app, KeyCode::Char('/'));
  for value in ["a\nb", "\u{1b}[31m", "\u{202e}", "\u{0085}"] {
    app.input(Event::Paste(value.into())).ok().unwrap();
    assert!(
      app
        .editor
        .as_ref()
        .unwrap()
        .query()
        .unwrap()
        .term
        .is_none()
    );
  }
  app.input(Event::Paste("あ".repeat(86))).ok().unwrap();
  assert!(
    app
      .editor
      .as_ref()
      .unwrap()
      .query()
      .unwrap()
      .term
      .is_none()
  );
  for ch in ['q', 'f', '['] {
    key(&mut app, KeyCode::Char(ch));
  }
  key(&mut app, KeyCode::Down);
  key(&mut app, KeyCode::Down);
  key(&mut app, KeyCode::Right);
  key(&mut app, KeyCode::Right);
  key(&mut app, KeyCode::Right);
  key(&mut app, KeyCode::Enter);
  assert!(app.notice.contains("正規表現"));
  assert!(!screen(&draw(&mut app, 80, 15)).contains("qf["));
  key(&mut app, KeyCode::Esc);
  assert_eq!(app.selected().unwrap().id, id);
  assert_eq!(app.rows.len(), 6);
}

#[test]
fn search_in_one_or_many_files_by_any_value_or_by_field() {
  for single in [false, true] {
    for individual in [false, true] {
      for (mode, text) in [
        (0, "aaaaaaaa"),
        (1, "aaaaaaaa"),
        (2, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
        (3, "^a{32}$"),
        (4, "a{32}"),
      ] {
        let (_root, mut app) = fixture();
        key(&mut app, KeyCode::Char('/'));
        app.input(Event::Paste(text.into())).ok().unwrap();
        key(&mut app, KeyCode::Down);
        if individual {
          for _ in 0..9 {
            key(&mut app, KeyCode::Right);
          }
        }
        key(&mut app, KeyCode::Down);
        for _ in 0..mode {
          key(&mut app, KeyCode::Right);
        }
        if single {
          for _ in 0..5 {
            key(&mut app, KeyCode::Down);
          }
          key(&mut app, KeyCode::Char(' '));
        }
        key(&mut app, KeyCode::Enter);
        assert_eq!(app.rows.len(), if single { 5 } else { 6 });
        assert!(app.rows.iter().all(|row| row.trace.as_str()
          == "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"));
      }
    }
  }
}

#[test]
fn period_is_half_open_and_only_accepted_as_a_pair() {
  let (_root, mut app) = fixture();
  key(&mut app, KeyCode::Char('/'));
  for _ in 0..3 {
    key(&mut app, KeyCode::Down);
  }
  app
    .input(Event::Paste("2026-12-30T10:00:00.007Z".into()))
    .ok()
    .unwrap();
  key(&mut app, KeyCode::Enter);
  assert_eq!(app.rows.len(), 6);
  assert!(app.notice.contains("期間"));
  key(&mut app, KeyCode::Down);
  app
    .input(Event::Paste("2026-12-30T10:00:00.014Z".into()))
    .ok()
    .unwrap();
  key(&mut app, KeyCode::Enter);
  assert_eq!(app.rows.len(), 1);
  assert_eq!(app.form.query().unwrap().scope, Scope::All);
  assert!(app.form.summary().contains("全世代"));
  assert_eq!(
    app.rows[0].code,
    Some(Code::TlsServerNameMismatch)
  );
}

#[test]
fn recent_tail_scope_period_and_resume_use_real_byte_ranges() {
  let root = tempfile::tempdir().unwrap();
  let dir = root.path().join("var/log/sousarc/content");
  fs::create_dir_all(&dir).unwrap();
  chmod(&dir, 0o700);
  let archive = dir.join("application.20261230.000001.log");
  let active = dir.join("application.log");
  let example = EXAMPLES
    .lines()
    .find(|line| {
      line.starts_with('{') && line.contains("HTTP_5XX")
    })
    .unwrap();
  let mut row =
    Record::from_line(format!("{example}\n").as_bytes())
      .unwrap();
  let old = row.log_event_id;
  let data = row.to_line().unwrap();
  fs::write(&archive, &data).unwrap();
  chmod(&archive, 0o600);
  let mut bytes = b"bad\n".to_vec();
  for n in 1..=MAX_EVENTS {
    row.log_event_id = format!("{n:032x}").parse().unwrap();
    row.timestamp = sousarc_log_schema::Timestamp::from_millis(
      row.timestamp.millis() + 1,
    )
    .unwrap();
    bytes.extend(row.to_line().unwrap());
  }
  fs::write(&active, bytes).unwrap();
  chmod(&active, 0o600);
  let mut app = open(&root, Some("application.log"));
  assert_eq!(app.form.query().unwrap().scope, Scope::Recent);
  assert_eq!(app.selected().unwrap().id, row.log_event_id);
  assert_eq!(app.progress.as_ref().unwrap().stop, Stop::Events);
  assert_eq!(app.rows.len(), MAX_EVENTS);
  let mut follow = open(&root, Some("application.log"));
  key(&mut follow, KeyCode::Char('f'));
  assert_eq!(
    follow.progress.as_ref().unwrap().stop,
    Stop::Waiting
  );
  let waiting = screen(&draw(&mut follow, 132, 16));
  assert!(waiting.contains("追従 待機 未走査あり"));
  assert_eq!(follow.selected().unwrap().id, row.log_event_id);
  key(&mut follow, KeyCode::Char('i'));
  assert!(
    screen(&draw(&mut follow, 132, 16)).contains("未走査 0..4")
  );
  drop(follow);
  key(&mut app, KeyCode::Char('i'));
  let coverage = screen(&draw(&mut app, 132, 16));
  assert!(coverage.contains("未走査 0..4"));
  assert!(coverage.contains("application.log バイト"));
  assert!(coverage.contains(
    "未走査 2 content application.20261230.000001.log"
  ));
  assert!(!coverage.contains("行None"));
  key(&mut app, KeyCode::Esc);
  key(&mut app, KeyCode::Char('n'));
  assert_eq!(app.rows.len(), 1);
  assert_eq!(app.selected().unwrap().id, old);
  assert_eq!(app.progress.as_ref().unwrap().issue_count, 1);
  key(&mut app, KeyCode::Char('/'));
  for _ in 0..5 {
    key(&mut app, KeyCode::Tab);
  }
  key(&mut app, KeyCode::Right);
  assert!(
    screen(&draw(&mut app, 88, 18)).contains("走査範囲 全世代")
  );
  key(&mut app, KeyCode::Enter);
  assert_eq!(app.form.query().unwrap().scope, Scope::All);
  assert!(app.rows.iter().any(|r| r.id == old));
  assert!(
    app
      .progress
      .as_ref()
      .unwrap()
      .files
      .iter()
      .all(|f| f.skipped.is_none())
  );
  key(&mut app, KeyCode::Char('/'));
  key(&mut app, KeyCode::Left);
  key(&mut app, KeyCode::Up);
  app
    .input(Event::Paste("2026-12-30T10:00:00.015Z".into()))
    .ok()
    .unwrap();
  key(&mut app, KeyCode::Up);
  app
    .input(Event::Paste("2026-12-30T10:00:00.014Z".into()))
    .ok()
    .unwrap();
  key(&mut app, KeyCode::Enter);
  assert_eq!(app.form.query().unwrap().scope, Scope::All);
  assert_eq!(app.rows.len(), 1);
  assert_eq!(app.selected().unwrap().id, old);
  assert!(
    !screen(&draw(&mut app, 88, 18))
      .contains("2026-12-30T10:00:00.015Z")
  );
}

#[test]
fn revoked_results_and_in_flight_navigation_are_discarded() {
  for paused in [false, true] {
    let (root, mut app) = fixture();
    if paused {
      key(&mut app, KeyCode::Char('f'));
      key(&mut app, KeyCode::Char('f'));
    }
    key(&mut app, KeyCode::Enter);
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.page, Page::Detail);
    assert!(app.detail.is_some());
    app
      .input(Event::Key(KeyEvent::new(
        KeyCode::Char('t'),
        KeyModifiers::NONE,
      )))
      .ok()
      .unwrap();
    let dir = root.path().join("var/log/sousarc/content");
    chmod(dir.join("application.log"), 0o644);
    chmod(dir.join("error.log"), 0o644);
    app.notice = "旧通知";
    assert!(app.check().ok().unwrap());
    assert!(app.rows.is_empty() && app.detail.is_none());
    assert!(app.notice.is_empty());
    assert_eq!(app.page, Page::List);
    settle(&mut app);
    assert_eq!(app.paused, paused);
    assert_eq!(app.rows.len(), 1);
    assert!(app.trace.is_empty() && app.detail.is_none());
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.page, Page::List);
    key(&mut app, KeyCode::Char('i'));
    let text = screen(&draw(&mut app, 100, 20));
    assert!(text.contains("未配備 authority"));
    assert!(
      text.contains("読取不能 2 content application.log")
    );
    assert!(text.contains("未作成 2 content db.log"));
    assert!(!text.contains("HTTP_5XX"));
    assert_eq!(app.rows[0].service, Service::Content);
  }
}
