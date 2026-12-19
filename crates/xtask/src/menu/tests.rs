use super::*;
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

fn press(
  menu: &mut Menu<'_>,
  code: KeyCode,
) -> Option<Option<Task>> {
  menu
    .event(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
}

fn navigate(menu: &mut Menu<'_>, codes: &[KeyCode]) {
  for &code in codes {
    assert!(
      press(menu, code).is_none(),
      "unexpected task after {code:?}"
    );
  }
}

fn submit(menu: &mut Menu<'_>, text: &str) -> Option<Task> {
  menu.event(Event::Paste(text.to_owned()));
  press(menu, Enter).flatten()
}

fn menu() -> Menu<'static> {
  Menu::new(Path::new("source"))
}

#[test]
fn success_waits_for_enter_then_starts_a_fresh_menu()
-> Result<()> {
  let mut m = menu();
  navigate(&mut m, &[Enter, Down, Enter]);
  submit(&mut m, "配備先");
  navigate(&mut m, &[Down, Enter, Down]);
  let task = press(&mut m, Enter).flatten().unwrap();
  assert_eq!(m.finish(&task, Flow::Done), Flow::Back);
  assert_eq!(m.page(), Page::Complete(Job::Deploy));

  let mut term = Terminal::new(TestBackend::new(60, 10))?;
  term.draw(|frame| m.draw(frame))?;
  let screen = term
    .backend()
    .buffer()
    .content()
    .iter()
    .map(|c| c.symbol())
    .collect::<String>()
    .replace(' ', "");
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
  assert!(m.cursors.is_empty());
  navigate(&mut m, &[Enter, Enter, Enter, Enter, Enter]);
  let build = press(&mut m, Enter).flatten().unwrap();
  assert_eq!(m.finish(&build, Flow::Done), Flow::Back);
  assert_eq!(m.page(), Page::Complete(Job::Compile));
  navigate(&mut m, &[Enter]);
  navigate(&mut m, &[End]);
  assert_eq!(Page::Home.options()[m.index(Page::Home)], "終了");
  assert!(matches!(press(&mut m, Enter), Some(None)));
  Ok(())
}

#[test]
fn back_and_cancel_do_not_report_success() {
  let mut m = menu();
  navigate(&mut m, &[Enter, End, Enter]);
  let task = submit(&mut m, "root").unwrap();
  assert_eq!(m.finish(&task, Flow::Back), Flow::Back);
  assert_eq!(m.page(), Page::Input(Field::Path(Job::Update)));
  assert_eq!(m.path(Job::Update), Path::new("root"));
  assert_eq!(m.finish(&task, Flow::Cancel), Flow::Cancel);
  assert_eq!(m.page(), Page::Input(Field::Path(Job::Update)));
}

#[test]
fn compilation_multiselect_profiles_and_history() {
  let mut m = menu();
  navigate(&mut m, &[Enter, Enter]);
  assert_eq!(m.selected, [true, true, true, false]);
  navigate(
    &mut m,
    &[Char(' '), Down, Char(' '), Down, Char(' '), Enter],
  );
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
  assert_eq!(args.resources, &Resource::INDIVIDUAL[..3]);
}

#[test]
fn deploy_chooses_profile_and_target_update_uses_installed_metadata()
 {
  let mut m = menu();
  navigate(&mut m, &[Enter, Down, Enter, Enter]);
  assert!(m.error.is_some());
  assert!(submit(&mut m, "配備 先").is_none());
  navigate(&mut m, &[Enter]);
  assert!(matches!(
    press(&mut m, Enter),
    Some(Some(Task::Deploy {
      debug: false,
      options: Options {
        interactive: true,
        target: Some(Target::All),
        ..
      }
    }))
  ));
  navigate(&mut m, &[Esc, Down, Enter, End]);
  assert!(
    matches!(press(&mut m, Enter), Some(Some(Task::Deploy {
    debug: true, options: Options { interactive: true, target: Some(Target::Content), dest, .. }
  })) if dest == Path::new("配備 先"))
  );
  let mut m = menu();
  navigate(&mut m, &[Enter, End, Enter]);
  assert!(
    matches!(submit(&mut m, "root"), Some(Task::Update(Options {
    interactive: true, target: None, release: false, dest, ..
  })) if dest == Path::new("root"))
  );
}

#[cfg(unix)]
#[test]
fn system_install_uses_bundle_and_does_not_reuse_previous_choices()
 {
  let mut m = menu();
  navigate(&mut m, &[Enter, Down, Enter]);
  submit(&mut m, "/");
  submit(&mut m, "bundle");
  assert!(matches!(submit(&mut m, "hex"), Some(Task::Deploy {
    debug: false, options: Options { target: None, interactive: true, from: Some(dir), sha256: Some(digest), .. }
  }) if dir == Path::new("bundle") && digest == "hex"));
  navigate(&mut m, &[Esc, Esc, Char('p'), Enter, Enter]);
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
    "--debug",
    "--authority-unit",
    "--defaults",
    "dev-build",
    "preview",
    "check startup",
  ] {
    assert!(m.help.contains(flag), "{flag}");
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
