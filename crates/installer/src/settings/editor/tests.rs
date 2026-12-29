use super::*;
use crate::settings::{Source, draft::Draft, operations};
use anyhow::{Result, bail, ensure};
use ratatui::{
  Terminal, backend::TestBackend,
  crossterm::event::KeyModifiers,
};
use sousarc_layout::Role;
use std::path::PathBuf;

#[derive(Default)]
struct FakeForm {
  values: Vec<(Tab, String, String)>,
  warnings: Vec<String>,
  review_error: bool,
  invalid_revision: bool,
  deletions: bool,
}

impl FakeForm {
  fn field(
    label: &str,
    key: &str,
    group: &'static str,
    kind: Kind,
    value: &str,
    state: State,
  ) -> Field {
    Field {
      group,
      label: label.into(),
      key: key.into(),
      hint: "この設定項目の説明です。設定値を入力してください。",
      kind,
      state,
      value: value.into(),
    }
  }
}

impl Form for FakeForm {
  fn tabs(&self) -> Vec<Tab> {
    vec![
      Tab::Role(Role::Authority),
      Tab::Role(Role::Content),
      Tab::Common,
    ]
  }

  fn fields(&self, tab: Tab) -> Vec<Field> {
    let mut fields = match tab {
      Tab::Role(Role::Authority) => vec![
        Self::field(
          "環境変数",
          "storage.url_env",
          "認証設定",
          Kind::Environment,
          "APP_DB",
          State::Stored,
        ),
        Self::field(
          "制限数",
          "limit",
          "認証設定",
          Kind::Number("件"),
          "42",
          State::Defaulted,
        ),
        Self::field(
          "接続許可",
          "enabled",
          "接続設定",
          Kind::Boolean,
          "false",
          State::Stored,
        ),
        Self::field(
          "保存形式",
          "storage",
          "接続設定",
          Kind::Choice(vec![
            "fjall".into(),
            "postgresql".into(),
          ]),
          "fjall",
          State::Stored,
        ),
        Self::field(
          "待ち受け",
          "listener",
          "接続設定",
          Kind::Socket,
          "[::1]:8443",
          State::Stored,
        ),
        Self::field(
          "旧キー",
          "obsolete",
          "その他",
          Kind::Remove,
          "",
          State::Invalid,
        ),
      ],
      Tab::Role(Role::Content) => vec![Self::field(
        "接続先",
        "endpoint",
        "接続設定",
        Kind::Socket,
        "127.0.0.1:8080",
        State::Required,
      )],
      Tab::Common => vec![Self::field(
        "文書上限",
        "shared.limit",
        "共通設定",
        Kind::Number("件"),
        "10",
        State::Conflict {
          authority: "10".into(),
          content: "20".into(),
        },
      )],
    };
    for (t, i, value) in &self.values {
      if *t == tab {
        let field = fields
          .iter_mut()
          .find(|field| &field.key == i)
          .unwrap();
        field.value = value.clone();
        field.state = State::Stored;
      }
    }
    fields
  }

  fn warnings(&self) -> Vec<String> {
    self.warnings.clone()
  }

  fn set(
    &mut self,
    tab: Tab,
    key: &str,
    value: &str,
  ) -> Result<()> {
    ensure!(
      value != "0",
      "数値の範囲外\n値は正の整数で入力してください。"
    );
    self.values.push((tab, key.to_owned(), value.into()));
    Ok(())
  }

  fn review(&self) -> Result<Review> {
    if self.review_error {
      bail!(
        "設定の下書きに問題があります\n{}\n末尾の検証行",
        "詳細の行\n".repeat(20)
      );
    }
    Ok(Review {
      changes: vec!["authority.limit".to_owned()],
      deletions: if self.deletions {
        vec!["authority.obsolete".to_owned()]
      } else {
        vec![]
      },
      files: vec![
        Revision {
          source: Source {
            role: Role::Authority,
            path: PathBuf::from(
              "/example/etc/sousarc/authority/config.toml",
            ),
            original: Some("original".to_owned()),
          },
          text: if self.invalid_revision {
            "invalid"
          } else {
            "secret-revision-content"
          }
          .to_owned(),
        },
        Revision {
          source: Source {
            role: Role::Content,
            path: PathBuf::from(
              "/example/etc/sousarc/content/config.toml",
            ),
            original: Some(
              "unchanged-secret-revision".to_owned(),
            ),
          },
          text: "unchanged-secret-revision".to_owned(),
        },
      ],
    })
  }
}

fn validate(files: &[Revision]) -> Result<()> {
  ensure!(files.len() == 2, "両方の設定が必要です");
  ensure!(
    files[0].text != "invalid",
    "静的検査に失敗\n{}\n検証失敗の末尾",
    "設定キーの詳細\n".repeat(20)
  );
  Ok(())
}

