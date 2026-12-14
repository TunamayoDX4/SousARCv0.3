use crate::{
  Cli, Component, PreviewAction, Task, check_absent, config,
  execute,
  tui::{self, View},
  update,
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
use std::{
  collections::HashMap,
  path::{Path, PathBuf},
};
use tui_input::Input;

pub(crate) fn run(root: &Path) -> Result<()> {
  let mut menu = Menu::new(root);
  tui::run_job(&mut menu, |menu, action| match action {
    Selected::Task(task) => execute(root, task),
    Selected::SaveConfig => menu
      .config
      .as_ref()
      .expect("active configuration")
      .save(),
    Selected::Cancel => Ok(()),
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
  Deploy(bool),
  Update(bool),
  Certs,
  TestWasm,
  Preview(PreviewAction),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Page {
  Home,
  Delivery,
  Verify,
  Manage,
  Target,
  BuildProfile(Component),
  WebDir(Component, bool),
  DeployDir,
  DeployProfile,
  UpdateProfile,
  UpdateBin(bool),
  UpdateWeb(bool),
  CertDir,
  Preview,
  Config,
  Review(Job),
  Help,
}

impl Page {
  fn choices(self) -> Vec<(&'static str, Self)> {
    use Component::{All, Servers, Web};
    use Page::*;
    match self {
      Home => vec![
        ("ビルド・デプロイ", Delivery),
        ("検証", Verify),
        ("管理", Manage),
        ("コマンドと引数の一覧", Help),
      ],
      Delivery => vec![
        ("ビルド", Target),
        ("新規インストール（配備先を作成）", DeployDir),
        (
          "アップデート（サーバーと Web を更新）",
          UpdateProfile,
        ),
      ],
      Verify => {
        vec![("SSDF の WASM 往復試験", Review(Job::TestWasm))]
      }
      Manage => {
        let mut items = vec![
          ("設定ファイルを作成", Config),
          ("開発用証明書を生成", CertDir),
        ];
        if cfg!(target_os = "linux") {
          items.push(("systemd プレビューを管理", Preview));
        }
        items
      }
      Target => vec![
        ("サーバーと Web", BuildProfile(All)),
        ("サーバーのみ", BuildProfile(Servers)),
        ("Web のみ", WebDir(Web, false)),
      ],
      BuildProfile(component) => {
        let next = |release| match component {
          Servers => Review(Job::Build(Servers, release)),
          _ => WebDir(component, release),
        };
        vec![("debug", next(false)), ("release", next(true))]
      }
      DeployProfile => vec![
        ("debug", Review(Job::Deploy(false))),
        ("release", Review(Job::Deploy(true))),
      ],
      UpdateProfile => vec![
        ("debug", UpdateBin(false)),
        ("release", UpdateBin(true)),
      ],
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

  fn title(self) -> &'static str {
    match self {
      Self::Home => "作業メニュー",
      Self::Delivery => "ビルド・デプロイ",
      Self::Verify => "検証",
      Self::Manage => "管理",
      Self::Target => "ビルド対象",
      Self::BuildProfile(_)
      | Self::DeployProfile
      | Self::UpdateProfile => "サーバーのビルドプロファイル",
      Self::WebDir(..) => "Web の出力先",
      Self::DeployDir => "インストール先",
      Self::UpdateBin(_) => "アップデート先（バイナリ）",
      Self::UpdateWeb(_) => "アップデート先（Web）",
      Self::CertDir => "開発用証明書の出力先",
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
  web_dir: Input,
  deploy_dir: Input,
  update_bin: Input,
  update_web: Input,
  cert_dir: Input,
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
      web_dir: Input::default(),
      deploy_dir: Input::default(),
      update_bin: Input::default(),
      update_web: Input::default(),
      cert_dir: Input::default(),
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
    match self.page() {
      Page::WebDir(..) => Some(&mut self.web_dir),
      Page::DeployDir => Some(&mut self.deploy_dir),
      Page::UpdateBin(_) => Some(&mut self.update_bin),
      Page::UpdateWeb(_) => Some(&mut self.update_web),
      Page::CertDir => Some(&mut self.cert_dir),
      _ => None,
    }
  }

  fn task(&self, job: Job) -> Task {
    match job {
      Job::Build(component, release) => Task::Build {
        component,
        release,
        web_out_dir: (!matches!(component, Component::Servers)
          && !self.web_dir.value().is_empty())
        .then(|| PathBuf::from(self.web_dir.value())),
      },
      Job::Deploy(release) => Task::Deploy {
        dest: self.deploy_dir.value().into(),
        release,
      },
      Job::Update(release) => {
        Task::Update(update::Options::from_input(
          release,
          self.update_bin.value(),
          self.update_web.value(),
        ))
      }
      Job::Certs => Task::DevCerts {
        dir: self.cert_dir.value().into(),
      },
      Job::TestWasm => Task::TestWasm,
      Job::Preview(action) => Task::Preview { action },
    }
  }

  fn summary(&self, job: Job) -> String {
    let profile =
      |release| if release { "release" } else { "debug" };
    match self.task(job) {
      Task::Build {
        component,
        release,
        web_out_dir,
      } => {
        let mut lines = vec!["ビルド".to_owned()];
        if component != Component::Web {
          lines.push(format!(
            "権威・コンテンツサーバー  {}",
            profile(release)
          ));
        }
        if component != Component::Servers {
          let dir = web_out_dir
            .unwrap_or_else(|| self.root.join("web/dist"));
          lines
            .push(format!("Web の出力先  {}", dir.display()));
        }
        lines.join("\n")
      }
      Task::Deploy { dest, release } => format!(
        "新規インストール  {}\nサーバー  {}（bin/）\nWeb クライアント  web/dist/",
        dest.display(),
        profile(release)
      ),
      Task::Update(options) => options.summary(self.root),
      Task::DevCerts { dir } => format!(
        "localhost 用の開発証明書と秘密鍵を生成\n保存先  {}",
        dir.display()
      ),
      Task::TestWasm => {
        "SSDF の Rust・WASM・Node.js 間の往復試験を実行します。"
          .into()
      }
      Task::Preview { action } => format!(
        "Linux の systemd ユーザープレビュー\n{}",
        match action {
          PreviewAction::Status =>
            "権威・コンテンツの状態を確認します。",
          PreviewAction::Start => "両サーバーを起動します。",
          PreviewAction::Stop => "両サーバーを停止します。",
          PreviewAction::Restart =>
            "両サーバーを再起動します。",
          PreviewAction::Deploy =>
            "ビルド後、稼働中の成果物を更新し、プレビューを起動します。",
        }
      ),
      Task::GenConfig { .. } => {
        unreachable!("configuration has its own review")
      }
      Task::VerifyExternalApi(_) => {
        unreachable!(
          "external API verification is command-line only"
        )
      }
    }
  }

  fn advance(&mut self) -> Result<Option<Selected>> {
    use Page::*;
    let next = match self.page() {
      WebDir(component, release) => {
        if !self.web_dir.value().is_empty() {
          check_absent(Path::new(self.web_dir.value()))?;
        }
        Review(Job::Build(component, release))
      }
      DeployDir => {
        ensure!(
          !self.deploy_dir.value().is_empty(),
          "配備先の新規ディレクトリを入力してください。"
        );
        check_absent(Path::new(self.deploy_dir.value()))?;
        DeployProfile
      }
      UpdateBin(release) => UpdateWeb(release),
      UpdateWeb(release) => Review(Job::Update(release)),
      CertDir => {
        ensure!(
          !self.cert_dir.value().is_empty(),
          "証明書の出力先を入力してください。"
        );
        Review(Job::Certs)
      }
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
          self.error = (!tui::paste(input, &text)).then(|| {
            "ディレクトリのパスを 1 行で入力してください。"
              .into()
          });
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
    let hint = match page {
      Page::Home => {
        "引数一覧は cargo xtask help、ビルドの詳細は cargo xtask help build で確認できます。"
      }
      Page::WebDir(..) => {
        "空欄で既定の web/dist を更新します。別の場所に出力するには新規ディレクトリを指定します。"
      }
      Page::DeployDir => {
        "サーバーと Web クライアントをまとめて配置する、新規ディレクトリを指定します。"
      }
      Page::UpdateBin(false) => {
        "空欄で target/debug にサーバー2本を配置します。"
      }
      Page::UpdateBin(true) => {
        "空欄で target/release にサーバー2本を配置します。"
      }
      Page::UpdateWeb(_) => {
        "空欄で web/dist の index.html と assets/ を更新します。"
      }
      Page::CertDir => {
        "localhost 用の証明書と秘密鍵を保存するディレクトリを指定します。"
      }
      _ => "",
    };
    let (body, footer) = tui::draw_page(
      frame,
      &header,
      page.title(),
      hint,
      self.error.as_deref(),
    );
    let controls = match page {
      Page::WebDir(..)
      | Page::DeployDir
      | Page::UpdateBin(_)
      | Page::UpdateWeb(_)
      | Page::CertDir => {
        let input = match page {
          Page::DeployDir => &self.deploy_dir,
          Page::UpdateBin(_) => &self.update_bin,
          Page::UpdateWeb(_) => &self.update_web,
          Page::CertDir => &self.cert_dir,
          _ => &self.web_dir,
        };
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
  fn editing_build_target_after_review_omits_irrelevant_options()
   {
    let dir = tempfile::tempdir().unwrap();
    let mut menu = Menu::new(dir.path());
    navigate(&mut menu, &[Enter, Enter, Enter, Down, Enter]);
    let path = dir.path().join("Web 出力先");
    menu.event(Event::Paste(path.to_str().unwrap().into()));
    navigate(
      &mut menu,
      &[Enter, Esc, Esc, Esc, Down, Enter, Enter],
    );
    assert!(matches!(
      press(&mut menu, Enter),
      Some(Selected::Task(Task::Build {
        component: Component::Servers,
        release: false,
        web_out_dir: None,
      }))
    ));
    navigate(&mut menu, &[Esc, Esc, Down, Enter, Enter]);
    assert!(
      matches!(press(&mut menu, Enter), Some(Selected::Task(Task::Build {
      component: Component::Web, release: false, web_out_dir: Some(output),
    })) if output == path)
    );
  }

  #[test]
  fn update_reviews_defaults_and_keeps_edits_separate_from_build()
   {
    let tmp = tempfile::tempdir().unwrap();
    let mut menu = Menu::new(tmp.path());
    menu.web_dir = Input::new("build-only".into());
    navigate(
      &mut menu,
      &[Enter, Down, Down, Enter, Down, Enter, Enter, Enter],
    );
    assert_eq!(menu.page(), Page::Review(Job::Update(true)));
    let summary = menu.summary(Job::Update(true));
    for dir in ["target/release", "web/dist"] {
      assert!(
        summary
          .contains(tmp.path().join(dir).to_str().unwrap())
      );
    }
    navigate(&mut menu, &[Esc, Esc]);
    let bin = tmp.path().join("配備 先");
    menu.event(Event::Paste(bin.to_str().unwrap().into()));
    navigate(&mut menu, &[Enter]);
    menu.event(Event::Paste("公開 Web".into()));
    navigate(&mut menu, &[Enter, Esc, Esc, Enter, Enter]);
    let Some(Selected::Task(Task::Update(options))) =
      press(&mut menu, Enter)
    else {
      panic!("expected update");
    };
    let summary = options.summary(tmp.path());
    assert!(summary.contains(bin.to_str().unwrap()));
    assert!(summary.contains("公開 Web"));
    assert_eq!(menu.web_dir.value(), "build-only");
    assert!(!bin.exists());
    assert!(matches!(
      menu.event(Event::Key(KeyEvent::new(
        Char('c'),
        KeyModifiers::CONTROL
      ))),
      Some(Selected::Cancel)
    ));
  }

  #[test]
  fn install_requires_a_new_destination_and_explicit_confirmation()
   {
    let tmp = tempfile::tempdir().unwrap();
    let mut menu = Menu::new(tmp.path());
    navigate(&mut menu, &[Enter, Down, Enter, Enter]);
    assert!(menu.error.is_some());
    menu
      .event(Event::Paste(tmp.path().to_str().unwrap().into()));
    navigate(&mut menu, &[Enter]);
    assert_eq!(menu.page(), Page::DeployDir);
    assert!(menu.error.is_some());
    menu.event(Event::Paste("/配備 先".into()));
    navigate(&mut menu, &[Enter, Down, Enter, Esc, Esc]);
    let dest = tmp.path().join("配備 先");
    assert_eq!(Path::new(menu.deploy_dir.value()), dest);
    navigate(&mut menu, &[Enter, Enter]);
    assert_eq!(menu.page(), Page::Review(Job::Deploy(true)));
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
      matches!(press(&mut menu, Enter), Some(Selected::Task(Task::Deploy { release: true, dest: path })) if path == dest)
    );
    assert!(!dest.exists());
  }

  #[test]
  fn config_first_screen_returns_to_management_and_ctrl_c_exits_everything()
   {
    let mut menu = Menu::new(Path::new("."));
    navigate(&mut menu, &[Down, Down, Enter, Enter, Esc]);
    assert_eq!(menu.page(), Page::Manage);
    navigate(&mut menu, &[Down, Enter]);
    assert_eq!(menu.page(), Page::CertDir);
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
