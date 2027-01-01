//! Full-screen navigation. Only the resulting typed task can touch the
//! filesystem. Each page keeps its own cursor and input when going back.
mod choices;
mod pages;
mod results;
mod tls;
pub(crate) use tls::choose_tls;

use crate::{
  InstallerArgs, Submission, Task,
  commands::{Check, ConfigAction, KeyAction, Scope, Systemd},
  display,
  distribution::{Options, Target},
  request::{BuildArgs, Resource},
  system_destination,
  tui::{self, Flow, View, scroll::Scroll},
};
use anyhow::{Result, ensure};
use choices::{Choices, Link, Profile};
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

pub fn run(
  root: &Path,
  standalone: bool,
  command: clap::Command,
  mut perform: impl FnMut(&Task, &mut Submission) -> Result<Flow>,
) -> Result<()> {
  tui::run_job_with_state(
    &mut Menu::new(
      root,
      standalone,
      crate::diagnostic::with_conflict_option(command),
    ),
    |menu, task, submission: &mut Submission| match task {
      Some(Task::Check(check)) => results::show(check),
      Some(task) => {
        // A locally built install payload survives edits to the destination.
        // Only the retry loop retains approvals for that destination.
        let prepared = menu.prepared.is_some();
        if prepared {
          submission.local = menu.prepared.take();
        }
        let result = crate::diagnostic::stage(
          perform(task, submission),
          task.stage(),
        );
        if prepared
          || matches!(task, Task::PrepareInstall { .. })
        {
          menu.prepared = submission.local.take();
        }
        Ok(menu.finish(task, result?))
      }
      None => Ok(Flow::Cancel),
    },
  )
}

fn arguments(mut cmd: clap::Command) -> String {
  fn append(cmd: &mut clap::Command, output: &mut String) {
    output.push_str(&cmd.render_long_help().to_string());
    for child in cmd.get_subcommands_mut() {
      if child.get_name() != "help" {
        output.push_str("\n\n");
        append(child, output);
      }
    }
  }
  cmd.build();
  let mut result = String::new();
  append(&mut cmd, &mut result);
  result
}

enum Transition {
  Navigate(Link),
  Back,
  Run(Task),
}

struct Menu {
  standalone: bool,
  prepared: Option<crate::distribution::LocalPayload>,
  history: Vec<Page>,
  choices: Choices,
  inputs: HashMap<Field, TextInput>,
  error: Option<String>,
  scroll: Scroll,
  help: String,
}

