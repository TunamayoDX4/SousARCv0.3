use crate::config::{
  self, Certificates, DATABASES, DEFAULT_DB_ENV, Database,
  TLS_FIELDS, TLS_MODES, TlsChoices, TlsField,
};
use crate::display;
use crate::tui::{self, Selection, View, draw_input};
use anyhow::Result;
use ratatui::{
  Frame,
  crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind},
  widgets::{Paragraph, Wrap},
};
use std::{collections::BTreeMap, path::Path};
use toml::{Table, Value};
use tui_input::Input;

pub(crate) struct ConfigForm {
  wizard: Wizard,
  authority: Table,
  content: Table,
}

impl ConfigForm {
  pub(crate) fn new(_root: &Path, dir: &str) -> Result<Self> {
    let (authority, content) = config::tables()?;
    Ok(Self {
      wizard: Wizard::new(dir),
      authority,
      content,
    })
  }

  pub(crate) fn save(&self) -> Result<()> {
    let mut authority = self.authority.clone();
    let mut content = self.content.clone();
    self.wizard.apply(&mut authority, &mut content)?;
    config::write(
      Path::new(self.wizard.directory.value()),
      self.wizard.choices(),
      &authority,
      &content,
    )
  }
}

impl View for ConfigForm {
  type Output = Navigation;

  fn draw(&self, frame: &mut Frame<'_>) {
    self.wizard.draw(frame);
  }

