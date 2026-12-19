use crate::{
  Cli, Component, Options, PreviewAction, Target, Task, config,
  execute,
  interactive::{
    BUILD_TARGETS, TARGETS, deployment_targets, profiles,
    summary,
  },
  system_destination,
  tui::{self, View},
  wizard::{ConfigForm, Navigation},
};
use anyhow::{Result, ensure};
use clap::CommandFactory;
use ratatui::{
  Frame,
  crossterm::event::{Event, KeyCode, KeyEventKind},
  text::Line,
  widgets::{Paragraph, Wrap},
};
use std::{collections::HashMap, path::Path};
use tui_input::Input;

pub(crate) fn run(root: &Path) -> Result<()> {
  let mut menu = Menu::new(root);
  tui::run_job(&mut menu, |menu, action| match action {
    Selected::Task(task) => execute(root, task),
    Selected::SaveConfig => menu
      .config
      .as_ref()
      .expect("active configuration")
      .save()
      .map(|()| tui::Flow::Done),
    Selected::Cancel => Ok(tui::Flow::Done),
  })
}

enum Selected {
  Cancel,
  Task(Task),
  SaveConfig,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Job {
  Build(Component, bool),
  Deploy {
    update: bool,
    target: Option<Target>,
    release: bool,
  },
  Bundle {
    update: bool,
  },
  Prepare(Target, bool),
  Verify,
  Certs,
  TestWasm,
  Preview(PreviewAction),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Field {
  BuildDir,
  DeployDir(bool),
  BundleDir(bool),
  Digest(bool),
  PrepareDir,
  VerifyDir,
  CertDir,
}

impl Field {
  fn title(self) -> &'static str {
    match self {
      Self::BuildDir => "開発用配備ルート",
      Self::DeployDir(_) => "配備ルート",
      Self::BundleDir(_) => "準備物のディレクトリ",
      Self::Digest(_) => "準備物の SHA-256",
      Self::PrepareDir => "準備物の出力先",
      Self::VerifyDir => "検証する配備ルート",
      Self::CertDir => "開発用証明書の出力先",
    }
  }

  fn hint(self) -> &'static str {
    match self {
      Self::BuildDir => {
        "空欄で .sousarc/dev を使用します。別の開発用ルートも指定できます。"
      }
      Self::DeployDir(false) => {
        "本番用の配備先を指定します。別サービスの追加もできます。/ には管理者権限と準備物が必要です。"
      }
      Self::DeployDir(true) => {
        "更新する配備ルートを指定します。/ には管理者権限と準備物が必要です。"
      }
      Self::BundleDir(_) => {
        "prepare で準備した成果物のディレクトリを指定します。"
      }
      Self::Digest(_) => {
        "prepare が表示した SHA-256 を指定すると準備物を照合します。空欄で省略できます。"
      }
      Self::PrepareDir => {
        "システム用の成果物を保存する新規ディレクトリを指定します。"
      }
      Self::VerifyDir => "検証する配備ルートを指定します。",
      Self::CertDir => {
        "localhost 用の証明書と秘密鍵を保存するディレクトリを指定します。"
      }
    }
  }

