use std::{
  io::{self, Write},
  process::ExitCode,
};

#[derive(Clone, Copy)]
pub enum Mode {
  Measure,
  Web,
}

pub enum Failure {
  Usage,
  Output,
  Panic,
}

#[expect(
  clippy::disallowed_methods,
  reason = "The SSDF examples only report fixed failure stages"
)]
fn write_failure(failure: Failure) {
  let message: &[u8] = match failure {
    Failure::Usage => b"ssdf.cost.usage: [--web]\n",
    Failure::Output => b"ssdf.cost.output\n",
    Failure::Panic => b"ssdf.cost.panic\n",
  };
  let _ = io::stderr().write_all(message);
}

pub fn execute(
  run: fn(Mode) -> Result<(), Failure>,
) -> ExitCode {
  std::panic::set_hook(Box::new(|_| {
    write_failure(Failure::Panic)
  }));
  let mut args = std::env::args_os().skip(1);
  let mode = match (args.next(), args.next()) {
    (None, None) => Mode::Measure,
    (Some(arg), None) if arg == "--web" => Mode::Web,
    _ => {
      write_failure(Failure::Usage);
      return ExitCode::from(2);
    }
  };
  match run(mode) {
    Ok(()) => ExitCode::SUCCESS,
    Err(failure) => {
      write_failure(failure);
      ExitCode::FAILURE
    }
  }
}
