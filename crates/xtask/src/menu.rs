//! Full-screen navigation. Only the resulting typed task can touch the
//! filesystem. Each page keeps its own cursor and input when going back.
mod pages;
mod results;

use crate::{
  Cli, Options, Target, Task,
  commands::{Check, ConfigAction, Scope, Systemd},
  compile::{BuildArgs, Resource},
  execute_submission, system_destination,
  tui::{self, Flow, View, scroll::Scroll},
};
use anyhow::{Result, ensure};
use clap::CommandFactory;
use pages::{Field, Job, Page};
use ratatui::{
  Frame,
  crossterm::event::{Event, KeyCode, KeyEventKind},
  style::Color,
};
use sousarc_layout::Role;
use std::{
  collections::HashMap,
  path::{Path, PathBuf},
};
use tui_input::Input as TextInput;

pub(crate) fn run(root: &Path) -> Result<()> {
  tui::run_job_with_state(
    &mut Menu::new(root),
    |menu, task, submission| match task {
      Some(Task::Check(check)) => results::show(check),
      Some(task) => Ok(menu.finish(
        task,
        execute_submission(root, task, submission)?,
      )),
      None => Ok(Flow::Cancel),
    },
  )
}

fn arguments() -> String {
  fn append(cmd: &mut clap::Command, output: &mut String) {
    output.push_str(&cmd.render_long_help().to_string());
    for child in cmd.get_subcommands_mut() {
      if child.get_name() != "help" {
        output.push_str("\n\n");
        append(child, output);
      }
    }
  }
  let mut cmd = Cli::command();
  cmd.build();
  let mut result = String::new();
  append(&mut cmd, &mut result);
  result
}

struct Menu<'a> {
  root: &'a Path,
  history: Vec<Page>,
  cursors: HashMap<Page, usize>,
  inputs: HashMap<Field, TextInput>,
  selected: [bool; Resource::INDIVIDUAL.len()],
  error: Option<String>,
  scroll: Scroll,
  help: String,
}

impl<'a> Menu<'a> {
  fn new(root: &'a Path) -> Self {
    let build = BuildArgs::default();
    Self {
      root,
      history: vec![Page::Home],
      cursors: HashMap::new(),
      inputs: HashMap::new(),
      selected: Resource::INDIVIDUAL.map(|r| build.selected(r)),
      error: None,
      scroll: Scroll::default(),
      help: String::new(),
    }
  }

  fn page(&self) -> Page {
    *self.history.last().expect("menu root")
  }

  fn finish(&mut self, task: &Task, flow: Flow) -> Flow {
    if flow != Flow::Done {
      return flow;
    }
    let job = match task {
      Task::Build(_) => Job::Compile,
      Task::Deploy { .. } => Job::Deploy,
      Task::Update(_) => Job::Update,
      Task::Config(ConfigAction::Create { .. }) => Job::Create,
      Task::Config(ConfigAction::Edit { .. }) => Job::Edit,
      _ => unreachable!("not a menu operation"),
    };
    // Never return to a submitted form or reuse its destination.
    *self = Self::new(self.root);
    self.history.push(Page::Complete(job));
    Flow::Back
  }

  fn index(&self, page: Page) -> usize {
    self.cursors.get(&page).copied().unwrap_or(0)
  }

  fn value(&self, field: Field) -> &str {
    self.inputs.get(&field).map_or("", |i| i.value().trim())
  }

  fn optional(&self, field: Field) -> Option<String> {
    let value = self.value(field);
    (!value.is_empty()).then(|| value.to_owned())
  }

  fn path(&self, job: Job) -> PathBuf {
    self.value(Field::Path(job)).into()
  }

  fn role(&self, job: Job) -> Option<Role> {
    match self.index(Page::Roles(job)) {
      1 => Some(Role::Authority),
      2 => Some(Role::Content),
      _ => None,
    }
  }

  fn target(&self, job: Job) -> Target {
    match self.role(job) {
      None => Target::All,
      Some(Role::Authority) => Target::Authority,
      Some(Role::Content) => Target::Content,
    }
  }

  fn compile(&self) -> BuildArgs {
    BuildArgs {
      resources: Resource::INDIVIDUAL
        .into_iter()
        .zip(self.selected)
        .filter_map(|(r, take)| take.then_some(r))
        .collect(),
      out: self
        .optional(Field::Path(Job::Compile))
        .map(PathBuf::from),
      debug: self.index(Page::Profile(Job::Compile)) == 1,
      release: false,
    }
  }

