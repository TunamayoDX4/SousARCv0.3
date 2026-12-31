use clap::{
  CommandFactory, FromArgMatches, Subcommand, error::ErrorKind,
};
use sousarc_layout::ServerArgs;
use sousarc_logging::{
  Code, LogWrapperDiagnostic, Service, diagnose,
};
use std::{
  io::{self, Write},
  path::{Component, PathBuf},
  process::ExitCode,
};

#[derive(clap::Parser)]
#[command(
  name = "sousarc-content-server",
  bin_name = "sousarc-content-server"
)]
pub(super) struct Args {
  #[command(flatten)]
  pub server: ServerArgs,
  #[command(subcommand)]
  pub command: Option<Command>,
}

#[derive(Subcommand)]
pub(super) enum Command {
  /// 許可済みの閲覧用ディレクトリにログを渡す
  ViewLogs {
    #[arg(long, value_name = "PATH", value_parser = view_root, conflicts_with = "build_info")]
    view_root: PathBuf,
  },
}

fn view_root(raw: &str) -> Result<PathBuf, &'static str> {
  let path = PathBuf::from(raw);
  if path.is_absolute()
    && path.parent().is_some()
    && !path
      .components()
      .any(|part| part == Component::ParentDir)
  {
    Ok(path)
  } else {
    Err(
      "閲覧先には専用ディレクトリの絶対パスを指定してください。",
    )
  }
}

// Only the fixed command definition and a static hint can reach stdio.
enum Usage {
  Help,
  Invalid,
}

fn command() -> clap::Command {
  Args::command()
    .mut_arg("root_dir", |arg| arg.hide_env_values(true))
}

#[expect(
  clippy::disallowed_methods,
  reason = "Fixed command help and usage only"
)]
fn usage(kind: Usage) -> ExitCode {
  let (result, code) = match kind {
    Usage::Help => {
      let help = command().render_help();
      (
        io::stdout()
          .lock()
          .write_all(help.to_string().as_bytes()),
        ExitCode::SUCCESS,
      )
    }
    Usage::Invalid => {
      const HINT: &[u8] = "sousarc-content-server の引数が不正です。--config は廃止されました。--help で用法を確認してください。\n".as_bytes();
      (io::stderr().lock().write_all(HINT), ExitCode::from(2))
    }
  };
  if result.is_err() {
    diagnose(
      LogWrapperDiagnostic::new(Code::LogIo)
        .service(Service::Content),
    );
    return ExitCode::FAILURE;
  }
  code
}

pub(super) fn arguments() -> Result<Args, ExitCode> {
  let matches =
    command().try_get_matches().map_err(|error| {
      usage(if error.kind() == ErrorKind::DisplayHelp {
        Usage::Help
      } else {
        Usage::Invalid
      })
    })?;
  let args = Args::from_arg_matches(&matches)
    .map_err(|_| usage(Usage::Invalid))?;
  if args.server.build_info && args.command.is_some() {
    return Err(usage(Usage::Invalid));
  }
  Ok(args)
}