fn key(
  editor: &mut Editor<'_>,
  code: KeyCode,
) -> Option<Decision> {
  editor
    .event(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
}

fn ctrl(editor: &mut Editor<'_>, ch: char) -> Option<Decision> {
  editor.event(Event::Key(KeyEvent::new(
    KeyCode::Char(ch),
    KeyModifiers::CONTROL,
  )))
}

fn paste(editor: &mut Editor<'_>, value: &str) {
  assert!(editor.event(Event::Paste(value.into())).is_none());
}

fn render(
  editor: &Editor<'_>,
  width: u16,
  height: u16,
) -> String {
  let mut terminal =
    Terminal::new(TestBackend::new(width, height)).unwrap();
  terminal.draw(|frame| editor.draw(frame)).unwrap();
  terminal
    .backend()
    .buffer()
    .content()
    .iter()
    .map(|cell| cell.symbol())
    .collect::<String>()
    .chars()
    .filter(|ch| !ch.is_whitespace())
    .collect()
}

#[test]
fn initial_warning_list_group_alignment_and_scroll() {
  let mut form = FakeForm {
    warnings: vec![
      "初期警告".into(),
      "警告詳細\n".repeat(15) + "最後の警告",
    ],
    ..Default::default()
  };
  let mut editor = Editor::new(&mut form, "新規展開", validate);
  let first = render(&editor, 42, 11);
  assert!(first.contains("読み込み時の警告"));
  assert!(first.contains("初期警告"));
  key(&mut editor, KeyCode::End);
  assert!(render(&editor, 42, 11).contains("最後の警告"));
  key(&mut editor, KeyCode::Enter);
  let list = render(&editor, 80, 20);
  assert!(list.contains("■認証設定■"));
  assert!(list.contains("環境変数APP_DB"));
  assert!(list.contains("制限数42件"));
  assert!(list.contains("DISABLED"));

  key(&mut editor, KeyCode::End);
  let bottom = render(&editor, 24, 11);
  assert!(bottom.contains("旧キー"));
  key(&mut editor, KeyCode::Tab);
  assert!(render(&editor, 32, 12).contains("[コンテンツ提供]"));
  key(&mut editor, KeyCode::BackTab);
  key(&mut editor, KeyCode::Char('?'));
  assert!(render(&editor, 40, 12).contains("storage.url_env"));
}

#[test]
fn credentials_are_filtered_for_all_environment_fields() {
  for key in [
    "storage.url_env",
    "auth.smtp_password_env",
    "images.storages.s3.secret_key_env",
  ] {
    let field = FakeForm::field(
      "変数名",
      key,
      "認証",
      Kind::Environment,
      "DB.Url-prod",
      State::Stored,
    );
    assert_eq!(
      Presentation::new(&field.kind, "DB.Url-prod").label(),
      "DB.Url-prod"
    );
    assert!(matches!(
      Presentation::new(&field.kind, "PASSWORD=private"),
      Presentation::Retained(_)
    ));
    let mut edit = EditField::new(field);
    assert!(
      edit
        .paste("postgresql://user:password@localhost/database")
        .is_err()
    );
    assert_eq!(edit.input().unwrap().value(), "DB.Url-prod");
    edit.paste("-1").unwrap();
    assert_eq!(edit.input().unwrap().value(), "DB.Url-prod-1");
  }
}

#[test]
fn text_number_and_cancelled_input() {
  let mut form = FakeForm::default();
  let mut editor =
    Editor::new(&mut form, "設定の編集", validate);
  key(&mut editor, KeyCode::Enter);
  key(&mut editor, KeyCode::End);
  key(&mut editor, KeyCode::Char('_'));
  key(&mut editor, KeyCode::Char('X'));
  key(&mut editor, KeyCode::Esc);
  key(&mut editor, KeyCode::Enter);
  ctrl(&mut editor, 'u');
  paste(
    &mut editor,
    "postgresql://credentials@example/database",
  );
  assert!(editor.notice.is_some());
  assert!(!render(&editor, 80, 16).contains("credentials"));
  key(&mut editor, KeyCode::Enter);
  paste(&mut editor, "NEW_ENV");
  key(&mut editor, KeyCode::Enter);
  key(&mut editor, KeyCode::Down);
  key(&mut editor, KeyCode::Enter);
  ctrl(&mut editor, 'u');
  paste(&mut editor, "0");
  key(&mut editor, KeyCode::Enter);
  assert!(render(&editor, 45, 12).contains("数値の範囲外"));
  key(&mut editor, KeyCode::Enter);
  ctrl(&mut editor, 'u');
  paste(&mut editor, "77");
  key(&mut editor, KeyCode::Enter);
  key(&mut editor, KeyCode::Esc);
  assert!(matches!(
    editor.screen,
    Screen::Discard(Confirmation::Cancel)
  ));
  key(&mut editor, KeyCode::Enter);
  assert!(matches!(editor.screen, Screen::List));
  key(&mut editor, KeyCode::Esc);
  key(&mut editor, KeyCode::Down);
  assert!(matches!(
    key(&mut editor, KeyCode::Enter),
    Some(Decision::Back)
  ));
  drop(editor);
  assert_eq!(
    form.values,
    vec![
      (
        Tab::Role(Role::Authority),
        "storage.url_env".into(),
        "NEW_ENV".into()
      ),
      (Tab::Role(Role::Authority), "limit".into(), "77".into())
    ]
  );
}

#[test]
fn boolean_choice_socket_removal() {
  let mut form = FakeForm::default();
  let mut editor =
    Editor::new(&mut form, "設定の編集", validate);
  key(&mut editor, KeyCode::Down);
  key(&mut editor, KeyCode::Down);
  key(&mut editor, KeyCode::Enter);
  assert!(render(&editor, 40, 10).contains("ENABLED"));
  key(&mut editor, KeyCode::Up);
  key(&mut editor, KeyCode::Enter);
  key(&mut editor, KeyCode::Down);
  key(&mut editor, KeyCode::Enter);
  key(&mut editor, KeyCode::Down);
  key(&mut editor, KeyCode::Enter);
  key(&mut editor, KeyCode::Down);
  key(&mut editor, KeyCode::Enter);
  assert!(render(&editor, 60, 18).contains("::1"));
  ctrl(&mut editor, 'u');
  paste(&mut editor, "2001:db8::1");
  key(&mut editor, KeyCode::Enter);
  ctrl(&mut editor, 'u');
  paste(&mut editor, "65536");
  key(&mut editor, KeyCode::Enter);
  assert!(render(&editor, 60, 18).contains("65535"));
  key(&mut editor, KeyCode::Esc);
  ctrl(&mut editor, 'u');
  paste(&mut editor, "1234");
  key(&mut editor, KeyCode::Enter);
  key(&mut editor, KeyCode::Down);
  key(&mut editor, KeyCode::Enter);
  key(&mut editor, KeyCode::Enter);
  assert!(matches!(editor.screen, Screen::List));
  key(&mut editor, KeyCode::Enter);
  key(&mut editor, KeyCode::Down);
  key(&mut editor, KeyCode::Enter);
  key(&mut editor, KeyCode::Tab);
  key(&mut editor, KeyCode::Enter);
  key(&mut editor, KeyCode::Enter);
  key(&mut editor, KeyCode::Enter);
  drop(editor);
  assert_eq!(
    form.values,
    vec![
      (
        Tab::Role(Role::Authority),
        "enabled".into(),
        "true".into()
      ),
      (
        Tab::Role(Role::Authority),
        "storage".into(),
        "postgresql".into()
      ),
      (
        Tab::Role(Role::Authority),
        "listener".into(),
        "[2001:db8::1]:1234".into()
      ),
      (
        Tab::Role(Role::Authority),
        "obsolete".into(),
        "remove".into()
      ),
      (
        Tab::Role(Role::Content),
        "endpoint".into(),
        "127.0.0.1:8080".into()
      ),
    ]
  );
}

#[test]
fn conflict_can_choose_either_value_or_input() {
  for (selection, expected) in [(0, "10"), (1, "20"), (2, "25")]
  {
    let mut form = FakeForm::default();
    let mut editor =
      Editor::new(&mut form, "設定の編集", validate);
    key(&mut editor, KeyCode::BackTab);
    assert!(render(&editor, 50, 12).contains("不一致"));
    key(&mut editor, KeyCode::Enter);
    let rendered = render(&editor, 40, 14);
    assert!(rendered.contains("権威の値を採用10"));
    assert!(rendered.contains("コンテンツの値を採用20"));
    for _ in 0..selection {
      key(&mut editor, KeyCode::Down);
    }
    key(&mut editor, KeyCode::Enter);
    if selection == 2 {
      ctrl(&mut editor, 'u');
      paste(&mut editor, "25");
      key(&mut editor, KeyCode::Enter);
    }
    drop(editor);
    assert_eq!(
      form.values,
      vec![(
        Tab::Common,
        "shared.limit".into(),
        expected.into()
      )]
    );
  }
}

#[test]
fn review_requires_validation_then_deletion_consent_then_final_confirmation()
 {
  let mut form = FakeForm {
    deletions: true,
    ..Default::default()
  };
  let mut editor =
    Editor::new(&mut form, "アップデート", validate);
  ctrl(&mut editor, 's');
  assert!(
    render(&editor, 60, 14).contains("authority.obsolete")
  );
  assert!(key(&mut editor, KeyCode::Esc).is_none());
  assert!(matches!(editor.screen, Screen::List));
  ctrl(&mut editor, 's');
  assert!(key(&mut editor, KeyCode::Enter).is_none());
  let summary = render(&editor, 60, 20);
  assert!(summary.contains("authority.limit"));
  assert!(
    summary
      .contains("/example/etc/sousarc/authority/config.toml")
  );
  assert!(summary.contains("変更なし"));
  assert!(summary.contains("authority.obsolete"));
  assert!(!summary.contains("secret-revision"));
  for kind in [KeyEventKind::Repeat, KeyEventKind::Release] {
    assert!(
      editor
        .event(Event::Key(KeyEvent::new_with_kind(
          KeyCode::Enter,
          KeyModifiers::NONE,
          kind
        )))
        .is_none()
    );
  }
  let Some(Decision::Accept(files)) =
    key(&mut editor, KeyCode::Enter)
  else {
    panic!("expected approved revisions")
  };
  assert_eq!(files.len(), 2);
  assert_eq!(files[0].text, "secret-revision-content");
  assert!(matches!(editor.screen, Screen::List));
}

#[test]
fn review_and_validation_errors_scroll_to_last_line() {
  for review_error in [true, false] {
    let mut form = FakeForm {
      review_error,
      invalid_revision: !review_error,
      ..Default::default()
    };
    let mut editor =
      Editor::new(&mut form, "設定の編集", validate);
    ctrl(&mut editor, 's');
    assert!(editor.notice.is_some());
    key(&mut editor, KeyCode::End);
    let rendered = render(&editor, 24, 10);
    assert!(rendered.contains(if review_error {
      "末尾の検証行"
    } else {
      "検証失敗の末尾"
    }));
    key(&mut editor, KeyCode::Enter);
    assert!(matches!(editor.screen, Screen::List));
  }
}

#[test]
fn keys_and_tiny_terminal() {
  let mut form = FakeForm::default();
  let mut editor =
    Editor::new(&mut form, "設定の編集", validate);
  for (width, height) in [(1, 1), (12, 6), (24, 8)] {
    render(&editor, width, height);
  }
  assert!(
    editor
      .event(Event::Key(KeyEvent::new_with_kind(
        KeyCode::Enter,
        KeyModifiers::NONE,
        KeyEventKind::Release
      )))
      .is_none()
  );
  assert!(matches!(editor.screen, Screen::List));
  assert!(matches!(
    key(&mut editor, KeyCode::Esc),
    Some(Decision::Back)
  ));
  key(&mut editor, KeyCode::Enter);
  assert!(matches!(
    ctrl(&mut editor, 'c'),
    Some(Decision::Cancel)
  ));
}

#[test]
fn scoped_ipv6_existing_value_preserves_scope() {
  let (ip, port) = socket_parts("[fe80::1%3]:8080");
  assert_eq!(ip, "fe80::1%3");
  assert_eq!(port, "8080");
  assert_eq!(
    parse_socket(&ip, port.parse().unwrap())
      .unwrap()
      .to_string(),
    "[fe80::1%3]:8080"
  );
}

#[test]
fn unicode_text_preserves_and_edits_existing_value() {
  let field = FakeForm::field(
    "保存先",
    "path",
    "保存設定",
    Kind::Text,
    "/設定",
    State::Stored,
  );
  let mut edit = EditField::new(field);
  edit
    .key(KeyEvent::new(KeyCode::End, KeyModifiers::NONE))
    .unwrap();
  edit.paste("/日本語").unwrap();
  let mut terminal =
    Terminal::new(TestBackend::new(20, 8)).unwrap();
  terminal
    .draw(|frame| edit.draw(frame, "設定の編集"))
    .unwrap();
  assert_eq!(
    edit
      .key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE))
      .unwrap(),
    Some("/設定/日本語".into())
  );
}