  fn optional(self) -> bool {
    matches!(self, Self::BuildDir | Self::Digest(_))
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Page {
  Home,
  Delivery,
  Verify,
  Manage,
  BuildTarget,
  BuildProfile(Component),
  DeployTarget(bool),
  DeployProfile(bool, Option<Target>),
  PrepareTarget,
  PrepareProfile(Target),
  Input(Field, Job),
  DeployDir(bool),
  BundleDir(bool),
  Preview,
  Config,
  Review(Job),
  Help,
}

impl Page {
  fn choices(self) -> Vec<(&'static str, Self)> {
    use Page::*;
    match self {
      Home => vec![
        ("ビルド・デプロイ", Delivery),
        ("検証", Verify),
        ("管理", Manage),
        ("コマンドと引数の一覧", Help),
      ],
      Delivery => vec![
        ("開発用ビルド", BuildTarget),
        ("新規展開・サービス追加", DeployDir(false)),
        ("配備済みサービスの更新", DeployDir(true)),
        ("システム用の成果物を準備", PrepareTarget),
      ],
      Verify => vec![
        ("SSDF の WASM 往復試験", Review(Job::TestWasm)),
        ("配備の検証", Input(Field::VerifyDir, Job::Verify)),
      ],
      Manage => {
        let mut items = vec![
          ("設定ファイルを作成", Config),
          (
            "開発用証明書を生成",
            Input(Field::CertDir, Job::Certs),
          ),
        ];
        if cfg!(target_os = "linux") {
          items.push(("systemd プレビューを管理", Preview));
        }
        items
      }
      BuildTarget => BUILD_TARGETS
        .map(|(label, component)| {
          (label, BuildProfile(component))
        })
        .into(),
      BuildProfile(component) => profiles(false)
        .map(|(label, release)| {
          (
            label,
            Input(
              Field::BuildDir,
              Job::Build(component, release),
            ),
          )
        })
        .into(),
      DeployTarget(update) => deployment_targets(update)
        .into_iter()
        .map(|(label, target)| {
          (label, DeployProfile(update, target))
        })
        .collect(),
      DeployProfile(update, target) => profiles(update)
        .map(|(label, release)| {
          (
            label,
            Review(Job::Deploy {
              update,
              target,
              release,
            }),
          )
        })
        .into(),
      PrepareTarget => TARGETS
        .map(|(label, target)| (label, PrepareProfile(target)))
        .into(),
      PrepareProfile(target) => profiles(false)
        .map(|(label, release)| {
          (
            label,
            Input(
              Field::PrepareDir,
              Job::Prepare(target, release),
            ),
          )
        })
        .into(),
      Preview => [
        ("状態を確認", PreviewAction::Status),
        ("起動", PreviewAction::Start),
        ("停止", PreviewAction::Stop),
        ("再起動", PreviewAction::Restart),
        ("ビルドして更新", PreviewAction::Deploy),
      ]
      .map(|(label, action)| {
        (label, Review(Job::Preview(action)))
      })
      .into(),
      _ => Vec::new(),
    }
  }

  fn field(self) -> Option<Field> {
    match self {
      Self::Input(field, _) => Some(field),
      Self::DeployDir(update) => Some(Field::DeployDir(update)),
      Self::BundleDir(update) => Some(Field::BundleDir(update)),
      _ => None,
    }
  }

  fn title(self) -> &'static str {
    match self {
      Self::Home => "作業メニュー",
      Self::Delivery => "ビルド・デプロイ",
      Self::Verify => "検証",
      Self::Manage => "管理",
      Self::BuildTarget
      | Self::DeployTarget(_)
      | Self::PrepareTarget => "対象を選択",
      Self::BuildProfile(_)
      | Self::DeployProfile(..)
      | Self::PrepareProfile(_) => "ビルドプロファイル",
      Self::Input(field, _) => field.title(),
      Self::DeployDir(update) => {
        Field::DeployDir(update).title()
      }
      Self::BundleDir(update) => {
        Field::BundleDir(update).title()
      }
      Self::Preview => "systemd プレビュー",
      Self::Config => "設定ファイルを作成",
      Self::Review(_) => "実行内容を確認",
      Self::Help => "コマンドと引数の一覧",
    }
  }
}

struct Menu<'a> {
  root: &'a Path,
  history: Vec<Page>,
  cursors: HashMap<Page, usize>,
  inputs: HashMap<Field, Input>,
  config: Option<ConfigForm>,
  help: String,
  help_scroll: usize,
  error: Option<String>,
}

impl<'a> Menu<'a> {
  fn new(root: &'a Path) -> Self {
    Self {
      root,
      history: vec![Page::Home],
      cursors: HashMap::new(),
      inputs: HashMap::new(),
      config: None,
      help: Cli::command().render_long_help().to_string(),
      help_scroll: 0,
      error: None,
    }
  }

  fn page(&self) -> Page {
    *self.history.last().expect("home screen")
  }

  fn cursor(&self) -> usize {
    self
      .cursors
      .get(&self.page())
      .copied()
      .unwrap_or_default()
  }