impl Menu {
  fn new(
    _root: &Path,
    standalone: bool,
    command: clap::Command,
  ) -> Self {
    Self {
      standalone,
      prepared: None,
      history: vec![Page::Home],
      choices: Choices::new(standalone),
      inputs: HashMap::new(),
      error: None,
      scroll: Scroll::default(),
      help: arguments(command),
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
      Task::PrepareInstall { .. } => {
        self.open(Page::Input(Field::Path(Job::Deploy)));
        return Flow::Back;
      }
      Task::Installer(_) => Job::Installer,
      Task::Verify { .. } => Job::Signatures,
      Task::Build(_) => Job::Compile,
      Task::Deploy { .. } => Job::Deploy,
      Task::Update { .. } => Job::Update,
      Task::Keys(KeyAction::Ed25519 { .. }) => Job::Ed25519,
      Task::Keys(KeyAction::Mtls { .. }) => Job::Mtls,
      Task::DevCerts { .. } => Job::DevCerts,
      Task::Config(ConfigAction::Create { .. }) => Job::Create,
      Task::Config(ConfigAction::Edit { .. }) => Job::Edit,
      _ => unreachable!("not a menu operation"),
    };
    // Never return to a submitted form or reuse its destination.
    self.choices = Choices::new(self.standalone);
    self.prepared = None;
    self.inputs.clear();
    self.history.truncate(1);
    self.error = None;
    self.scroll = Scroll::default();
    self.history.push(Page::Complete(job));
    Flow::Back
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

  fn target(&self, job: Job) -> Target {
    match self.choices.role(job) {
      None => Target::All,
      Some(Role::Authority) => Target::Authority,
      Some(Role::Content) => Target::Content,
    }
  }

  fn compile(&self) -> BuildArgs {
    BuildArgs {
      resources: self.choices.resources(),
      out: self
        .optional(Field::Path(Job::Compile))
        .map(PathBuf::from),
      debug: self.choices.profile(Job::Compile)
        == Profile::Debug,
      release: false,
    }
  }

  fn compile_summary(&self) -> String {
    let args = self.compile();
    let resources = args
      .resources
      .iter()
      .copied()
      .map(Resource::label)
      .collect::<Vec<_>>()
      .join("、");
    format!(
      "SousARCのコンパイル\n対象  {resources}\nプロファイル  {}\n出力先  {}\n実行環境は展開しません。",
      if args.debug { "debug" } else { "release" },
      if args.out.is_some() {
        "指定先"
      } else {
        "既定の出力先"
      },
    )
  }

  fn installer(&self) -> InstallerArgs {
    let system = self.choices.system();
    InstallerArgs {
      target: self.target(Job::Installer),
      out: self.path(Job::Installer),
      debug: !system
        && self.choices.profile(Job::Installer)
          == Profile::Debug,
      system,
    }
  }

  fn installer_summary(&self) -> String {
    let args = self.installer();
    format!(
      "配備先  {}\n対象  {}\nプロファイル  {}\n出力ファイル  {}\n既存ファイルは置換前に確認します。",
      if args.system {
        "システム（Linux の /）"
      } else {
        "通常"
      },
      args.target.label(),
      if args.debug { "Debug" } else { "Release" },
      "指定先",
    )
  }

  fn installation(&self, job: Job) -> Task {
    let dest = self.path(job);
    let system = system_destination(&dest);
    let update = job == Job::Update;
    let supplied = !self.standalone
      && (system
        || self.choices.source(job) == choices::Source::Bundle);
    let target = if self.standalone || supplied {
      self.choices.target(job)
    } else if system || update {
      None
    } else {
      Some(self.target(job))
    };
    let options = Options {
      dest,
      target,
      release: false,
      interactive: true,
      from: supplied
        .then(|| self.value(Field::Bundle(job)).into()),
      sha256: if supplied {
        self.optional(Field::Digest(job))
      } else {
        None
      },
    };
    if update {
      Task::Update {
        options,
        with_logs: false,
      }
    } else {
      Task::Deploy {
        options,
        tls: Default::default(),
        debug: !self.standalone
          && !supplied
          && self.choices.profile(job) == Profile::Debug,
      }
    }
  }

  fn systemd(&self) -> Task {
    let scope = self.choices.scope();
    let role = self.choices.role(Job::Systemd);
    let unit = |r, field| {
      if scope == Scope::System
        && role.is_none_or(|selected| selected == r)
      {
        self.optional(field)
      } else {
        None
      }
    };
    Task::Check(Check::Systemd(Systemd {
      scope,
      role,
      authority_unit: unit(
        Role::Authority,
        Field::AuthorityUnit,
      ),
      content_unit: unit(Role::Content, Field::ContentUnit),
    }))
  }

  fn advance(&self) -> Result<Transition> {
    use crate::commands::Scope::Preview;
    use Field::*;
    use Job::*;
    use Page::*;
    use Transition::{Back, Navigate, Run};
    let page = self.page();
    if let Input(field) = page {
      ensure!(
        display::confirmable_input(self.value(field)),
        tui::INVALID_INPUT
      );
      ensure!(
        field.optional() || !self.value(field).is_empty(),
        "パスを入力してください。"
      );
    }
    let next = match page {
      Home | Delivery | Manage | Settings | Keys | Verify
      | StartupChecks => {
        return Ok(Navigate(self.choices.link(page)));
      }
      Resources => {
        ensure!(
          !self.choices.resources().is_empty(),
          "コンパイルする対象を少なくとも1つ選んでください。"
        );
        Profile(Compile)
      }
      Profile(Compile) => Input(Path(Compile)),
      Input(Path(Compile)) => Review,
      Review => {
        return Ok(Run(Task::Build(self.compile())));
      }
      InstallerMode => Roles(Installer),
      Roles(Installer) if !self.choices.system() => {
        Profile(Installer)
      }
      Roles(Installer) | Profile(Installer) => {
        Input(Path(Installer))
      }
      Input(Path(Installer)) => InstallerReview,
      InstallerReview => {
        return Ok(Run(Task::Installer(self.installer())));
      }
      Input(Path(job @ (Deploy | Update))) => {
        if self.standalone {
          Targets(job)
        } else if job == Deploy
          && self.choices.source(job) == choices::Source::Local
        {
          ensure!(
            !system_destination(&self.path(job)),
            "システムへの展開には「準備物を使う」を選択してください。"
          );
          return Ok(Run(self.installation(job)));
        } else if job == Deploy
          || system_destination(&self.path(job))
        {
          Input(Bundle(job))
        } else {
          Source(job)
        }
      }
      Source(job) => match self.choices.source(job) {
        choices::Source::Bundle if job == Deploy => {
          Input(Path(job))
        }
        choices::Source::Bundle => Input(Bundle(job)),
        choices::Source::Local if job == Deploy => {
          Profile(Deploy)
        }
        choices::Source::Local => {
          return Ok(Run(self.installation(job)));
        }
      },
      Input(Bundle(job)) => Input(Digest(job)),
      Profile(Deploy) => Roles(Deploy),
      Roles(Deploy) => {
        return Ok(Run(Task::PrepareInstall {
          target: self.target(Deploy),
          debug: self.choices.profile(Deploy)
            == choices::Profile::Debug,
        }));
      }
      Input(Digest(job)) => Targets(job),
      Targets(job) => {
        return Ok(Run(self.installation(job)));
      }
      Input(Path(Signatures)) => {
        return Ok(Run(Task::Verify {
          dest: self.path(Signatures),
          with_logs: false,
        }));
      }
      Input(Path(job @ (Ed25519 | Mtls | DevCerts))) => {
        KeyReview(job)
      }
      KeyReview(Ed25519) => {
        return Ok(Run(Task::Keys(KeyAction::Ed25519 {
          dir: self.path(Ed25519),
        })));
      }
      KeyReview(Mtls) => {
        return Ok(Run(Task::Keys(KeyAction::Mtls {
          dest: self.path(Mtls),
        })));
      }
      KeyReview(DevCerts) => {
        return Ok(Run(Task::DevCerts {
          dir: self.path(DevCerts),
        }));
      }
      Roles(Create) => Location,
      Location => Input(Path(Create)),
      Input(Path(Create)) => {
        let flat =
          self.choices.location() == choices::Location::Flat;
        return Ok(Run(Task::Config(ConfigAction::Create {
          target: self.target(Create),
          dest: (!flat).then(|| self.path(Create)),
          dir: flat.then(|| self.path(Create)),
          defaults: false,
          interactive: true,
        })));
      }
      Input(Path(job @ (Edit | Config))) => Roles(job),
      Roles(Edit) => {
        return Ok(Run(Task::Config(ConfigAction::Edit {
          path: self.path(Edit),
          role: self.choices.role(Edit),
        })));
      }
      Roles(Config) => {
        return Ok(Run(Task::Check(Check::Config {
          path: self.path(Config),
          role: self.choices.role(Config),
        })));
      }
      Input(Path(Startup)) => {
        return Ok(Run(Task::Check(Check::Startup {
          dest: self.path(Startup),
        })));
      }
      Input(Path(Ssdf)) => {
        return Ok(Run(Task::Check(Check::Ssdf {
          dest: self.path(Ssdf),
        })));
      }
      Scope => Roles(Systemd),
      Roles(Systemd) => {
        if self.choices.scope() == Preview {
          return Ok(Run(self.systemd()));
        }
        if self.choices.role(Systemd) == Some(Role::Content) {
          Input(ContentUnit)
        } else {
          Input(AuthorityUnit)
        }
      }
      Input(AuthorityUnit)
        if self.choices.role(Systemd).is_none() =>
      {
        Input(ContentUnit)
      }
      Input(AuthorityUnit | ContentUnit) => {
        return Ok(Run(self.systemd()));
      }
      Complete(_) | Help => return Ok(Back),
      _ => unreachable!("invalid job for menu page"),
    };
    Ok(Navigate(Link::Open(next)))
  }

  fn open(&mut self, next: Page) {
    if let Page::Input(field) = next {
      self.inputs.entry(field).or_default();
    }
    self.scroll = Scroll::default();
    self.history.push(next);
  }
}

impl View for Menu {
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
        self.prepared = None;
        self.history.pop();
      }
      KeyCode::Enter if press => match self.advance() {
        Ok(Transition::Navigate(Link::Exit)) => {
          return Some(None);
        }
        Ok(Transition::Navigate(Link::Open(next))) => {
          self.open(next)
        }
        Ok(Transition::Back) => {
          self.history.pop();
        }
        Ok(Transition::Run(task)) => return Some(Some(task)),
        Err(_) => {
          self.error = Some(
            "入力形式と選択内容を確認してください。".into(),
          )
        }
      },
      KeyCode::Char(' ')
        if press && page == Page::Resources =>
      {
        self.choices.toggle_resource();
      }
      _ => match page {
        Page::Input(field) => {
          let input = self.inputs.entry(field).or_default();
          self.error =
            tui::edit(input, key).err().map(String::from);
        }
        Page::Help
        | Page::Review
        | Page::InstallerReview
        | Page::KeyReview(_)
        | Page::Complete(_) => {
          self.scroll.key(key.code);
        }
        _ => self.choices.move_cursor(page, key.code),
      },
    }
    None
  }

  fn draw(&self, frame: &mut Frame<'_>) {
    let page = self.page();
    let hint = if page == Page::Input(Field::Path(Job::Compile))
    {
      "出力先（空欄なら既定の出力先）".to_owned()
    } else if self.standalone
      && matches!(page, Page::Targets(_))
    {
      format!(
        "実行ファイルの隣の payload/ を使用します。{}",
        page.hint()
      )
    } else {
      page.hint().to_owned()
    };
    let (body, footer) = tui::draw_page(
      frame,
      if self.standalone {
        "SousARC v0.3  /  sousarc-installer"
      } else {
        "SousARC v0.3  /  xtask"
      },
      page.title(self.standalone),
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
      Page::InstallerReview => {
        self.scroll.draw(
          frame,
          body,
          &self.installer_summary(),
          Color::Reset,
        );
        "Enter 作成   Esc 戻る   ↑↓ スクロール"
      }
      Page::KeyReview(job) => {
        let details = match job {
          Job::Ed25519 => {
            "秘密鍵  ed25519-private.pem（暗号化なし、PKCS#8）\n公開鍵  ed25519-public.pem（SPKI）"
          }
          Job::Mtls => {
            "既定の tls/ に Authority と Content の相互 TLS 用の証明書と鍵を計 6 ファイル生成します。公開 HTTPS は別途用意してください。CA 秘密鍵は保存しません。"
          }
          Job::DevCerts => {
            "localhost 用の開発証明書と秘密鍵を生成します（公開 HTTPS と相互 TLS）。"
          }
          _ => unreachable!("not a key task"),
        };
        let label = if job == Job::Mtls {
          "配備ルート"
        } else {
          "出力先"
        };
        let path = "指定先";
        let summary = format!(
          "{label}  {path}\n\n{details}\n\n既存ファイルは置換前に確認します。"
        );
        self.scroll.draw(frame, body, &summary, Color::Reset);
        "Enter 生成   Esc 戻る   ↑↓ スクロール"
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
        let (labels, cursor) = self.choices.resource_labels();
        let choices =
          labels.iter().map(String::as_str).collect::<Vec<_>>();
        tui::draw_choices(frame, body, &choices, cursor);
        "↑↓ 移動   Space 切替   Enter 次へ   Esc 戻る"
      }
      _ => {
        let (labels, cursor) = self.choices.labels(page);
        tui::draw_choices(frame, body, &labels, cursor);
        "↑↓ 移動   Enter 選択   Esc 戻る"
      }
    };
    tui::draw_controls(frame, footer, controls);
  }
}

#[cfg(test)]
mod tests;

#[test]
fn unsafe_input_cannot_launch_a_menu_task() {
  use ratatui::crossterm::event::{KeyEvent, KeyModifiers};
  let mut menu = Menu::new(
    Path::new("example"),
    false,
    clap::Command::new("xtask"),
  );
  let page = Page::Input(Field::Path(Job::Create));
  menu.open(page);
  let key =
    |code| Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
  for value in [
    "demo://user:FAKE_AUTH@example.test",
    "-----BEGIN PRIVATE KEY-----FAKE_BODY",
  ] {
    for ch in value.chars() {
      menu.event(key(KeyCode::Char(ch)));
    }
    assert!(menu.event(key(KeyCode::Enter)).is_none());
    assert!(menu.page() == page);
    assert!(menu.error.is_some());
    menu.event(Event::Key(KeyEvent::new(
      KeyCode::Char('u'),
      KeyModifiers::CONTROL,
    )));
  }
  menu.event(Event::Paste("設定/例".into()));
  assert!(matches!(
    menu.event(key(KeyCode::Enter)),
    Some(Some(Task::Config(ConfigAction::Create { .. })))
  ));
}