fn authority_draft(text: &str) -> Draft {
  Draft::new(vec![Source {
    role: Role::Authority,
    path: "authority-server.toml".into(),
    original: Some(text.to_owned()),
  }])
  .unwrap()
}

fn template() -> String {
  toml::to_string_pretty(&crate::config::tables().unwrap().0)
    .unwrap()
}

fn open(editor: &mut Editor<'_>, name: &str) {
  editor.selected = Some(name.to_owned());
  key(editor, KeyCode::Enter);
  assert!(matches!(editor.screen, Screen::Edit(_)), "{name}");
}

fn confirm(editor: &mut Editor<'_>) -> String {
  ctrl(editor, 's');
  assert!(matches!(editor.screen, Screen::Review { .. }));
  let Some(Decision::Accept(files)) =
    key(editor, KeyCode::Enter)
  else {
    panic!("missing confirmation");
  };
  let file = files.into_iter().next().unwrap();
  sousarc_config::validate(
    file.source.role,
    &file.source.path,
    &file.text,
  )
  .unwrap();
  file.text
}

#[test]
fn typed_secrets_stay_hidden_in_every_frame_and_cannot_replace_tls_paths()
 {
  let text = template();
  let mut draft = authority_draft(&text);
  let mut editor = Editor::new(&mut draft, "設定", |_| Ok(()));
  for value in [
    "demo://user:FAKE_AUTH@example.test/k.pem",
    "demo://user:FAKE_AUTH",
    "demo://FAKE_USER@example.test",
    "https://example.test/path?token=FAKE_QUERY",
    "-----BEGIN PRIVATE KEY-----FAKE_BODY",
    "path\x1bFAKE_CONTROL",
  ] {
    open(&mut editor, "authority.key");
    ctrl(&mut editor, 'u');
    for (i, ch) in value.char_indices() {
      key(&mut editor, KeyCode::Char(ch));
      let prefix = &value[..i + ch.len_utf8()];
      for height in [4, 14] {
        let frame = render(&editor, 80, height);
        assert!(!frame.contains("FAKE"), "{frame}");
        if prefix.contains("://")
          || prefix.contains("-----BEGIN ")
        {
          assert!(frame.contains(display::HIDDEN), "{frame}");
        }
      }
    }
    key(&mut editor, KeyCode::Enter);
    assert!(matches!(editor.screen, Screen::Edit(_)));
    assert!(!editor.dirty);
    if editor.notice.is_some() {
      key(&mut editor, KeyCode::Enter);
    }
    key(&mut editor, KeyCode::Esc);
    assert_eq!(confirm(&mut editor), text);
  }
}