  fn input(&mut self) -> Option<&mut Input> {
    let field = self.page().field()?;
    Some(self.inputs.entry(field).or_default())
  }

  fn value(&self, field: Field) -> &str {
    self
      .inputs
      .get(&field)
      .map(Input::value)
      .unwrap_or_default()
  }

  fn deployment_task(
    &self,
    update: bool,
    target: Option<Target>,
    release: bool,
    bundle: bool,
  ) -> Task {
    let digest = self.value(Field::Digest(update));
    let options = Options {
      target,
      release,
      dest: self.value(Field::DeployDir(update)).into(),
      from: bundle
        .then(|| self.value(Field::BundleDir(update)).into()),
      sha256: (bundle && !digest.is_empty())
        .then(|| digest.to_owned()),
    };
    if update {
      Task::Update(options)
    } else {
      Task::Deploy {
        debug: options.from.is_none() && !options.release,
        options,
      }
    }
  }

  fn task(&self, job: Job) -> Task {
    match job {
      Job::Build(component, release) => {
        let dest = self.value(Field::BuildDir);
        Task::DevBuild {
          component,
          release,
          dest: (!dest.is_empty()).then(|| dest.into()),
        }
      }
      Job::Deploy {
        update,
        target,
        release,
      } => self.deployment_task(update, target, release, false),
      Job::Bundle { update } => {
        self.deployment_task(update, None, false, true)
      }
      Job::Prepare(target, release) => Task::Prepare {
        target,
        release,
        out: self.value(Field::PrepareDir).into(),
      },
      Job::Verify => Task::Verify {
        dest: self.value(Field::VerifyDir).into(),
      },
      Job::Certs => Task::DevCerts {
        dir: self.value(Field::CertDir).into(),
      },
      Job::TestWasm => Task::TestWasm,
      Job::Preview(action) => Task::Preview { action },
    }
  }

  fn summary(&self, job: Job) -> String {
    summary(self.root, &self.task(job))
  }

  fn advance(&mut self) -> Result<Option<Selected>> {
    use Page::*;
    if let Some(field) = self.page().field() {
      ensure!(
        field.optional() || !self.value(field).is_empty(),
        "ディレクトリのパスを入力してください。"
      );
    }
    let next = match self.page() {
      DeployDir(update) => {
        if system_destination(Path::new(
          self.value(Field::DeployDir(update)),
        )) {
          BundleDir(update)
        } else {
          DeployTarget(update)
        }
      }
      BundleDir(update) => {
        Input(Field::Digest(update), Job::Bundle { update })
      }
      Input(_, job) => Review(job),
      Review(job) => {
        return Ok(Some(Selected::Task(self.task(job))));
      }
      Help => {
        self.history.pop();
        return Ok(None);
      }
      page => page.choices()[self.cursor()].1,
    };
    if next == Config && self.config.is_none() {
      self.config =
        Some(ConfigForm::new(self.root, config::DEFAULT_DIR)?);
    }
    self.history.push(next);
    self.error = None;
    Ok(None)
  }
}