  fn event(&mut self, event: Event) -> Option<Navigation> {
    match event {
      Event::Key(key) => match self.wizard.key(key) {
        Navigation::Continue => None,
        other => Some(other),
      },
      Event::Paste(text) => {
        self.wizard.paste(&text);
        None
      }
      _ => None,
    }
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
  Directory,
  Database,
  DatabaseValue,
  TlsMode,
  HttpsMode,
  TlsPath(TlsField),
  Review,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Navigation {
  Back,
  Continue,
  Save,
  Cancel,
}

struct Wizard {
  history: Vec<Step>,
  directory: Input,
  database: Selection<Database>,
  database_env: Input,
  env_blocked: bool,
  certificates: Selection<Certificates>,
  https: Selection<Certificates>,
  tls_order: [TlsField; TLS_FIELDS.len()],
  tls_paths: BTreeMap<TlsField, Input>,
  error: Option<String>,
}

impl Wizard {
  fn new(dir: &str) -> Self {
    Self {
      history: vec![Step::Directory],
      directory: Input::new(dir.to_owned()),
      database: Selection::new(
        Database::default(),
        DATABASES.map(|row| (row.id, row.label)),
      ),
      database_env: Input::new(DEFAULT_DB_ENV.into()),
      env_blocked: false,
      certificates: Selection::new(
        Certificates::default(),
        TLS_MODES.map(|row| (row.id, row.label)),
      ),
      https: Selection::new(
        Certificates::Existing,
        TLS_MODES.map(|row| (row.id, row.label)),
      ),
      tls_order: TLS_FIELDS,
      tls_paths: TLS_FIELDS
        .into_iter()
        .map(|field| (field, Input::from(field.spec().default)))
        .collect(),
      error: None,
    }
  }

  fn step(&self) -> Step {
    *self
      .history
      .last()
      .expect("the wizard starts at Directory")
  }

  fn choices(&self) -> TlsChoices {
    TlsChoices {
      internal: self.certificates.selected(),
      https: self.https.selected(),
    }
  }

  fn paths(&self) -> impl Iterator<Item = TlsField> + '_ {
    self.tls_order.iter().copied().filter(|&field| {
      self.choices().mode(field) == Certificates::Existing
    })
  }

  fn advance(&mut self) -> Navigation {
    let next = match self.step() {
      Step::Directory => {
        if self.directory.value().is_empty()
          || !display::confirmable_input(self.directory.value())
        {
          return self
            .invalid("設定の出力先を入力してください。");
        }
        if let Err(error) = config::check_output_paths(
          Path::new(self.directory.value()),
        ) {
          return self
            .invalid(display::label(&error.to_string()));
        }
        Step::Database
      }
      Step::Database => match self.database.selected() {
        Database::Postgres => Step::DatabaseValue,
        Database::Fjall => Step::TlsMode,
      },
      Step::DatabaseValue => {
        if self.env_blocked {
          return Navigation::Continue;
        }
        if !config::valid_env_name(self.database_env.value()) {
          return self.invalid("変数名は英字か _ で始め、英数字と _ を使ってください。");
        }
        Step::TlsMode
      }
      Step::TlsMode => Step::HttpsMode,
      Step::HttpsMode => {
        self.paths().next().map_or(Step::Review, Step::TlsPath)
      }
      Step::TlsPath(field) => {
        let path = self.tls_paths[&field].value();
        if path.is_empty() || !display::confirmable_input(path)
        {
          return self
            .invalid("PEM ファイルのパスを入力してください。");
        }
        let mut fields = self.paths();
        fields.find(|&id| id == field);
        fields.next().map_or(Step::Review, Step::TlsPath)
      }
      Step::Review => return Navigation::Save,
    };
    self.error = None;
    self.history.push(next);
    Navigation::Continue
  }

  fn invalid(
    &mut self,
    message: impl Into<String>,
  ) -> Navigation {
    self.error = Some(message.into());
    Navigation::Continue
  }

  fn back(&mut self) -> Navigation {
    if self.history.len() == 1 {
      return Navigation::Back;
    }
    self.history.pop();
    self.env_blocked = false;
    self.error = None;
    Navigation::Continue
  }

  fn key(&mut self, key: KeyEvent) -> Navigation {
    if key.kind == KeyEventKind::Release {
      return Navigation::Continue;
    }
    let control = tui::control(key);
    if key.kind == KeyEventKind::Press {
      match key.code {
        KeyCode::Char('c' | 'C') if control => {
          return Navigation::Cancel;
        }
        KeyCode::Esc => return self.back(),
        KeyCode::Enter => return self.advance(),
        _ => {}
      }
    }
    match self.step() {
      Step::Database => self.database.move_cursor(key.code),
      Step::TlsMode => self.certificates.move_cursor(key.code),
      Step::HttpsMode => self.https.move_cursor(key.code),
      Step::DatabaseValue => {
        // Terminals without bracketed paste may send a URL one key
        // at a time. Do not append or echo its tail after a separator.
        if control
          && matches!(key.code, KeyCode::Char('u' | 'U'))
        {
          self.env_blocked = false;
        } else if self.env_blocked {
          return Navigation::Continue;
        } else if let KeyCode::Char(ch) = key.code
          && !control
          && !display::env_character(ch)
        {
          self.env_blocked = true;
          return self.invalid("環境変数名のみ入力してください。Ctrl+U で入力を消去できます。");
        }
      }
      _ => {}
    }
    if let Some(input) = self.input_mut() {
      match tui::edit(input, key) {
        Ok(true) => self.error = None,
        Ok(false) => {}
        Err(message) => return self.invalid(message),
      }
    }
    Navigation::Continue
  }

  fn input_mut(&mut self) -> Option<&mut Input> {
    match self.step() {
      Step::Directory => Some(&mut self.directory),
      Step::DatabaseValue => Some(&mut self.database_env),
      Step::TlsPath(field) => self.tls_paths.get_mut(&field),
      _ => None,
    }
  }

  fn paste(&mut self, text: &str) {
    if self.step() == Step::DatabaseValue {
      if self.env_blocked {
        return;
      }
      if !display::visible_env(
        text.trim_end_matches(['\r', '\n']),
      ) {
        self.invalid("接続 URL ではなく、環境変数名のみ貼り付けてください。");
        return;
      }
    }
    let Some(input) = self.input_mut() else {
      return;
    };
    if tui::paste(input, text) {
      self.error = None;
    } else {
      self.invalid("ファイルのパスや環境変数名を 1 行で貼り付けてください。");
    }
  }

  fn apply(
    &self,
    authority: &mut Table,
    content: &mut Table,
  ) -> Result<()> {
    authority.insert(
      "storage".into(),
      self
        .database
        .selected()
        .table(self.database_env.value().to_owned()),
    );
    for field in self.paths() {
      *field.spec().path_mut(authority, content)? =
        Value::String(
          self.tls_paths[&field].value().to_owned(),
        );
    }
    Ok(())
  }

  fn visible_database_env(&self) -> Option<&str> {
    let name = self.database_env.value();
    (!self.env_blocked && display::visible_env(name))
      .then_some(name)
  }

  fn draw(&self, frame: &mut Frame<'_>) {
    let step = self.step();
    let (title, hint) = match step {
      Step::Directory => (
        "配備ルート",
        "各サービスの設定は etc/sousarc/<role>/ に保存します。",
      ),
      Step::Database => {
        ("データベース", "権威サーバーの保存先を選びます。")
      }
      Step::DatabaseValue => (
        "PostgreSQL の接続 URL を渡す環境変数",
        "ここには変数名を入力します。接続 URL は権威サーバーの起動環境に設定します。",
      ),
      Step::TlsMode => (
        "サーバー間の相互 TLS",
        "Authority と Content の間で使う証明書と鍵の準備方法を選びます。",
      ),
      Step::HttpsMode => (
        "公開 HTTPS の証明書",
        "自動生成時は利用端末で public-ca.pem の信頼設定が必要です。",
      ),
      Step::TlsPath(field) => (
        field.spec().label,
        "PEM ファイルを指定します。相対パスの基準は各サービスの TOML の保存先です。",
      ),
      Step::Review => (
        "保存内容を確認",
        "Enter で設定を作成します。Esc で前の項目を編集できます。",
      ),
    };
    let (body, footer) = tui::draw_page(
      frame,
      "SousARC  /  設定ファイルを作成",
      title,
      hint,
      self.error.as_deref(),
    );
    let controls = match step {
      Step::Directory => {
        draw_input(frame, body, &self.directory);
        "Enter 次へ   Ctrl+U 入力を消去   Esc 戻る"
      }
      Step::Database => {
        self.database.draw(frame, body);
        "↑ ↓ 選択   Enter 次へ   Esc 戻る"
      }
      Step::DatabaseValue => {
        if self.visible_database_env().is_some() {
          draw_input(frame, body, &self.database_env);
        } else {
          frame.render_widget(
            Paragraph::new(display::HIDDEN),
            body,
          );
        }
        "Enter 次へ   Ctrl+U 入力を消去   Esc 戻る"
      }
      Step::HttpsMode => {
        self.https.draw(frame, body);
        "↑ ↓ 選択   Enter 次へ   Esc 戻る"
      }
      Step::TlsMode => {
        self.certificates.draw(frame, body);
        "↑ ↓ 選択   Enter 次へ   Esc 戻る"
      }
      Step::TlsPath(field) => {
        draw_input(frame, body, &self.tls_paths[&field]);
        "Enter 次へ   Ctrl+U 入力を消去   Esc 戻る"
      }
      Step::Review => {
        let db = self.database.label();
        let tls = self.certificates.label();
        let https = self.https.label();
        let mut summary = format!(
          "出力先  {}\n保存先  {db}\n相互 TLS     {tls}\n公開 HTTPS  {https}",
          display::label(self.directory.value())
        );
        if self.database.selected() == Database::Postgres {
          summary.push_str(&format!(
            "\n環境変数  {}",
            self
              .visible_database_env()
              .unwrap_or(display::HIDDEN)
          ));
        }
        frame.render_widget(
          Paragraph::new(summary).wrap(Wrap { trim: false }),
          body,
        );
        "Enter 保存   Esc 戻る"
      }
    };
    tui::draw_controls(frame, footer, controls);
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use anyhow::Context;
  use ratatui::{
    Terminal, backend::TestBackend,
    crossterm::event::KeyModifiers,
  };

  fn screen(wizard: &Wizard) -> String {
    let mut terminal =
      Terminal::new(TestBackend::new(120, 18)).unwrap();
    terminal.draw(|frame| wizard.draw(frame)).unwrap();
    terminal
      .backend()
      .buffer()
      .content()
      .iter()
      .map(|cell| cell.symbol())
      .collect::<String>()
      .replace(' ', "")
  }

  fn press(wizard: &mut Wizard, code: KeyCode) {
    assert_eq!(
      wizard.key(KeyEvent::new(code, KeyModifiers::NONE)),
      Navigation::Continue
    );
  }

  fn clear(wizard: &mut Wizard) {
    wizard.key(KeyEvent::new(
      KeyCode::Char('u'),
      KeyModifiers::CONTROL,
    ));
  }

  #[test]
  fn reordered_choices_keep_defaults_highlights_branches_and_review()
  -> Result<()> {
    let dest = tempfile::tempdir()?;
    let mut wizard =
      Wizard::new(dest.path().to_str().context("test path")?);
    wizard.database.rows_mut().reverse();
    wizard.certificates.rows_mut().reverse();
    press(&mut wizard, KeyCode::Enter);
    assert!(screen(&wizard).contains("›Fjall"));
    press(&mut wizard, KeyCode::Enter);
    assert_eq!(wizard.step(), Step::TlsMode);
    assert!(screen(&wizard).contains("›既存のPEM"));
    press(&mut wizard, KeyCode::Esc);
    press(&mut wizard, KeyCode::Up);
    assert!(screen(&wizard).contains("›PostgreSQL"));
    press(&mut wizard, KeyCode::Enter);
    assert_eq!(wizard.step(), Step::DatabaseValue);
    press(&mut wizard, KeyCode::Enter);
    press(&mut wizard, KeyCode::Up);
    assert!(screen(&wizard).contains("›localhost"));
    press(&mut wizard, KeyCode::Enter);
    assert_eq!(wizard.step(), Step::HttpsMode);
    assert!(screen(&wizard).contains("›既存のPEM"));
    press(&mut wizard, KeyCode::Down);
    press(&mut wizard, KeyCode::Enter);
    assert_eq!(wizard.step(), Step::Review);
    let review = screen(&wizard);
    assert!(review.contains("保存先PostgreSQL"));
    assert!(review.contains(DEFAULT_DB_ENV));
    assert!(review.contains("TLSlocalhost"));
    assert!(review.contains("HTTPSlocalhost"));
    press(&mut wizard, KeyCode::Esc);
    press(&mut wizard, KeyCode::Esc);
    wizard
      .certificates
      .rows_mut()
      .retain(|row| row.0 != Certificates::Generate);
    assert!(screen(&wizard).contains("›既存のPEM"));
    press(&mut wizard, KeyCode::Enter);
    press(&mut wizard, KeyCode::Enter);
    assert_eq!(
      wizard.step(),
      Step::TlsPath(TlsField::AuthorityCert)
    );
    Ok(())
  }

  #[test]
  fn tls_edits_follow_field_ids_in_reverse_prompt_order()
  -> Result<()> {
    let mut wizard = Wizard::new("demo");
    wizard.tls_order.reverse();
    wizard.history.push(Step::TlsMode);
    press(&mut wizard, KeyCode::Enter);
    press(&mut wizard, KeyCode::Enter);
    for field in TLS_FIELDS.into_iter().rev() {
      let spec = field.spec();
      assert_eq!(wizard.step(), Step::TlsPath(field));
      let page = screen(&wizard);
      assert!(page.contains(&spec.label.replace(' ', "")));
      assert!(page.contains(spec.default));
      clear(&mut wizard);
      wizard.paste(&format!("demo/{field:?}.pem"));
      press(&mut wizard, KeyCode::Enter);
    }
    assert_eq!(wizard.step(), Step::Review);
    press(&mut wizard, KeyCode::Esc);
    assert_eq!(
      wizard.step(),
      Step::TlsPath(TlsField::AuthorityCert)
    );
    assert!(screen(&wizard).contains("demo/AuthorityCert.pem"));

    let (mut authority, mut content) = config::tables()?;
    wizard.apply(&mut authority, &mut content)?;
    for field in TLS_FIELDS {
      let spec = field.spec();
      let table = match spec.role {
        sousarc_layout::Role::Authority => &authority,
        sousarc_layout::Role::Content => &content,
      };
      assert_eq!(
        table[spec.role.name()][spec.key],
        Value::String(format!("demo/{field:?}.pem"))
      );
    }
    Ok(())
  }

  #[test]
  fn tls_input_masks_partial_urls_and_rejects_credentials() {
    let mut wizard = Wizard::new("demo");
    wizard.history.push(Step::TlsMode);
    press(&mut wizard, KeyCode::Enter);
    press(&mut wizard, KeyCode::Enter);
    let step = wizard.step();
    clear(&mut wizard);
    for ch in "demo://user:FAKE_AUTH".chars() {
      press(&mut wizard, KeyCode::Char(ch));
      assert!(!screen(&wizard).contains("FAKE"));
    }
    press(&mut wizard, KeyCode::Enter);
    assert_eq!(wizard.step(), step);
    assert!(wizard.error.is_some());
    for ch in "@example.test/k.pem".chars() {
      press(&mut wizard, KeyCode::Char(ch));
    }
    press(&mut wizard, KeyCode::Enter);
    assert_eq!(wizard.step(), step);
    assert!(!screen(&wizard).contains("FAKE"));
    clear(&mut wizard);
    wizard.paste("証明書/demo.pem");
    press(&mut wizard, KeyCode::Enter);
    assert_ne!(wizard.step(), step);
  }

  #[test]
  fn unsafe_environment_input_never_reaches_the_screen_or_storage()
  -> Result<()> {
    let mut wizard = Wizard::new("demo");
    wizard.database.move_cursor(KeyCode::Down);
    wizard.history.push(Step::DatabaseValue);
    for text in [
      "postgresql://demo:FAKE_TOKEN@db.invalid/demo",
      "https://FAKE_HOST.invalid",
      "-----BEGIN PRIVATE KEY-----FAKE_BODY",
      "name=FAKE_VALUE",
      "name\x1b[31mFAKE_COLOR",
      "line\nFAKE_LINE",
    ] {
      wizard.paste(text);
      assert_eq!(wizard.database_env.value(), DEFAULT_DB_ENV);
      assert!(wizard.error.is_some());
      assert!(!screen(&wizard).contains("FAKE"));
    }
    clear(&mut wizard);
    for text in [
      "postgresql://demo:FAKE_TOKEN@db.invalid/demo",
      "-----BEGIN PRIVATE KEY-----FAKE_BODY",
    ] {
      for ch in text.chars() {
        press(&mut wizard, KeyCode::Char(ch));
      }
      assert!(!wizard.database_env.value().contains("FAKE"));
      assert!(!screen(&wizard).contains("FAKE"));
      press(&mut wizard, KeyCode::Enter);
      assert_eq!(wizard.step(), Step::DatabaseValue);
      clear(&mut wizard);
    }
    wizard.paste("DEMO_DB_\r\n");
    press(&mut wizard, KeyCode::Char('2'));
    press(&mut wizard, KeyCode::Enter);
    assert_eq!(wizard.step(), Step::TlsMode);
    press(&mut wizard, KeyCode::Down);
    press(&mut wizard, KeyCode::Enter);
    assert_eq!(wizard.step(), Step::HttpsMode);
    press(&mut wizard, KeyCode::Down);
    press(&mut wizard, KeyCode::Enter);
    let review = screen(&wizard);
    assert!(review.contains("DEMO_DB_2"));
    assert!(!review.contains("FAKE"));
    let (mut authority, mut content) = config::tables()?;
    wizard.apply(&mut authority, &mut content)?;
    assert_eq!(
      authority["storage"]["url_env"].as_str(),
      Some("DEMO_DB_2")
    );

    // Both render paths must also guard a value already in the draft.
    wizard.database_env =
      Input::from("https://FAKE_HOST.invalid");
    assert!(!screen(&wizard).contains("FAKE"));
    wizard.history.push(Step::DatabaseValue);
    assert!(!screen(&wizard).contains("FAKE"));
    Ok(())
  }

  #[test]
  fn a_failed_save_can_be_retried_without_changing_the_draft()
  -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let occupied = scratch.path().join("occupied");
    let existing = sousarc_layout::Layout::new(
      &occupied,
      sousarc_layout::Role::Authority,
    )
    .config();
    std::fs::create_dir_all(existing.parent().unwrap())?;
    std::fs::write(&existing, "preserve me")?;

    let mut form = ConfigForm::new(
      scratch.path(),
      occupied.to_str().context("test path")?,
    )?;
    let defaults = form.authority.clone();
    form.wizard.database.move_cursor(KeyCode::Down);
    form.wizard.database_env =
      Input::new("EDITED_DB_URL".into());
    form.wizard.tls_paths.insert(
      TlsField::AuthorityCert,
      Input::from("edited.pem"),
    );

    let error = form.save().unwrap_err();
    assert!(!error.is::<crate::RollbackFailed>());
    assert_eq!(
      std::fs::read_to_string(existing)?,
      "preserve me"
    );
    assert_eq!(form.authority, defaults);

    let available = scratch.path().join("available");
    form.wizard.directory = Input::new(
      available.to_str().context("test path")?.into(),
    );
    form.save()?;
    let authority: Table =
      toml::from_str(&std::fs::read_to_string(
        sousarc_layout::Layout::new(
          &available,
          sousarc_layout::Role::Authority,
        )
        .config(),
      )?)?;
    assert_eq!(
      authority["storage"]["url_env"].as_str(),
      Some("EDITED_DB_URL")
    );
    assert_eq!(
      authority["authority"]["cert"].as_str(),
      Some("edited.pem")
    );
    Ok(())
  }

  #[test]
  fn revisiting_steps_preserves_input_and_saves_only_the_selected_branches()
  -> Result<()> {
    let dest = tempfile::tempdir()?;
    let mut wizard =
      Wizard::new(dest.path().to_str().context("test path")?);
    let enter =
      KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    let esc = KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
    let down = KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
    let up = KeyEvent::new(KeyCode::Up, KeyModifiers::NONE);
    let clear =
      KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL);
    assert_eq!(wizard.key(enter), Navigation::Continue);
    wizard.key(down);
    wizard.key(enter);
    wizard.key(clear);
    wizard.paste("CUSTOM_DB_URL");
    wizard.key(enter);
    assert_eq!(wizard.step(), Step::TlsMode);

    wizard.key(esc);
    assert_eq!(wizard.database_env.value(), "CUSTOM_DB_URL");
    wizard.key(esc);
    wizard.key(up);
    wizard.key(enter);
    assert_eq!(wizard.step(), Step::TlsMode);
    assert_eq!(wizard.database_env.value(), "CUSTOM_DB_URL");
    wizard.key(enter);
    assert_eq!(wizard.step(), Step::HttpsMode);
    wizard.key(enter);

    assert_eq!(
      wizard.step(),
      Step::TlsPath(TlsField::AuthorityCert)
    );
    wizard.key(clear);
    wizard.paste("outside/authority.pem");
    wizard.key(enter);
    wizard.key(esc);
    assert_eq!(
      wizard.tls_paths[&TlsField::AuthorityCert].value(),
      "outside/authority.pem"
    );
    wizard.key(esc);
    assert_eq!(wizard.step(), Step::HttpsMode);
    wizard.key(esc);
    assert_eq!(wizard.step(), Step::TlsMode);
    wizard.key(down);
    wizard.key(enter);
    wizard.key(down);
    wizard.key(enter);
    assert_eq!(wizard.step(), Step::Review);
    assert_eq!(wizard.key(enter), Navigation::Save);

    let mut authority: Table = toml::from_str(
      "[authority]\ncert = 'tls/authority.pem'",
    )?;
    let mut content = Table::new();
    wizard.apply(&mut authority, &mut content)?;
    assert!(authority["storage"].get("url_env").is_none());
    assert!(authority["storage"].get("path").is_none());
    assert_eq!(
      authority["storage"]["driver"].as_str(),
      Some("fjall")
    );
    assert_eq!(
      authority["authority"]["cert"].as_str(),
      Some("tls/authority.pem")
    );
    Ok(())
  }
}