#[test]
fn hidden_tls_path_survives_rejected_paste_and_undone_replacement()
 {
  let text = template().replace(
    "tls/authority.key",
    "demo://demo:FAKE_ORIGINAL@example.test/k.pem",
  );
  let mut draft = authority_draft(&text);
  let mut editor = Editor::new(&mut draft, "設定", |_| Ok(()));
  open(&mut editor, "authority.key");
  key(&mut editor, KeyCode::Char('\x1b'));
  assert!(editor.notice.is_some());
  key(&mut editor, KeyCode::Esc);
  assert!(render(&editor, 80, 14).contains("元の値を保持"));
  for value in [
    "demo://user:FAKE_AUTH@example.test/k.pem",
    "-----BEGIN PRIVATE KEY-----FAKE_BODY",
    "name\x1bFAKE_CONTROL",
  ] {
    paste(&mut editor, value);
    assert!(editor.notice.is_some());
    assert!(!render(&editor, 80, 14).contains("FAKE"));
    key(&mut editor, KeyCode::Esc);
    assert!(render(&editor, 80, 14).contains("元の値を保持"));
  }
  let prefix = "demo://user:FAKE_AUTH";
  for ch in prefix.chars() {
    key(&mut editor, KeyCode::Char(ch));
  }
  paste(&mut editor, "@example.test/k.pem");
  assert!(editor.notice.is_some());
  key(&mut editor, KeyCode::Enter);
  assert!(!render(&editor, 80, 14).contains("FAKE"));
  for _ in prefix.chars() {
    key(&mut editor, KeyCode::Backspace);
  }
  assert!(render(&editor, 80, 14).contains("元の値を保持"));
  key(&mut editor, KeyCode::Enter);
  assert_eq!(confirm(&mut editor), text);
}

#[test]
fn editing_a_marker_cannot_unmask_the_rest_of_a_secret() {
  for (prefix, tail) in [
    ("demo:", "//user:FAKE_AUTH"),
    ("demo:", "//user:1234"),
    ("demo:", "//user:FAKE_AUTH@example.test"),
    ("-", "----BEGIN PRIVATE KEY-----FAKE_BODY"),
  ] {
    let text = template();
    let mut draft = authority_draft(&text);
    let mut editor =
      Editor::new(&mut draft, "設定", |_| Ok(()));
    open(&mut editor, "authority.key");
    ctrl(&mut editor, 'u');
    for ch in prefix.chars().chain(tail.chars()) {
      key(&mut editor, KeyCode::Char(ch));
    }
    key(&mut editor, KeyCode::Home);
    for _ in prefix.chars() {
      key(&mut editor, KeyCode::Right);
    }
    key(&mut editor, KeyCode::Delete);
    assert!(editor.notice.is_some());
    key(&mut editor, KeyCode::Esc);
    assert!(render(&editor, 80, 14).contains(display::HIDDEN));
    paste(&mut editor, "x");
    assert!(editor.notice.is_some());
    key(&mut editor, KeyCode::Esc);
    assert!(render(&editor, 80, 14).contains(display::HIDDEN));
    key(&mut editor, KeyCode::Esc);
    assert_eq!(confirm(&mut editor), text);
  }
}