impl View for Menu<'_> {
  type Output = Selected;

  fn event(&mut self, event: Event) -> Option<Self::Output> {
    let page = self.page();
    if page == Page::Config {
      match self
        .config
        .as_mut()
        .expect("active configuration")
        .event(event)?
      {
        Navigation::Save => {
          return Some(Selected::SaveConfig);
        }
        Navigation::Cancel => return Some(Selected::Cancel),
        Navigation::Back => {
          self.history.pop();
        }
        Navigation::Continue => {}
      }
      return None;
    }
    match event {
      Event::Key(key) if key.kind != KeyEventKind::Release => {
        match key.code {
          KeyCode::Char('c' | 'C') if tui::control(key) => {
            return Some(Selected::Cancel);
          }
          KeyCode::Esc if key.kind == KeyEventKind::Press => {
            if self.history.len() == 1 {
              return Some(Selected::Cancel);
            }
            self.history.pop();
            self.error = None;
          }
          KeyCode::Enter if key.kind == KeyEventKind::Press => {
            match self.advance() {
              Ok(Some(task)) => return Some(task),
              Ok(None) => {}
              Err(err) => self.error = Some(err.to_string()),
            }
          }
          KeyCode::Up | KeyCode::Down if page == Page::Help => {
            self.help_scroll = if key.code == KeyCode::Up {
              self.help_scroll.saturating_sub(1)
            } else {
              self.help_scroll.saturating_add(1).min(
                self.help.lines().count().saturating_sub(1),
              )
            };
          }
          KeyCode::Up | KeyCode::Down => {
            let last = page.choices().len().saturating_sub(1);
            let cursor = self.cursors.entry(page).or_default();
            *cursor = if key.code == KeyCode::Up {
              cursor.saturating_sub(1)
            } else {
              (*cursor + 1).min(last)
            };
          }
          _ => {
            if let Some(input) = self.input()
              && tui::edit(input, key)
            {
              self.error = None;
            }
          }
        }
      }
      Event::Paste(text) => {
        if let Some(input) = self.input() {
          self.error = (!tui::paste(input, &text))
            .then(|| "値を 1 行で入力してください。".into());
        }
      }
      _ => {}
    }
    None
  }

  fn draw(&self, frame: &mut Frame<'_>) {
    let page = self.page();
    if page == Page::Config {
      self
        .config
        .as_ref()
        .expect("active configuration")
        .draw(frame);
      return;
    }
    let category = self.history.get(1).filter(|p| {
      matches!(p, Page::Delivery | Page::Verify | Page::Manage)
    });
    let header = category.map_or_else(
      || "SousARC  /  xtask".into(),
      |p| format!("SousARC  /  xtask  /  {}", p.title()),
    );
    let hint = if let Some(field) = page.field() {
      field.hint()
    } else if page == Page::Home {
      "引数一覧は cargo xtask help、ビルドの詳細は cargo xtask help build で確認できます。"
    } else {
      ""
    };
    let (body, footer) = tui::draw_page(
      frame,
      &header,
      page.title(),
      hint,
      self.error.as_deref(),
    );
    let controls = match page {
      page if page.field().is_some() => {
        let empty = Input::default();
        let input = self
          .inputs
          .get(&page.field().unwrap())
          .unwrap_or(&empty);
        tui::draw_input(frame, body, input);
        "Enter 次へ   Ctrl+U 入力を消去   Esc 戻る"
      }
      Page::Review(job) => {
        frame.render_widget(
          Paragraph::new(self.summary(job))
            .wrap(Wrap { trim: false }),
          body,
        );
        "Enter 実行   Esc 戻る"
      }
      Page::Help => {
        frame.render_widget(
          Paragraph::new(
            self
              .help
              .lines()
              .skip(self.help_scroll)
              .map(Line::from)
              .collect::<Vec<_>>(),
          )
          .wrap(Wrap { trim: false }),
          body,
        );
        "↑ ↓ スクロール   Esc 戻る"
      }
      _ => {
        let labels: Vec<_> = page
          .choices()
          .into_iter()
          .map(|(label, _)| label)
          .collect();
        tui::draw_choices(frame, body, &labels, self.cursor());
        if page == Page::Home {
          "↑ ↓ 選択   Enter 決定   Esc 終了"
        } else {
          "↑ ↓ 選択   Enter 決定   Esc 戻る"
        }
      }
    };
    tui::draw_controls(frame, footer, controls);
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use ratatui::crossterm::event::{
    KeyCode::{Char, Down, Enter, Esc, Up},
    KeyEvent, KeyModifiers,
  };

  fn press(
    menu: &mut Menu<'_>,
    key: KeyCode,
  ) -> Option<Selected> {
    menu
      .event(Event::Key(KeyEvent::new(key, KeyModifiers::NONE)))
  }

  fn navigate(menu: &mut Menu<'_>, keys: &[KeyCode]) {
    for key in keys {
      assert!(
        press(menu, *key).is_none(),
        "unexpected exit on {key:?}"
      );
    }
  }

  #[test]
  fn development_build_review_preserves_path_when_editing_target()
   {
    let dir = tempfile::tempdir().unwrap();
    let mut menu = Menu::new(dir.path());
    navigate(&mut menu, &[Enter, Enter, Enter, Down, Enter]);
    let path = dir.path().join("開発 ルート");
    menu.event(Event::Paste(path.to_str().unwrap().into()));
    navigate(
      &mut menu,
      &[Enter, Esc, Esc, Esc, Down, Down, Enter, Enter, Enter],
    );
    assert!(
      matches!(press(&mut menu, Enter), Some(Selected::Task(Task::DevBuild { component: Component::Content, release: false, dest: Some(output) })) if output == path)
    );
    navigate(
      &mut menu,
      &[Esc, Esc, Esc, Down, Down, Enter, Down, Enter, Enter],
    );
    assert!(
      matches!(press(&mut menu, Enter), Some(Selected::Task(Task::DevBuild { component: Component::Web, release: true, dest: Some(output) })) if output == path)
    );
  }

  #[test]
  fn update_reviews_defaults_and_keeps_destination_fields_separate()
   {
    let tmp = tempfile::tempdir().unwrap();
    let mut menu = Menu::new(tmp.path());
    menu
      .inputs
      .insert(Field::BuildDir, Input::new("build-only".into()));
    menu.inputs.insert(
      Field::DeployDir(false),
      Input::new("deploy-only".into()),
    );
    navigate(&mut menu, &[Enter, Down, Down, Enter]);
    let dest = tmp.path().join("配備 先");
    menu.event(Event::Paste(dest.to_str().unwrap().into()));
    navigate(&mut menu, &[Enter, Enter, Enter]);
    let job = Job::Deploy {
      update: true,
      target: None,
      release: false,
    };
    assert_eq!(menu.page(), Page::Review(job));
    let summary = menu.summary(job);
    assert!(summary.contains("既存のプロファイルを引き継ぐ"));
    assert!(summary.contains(dest.to_str().unwrap()));
    assert!(summary.contains("配置済みの全サービス"));
    assert!(
      matches!(press(&mut menu, Enter), Some(Selected::Task(Task::Update(Options { target: None, release: false, dest: path, from: None, sha256: None }))) if path == dest)
    );
    navigate(
      &mut menu,
      &[Esc, Esc, Down, Down, Down, Enter, Down, Enter],
    );
    assert!(
      matches!(press(&mut menu, Enter), Some(Selected::Task(Task::Update(Options { target: Some(Target::Content), release: true, dest: path, from: None, sha256: None }))) if path == dest)
    );
    assert_eq!(menu.value(Field::BuildDir), "build-only");
    assert_eq!(
      menu.value(Field::DeployDir(false)),
      "deploy-only"
    );
    assert!(!dest.exists());
    assert!(matches!(
      menu.event(Event::Key(KeyEvent::new(
        Char('c'),
        KeyModifiers::CONTROL
      ))),
      Some(Selected::Cancel)
    ));
  }

  #[test]
  fn install_allows_existing_root_for_another_service_and_requires_confirmation()
   {
    let tmp = tempfile::tempdir().unwrap();
    let mut menu = Menu::new(tmp.path());
    navigate(&mut menu, &[Enter, Down, Enter, Enter]);
    assert!(menu.error.is_some());
    menu
      .event(Event::Paste(tmp.path().to_str().unwrap().into()));
    navigate(&mut menu, &[Enter, Down, Enter, Down, Enter]);
    assert_eq!(
      menu.page(),
      Page::Review(Job::Deploy {
        update: false,
        target: Some(Target::Authority),
        release: true
      })
    );
    for kind in [KeyEventKind::Release, KeyEventKind::Repeat] {
      assert!(
        menu
          .event(Event::Key(KeyEvent::new_with_kind(
            Enter,
            KeyModifiers::NONE,
            kind
          )))
          .is_none()
      );
    }
    assert!(
      matches!(press(&mut menu, Enter), Some(Selected::Task(Task::Deploy { options: Options { target: Some(Target::Authority), release: true, dest, from: None, sha256: None }, .. })) if dest == tmp.path())
    );
  }

  #[test]
  fn prepare_and_verify_review_directory() {
    let mut menu = Menu::new(Path::new("workspace"));
    navigate(
      &mut menu,
      &[
        Enter, Down, Down, Down, Enter, Down, Down, Enter,
        Down, Enter,
      ],
    );
    menu.event(Event::Paste("準備 先".into()));
    navigate(&mut menu, &[Enter]);
    assert!(
      matches!(press(&mut menu, Enter), Some(Selected::Task(Task::Prepare { target: Target::Content, release: true, out })) if out == Path::new("準備 先"))
    );
    let mut menu = Menu::new(Path::new("workspace"));
    navigate(&mut menu, &[Down, Enter, Down, Enter, Enter]);
    assert!(menu.error.is_some());
    menu.event(Event::Paste("配備 先".into()));
    navigate(&mut menu, &[Enter]);
    assert!(
      matches!(press(&mut menu, Enter), Some(Selected::Task(Task::Verify { dest })) if dest == Path::new("配備 先"))
    );
  }

  #[cfg(unix)]
  #[test]
  fn system_install_review_uses_bundle_and_omits_stale_options_after_edit()
   {
    let mut menu = Menu::new(Path::new("workspace"));
    navigate(&mut menu, &[Enter, Down, Enter]);
    menu.event(Event::Paste("/".into()));
    navigate(&mut menu, &[Enter, Enter]);
    assert!(menu.error.is_some());
    menu.event(Event::Paste("準備 物".into()));
    navigate(&mut menu, &[Enter]);
    let digest = "a".repeat(64);
    menu.event(Event::Paste(digest.clone()));
    navigate(&mut menu, &[Enter]);
    assert!(
      matches!(press(&mut menu, Enter), Some(Selected::Task(Task::Deploy { options: Options { target: None, release: false, dest, from: Some(from), sha256: Some(sha256) }, .. })) if dest == Path::new("/") && from == Path::new("準備 物") && sha256 == digest)
    );
    navigate(&mut menu, &[Esc, Esc, Esc]);
    menu.event(Event::Key(KeyEvent::new(
      Char('u'),
      KeyModifiers::CONTROL,
    )));
    menu.event(Event::Paste("配備 先".into()));
    navigate(&mut menu, &[Enter, Enter, Enter]);
    assert!(
      matches!(press(&mut menu, Enter), Some(Selected::Task(Task::Deploy { options: Options { target: Some(Target::All), release: false, dest, from: None, sha256: None }, .. })) if dest == Path::new("配備 先"))
    );
  }

  #[test]
  fn config_first_screen_returns_to_management_and_ctrl_c_exits_everything()
   {
    let mut menu = Menu::new(Path::new("."));
    navigate(&mut menu, &[Down, Down, Enter, Enter, Esc]);
    assert_eq!(menu.page(), Page::Manage);
    navigate(&mut menu, &[Down, Enter]);
    assert_eq!(
      menu.page(),
      Page::Input(Field::CertDir, Job::Certs)
    );
    navigate(&mut menu, &[Esc, Up, Enter]);
    assert!(matches!(
      menu.event(Event::Key(KeyEvent::new(
        Char('c'),
        KeyModifiers::CONTROL
      ))),
      Some(Selected::Cancel)
    ));
  }

  #[test]
  fn verification_and_preview_review_before_dispatch() {
    let mut menu = Menu::new(Path::new("."));
    navigate(&mut menu, &[Down, Enter, Enter]);
    assert!(matches!(
      press(&mut menu, Enter),
      Some(Selected::Task(Task::TestWasm))
    ));
    navigate(&mut menu, &[Esc, Esc, Down, Enter]);
    assert_eq!(
      menu
        .page()
        .choices()
        .iter()
        .any(|(_, page)| *page == Page::Preview),
      cfg!(target_os = "linux")
    );
    if cfg!(target_os = "linux") {
      navigate(&mut menu, &[Down, Down, Enter]);
      for action in [
        PreviewAction::Status,
        PreviewAction::Start,
        PreviewAction::Stop,
        PreviewAction::Restart,
        PreviewAction::Deploy,
      ] {
        navigate(&mut menu, &[Enter]);
        assert!(
          matches!(press(&mut menu, Enter), Some(Selected::Task(Task::Preview { action: selected })) if selected == action)
        );
        navigate(&mut menu, &[Esc, Down]);
      }
    }
  }
}
