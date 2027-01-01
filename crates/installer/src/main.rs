//! Standalone entry point. It never searches the current directory for sources.
use anyhow::{Context, Result, ensure};
use clap::{Command, Subcommand};
use sousarc_installer::{
  Submission, Task,
  diagnostic::{self, Diagnostic, Stage},
  execute, menu, tui,
};
use std::{env, process::ExitCode};

fn command() -> Command {
  let all = Task::augment_subcommands(Command::new(
    "sousarc-installer",
  ));
  let actions = all
    .get_subcommands()
    .filter(|cmd| {
      !matches!(cmd.get_name(), "build" | "installer")
    })
    .cloned()
    .map(standalone_options);
  Command::new("sousarc-installer")
    .about("Install, update and manage SousARC without a build environment")
    .subcommands(actions)
    .subcommand_required(true)
    .arg_required_else_help(true)
}

// The shared parser still reads profile flags, but only the builder can
// choose them. --sha256 can also pin the implicit adjacent payload.
fn standalone_options(mut cmd: Command) -> Command {
  match cmd.get_name() {
    "deploy" => {
      cmd = cmd.mut_arg("debug", |a| a.hide(true)).about(
        "Install the selected services from a prebuilt payload",
      );
    }
    "update" => {}
    _ => return cmd,
  }
  cmd.mut_arg("release", |a| a.hide(true))
    .mut_arg("from", |a| a.help("Payload directory (default: payload next to this executable)"))
    .mut_arg("sha256", |_| {
      clap::Arg::new("sha256")
        .long("sha256")
        .value_name("HEX")
        .help("Check the SHA-256 of the payload index")
    })
}

fn main() -> ExitCode {
  sousarc_startup::install_panic_hook();
  let mut stage = Stage::Tool;
  let result = sousarc_startup::catch_startup_panic(
    std::panic::AssertUnwindSafe(|| run(&mut stage)),
  );
  match result {
    Ok(Ok(code)) => code,
    Ok(Err(error))
      if error
        .is::<sousarc_installer::conflict::Cancelled>() =>
    {
      ExitCode::SUCCESS
    }
    Ok(Err(error)) => Diagnostic::new(stage, &error).report(),
    Err(error) => error.report("sousarc-installer"),
  }
}

fn run(stage: &mut Stage) -> Result<ExitCode> {
  let exe = env::current_exe()
    .context("インストーラのパスを取得できません。")?;
  let root = exe
    .parent()
    .context("インストーラの場所を確認してください。")?;
  let payload = root.join("payload");
  let perform = |task: &Task, state: &mut Submission| {
    execute(task, state, Some(&payload))
  };
  if env::args_os().nth(1).is_none() && tui::has_terminal() {
    ensure!(
      tui::available(),
      "対話端末が必要です。sousarc-installer --help で引数を確認してください。"
    );
    *stage = Stage::Menu;
    menu::run(root, true, command(), perform)?;
    return Ok(ExitCode::SUCCESS);
  }
  let (task, choice): (Task, _) =
    match diagnostic::parse(command()) {
      Ok(task) => task,
      Err(code) => return Ok(code),
    };
  *stage = task.stage();
  if let Task::Deploy { options, .. }
  | Task::Update { options, .. } = &task
  {
    ensure!(
      !options.release
        && !matches!(task, Task::Deploy { debug: true, .. }),
      "ビルド種別は配布物の作成時に指定します。"
    );
  }
  let _choice = choice.map(sousarc_installer::conflict::select);
  perform(&task, &mut Submission::default())?;
  Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
  use super::*;
  use clap::FromArgMatches;
  #[test]
  fn standalone_commands_use_shared_arguments() {
    command().debug_assert();
    let args =
      ["tool", "update", "--dest", "app", "--with-logs"];
    let matches = command().try_get_matches_from(args).unwrap();
    assert!(matches!(
      Task::from_arg_matches(&matches).unwrap(),
      Task::Update {
        with_logs: true,
        ..
      }
    ));
    assert!(
      command()
        .try_get_matches_from([
          "tool",
          "deploy",
          "--dest",
          "app",
          "--with-logs"
        ])
        .is_err()
    );
    for name in
      ["build", "installer", "prepare", "dev-build", "preview"]
    {
      assert!(command().find_subcommand(name).is_none());
    }
    for name in ["deploy", "update"] {
      let matches = command()
        .try_get_matches_from([
          "tool", name, "--dest", "app", "--sha256", "abc",
        ])
        .unwrap();
      let options =
        match Task::from_arg_matches(&matches).unwrap() {
          Task::Deploy { options, .. }
          | Task::Update { options, .. } => options,
          _ => panic!("expected deploy or update"),
        };
      assert!(options.from.is_none());
      assert!(options.sha256.as_deref() == Some("abc"));
    }
  }
}
