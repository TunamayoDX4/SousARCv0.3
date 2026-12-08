use crate::config::{
  self, Certificates, DEFAULT_DB_ENV, Database, TLS_FIELDS,
};
use crate::tui::{self, View, draw_choices, draw_input};
use anyhow::{Context, Result};
use ratatui::{
  Frame,
  crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind},
  widgets::{Paragraph, Wrap},
};
use std::path::Path;
use toml::{Table, Value};
use tui_input::Input;

const DATABASES: [&str; 2] =
  ["Fjall（ローカルディレクトリ）", "PostgreSQL"];
const TLS_MODES: [&str; 2] = [
  "既存の PEM ファイルを使う",
  "localhost 用の証明書を certs/ に生成する",
];

pub(crate) struct ConfigForm {
  wizard: Wizard,
  authority: Table,
  content: Table,
}

impl ConfigForm {
  pub(crate) fn new(root: &Path, dir: &str) -> Result<Self> {
    let (mut authority, mut content) = config::tables(root)?;
    let mut tls_paths = Vec::with_capacity(TLS_FIELDS.len());
    for (section, key, _) in TLS_FIELDS {
      let path = config::tls_path_mut(
        &mut authority,
        &mut content,
        section,
        key,
      )?
      .as_str()
      .with_context(|| {
        format!("Expected a TLS path for {section}.{key}")
      })?;
      tls_paths.push(Input::new(path.to_owned()));
    }
    Ok(Self {
      wizard: Wizard::new(dir, tls_paths),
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
      self.wizard.certificates,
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
  TlsPath(usize),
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
  database: Database,
  fjall_path: Input,
  database_env: Input,
  certificates: Certificates,
  tls_paths: Vec<Input>,
  error: Option<String>,
}

impl Wizard {
  fn new(dir: &str, tls_paths: Vec<Input>) -> Self {
    Self {
      history: vec![Step::Directory],
      directory: Input::new(dir.to_owned()),
      database: Database::Fjall,
      fjall_path: Input::new("data".into()),
      database_env: Input::new(DEFAULT_DB_ENV.into()),
      certificates: Certificates::Existing,
      tls_paths,
      error: None,
    }
  }

  fn step(&self) -> Step {
    *self
      .history
      .last()
      .expect("the wizard starts at Directory")
  }

  fn advance(&mut self) -> Navigation {
    let next = match self.step() {
      Step::Directory => {
        if self.directory.value().is_empty() {
          return self
            .invalid("設定の出力先を入力してください。");
        }
        if let Err(error) = config::check_output_paths(
          Path::new(self.directory.value()),
        ) {
          return self.invalid(error.to_string());
        }
        Step::Database
      }
      Step::Database => Step::DatabaseValue,
      Step::DatabaseValue => {
        if self.database == Database::Fjall
          && self.fjall_path.value().is_empty()
        {
          return self
            .invalid("Fjall の保存先を入力してください。");
        }
        if self.database == Database::Postgres
          && !config::valid_env_name(self.database_env.value())
        {
          return self.invalid("変数名は英字か _ で始め、英数字と _ を使ってください。");
        }
        Step::TlsMode
      }
      Step::TlsMode
        if self.certificates == Certificates::Existing =>
      {
        Step::TlsPath(0)
      }
      Step::TlsMode => Step::Review,
      Step::TlsPath(index) => {
        let path = self.tls_paths[index].value();
        if path.is_empty()
          || path.trim_start().starts_with("-----BEGIN ")
        {
          return self
            .invalid("PEM ファイルのパスを入力してください。");
        }
        if index + 1 == self.tls_paths.len() {
          Step::Review
        } else {
          Step::TlsPath(index + 1)
        }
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
    let Some(input) = self.input_mut() else {
      match (self.step(), key.code) {
        (Step::Database, KeyCode::Up) => {
          self.database = Database::Fjall
        }
        (Step::Database, KeyCode::Down) => {
          self.database = Database::Postgres
        }
        (Step::TlsMode, KeyCode::Up) => {
          self.certificates = Certificates::Existing
        }
        (Step::TlsMode, KeyCode::Down) => {
          self.certificates = Certificates::Generate
        }
        _ => {}
      }
      return Navigation::Continue;
    };
    if tui::edit(input, key) {
      self.error = None;
    }
    Navigation::Continue
  }

  fn input_mut(&mut self) -> Option<&mut Input> {
    match self.step() {
      Step::Directory => Some(&mut self.directory),
      Step::DatabaseValue
        if self.database == Database::Fjall =>
      {
        Some(&mut self.fjall_path)
      }
      Step::DatabaseValue => Some(&mut self.database_env),
      Step::TlsPath(index) => Some(&mut self.tls_paths[index]),
      _ => None,
    }
  }

  fn paste(&mut self, text: &str) {
    let Some(input) = self.input_mut() else {
      return;
    };
    if tui::paste(input, text) {
      self.error = None;
    } else {
      self.invalid("ファイルのパスや環境変数名を 1 行で貼り付けてください。");
    }
  }

  fn database_value(&self) -> &Input {
    match self.database {
      Database::Fjall => &self.fjall_path,
      Database::Postgres => &self.database_env,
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
        .table(self.database_value().value().to_owned()),
    );
    if self.certificates == Certificates::Existing {
      for ((section, key, _), path) in
        TLS_FIELDS.into_iter().zip(&self.tls_paths)
      {
        *config::tls_path_mut(
          authority, content, section, key,
        )? = Value::String(path.value().to_owned());
      }
    }
    Ok(())
  }

  fn draw(&self, frame: &mut Frame<'_>) {
    let step = self.step();
    let (title, hint) = match step {
      Step::Directory => (
        "設定の出力先",
        "authority.toml と content.toml の保存先を指定します。",
      ),
      Step::Database => {
        ("データベース", "権威サーバーの保存先を選びます。")
      }
      Step::DatabaseValue
        if self.database == Database::Fjall =>
      {
        (
          "Fjall のデータディレクトリ",
          "相対パスの基準は authority.toml の保存先です。",
        )
      }
      Step::DatabaseValue => (
        "PostgreSQL の接続 URL を渡す環境変数",
        "ここには変数名を入力します。接続 URL は権威サーバーの起動環境に設定します。",
      ),
      Step::TlsMode => (
        "TLS 証明書と秘密鍵",
        "既存の PEM ファイルを指定する方法と、開発用に生成する方法を選べます。",
      ),
      Step::TlsPath(index) => (
        TLS_FIELDS[index].2,
        "PEM ファイルを指定します。相対パスの基準は設定の出力先です。",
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
        draw_choices(
          frame,
          body,
          &DATABASES,
          usize::from(self.database == Database::Postgres),
        );
        "↑ ↓ 選択   Enter 次へ   Esc 戻る"
      }
      Step::DatabaseValue => {
        draw_input(frame, body, self.database_value());
        "Enter 次へ   Ctrl+U 入力を消去   Esc 戻る"
      }
      Step::TlsMode => {
        draw_choices(
          frame,
          body,
          &TLS_MODES,
          usize::from(
            self.certificates == Certificates::Generate,
          ),
        );
        "↑ ↓ 選択   Enter 次へ   Esc 戻る"
      }
      Step::TlsPath(index) => {
        draw_input(frame, body, &self.tls_paths[index]);
        "Enter 次へ   Ctrl+U 入力を消去   Esc 戻る"
      }
      Step::Review => {
        let db = DATABASES
          [usize::from(self.database == Database::Postgres)];
        let tls = TLS_MODES[usize::from(
          self.certificates == Certificates::Generate,
        )];
        let summary = format!(
          "出力先  {}\n保存先  {db}\n入力値  {}\nTLS     {tls}",
          self.directory.value(),
          self.database_value().value()
        );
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
  use ratatui::crossterm::event::KeyModifiers;

  #[test]
  fn a_failed_save_can_be_retried_without_changing_the_draft()
  -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let occupied = scratch.path().join("occupied");
    std::fs::create_dir(&occupied)?;
    let existing = occupied.join("authority.toml");
    std::fs::write(&existing, "preserve me")?;

    let mut form = ConfigForm::new(
      scratch.path(),
      occupied.to_str().context("test path")?,
    )?;
    let defaults = form.authority.clone();
    form.wizard.fjall_path = Input::new("edited data".into());
    form.wizard.tls_paths[0] = Input::new("edited.pem".into());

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
        available.join("authority.toml"),
      )?)?;
    assert_eq!(
      authority["storage"]["path"].as_str(),
      Some("edited data")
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
    let mut wizard = Wizard::new(
      dest.path().to_str().context("test path")?,
      vec![
        Input::new("certs/authority.pem".into());
        TLS_FIELDS.len()
      ],
    );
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
    assert_eq!(
      wizard.database_value().value(),
      "CUSTOM_DB_URL"
    );
    wizard.key(esc);
    wizard.key(up);
    wizard.key(enter);
    assert_eq!(wizard.database_value().value(), "data");
    wizard.key(clear);
    wizard.paste("文書 データ");
    wizard.key(enter);
    wizard.key(enter);

    assert_eq!(wizard.step(), Step::TlsPath(0));
    wizard.key(clear);
    wizard.paste("outside/authority.pem");
    wizard.key(enter);
    wizard.key(esc);
    assert_eq!(
      wizard.tls_paths[0].value(),
      "outside/authority.pem"
    );
    wizard.key(esc);
    wizard.key(down);
    wizard.key(enter);
    assert_eq!(wizard.step(), Step::Review);
    assert_eq!(wizard.key(enter), Navigation::Save);

    let mut authority: Table = toml::from_str(
      "[authority]\ncert = 'certs/authority.pem'",
    )?;
    let mut content = Table::new();
    wizard.apply(&mut authority, &mut content)?;
    assert!(authority["storage"].get("url_env").is_none());
    assert_eq!(
      authority["storage"]["path"].as_str(),
      Some("文書 データ")
    );
    assert_eq!(
      authority["authority"]["cert"].as_str(),
      Some("certs/authority.pem")
    );
    Ok(())
  }
}