#[test]
fn safe_text_ports_and_ipv6_can_be_confirmed_after_rejection() {
  let text = template();
  let mut draft = authority_draft(&text);
  let mut editor = Editor::new(&mut draft, "設定", |_| Ok(()));
  open(&mut editor, "authority.key");
  ctrl(&mut editor, 'u');
  paste(&mut editor, "demo://user:1234");
  assert!(render(&editor, 80, 14).contains(display::HIDDEN));
  key(&mut editor, KeyCode::Char('@'));
  key(&mut editor, KeyCode::Enter);
  assert!(editor.notice.is_some());
  key(&mut editor, KeyCode::Enter);
  ctrl(&mut editor, 'u');
  let path = "鍵/テスト:user@example.test.pem";
  for ch in path.chars() {
    key(&mut editor, KeyCode::Char(ch));
  }
  assert!(render(&editor, 80, 14).contains(path));
  key(&mut editor, KeyCode::Enter);

  open(&mut editor, "auth.rp_id");
  ctrl(&mut editor, 'u');
  paste(&mut editor, "example.test");
  key(&mut editor, KeyCode::Enter);
  open(&mut editor, "auth.public_origin");
  ctrl(&mut editor, 'u');
  let origin = "https://app.example.test:9443";
  for ch in origin.chars() {
    key(&mut editor, KeyCode::Char(ch));
  }
  key(&mut editor, KeyCode::Enter);
  assert!(render(&editor, 110, 50).contains(origin));
  open(&mut editor, "authority.listen");
  ctrl(&mut editor, 'u');
  for ch in "2001:db8::1".chars() {
    key(&mut editor, KeyCode::Char(ch));
  }
  key(&mut editor, KeyCode::Enter);
  ctrl(&mut editor, 'u');
  paste(&mut editor, "10443");
  key(&mut editor, KeyCode::Enter);
  let updated = confirm(&mut editor);
  for value in [path, origin, "[2001:db8::1]:10443"] {
    assert!(updated.contains(value));
  }
}

#[test]
fn ipv6_origin_can_be_completed_across_keys_and_paste() {
  let mut draft =
    Draft::new(vec![url_source(Role::Content)]).unwrap();
  let mut editor = Editor::new(&mut draft, "設定", |_| Ok(()));
  open(&mut editor, "content.authority_url");
  ctrl(&mut editor, 'u');
  paste(&mut editor, "https://[2001:");
  assert!(render(&editor, 80, 14).contains("https://[2001:"));
  for ch in "db8::1]:".chars() {
    key(&mut editor, KeyCode::Char(ch));
  }
  key(&mut editor, KeyCode::Enter);
  assert!(editor.notice.is_some());
  key(&mut editor, KeyCode::Esc);
  paste(&mut editor, "9443");
  let url = "https://[2001:db8::1]:9443";
  assert!(render(&editor, 80, 14).contains(url));
  key(&mut editor, KeyCode::Enter);
  assert!(render(&editor, 110, 32).contains(url));
  assert!(confirm(&mut editor).contains(url));
}

const URL_FIELDS: [(Role, &str, &str, &str); 3] = [
  (
    Role::Authority,
    "auth.public_origin",
    "https://localhost:8443",
    "https://localhost:10443",
  ),
  (
    Role::Content,
    "content.authority_url",
    "https://localhost:9443",
    "https://[2001:db8::1]:9443",
  ),
  (
    Role::Authority,
    "images.storages.archive.endpoint",
    "https://s3.example.test:7443",
    "http://[::1]:9000/s3/archive",
  ),
];

fn url_source(role: Role) -> Source {
  let original = match role {
    Role::Authority => {
      template()
        + r#"
[images.storages.archive]
kind = "s3"
endpoint = "https://s3.example.test:7443"
region = "example"
bucket = "example"
prefix = ""
access_key_env = "KEY"
secret_key_env = "SECRET"
"#
    }
    Role::Content => toml::to_string_pretty(
      &crate::config::tables().unwrap().1,
    )
    .unwrap(),
  };
  Source {
    role,
    path: format!("{}.toml", role.name()).into(),
    original: Some(original),
  }
}

#[test]
fn paired_public_url_edits_are_reviewed_and_can_be_cancelled() {
  let mut draft =
    Draft::new(Role::ALL.map(url_source).into()).unwrap();
  let mut editor =
    Editor::new(&mut draft, "設定", operations::validate);
  key(&mut editor, KeyCode::BackTab);
  let name = "content.public_url";
  open(&mut editor, name);
  assert!(!render(&editor, 100, 16).contains("元の値を保持"));
  paste(&mut editor, "https://user:SECRET@localhost");
  assert!(editor.notice.is_some());
  assert!(!render(&editor, 100, 16).contains("SECRET"));
  key(&mut editor, KeyCode::Esc);
  paste(&mut editor, "https://localhost:8443/apps/../arc");
  key(&mut editor, KeyCode::Enter);
  assert!(editor.notice.is_some());
  key(&mut editor, KeyCode::Esc);
  key(&mut editor, KeyCode::Esc);
  assert!(!editor.dirty);
  assert!(editor.form.review().unwrap().changes.is_empty());

  open(&mut editor, name);
  paste(&mut editor, "https://other.test/apps/arc");
  key(&mut editor, KeyCode::Enter);
  ctrl(&mut editor, 's');
  assert!(
    render(&editor, 100, 16).contains("auth.public_origin")
  );
  key(&mut editor, KeyCode::Esc);
  open(&mut editor, name);
  ctrl(&mut editor, 'u');
  let url = "https://LOCALHOST:8443/apps/Arc/";
  paste(&mut editor, url);
  key(&mut editor, KeyCode::Enter);
  ctrl(&mut editor, 's');
  let review = render(&editor, 110, 24);
  assert!(
    review.contains("auth.public_path=/apps/Arc"),
    "{review}"
  );
  assert!(review.contains(&format!("{name}={url}")));
  assert!(!review.contains("auth.rp_id"));
  key(&mut editor, KeyCode::Esc);
  open(&mut editor, name);
  ctrl(&mut editor, 'u');
  key(&mut editor, KeyCode::Esc);
  assert_eq!(editor.form.review().unwrap().changes.len(), 2);
  open(&mut editor, name);
  ctrl(&mut editor, 'u');
  key(&mut editor, KeyCode::Enter);
  ctrl(&mut editor, 's');
  assert!(render(&editor, 100, 24).contains("変更項目なし"));
  key(&mut editor, KeyCode::Esc);
  open(&mut editor, name);
  paste(&mut editor, url);
  key(&mut editor, KeyCode::Enter);
  ctrl(&mut editor, 's');
  assert!(matches!(
    ctrl(&mut editor, 'c'),
    Some(Decision::Cancel)
  ));
}

