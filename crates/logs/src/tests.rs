use crate::{app::App, cli::Options};
use crossterm::event::{
  Event, KeyCode, KeyEvent, KeyModifiers,
};
use ratatui::{Terminal, backend::TestBackend, style::Color};
use sousarc_log_reader::Permission;
use sousarc_log_schema::{Code, Level, Outcome, Record};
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
  fs::set_permissions(
    root.path(),
    fs::Permissions::from_mode(0o750),
  )
  .unwrap();
  let grant = root.path().join("grant.json");
  let policy = serde_json::json!({
    "version":1, "revision":1, "audit":false,
    "expires":"2099-03-01T00:00:00.000Z",
    "start":"2026-01-01T00:00:00.000Z", "end":"2099-02-01T00:00:00.000Z",
    "inputs":[{"service":"content","files":["application.log","conn_authority.log","error.log"]}],
    "fields":"all"
  });
  fs::write(&grant, policy.to_string()).unwrap();
  fs::set_permissions(grant, fs::Permissions::from_mode(0o440))
    .unwrap();
  let dir = root.path().join("var/log/sousarc/content");
  fs::create_dir_all(&dir).unwrap();
  for name in [
    "var",
    "var/log",
    "var/log/sousarc",
    "var/log/sousarc/content",
  ] {
    fs::set_permissions(
      root.path().join(name),
      fs::Permissions::from_mode(0o750),
    )
    .unwrap();
  }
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
    fs::set_permissions(
      path,
      fs::Permissions::from_mode(0o440),
    )
    .unwrap();
  }
  let args = Options {
    root: root.path().to_owned(),
    role: None,
    file: None,
    no_color: false,
  };
  let permit = Permission::open(root.path()).unwrap();
  let mut app = App::new(permit, &args, true).ok().unwrap();
  settle(&mut app);
  (root, app)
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
          for _ in 0..4 {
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
  assert_eq!(
    app.rows[0].code,
    Some(Code::TlsServerNameMismatch)
  );
}
