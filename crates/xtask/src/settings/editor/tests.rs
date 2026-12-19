use super::*;
use crate::settings::Source;
use anyhow::{Result, bail, ensure};
use ratatui::{
  Terminal, backend::TestBackend,
  crossterm::event::KeyModifiers,
};
use sousarc_layout::Role;
use std::path::PathBuf;

#[derive(Default)]
struct FakeForm {
  values: Vec<(usize, usize, String)>,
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
  fn tabs(&self) -> Vec<&'static str> {
    vec!["権威", "コンテンツ", "共通"]
  }

  fn fields(&self, tab: usize) -> Vec<Field> {
    let mut fields = match tab {
      0 => vec![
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
      1 => vec![Self::field(
        "接続先",
        "endpoint",
        "接続設定",
        Kind::Socket,
        "127.0.0.1:8080",
        State::Required,
      )],
      2 => vec![Self::field(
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
      _ => Vec::new(),
    };
    for (t, i, value) in &self.values {
      if *t == tab {
        let field = &mut fields[*i];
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
    tab: usize,
    index: usize,
    value: &str,
  ) -> Result<()> {
    ensure!(
      value != "0",
      "数値の範囲外\n値は正の整数で入力してください。"
    );
    self.values.push((tab, index, value.into()));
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
  assert!(render(&editor, 32, 12).contains("[コンテンツ]"));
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
      safe_value(&field, "DB.Url-prod"),
      Some("DB.Url-prod")
    );
    assert_eq!(safe_value(&field, "PASSWORD=private"), None);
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
  assert!(matches!(editor.screen, Screen::Discard(false)));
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
    vec![(0, 0, "NEW_ENV".into()), (0, 1, "77".into())]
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
      (0, 2, "true".into()),
      (0, 3, "postgresql".into()),
      (0, 4, "[2001:db8::1]:1234".into()),
      (0, 5, "remove".into()),
      (1, 0, "127.0.0.1:8080".into()),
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
    assert_eq!(form.values, vec![(2, 0, expected.into())]);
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