#[test]
fn single_public_fields_show_peer_instructions_and_allow_removal()
 {
  for (role, field, input, peer) in [
    (
      Role::Authority,
      "auth.public_path",
      "/apps/arc",
      "content.public_url",
    ),
    (
      Role::Content,
      "content.public_url",
      "https://host.test/apps/arc/",
      "auth.public_path",
    ),
  ] {
    let mut draft = Draft::new(vec![url_source(role)]).unwrap();
    let mut editor =
      Editor::new(&mut draft, "設定", operations::validate);
    open(&mut editor, field);
    paste(&mut editor, input);
    key(&mut editor, KeyCode::Enter);
    ctrl(&mut editor, 's');
    let view = render(&editor, 100, 24);
    assert!(
      view.contains("未確認") && view.contains(peer),
      "{view}"
    );
    let Some(Decision::Accept(files)) =
      key(&mut editor, KeyCode::Enter)
    else {
      panic!("missing confirmation");
    };
    assert_eq!(files.len(), 1);
    assert!(files[0].text.contains(input));
    let mut source = files[0].source.clone();
    source.original = Some(files[0].text.clone());
    let mut draft = Draft::new(vec![source]).unwrap();
    let mut editor =
      Editor::new(&mut draft, "設定", operations::validate);
    open(&mut editor, field);
    ctrl(&mut editor, 'u');
    key(&mut editor, KeyCode::Enter);
    let text = confirm(&mut editor);
    assert!(!text.contains(field.split_once('.').unwrap().1));
  }
}

#[test]
fn required_urls_still_reject_empty_input() {
  for (role, name, original, _) in URL_FIELDS {
    let mut draft = Draft::new(vec![url_source(role)]).unwrap();
    let mut editor =
      Editor::new(&mut draft, "設定", operations::validate);
    open(&mut editor, name);
    ctrl(&mut editor, 'u');
    key(&mut editor, KeyCode::Enter);
    assert!(editor.notice.is_some());
    assert!(!editor.dirty);
    key(&mut editor, KeyCode::Esc);
    key(&mut editor, KeyCode::Esc);
    assert!(confirm(&mut editor).contains(original));
  }
}

#[test]
fn url_fields_support_inline_edits_and_horizontal_scrolling() {
  for (role, name, original, replacement) in URL_FIELDS {
    let mut draft = Draft::new(vec![url_source(role)]).unwrap();
    let mut editor =
      Editor::new(&mut draft, "設定", |_| Ok(()));
    editor.selected = Some(name.into());
    assert!(render(&editor, 100, 20).contains(original));
    assert!(render(&editor, 18, 20).contains(original));
    open(&mut editor, name);
    assert!(render(&editor, 80, 14).contains(original));
    key(&mut editor, KeyCode::Home);
    assert!(render(&editor, 16, 14).contains("https://"));
    for _ in 0.."https://".len() {
      key(&mut editor, KeyCode::Right);
    }
    key(&mut editor, KeyCode::Delete);
    let host = &original["https://".len()..];
    assert!(
      render(&editor, 80, 14)
        .contains(&format!("https://{}", &host[1..]))
    );
    paste(&mut editor, &host[..1]);
    key(&mut editor, KeyCode::End);
    assert!(
      render(&editor, 16, 14)
        .contains(&original[original.len() - 5..])
    );
    key(&mut editor, KeyCode::Left);
    key(&mut editor, KeyCode::Backspace);
    key(&mut editor, KeyCode::Char('5'));
    assert!(
      render(&editor, 80, 14)
        .contains(&original.replace("43", "53"))
    );
    ctrl(&mut editor, 'u');
    for (i, ch) in replacement.char_indices() {
      key(&mut editor, KeyCode::Char(ch));
      let frame = render(&editor, 80, 14);
      let prefix = &replacement[..i + ch.len_utf8()];
      assert!(frame.contains(prefix), "{frame}");
    }
    key(&mut editor, KeyCode::Enter);
    assert!(render(&editor, 100, 20).contains(replacement));
    assert!(confirm(&mut editor).contains(replacement));
  }
}

#[test]
fn url_fields_reject_sensitive_edits_and_pastes_atomically() {
  for (role, name, original, _) in URL_FIELDS {
    let mut draft = Draft::new(vec![url_source(role)]).unwrap();
    let mut editor =
      Editor::new(&mut draft, "設定", |_| Ok(()));
    open(&mut editor, name);
    key(&mut editor, KeyCode::Left);
    for text in [
      "https://demo:FAKE@host",
      "https://demo:FAKE",
      "@host",
      "?token=FAKE",
      "#FAKE",
      "-----BEGIN PRIVATE KEY-----FAKE",
      "\x1bFAKE",
      "\r\n",
    ] {
      paste(&mut editor, text);
      assert!(editor.notice.is_some(), "{name}");
      assert!(!render(&editor, 80, 14).contains("FAKE"));
      key(&mut editor, KeyCode::Esc);
      assert!(render(&editor, 80, 14).contains(original));
      assert!(editor.form.set(editor.tab, name, text).is_err());
    }
    for ch in ['@', '?', '#', '\t', 'x'] {
      key(&mut editor, KeyCode::Char(ch));
      assert!(editor.notice.is_some(), "{name}");
      key(&mut editor, KeyCode::Esc);
    }
    // Rejection must preserve the cursor as well as the text.
    key(&mut editor, KeyCode::Char('2'));
    assert!(
      render(&editor, 80, 14)
        .contains(&original.replace("43", "423"))
    );
    ctrl(&mut editor, 'u');
    paste(&mut editor, "https://example.test/-----BEGIN");
    paste(&mut editor, " PRIVATE KEY-----FAKE");
    assert!(editor.notice.is_some());
    key(&mut editor, KeyCode::Esc);
    assert!(render(&editor, 80, 14).contains("-----BEGIN"));
    key(&mut editor, KeyCode::Esc);
    assert!(!editor.dirty);
    assert!(confirm(&mut editor).contains(original));
  }
}

