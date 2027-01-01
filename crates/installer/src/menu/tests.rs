use super::*;
use clap::{Command, Subcommand};
use ratatui::{
  Terminal,
  backend::TestBackend,
  crossterm::event::{
    KeyCode::{
      Backspace, Char, Down, End, Enter, Esc, Home, Up,
    },
    KeyEvent, KeyModifiers,
  },
};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

fn press(
  menu: &mut Menu,
  code: KeyCode,
) -> Option<Option<Task>> {
  menu
    .event(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
}

fn navigate(menu: &mut Menu, codes: &[KeyCode]) {
  for &code in codes {
    assert!(press(menu, code).is_none());
  }
}

fn submit(menu: &mut Menu, text: &str) -> Option<Task> {
  menu.event(Event::Paste(text.to_owned()));
  press(menu, Enter).flatten()
}

fn prepare(m: &mut Menu, target: Target, debug: bool) {
  let task = press(m, Enter).flatten().unwrap();
  assert!(
    matches!(task, Task::PrepareInstall { target:t, debug:d } if t==target && d==debug)
  );
  assert_eq!(m.finish(&task, Flow::Done), Flow::Back);
  assert_eq!(m.page(), Page::Input(Field::Path(Job::Deploy)));
}

fn menu() -> Menu {
  let command =
    Task::augment_subcommands(Command::new("xtask"))
      .subcommand(Command::new("dev-build"))
      .subcommand(Command::new("preview"));
  Menu::new(Path::new("source"), false, command)
}

fn standalone() -> Menu {
  let command = Command::new("sousarc-installer")
    .subcommand(Command::new("deploy"))
    .subcommand(Command::new("update"))
    .subcommand(
      Command::new("verify")
        .arg(clap::Arg::new("dest").long("dest")),
    );
  Menu::new(Path::new("bin"), true, command)
}

#[test]
fn installer_review_preserves_input_and_system_skips_debug()
-> Result<()> {
  let mut m = menu();
  navigate(&mut m, &[Enter]);
  assert!(screen(&m)?.contains("インストーラの作成"));
  navigate(
    &mut m,
    &[Down, Enter, Enter, End, Enter, Down, Enter],
  );
  assert_eq!(
    m.page(),
    Page::Input(Field::Path(Job::Installer))
  );
  navigate(&mut m, &[Enter]);
  assert!(m.error.is_some());
  assert!(submit(&mut m, "配布 先.tar.gz").is_none());
  assert_eq!(m.page(), Page::InstallerReview);
  let review = screen(&m)?;
  for text in ["通常", "content", "Debug", "指定先"] {
    assert!(review.contains(text));
  }
  assert!(matches!(
    press(&mut m, Enter),
    Some(Some(Task::Installer(InstallerArgs {
      target: Target::Content, debug: true, system: false, out
    }))) if out == Path::new("配布 先.tar.gz")
  ));
  navigate(
    &mut m,
    &[Esc, Esc, Esc, Esc, Down, Enter, Home, Down, Enter],
  );
  assert_eq!(
    m.page(),
    Page::Input(Field::Path(Job::Installer))
  );
  navigate(&mut m, &[Enter]);
  let review = screen(&m)?;
  assert!(review.contains("システム"));
  assert!(review.contains("Release"));
  let task = press(&mut m, Enter).flatten().unwrap();
  assert!(matches!(
    &task,
    Task::Installer(InstallerArgs {
      target: Target::Authority, debug: false, system: true, out
    }) if out == Path::new("配布 先.tar.gz")
  ));
  assert_eq!(m.finish(&task, Flow::Back), Flow::Back);
  assert_eq!(m.page(), Page::InstallerReview);
  assert_eq!(m.finish(&task, Flow::Done), Flow::Back);
  assert_eq!(m.page(), Page::Complete(Job::Installer));
  navigate(&mut m, &[Enter, Enter, Down, Enter, Enter, Enter]);
  assert_eq!(m.page(), Page::Profile(Job::Installer));
  assert!(m.inputs.is_empty());
  assert_eq!(
    m.choices.profile(Job::Installer),
    Profile::Release
  );
  assert_eq!(m.target(Job::Installer), Target::All);
  Ok(())
}

#[test]
fn standalone_uses_adjacent_payload_for_every_target()
-> Result<()> {
  for (job, movement) in
    [(Job::Deploy, Home), (Job::Update, End)]
  {
    for (steps, target) in [
      (0, None),
      (1, Some(Target::All)),
      (2, Some(Target::Authority)),
      (3, Some(Target::Content)),
    ] {
      let mut m = standalone();
      let home = screen(&m)?;
      assert!(home.contains("sousarc-installer"));
      assert!(!home.contains("ビルド"));
      navigate(&mut m, &[Enter]);
      let delivery = screen(&m)?;
      assert!(
        delivery.contains("新規展開")
          && delivery.contains("アップデート")
      );
      assert!(
        !delivery.contains("コンパイル")
          && !delivery.contains("インストーラの作成")
      );
      navigate(&mut m, &[movement, Enter]);
      let dest = if steps == 0 { "/" } else { "root" };
      assert!(submit(&mut m, dest).is_none());
      assert_eq!(m.page(), Page::Targets(job));
      assert!(screen(&m)?.contains("payload/"));
      for _ in 0..steps {
        navigate(&mut m, &[Down]);
      }
      navigate(&mut m, &[Esc, Enter]);
      let task = press(&mut m, Enter).flatten().unwrap();
      let options = match (&task, job) {
        (
          Task::Deploy {
            options,
            debug: false,
            ..
          },
          Job::Deploy,
        )
        | (Task::Update { options, .. }, Job::Update) => {
          options
        }
        _ => panic!("unexpected task"),
      };
      assert_eq!(options.dest, Path::new(dest));
      assert_eq!(options.target, target);
      assert!(options.interactive && !options.release);
      assert!(
        options.from.is_none() && options.sha256.is_none()
      );
      assert_eq!(m.finish(&task, Flow::Done), Flow::Back);
      assert_eq!(m.page(), Page::Complete(job));
      navigate(&mut m, &[Enter, Enter]);
      assert_eq!(screen(&m)?, delivery);
      assert!(m.inputs.is_empty());
    }
  }
  Ok(())
}

#[test]
fn standalone_verify_and_help_follow_the_supplied_command()
-> Result<()> {
  let mut m = standalone();
  navigate(&mut m, &[Down, Down, Enter, End]);
  assert!(screen(&m)?.contains("配備物の署名検証"));
  navigate(&mut m, &[Enter, Esc, Enter]);
  let task = submit(&mut m, "root").unwrap();
  assert!(
    matches!(&task, Task::Verify { dest, with_logs: false } if dest == Path::new("root"))
  );
  assert_eq!(m.finish(&task, Flow::Done), Flow::Back);
  assert_eq!(m.page(), Page::Complete(Job::Signatures));
  navigate(&mut m, &[Esc, End, Up, Enter]);
  assert_eq!(m.page(), Page::Help);
  assert!(m.help.contains("sousarc-installer verify"));
  assert!(m.help.contains("--dest"));
  for omitted in ["build", "preview", "--debug", "--system"] {
    assert!(!m.help.contains(omitted));
  }
  navigate(&mut m, &[Esc]);
  assert_eq!(m.page(), Page::Home);
  Ok(())
}

#[test]
fn xtask_can_use_a_payload_or_return_to_local_build() {
  for (job, movement) in [(Job::Deploy, Up), (Job::Update, End)]
  {
    let mut m = menu();
    navigate(&mut m, &[Enter, End, movement, Enter]);
    if job == Job::Update {
      submit(&mut m, "root");
    }
    assert_eq!(m.page(), Page::Source(job));
    navigate(&mut m, &[Down, Enter]);
    if job == Job::Deploy {
      submit(&mut m, "root");
    }
    navigate(&mut m, &[Enter]);
    assert!(m.error.is_some());
    submit(&mut m, "unpacked/payload");
    submit(&mut m, "digest");
    assert_eq!(m.page(), Page::Targets(job));
    navigate(&mut m, &[End]);
    let task = press(&mut m, Enter).flatten().unwrap();
    let options = match (task, job) {
      (
        Task::Deploy {
          options,
          debug: false,
          ..
        },
        Job::Deploy,
      )
      | (Task::Update { options, .. }, Job::Update) => options,
      _ => panic!("unexpected task"),
    };
    assert_eq!(
      options.from.as_deref(),
      Some(Path::new("unpacked/payload"))
    );
    assert_eq!(options.sha256.as_deref(), Some("digest"));
    assert_eq!(options.target, Some(Target::Content));
    navigate(&mut m, &[Esc, Esc, Esc]);
    if job == Job::Deploy {
      navigate(&mut m, &[Esc, Up, Enter, Down, Enter]);
      prepare(&mut m, Target::All, true);
    } else {
      navigate(&mut m, &[Up]);
    }
    let task = press(&mut m, Enter).flatten().unwrap();
    let options = match (task, job) {
      (
        Task::Deploy {
          options,
          debug: true,
          ..
        },
        Job::Deploy,
      ) => {
        assert_eq!(options.target, Some(Target::All));
        options
      }
      (Task::Update { options, .. }, Job::Update) => {
        assert_eq!(options.target, None);
        options
      }
      _ => panic!("unexpected task"),
    };
    assert!(options.from.is_none() && options.sha256.is_none());
  }
}

fn screen(m: &Menu) -> Result<String> {
  let mut term = Terminal::new(TestBackend::new(100, 16))?;
  term.draw(|frame| m.draw(frame))?;
  Ok(
    term
      .backend()
      .buffer()
      .content()
      .iter()
      .map(|c| c.symbol())
      .collect::<String>()
      .replace(' ', ""),
  )
}

#[test]
fn success_waits_for_enter_then_starts_a_fresh_menu()
-> Result<()> {
  let mut m = menu();
  navigate(&mut m, &[Enter, Down, Down, Enter]);
  navigate(&mut m, &[Enter, Down, Enter, Down]);
  prepare(&mut m, Target::Authority, true);
  let task = submit(&mut m, "配備先").unwrap();
  assert_eq!(m.finish(&task, Flow::Done), Flow::Back);
  assert_eq!(m.page(), Page::Complete(Job::Deploy));

  let screen = screen(&m)?;
  assert!(screen.contains("■正常終了■"));
  assert!(
    screen.contains("タスク(新規展開)は正常に終了しました")
  );
  assert!(screen.contains("Enter:OK"));

  navigate(&mut m, &[Down, Char(' ')]);
  assert_eq!(m.page(), Page::Complete(Job::Deploy));
  navigate(&mut m, &[Enter]);
  assert_eq!(m.page(), Page::Home);
  assert!(m.inputs.is_empty());
  assert_eq!(
    m.choices.link(Page::Home),
    Link::Open(Page::Delivery)
  );
  assert_eq!(m.choices.profile(Job::Deploy), Profile::Release);
  assert_eq!(m.choices.role(Job::Deploy), None);
  navigate(&mut m, &[Enter, Enter, Enter, Enter, Enter]);
  let build = press(&mut m, Enter).flatten().unwrap();
  assert_eq!(m.finish(&build, Flow::Done), Flow::Back);
  assert_eq!(m.page(), Page::Complete(Job::Compile));
  navigate(&mut m, &[Enter]);
  navigate(&mut m, &[End]);
  assert_eq!(m.choices.link(Page::Home), Link::Exit);
  assert!(matches!(press(&mut m, Enter), Some(None)));
  Ok(())
}

#[test]
fn back_and_cancel_do_not_report_success() {
  let mut m = menu();
  navigate(&mut m, &[Enter, End, Enter]);
  submit(&mut m, "root");
  let task = press(&mut m, Enter).flatten().unwrap();
  assert_eq!(m.finish(&task, Flow::Back), Flow::Back);
  assert_eq!(m.page(), Page::Source(Job::Update));
  assert_eq!(m.path(Job::Update), Path::new("root"));
  assert_eq!(m.finish(&task, Flow::Cancel), Flow::Cancel);
  navigate(&mut m, &[Esc]);
  assert_eq!(m.page(), Page::Input(Field::Path(Job::Update)));
}

#[test]
fn compilation_multiselect_profiles_and_history() {
  let mut m = menu();
  navigate(&mut m, &[Enter, Enter]);
  let defaults = vec![
    Resource::Authority,
    Resource::Content,
    Resource::Wasm,
    #[cfg(target_os = "linux")]
    Resource::Logs,
  ];
  assert_eq!(m.choices.resources(), defaults);
  navigate(
    &mut m,
    &[Char(' '), Down, Char(' '), Down, Char(' ')],
  );
  if cfg!(target_os = "linux") {
    navigate(&mut m, &[End, Char(' '), Up, Up]);
  }
  navigate(&mut m, &[Enter]);
  assert!(m.error.is_some());
  navigate(&mut m, &[Down, Char(' '), Enter, Down, Enter]);
  assert!(submit(&mut m, "出力 先\n").is_none());
  assert_eq!(m.page(), Page::Review);
  navigate(&mut m, &[Esc, Backspace, Char('先'), Enter]);
  let Some(Some(Task::Build(args))) = press(&mut m, Enter)
  else {
    panic!("expected build")
  };
  assert!(args.debug);
  assert_eq!(args.resources, vec![Resource::Tests]);
  assert_eq!(args.out.unwrap(), Path::new("出力 先"));
  let mut m = menu();
  navigate(&mut m, &[Enter, Enter, Enter, Enter, Enter]);
  let Some(Some(Task::Build(args))) = press(&mut m, Enter)
  else {
    panic!("expected default build")
  };
  assert!(!args.debug);
  assert!(args.out.is_none());
  assert_eq!(args.resources, defaults);
}

#[test]
fn deploy_chooses_profile_and_target_update_uses_installed_metadata()
 {
  let mut m = menu();
  navigate(&mut m, &[Enter, Down, Down, Enter, Enter]);
  navigate(&mut m, &[Enter]);
  assert!(m.path(Job::Deploy).as_os_str().is_empty());
  prepare(&mut m, Target::All, false);
  navigate(&mut m, &[Enter]);
  assert!(m.error.is_some());
  assert!(matches!(
    submit(&mut m, "配備 先"),
    Some(Task::Deploy {
      tls: crate::distribution::TlsOptions {
        internal_tls: None,
        public_https: None,
        public_host: None
      },
      debug: false,
      options: Options {
        interactive: true,
        target: Some(Target::All),
        ..
      }
    })
  ));
  navigate(&mut m, &[Esc, Esc, Down, Enter, End]);
  prepare(&mut m, Target::Content, true);
  assert!(
    matches!(press(&mut m, Enter), Some(Some(Task::Deploy {
    tls: crate::distribution::TlsOptions { internal_tls: None, public_https: None, public_host: None }, debug: true, options: Options { interactive: true, target: Some(Target::Content), dest, .. }
  })) if dest == Path::new("配備 先"))
  );
  let mut m = menu();
  navigate(&mut m, &[Enter, End, Enter]);
  submit(&mut m, "root");
  assert!(
    matches!(press(&mut m, Enter), Some(Some(Task::Update { with_logs: false, options: Options {
    interactive: true, target: None, release: false, dest, ..
  }})) if dest == Path::new("root"))
  );
}

#[cfg(unix)]
#[test]
fn system_install_uses_bundle_and_does_not_reuse_previous_choices()
 {
  let mut m = menu();
  navigate(&mut m, &[Enter, Down, Down, Enter, Down, Enter]);
  submit(&mut m, "/");
  submit(&mut m, "bundle");
  submit(&mut m, "hex");
  assert!(
    matches!(press(&mut m, Enter).flatten(), Some(Task::Deploy {
    tls: crate::distribution::TlsOptions { internal_tls: None, public_https: None, public_host: None }, debug: false, options: Options { target: None, interactive: true, from: Some(dir), sha256: Some(digest), .. }
  }) if dir == Path::new("bundle") && digest == "hex")
  );
  navigate(&mut m, &[Esc, Esc, Esc, Esc, Up, Enter, Enter]);
  prepare(&mut m, Target::All, false);
  navigate(&mut m, &[Enter]);
  assert!(m.error.is_some());
  navigate(&mut m, &[Char('p')]);
  assert!(matches!(
    press(&mut m, Enter),
    Some(Some(Task::Deploy {
      options: Options {
        from: None,
        sha256: None,
        ..
      },
      ..
    }))
  ));
}

#[test]
fn manage_selects_flat_and_standard_files_or_edits_a_path() {
  let mut m = menu();
  navigate(
    &mut m,
    &[Down, Enter, Enter, Enter, Down, Enter, Enter],
  );
  assert!(matches!(
    submit(&mut m, "here"),
    Some(Task::Config(ConfigAction::Create {
      target: Target::Authority,
      dest: Some(_),
      dir: None,
      interactive: true,
      ..
    }))
  ));
  navigate(&mut m, &[Esc, Down, Enter]);
  assert!(matches!(
    press(&mut m, Enter),
    Some(Some(Task::Config(ConfigAction::Create {
      dest: None,
      dir: Some(_),
      ..
    })))
  ));
  navigate(&mut m, &[Esc, Esc, Esc, Down, Enter]);
  submit(&mut m, "settings.toml");
  navigate(&mut m, &[End]);
  assert!(
    matches!(press(&mut m, Enter), Some(Some(Task::Config(ConfigAction::Edit {
    path, role: Some(Role::Content)
  }))) if path == Path::new("settings.toml"))
  );
}

#[test]
fn read_only_checks_follow_the_requested_tree() {
  let mut m = menu();
  navigate(&mut m, &[Down, Down, Enter, Enter, Enter]);
  submit(&mut m, "config");
  assert!(matches!(
    press(&mut m, Enter),
    Some(Some(Task::Check(Check::Config { role: None, .. })))
  ));
  navigate(&mut m, &[Esc, Esc, Down, Enter]);
  assert!(matches!(
    submit(&mut m, "root"),
    Some(Task::Check(Check::Startup { .. }))
  ));
  navigate(&mut m, &[Esc, Esc, Down, Enter]);
  assert!(matches!(
    submit(&mut m, "root"),
    Some(Task::Check(Check::Ssdf { .. }))
  ));
  navigate(&mut m, &[Esc, Down, Enter, Enter]);
  assert!(matches!(
    press(&mut m, Enter),
    Some(Some(Task::Check(Check::Systemd(Systemd {
      scope: Scope::Preview,
      role: None,
      ..
    }))))
  ));
  navigate(&mut m, &[Esc, Down, Enter, Enter]);
  submit(&mut m, "authority-v3.service");
  assert!(
    matches!(submit(&mut m, ""), Some(Task::Check(Check::Systemd(Systemd {
    scope: Scope::System, authority_unit: Some(unit), content_unit: None, ..
  }))) if unit == "authority-v3.service")
  );
  navigate(&mut m, &[Esc, Esc, End, Enter]);
  assert!(matches!(
    submit(&mut m, "web"),
    Some(Task::Check(Check::Systemd(Systemd {
      scope: Scope::System,
      authority_unit: None,
      content_unit: Some(_),
      role: Some(Role::Content)
    })))
  ));
}

#[test]
fn help_includes_nested_arguments_and_handles_narrow_displays()
-> Result<()> {
  let mut m = menu();
  let mut backend = Terminal::new(TestBackend::new(25, 10))?;
  for steps in [
    &[End, Up, Enter][..],
    &[End],
    &[Esc, Home, Enter, Enter],
    &[Enter, Enter],
    &[Char('あ'), Enter],
  ] {
    navigate(&mut m, steps);
    backend.draw(|frame| m.draw(frame))?;
  }
  for flag in [
    "--out",
    "installer",
    "--system",
    "--internal-tls",
    "--public-https",
    "--public-host",
    "keys ed25519",
    "keys mtls",
    "--debug",
    "--authority-unit",
    "--defaults",
    "dev-build",
    "preview",
    "check startup",
  ] {
    assert!(m.help.contains(flag));
  }
  assert!(matches!(
    m.event(Event::Key(KeyEvent::new(
      Char('c'),
      KeyModifiers::CONTROL
    ))),
    Some(None)
  ));
  assert!(matches!(press(&mut menu(), Esc), Some(None)));
  Ok(())
}

#[test]
fn exit_follows_its_label_and_success_returns_home()
-> Result<()> {
  let mut m = menu();
  m.choices.reverse_rows();
  assert!(screen(&m)?.contains("›ビルド・展開"));
  navigate(&mut m, &[Enter, Home, Enter]);
  assert_eq!(m.page(), Page::Input(Field::Path(Job::Update)));
  submit(&mut m, "sample-root");
  let task = press(&mut m, Enter).flatten().unwrap();
  assert_eq!(m.finish(&task, Flow::Done), Flow::Back);
  m.choices.reverse_rows();
  navigate(&mut m, &[Enter]);
  assert_eq!(m.page(), Page::Home);
  assert!(screen(&m)?.contains("›ビルド・展開"));
  navigate(&mut m, &[Home, Down, Enter]);
  assert_eq!(m.page(), Page::Help);
  navigate(&mut m, &[Enter, Up]);
  assert!(screen(&m)?.contains("›終了"));
  assert!(matches!(press(&mut m, Enter), Some(None)));
  Ok(())
}

#[test]
fn reordered_build_preserves_checks_and_profile() -> Result<()>
{
  let mut m = menu();
  m.choices.reverse_rows();
  navigate(&mut m, &[Enter, Enter]);
  assert!(screen(&m)?.contains("›[x]Authority"));
  navigate(&mut m, &[Char(' '), Home]);
  if cfg!(target_os = "linux") {
    assert!(
      screen(&m)?.contains("›[x]ログ閲覧ツール（Linux）")
    );
    navigate(&mut m, &[Char(' '), Down]);
  }
  assert!(
    screen(&m)?.contains("›[]Rustテスト・補助プログラム")
  );
  navigate(&mut m, &[Char(' '), Enter]);
  assert!(screen(&m)?.contains("›Release最適化あり"));
  navigate(&mut m, &[Home, Esc]);
  assert!(
    screen(&m)?.contains("›[x]Rustテスト・補助プログラム")
  );
  m.choices.reverse_rows();
  navigate(&mut m, &[Enter]);
  assert!(screen(&m)?.contains("›Debugデバッグ用"));
  navigate(&mut m, &[Enter, Enter]);
  let Some(Some(Task::Build(args))) = press(&mut m, Enter)
  else {
    panic!("expected build")
  };
  assert!(args.debug);
  assert_eq!(
    args.resources,
    [Resource::Content, Resource::Wasm, Resource::Tests]
  );
  Ok(())
}

#[test]
fn reordered_deploy_and_settings_keep_separate_values()
-> Result<()> {
  let mut m = menu();
  m.choices.reverse_rows();
  navigate(&mut m, &[Enter, Up, Up, Enter]);
  navigate(&mut m, &[Enter]);
  assert!(screen(&m)?.contains("›Release実展開"));
  navigate(&mut m, &[Home, Enter, Home]);
  prepare(&mut m, Target::Content, true);
  m.event(Event::Paste("sample-deploy".into()));
  assert!(matches!(
    press(&mut m, Enter),
    Some(Some(Task::Deploy {
      tls: crate::distribution::TlsOptions {
        internal_tls: None,
        public_https: None,
        public_host: None
      },
      debug: true,
      options: Options {
        target: Some(Target::Content),
        ..
      }
    }))
  ));
  navigate(
    &mut m,
    &[Esc, Esc, Esc, Esc, Esc, Up, Enter, Enter],
  );
  assert!(screen(&m)?.contains("›作成"));
  navigate(&mut m, &[Enter, Enter]);
  assert!(screen(&m)?.contains("›配備ルート"));
  navigate(&mut m, &[Home, Enter]);
  assert!(matches!(
    submit(&mut m, "sample-flat"),
    Some(Task::Config(ConfigAction::Create {
      target: Target::All,
      dest: None,
      dir: Some(_),
      ..
    }))
  ));
  navigate(&mut m, &[Esc, Esc, Esc, Home, Enter]);
  submit(&mut m, "sample.toml");
  assert!(screen(&m)?.contains("›自動判定"));
  navigate(&mut m, &[Home]);
  assert!(matches!(
    press(&mut m, Enter),
    Some(Some(Task::Config(ConfigAction::Edit {
      role: Some(Role::Content),
      ..
    })))
  ));
  Ok(())
}

#[test]
fn reordered_checks_use_the_selected_service_and_scope()
-> Result<()> {
  let mut m = menu();
  m.choices.reverse_rows();
  navigate(&mut m, &[Up, Up, Enter, Enter, Enter]);
  submit(&mut m, "sample-config");
  assert!(matches!(
    press(&mut m, Enter),
    Some(Some(Task::Check(Check::Config { role: None, .. })))
  ));
  navigate(&mut m, &[Esc, Esc, Home, Enter]);
  assert!(matches!(
    submit(&mut m, "sample-check"),
    Some(Task::Check(Check::Startup { .. }))
  ));
  navigate(&mut m, &[Esc, Esc, Home, Enter, Enter]);
  assert!(matches!(
    press(&mut m, Enter),
    Some(Some(Task::Check(Check::Systemd(Systemd {
      scope: Scope::Preview,
      role: None,
      ..
    }))))
  ));
  navigate(&mut m, &[Esc, Home, Enter, Home, Enter]);
  assert_eq!(m.page(), Page::Input(Field::ContentUnit));
  assert!(matches!(
    submit(&mut m, "sample.service"),
    Some(Task::Check(Check::Systemd(Systemd {
      scope: Scope::System,
      role: Some(Role::Content),
      authority_unit: None,
      content_unit: Some(_)
    })))
  ));
  assert!(matches!(
    m.event(Event::Key(KeyEvent::new(
      Char('c'),
      KeyModifiers::CONTROL
    ))),
    Some(None)
  ));
  Ok(())
}

#[test]
fn output_hint_and_review_hide_sensitive_paths() -> Result<()> {
  let mut m = menu();

  navigate(&mut m, &[Enter, Enter, Enter, Enter]);
  let hint = screen(&m)?;
  assert!(hint.contains("既定の出力先"));
  assert!(!hint.contains("fake-root"));
  let path = "https://user:fake-output@example.invalid";
  for ch in path.chars() {
    navigate(&mut m, &[Char(ch)]);
  }
  assert!(!screen(&m)?.contains("fake-output"));
  navigate(&mut m, &[Enter]);
  let review = screen(&m)?;
  assert!(review.contains("出力先"));
  assert!(!review.contains("fake-output"));
  assert_eq!(m.path(Job::Compile), Path::new(path));
  Ok(())
}

#[test]
fn key_generation_requires_review_and_returns_home()
-> Result<()> {
  for (movement, job) in [
    (Home, Job::Ed25519),
    (Down, Job::Mtls),
    (End, Job::DevCerts),
  ] {
    let mut m = menu();
    navigate(
      &mut m,
      &[Down, Enter, Down, Enter, movement, Enter],
    );
    assert_eq!(m.page(), Page::Input(Field::Path(job)));
    assert!(submit(&mut m, "鍵の保存先").is_none());
    assert_eq!(m.page(), Page::KeyReview(job));
    let summary = screen(&m)?;
    assert!(
      summary.contains("指定先")
        && summary.contains("置換前に確認します")
    );
    navigate(&mut m, &[Esc, Enter]);
    let task = press(&mut m, Enter).flatten().unwrap();
    let path = match (&task, job) {
      (
        Task::Keys(KeyAction::Ed25519 { dir }),
        Job::Ed25519,
      ) => dir,
      (Task::Keys(KeyAction::Mtls { dest }), Job::Mtls) => dest,
      (Task::DevCerts { dir }, Job::DevCerts) => dir,
      _ => panic!("wrong key action"),
    };
    assert_eq!(path, Path::new("鍵の保存先"));
    assert_eq!(m.finish(&task, Flow::Done), Flow::Back);
    assert_eq!(m.page(), Page::Complete(job));
    navigate(&mut m, &[Enter]);
    assert_eq!(m.page(), Page::Home);
  }
  Ok(())
}
