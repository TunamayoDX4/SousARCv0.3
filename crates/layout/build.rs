// Both xtask and the servers can check the target without trusting
// arbitrary text returned by a compiler wrapper or a signed file.
use std::{env, fs, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
  if let (Ok(target), Some(dir)) =
    (env::var("TARGET"), env::var_os("OUT_DIR"))
    && target
      .bytes()
      .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    && fs::write(PathBuf::from(dir).join("target"), target)
      .is_ok()
  {
    ExitCode::SUCCESS
  } else {
    ExitCode::FAILURE
  }
}
