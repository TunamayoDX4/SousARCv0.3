//! Standalone entry point. It never searches the current directory for sources.
use anyhow::{Context, Result, ensure};
use clap::{Command, FromArgMatches, Subcommand};
use sousarc_installer::{
  Submission, Task, display, execute, menu, tui,
};
use std::{
  env,
  io::{self, IsTerminal},
  path::Path,
};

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

fn main() -> Result<()> {
  let exe = env::current_exe()
    .context("インストーラのパスを取得できません。")?;
  let root = exe
    .parent()
    .context("インストーラの場所を確認してください。")?;
  let payload = root.join("payload");
  let perform = |task: &Task, state: &mut Submission| {
    execute(task, state, Some(&payload))
  };
  if env::args_os().nth(1).is_none()
    && io::stdin().is_terminal()
    && io::stdout().is_terminal()
  {
    ensure!(
      tui::available(),
      "対話端末が必要です。sousarc-installer --help で引数を確認してください。"
    );
    return menu::run(root, true, command(), perform);
  }
  let matches =
    command().try_get_matches().unwrap_or_else(|err| {
      if err.use_stderr()
        && env::args_os().skip(1).any(|v| {
          display::path(Path::new(&v)) == display::HIDDEN
        })
      {
        clap::Error::raw(
          err.kind(),
          "引数が不正です。入力値は非表示です。\n",
        )
        .exit()
      }
      err.exit()
    });
  let task = Task::from_arg_matches(&matches)?;
  if let Task::Deploy { options, .. } | Task::Update(options) =
    &task
  {
    ensure!(
      !options.release
        && !matches!(task, Task::Deploy { debug: true, .. }),
      "ビルド種別は配布物の作成時に指定します。"
    );
  }
  perform(&task, &mut Submission::default())?;
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn standalone_commands_use_shared_arguments() {
    command().debug_assert();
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
          | Task::Update(options) => options,
          _ => panic!("expected deploy or update"),
        };
      assert!(options.from.is_none());
      assert_eq!(options.sha256.as_deref(), Some("abc"));
    }
  }
}