  fn compile_summary(&self) -> String {
    let args = self.compile();
    let resources = Resource::INDIVIDUAL
      .into_iter()
      .filter(|&r| args.selected(r))
      .map(Resource::label)
      .collect::<Vec<_>>()
      .join("、");
    format!(
      "SousARCのコンパイル\n対象  {resources}\nプロファイル  {}\n出力先  {}\n実行環境は展開しません。",
      if args.debug { "debug" } else { "release" },
      args.output(self.root).display(),
    )
  }

  fn installation(&self, job: Job) -> Task {
    let dest = self.path(job);
    let system = system_destination(&dest);
    let update = job == Job::Update;
    let options = Options {
      dest,
      target: (!system && !update).then(|| self.target(job)),
      release: false,
      interactive: true,
      from: system
        .then(|| self.value(Field::Bundle(job)).into()),
      sha256: if system {
        self.optional(Field::Digest(job))
      } else {
        None
      },
    };
    if update {
      Task::Update(options)
    } else {
      Task::Deploy {
        options,
        debug: !system && self.index(Page::Profile(job)) == 1,
      }
    }
  }

  fn systemd(&self) -> Task {
    let system = self.index(Page::Scope) == 1;
    let role = self.role(Job::Systemd);
    let unit = |r, field| {
      if system && role.is_none_or(|selected| selected == r) {
        self.optional(field)
      } else {
        None
      }
    };
    Task::Check(Check::Systemd(Systemd {
      scope: if system {
        Scope::System
      } else {
        Scope::Preview
      },
      role,
      authority_unit: unit(
        Role::Authority,
        Field::AuthorityUnit,
      ),
      content_unit: unit(Role::Content, Field::ContentUnit),
    }))
  }

  fn advance(&mut self) -> Result<Option<Task>> {
    use Field::*;
    use Job::*;
    use Page::*;
    let page = self.page();
    let index = self.index(page);
    if let Input(field) = page {
      ensure!(
        field.optional() || !self.value(field).is_empty(),
        "パスを入力してください。"
      );
    }
    let next = match page {
      Home => [Delivery, Manage, Verify, Help][index],
      Delivery => {
        [Resources, Input(Path(Deploy)), Input(Path(Update))]
          [index]
      }
      Manage => Settings,
      Settings => [Roles(Create), Input(Path(Edit))][index],
      Verify => {
        [StartupChecks, Input(Path(Ssdf)), Scope][index]
      }
      StartupChecks => {
        [Input(Path(Config)), Input(Path(Startup))][index]
      }
      Resources => {
        ensure!(
          self.selected.contains(&true),
          "コンパイルする対象を少なくとも1つ選んでください。"
        );
        Profile(Compile)
      }
      Profile(Compile) => Input(Path(Compile)),
      Input(Path(Compile)) => Review,
      Review => return Ok(Some(Task::Build(self.compile()))),
      Input(Path(job @ (Deploy | Update))) => {
        if system_destination(&self.path(job)) {
          Input(Bundle(job))
        } else if job == Deploy {
          Profile(Deploy)
        } else {
          return Ok(Some(self.installation(job)));
        }
      }
      Input(Bundle(job)) => Input(Digest(job)),
      Profile(Deploy) => Roles(Deploy),
      Roles(Deploy) => {
        return Ok(Some(self.installation(Deploy)));
      }
      Input(Digest(job)) => {
        return Ok(Some(self.installation(job)));
      }
      Roles(Create) => Location,
      Location => Input(Path(Create)),
      Input(Path(Create)) => {
        let flat = self.index(Location) == 1;
        return Ok(Some(Task::Config(ConfigAction::Create {
          target: self.target(Create),
          dest: (!flat).then(|| self.path(Create)),
          dir: flat.then(|| self.path(Create)),
          defaults: false,
          interactive: true,
        })));
      }
      Input(Path(job @ (Edit | Config))) => Roles(job),
      Roles(Edit) => {
        return Ok(Some(Task::Config(ConfigAction::Edit {
          path: self.path(Edit),
          role: self.role(Edit),
        })));
      }
      Roles(Config) => {
        return Ok(Some(Task::Check(Check::Config {
          path: self.path(Config),
          role: self.role(Config),
        })));
      }
      Input(Path(Startup)) => {
        return Ok(Some(Task::Check(Check::Startup {
          dest: self.path(Startup),
        })));
      }
      Input(Path(Ssdf)) => {
        return Ok(Some(Task::Check(Check::Ssdf {
          dest: self.path(Ssdf),
        })));
      }
      Scope => Roles(Systemd),
      Roles(Systemd) => {
        if self.index(Scope) == 0 {
          return Ok(Some(self.systemd()));
        }
        if self.role(Systemd) == Some(Role::Content) {
          Input(ContentUnit)
        } else {
          Input(AuthorityUnit)
        }
      }
      Input(AuthorityUnit) if self.role(Systemd).is_none() => {
        Input(ContentUnit)
      }
      Input(AuthorityUnit | ContentUnit) => {
        return Ok(Some(self.systemd()));
      }
      Complete(_) | Help => {
        self.history.pop();
        return Ok(None);
      }
      _ => unreachable!("invalid job for menu page"),
    };
    if let Input(field) = next {
      self.inputs.entry(field).or_default();
    }
    if next == Help && self.help.is_empty() {
      self.help = arguments();
    }
    self.scroll = Scroll::default();
    self.history.push(next);
    Ok(None)
  }
}