#[test]
fn unsafe_stored_urls_are_retained_until_replaced() {
  for (role, name, original, replacement) in URL_FIELDS {
    let mut source = url_source(role);
    let text = source
      .original
      .unwrap()
      .replace(original, "https://demo:FAKE@host");
    source.original = Some(text.clone());
    let mut draft = Draft::new(vec![source]).unwrap();
    let mut editor =
      Editor::new(&mut draft, "設定", |_| Ok(()));
    editor.selected = Some(name.into());
    let list = render(&editor, 100, 20);
    assert!(
      list.contains("元の値を保持") && !list.contains("FAKE")
    );
    open(&mut editor, name);
    paste(&mut editor, "?FAKE");
    assert!(editor.notice.is_some());
    key(&mut editor, KeyCode::Esc);
    assert!(render(&editor, 80, 14).contains("元の値を保持"));
    key(&mut editor, KeyCode::Char('h'));
    key(&mut editor, KeyCode::Backspace);
    let edit = render(&editor, 80, 14);
    assert!(
      edit.contains("元の値を保持") && !edit.contains("FAKE")
    );
    key(&mut editor, KeyCode::Enter);
    assert!(!editor.dirty);
    assert_eq!(
      editor.form.review().unwrap().files[0].text,
      text
    );
    open(&mut editor, name);
    paste(&mut editor, replacement);
    key(&mut editor, KeyCode::Enter);
    let updated = confirm(&mut editor);
    assert!(
      updated.contains(replacement)
        && !updated.contains("FAKE")
    );
  }
}

#[test]
fn url_fields_leave_server_rules_to_shared_validation() {
  for (role, name, _, _) in URL_FIELDS {
    let mut draft = Draft::new(vec![url_source(role)]).unwrap();
    draft
      .set(Tab::Role(role), name, "http://remote.example.test")
      .unwrap();
    let review = draft.review().unwrap();
    let file = &review.files[0];
    assert!(
      sousarc_config::validate(
        role,
        &file.source.path,
        &file.text
      )
      .is_err()
    );
  }
}

