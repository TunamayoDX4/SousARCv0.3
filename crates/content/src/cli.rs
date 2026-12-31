use clap::{CommandFactory, FromArgMatches};
use sousarc_layout::ServerArgs;
use sousarc_logging::{
  Code, LogWrapperDiagnostic, Service, diagnose,
};
use std::{
  io::{self, Write},
  process::ExitCode,
};

#[derive(clap::Parser)]
#[command(
  name = "sousarc-content-server",
  bin_name = "sousarc-content-server",
  disable_help_flag = true
)]
struct Args {
  #[command(flatten)]
  server: ServerArgs,
  // Validate trailing arguments even when help comes first.
  #[arg(short, long, help = "Print help")]
  help: bool,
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

pub(super) fn arguments() -> Result<ServerArgs, ExitCode> {
  let matches = command()
    .try_get_matches()
    .map_err(|_| usage(Usage::Invalid))?;
  let args = Args::from_arg_matches(&matches)
    .map_err(|_| usage(Usage::Invalid))?;
  if args.help {
    return Err(usage(Usage::Help));
  }
  Ok(args.server)
}