impl View for Menu<'_> {
  type Output = Option<Task>;

  fn event(&mut self, event: Event) -> Option<Self::Output> {
    let page = self.page();
    let key = match event {
      Event::Key(key) if key.kind != KeyEventKind::Release => {
        key
      }
      Event::Paste(text) => {
        if let Page::Input(field) = page {
          let input = self.inputs.entry(field).or_default();
          self.error = (!tui::paste(input, &text)).then(|| {
            "貼り付けには1行の文字列を使ってください。".into()
          });
        }
        return None;
      }
      _ => return None,
    };
    let press = key.kind == KeyEventKind::Press;
    self.error = None;
    match key.code {
      KeyCode::Char('c' | 'C') if tui::control(key) => {
        return Some(None);
      }
      KeyCode::Esc if press => {
        if page == Page::Home {
          return Some(None);
        }
        self.history.pop();
      }
      KeyCode::Enter
        if press
          && page == Page::Home
          && self.index(page) == page.len() - 1 =>
      {
        return Some(None);
      }
      KeyCode::Enter if press => match self.advance() {
        Ok(Some(task)) => return Some(Some(task)),
        Ok(None) => {}
        Err(error) => self.error = Some(error.to_string()),
      },
      _ => match page {
        Page::Input(field) => {
          tui::edit(self.inputs.entry(field).or_default(), key);
        }
        Page::Help | Page::Review | Page::Complete(_) => {
          self.scroll.key(key.code);
        }
        _ => {
          let n = self.cursors.entry(page).or_default();
          match key.code {
            KeyCode::Up => *n = n.saturating_sub(1),
            KeyCode::Down => *n = (*n + 1).min(page.len() - 1),
            KeyCode::Home => *n = 0,
            KeyCode::End => *n = page.len() - 1,
            KeyCode::Char(' ')
              if press && page == Page::Resources =>
            {
              self.selected[*n] = !self.selected[*n];
            }
            _ => {}
          }
        }
      },
    }
    None
  }

  fn draw(&self, frame: &mut Frame<'_>) {
    let page = self.page();
    let hint = if page == Page::Input(Field::Path(Job::Compile))
    {
      let mut args = self.compile();
      args.out = None;
      format!(
        "出力先（空欄なら {}）",
        args.output(self.root).display()
      )
    } else {
      page.hint().to_owned()
    };
    let (body, footer) = tui::draw_page(
      frame,
      "SousARC v0.3  /  xtask",
      page.title(),
      &hint,
      self.error.as_deref(),
    );
    let controls = match page {
      Page::Input(field) => {
        tui::draw_input(frame, body, &self.inputs[&field]);
        "Enter 次へ   Ctrl+U クリア   Esc 戻る"
      }
      Page::Review => {
        self.scroll.draw(
          frame,
          body,
          &self.compile_summary(),
          Color::Reset,
        );
        "Enter コンパイル   Esc 戻る   ↑↓ スクロール"
      }
      Page::Complete(job) => {
        self.scroll.draw(
          frame,
          body,
          &format!(
            "タスク({})は正常に終了しました",
            job.title()
          ),
          Color::LightGreen,
        );
        frame.render_widget("Enter: OK", footer);
        return;
      }
      Page::Help => {
        self.scroll.draw(frame, body, &self.help, Color::Reset);
        "↑↓ / PageUp・Down スクロール   Enter / Esc 戻る"
      }
      Page::Resources => {
        let labels = Resource::INDIVIDUAL
          .into_iter()
          .zip(self.selected)
          .map(|(r, selected)| {
            format!(
              "[{}] {}",
              if selected { "x" } else { " " },
              r.label()
            )
          })
          .collect::<Vec<_>>();
        let choices =
          labels.iter().map(String::as_str).collect::<Vec<_>>();
        tui::draw_choices(
          frame,
          body,
          &choices,
          self.index(page),
        );
        "↑↓ 移動   Space 切替   Enter 次へ   Esc 戻る"
      }
      _ => {
        tui::draw_choices(
          frame,
          body,
          page.options(),
          self.index(page),
        );
        "↑↓ 移動   Enter 選択   Esc 戻る"
      }
    };
    tui::draw_controls(frame, footer, controls);
  }
}

#[cfg(test)]
mod tests;