#[test]
fn hidden_input_keeps_original_bytes_until_replaced_or_explicitly_cleared()
 {
  let text = template()
    .replace("email_delivery_enabled = false", r#"email_delivery_enabled = true
smtp_host = "localhost"
smtp_port = 587
smtp_tls = true
mail_from = "demo@example.test"
smtp_username_env = 'MAIL USER' # preserve
smtp_password_env = 'MAIL PASSWORD'"#)
    .replace("driver = \"fjall\"", "driver = 'postgresql'\nurl_env = 'postgresql://demo:SENTINEL@db.invalid/db'");
  let mut draft = authority_draft(&text);
  let mut editor = Editor::new(&mut draft, "設定", |_| Ok(()));
  let smtp =
    ["auth.smtp_username_env", "auth.smtp_password_env"];
  for name in smtp.into_iter().chain(["storage.url_env"]) {
    open(&mut editor, name);
    let view = render(&editor, 80, 14);
    assert!(view.contains("元の値を保持"));
    assert!(
      !view.contains("MAIL") && !view.contains("SENTINEL")
    );
    for code in
      [KeyCode::End, KeyCode::Delete, KeyCode::Backspace]
    {
      key(&mut editor, code);
    }
    paste(&mut editor, "\r\n");
    key(&mut editor, KeyCode::Char('X'));
    key(&mut editor, KeyCode::Backspace);
    paste(&mut editor, "BAD=SECRET");
    assert!(editor.notice.is_some());
    key(&mut editor, KeyCode::Enter);
    assert!(render(&editor, 80, 14).contains("元の値を保持"));
    key(&mut editor, KeyCode::Enter);
    assert!(!editor.dirty);
    assert!(render(&editor, 100, 36).contains("元の値を保持"));
  }
  assert_eq!(confirm(&mut editor), text);
  open(&mut editor, "storage.url_env");
  paste(&mut editor, "APP_DATABASE");
  key(&mut editor, KeyCode::Esc);
  assert_eq!(confirm(&mut editor), text);
  open(&mut editor, "storage.url_env");
  key(&mut editor, KeyCode::Char('X'));
  paste(&mut editor, "_DATABASE");
  key(&mut editor, KeyCode::Enter);
  let updated = confirm(&mut editor);
  assert!(
    updated.contains("X_DATABASE")
      && !updated.contains("SENTINEL")
  );
  assert!(updated.contains("'MAIL USER' # preserve"));
  for name in smtp {
    open(&mut editor, name);
    ctrl(&mut editor, 'u');
    key(&mut editor, KeyCode::Enter);
  }
  let cleared = confirm(&mut editor);
  assert!(
    !cleared.contains("smtp_username_env")
      && !cleared.contains("smtp_password_env")
  );
}

#[test]
fn hidden_storage_identity_survives_choices_help_and_unrelated_changes()
 {
  let text = template().replace(
    "active_storage = \"local\"",
    r#"active_storage = "SENTINEL\nname""#,
  ) + r#"
[images.storages."SENTINEL\nname"]
kind = "s3"
endpoint = "https://example.test"
region = "example"
bucket = "example"
prefix = "-----BEGIN SENTINEL-----"
access_key_env = "KEY"
secret_key_env = "SECRET"
"#;
  let mut draft = authority_draft(&text);
  let mut editor = Editor::new(&mut draft, "設定", |_| Ok(()));
  open(&mut editor, "images.active_storage");
  let choices = render(&editor, 100, 20);
  assert!(
    choices.contains("元の値を保持")
      && !choices.contains("SENTINEL")
  );
  key(&mut editor, KeyCode::Enter);
  let prefix = editor
    .form
    .fields(editor.tab)
    .into_iter()
    .find(|f| f.key.ends_with(".prefix"))
    .unwrap()
    .key;
  editor.selected = Some(prefix.clone());
  assert!(!render(&editor, 110, 48).contains("SENTINEL"));
  key(&mut editor, KeyCode::F(1));
  assert!(!render(&editor, 110, 48).contains("SENTINEL"));
  key(&mut editor, KeyCode::Esc);
  open(&mut editor, &prefix);
  assert!(render(&editor, 80, 18).contains("元の値を保持"));
  key(&mut editor, KeyCode::Enter);
  assert_eq!(confirm(&mut editor), text);
  open(&mut editor, "authority.session_idle_seconds");
  ctrl(&mut editor, 'u');
  paste(&mut editor, "900");
  key(&mut editor, KeyCode::Enter);
  assert_eq!(
    confirm(&mut editor),
    text.replace("86400", "900")
  );
}

#[test]
fn dynamic_rows_follow_keys_and_do_not_chain_deletions() {
  let text = template()
    + "\n[images.storages.a]\nkind='filesystem'\n[images.storages.b]\nkind='filesystem'\n";
  let mut draft = authority_draft(&text);
  let mut editor = Editor::new(&mut draft, "設定", |_| Ok(()));
  open(&mut editor, "storage.driver");
  key(&mut editor, KeyCode::Enter);
  assert!(matches!(
    key(&mut editor, KeyCode::Esc),
    Some(Decision::Back)
  ));
  open(&mut editor, "images.storages.a");
  key(&mut editor, KeyCode::Down);
  key(&mut editor, KeyCode::Enter);
  assert_eq!(
    editor.selected.as_deref(),
    Some("images.storages")
  );
  key(&mut editor, KeyCode::Enter);
  paste(&mut editor, "c");
  key(&mut editor, KeyCode::Enter);
  assert_eq!(
    editor.selected.as_deref(),
    Some("images.storages")
  );
  assert!(
    editor
      .form
      .set(editor.tab, "images.storages.a", "remove")
      .is_err()
  );
  assert!(
    editor
      .form
      .set(
        Tab::Role(Role::Content),
        "images.storages.b",
        "remove"
      )
      .is_err()
  );
  let updated = confirm(&mut editor);
  assert!(
    updated.contains("storages.b")
      && updated.contains("storages.c")
  );
  assert!(!updated.contains("storages.a"));
}

#[test]
fn reordering_actions_never_changes_the_selected_meaning() {
  let mut selection = Confirmation::Cancel;
  let options = [Confirmation::Proceed, Confirmation::Cancel];
  move_choice(&mut selection, &options, KeyCode::Enter);
  assert!(selection == Confirmation::Cancel);
  move_choice(&mut selection, &options, KeyCode::Up);
  assert!(selection == Confirmation::Proceed);
  let mut resolution = Resolution::Authority;
  let options = [
    Resolution::Custom,
    Resolution::Content,
    Resolution::Authority,
  ];
  move_choice(&mut resolution, &options, KeyCode::Home);
  assert!(resolution == Resolution::Custom);
}

#[test]
fn rejected_paste_does_not_change_visible_or_retained_input() {
  for original in ["-----BEGIN", "-----BEGIN SENTINEL-----"] {
    let mut edit = EditField::new(FakeForm::field(
      "パス",
      "authority.cert",
      "TLS",
      Kind::Text,
      original,
      State::Stored,
    ));
    if matches!(edit.mode, Mode::Retained) {
      assert!(edit.paste("-----BEGIN SENTINEL-----").is_err());
      assert!(matches!(edit.mode, Mode::Retained));
    } else {
      assert!(edit.paste(" PRIVATE KEY-----").is_err());
      assert_eq!(edit.input().unwrap().value(), original);
    }
  }
}

#[test]
fn hidden_storage_numbers_stay_distinct_after_a_change_and_removal()
 {
  let mut text = template();
  for (name, prefix) in [
    (r"SENTINEL\nfirst", "one"),
    (r"SENTINEL\nsecond", "two"),
    ("（非表示の保存先 1）", "three"),
  ] {
    text += &format!(
      r#"
[images.storages."{name}"]
kind = "s3"
endpoint = "https://example.test"
region = "example"
bucket = "example"
prefix = "{prefix}"
access_key_env = "KEY"
secret_key_env = "SECRET"
"#
    );
  }
  let mut draft = authority_draft(&text);
  let mut editor = Editor::new(&mut draft, "設定", |_| Ok(()));
  open(&mut editor, "images.active_storage");
  let choices = render(&editor, 120, 20);
  for i in 1..=3 {
    assert!(
      choices.contains(&format!("（非表示の保存先{i}）"))
    );
  }
  assert!(!choices.contains("SENTINEL"));
  key(&mut editor, KeyCode::Down);
  key(&mut editor, KeyCode::Down);
  key(&mut editor, KeyCode::Enter);
  let fields = editor.form.fields(editor.tab);
  let active = fields
    .iter()
    .find(|f| f.key == "images.active_storage")
    .unwrap();
  assert_eq!(active.value, "SENTINEL\nsecond");
  assert_eq!(
    display_value(active),
    "（非表示の保存先 2）[変更済み]"
  );
  let removal = fields
    .iter()
    .find(|f| f.label == "（非表示の保存先 1） / 設定から削除")
    .unwrap();
  open(&mut editor, &removal.key);
  let removal_view = render(&editor, 120, 20);
  assert!(removal_view.contains("非表示の保存先1"));
  assert!(!removal_view.contains("SENTINEL"));
  key(&mut editor, KeyCode::Down);
  key(&mut editor, KeyCode::Enter);
  open(&mut editor, "images.active_storage");
  let choices = render(&editor, 120, 20);
  assert!(!choices.contains("非表示の保存先1"));
  assert!(choices.contains("非表示の保存先2"));
  assert!(choices.contains("非表示の保存先3"));
  assert!(!choices.contains("元の値を保持"));
  key(&mut editor, KeyCode::Enter);
  let review = editor.form.review().unwrap();
  assert!(
    review
      .changes
      .iter()
      .any(|s| s.contains("非表示の保存先 1"))
  );
  assert!(
    !review.changes.iter().any(|s| s.contains("SENTINEL"))
  );
  let updated = confirm(&mut editor);
  let parsed = updated.parse::<toml::Table>().unwrap();
  assert_eq!(
    parsed["images"]["active_storage"].as_str(),
    Some("SENTINEL\nsecond")
  );
  let stores = parsed["images"]["storages"].as_table().unwrap();
  assert!(!stores.contains_key("SENTINEL\nfirst"));
  assert_eq!(
    stores["SENTINEL\nsecond"]["prefix"].as_str(),
    Some("two")
  );
  assert_eq!(
    stores["（非表示の保存先 1）"]["prefix"].as_str(),
    Some("three")
  );
}
