//! Process isolation for installer and xtask. Call before adding any
//! explicit protocol environment, e.g. the validated build-info JSON.
use std::{
  env,
  ffi::OsStr,
  io::{self, Read},
  process::{Command, ExitStatus, Stdio},
};

pub fn command(program: impl AsRef<OsStr>) -> Command {
  let mut child = Command::new(program);
  child
    .env_clear()
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());
  for key in [
    "PATH",
    "HOME",
    "USERPROFILE",
    "SystemRoot",
    "WINDIR",
    "ComSpec",
    "PATHEXT",
    "TMPDIR",
    "TMP",
    "TEMP",
    "CARGO_HOME",
    "RUSTUP_HOME",
    "RUSTUP_TOOLCHAIN",
    "RUSTC",
    "CARGO_BUILD_RUSTC",
    "CARGO",
    "GIT_CONFIG_NOSYSTEM",
  ] {
    if let Some(value) = env::var_os(key) {
      child.env(key, value);
    }
  }
  child
}

#[cfg(target_os = "linux")]
pub fn systemd(program: &str) -> Command {
  let mut child = command(program);
  for key in ["XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS"] {
    if let Some(value) = env::var_os(key) {
      child.env(key, value);
    }
  }
  child.env("SYSTEMD_PAGER", "cat").env("LC_ALL", "C");
  child
}

/// Consume only a bounded stdout protocol. Never pipe stderr. Drop the
/// read end and terminate a child that sends more data than we accept.
pub fn capture(
  child: &mut Command,
  limit: usize,
) -> io::Result<(ExitStatus, Vec<u8>)> {
  let mut process = child
    .stdin(Stdio::null())
    .stderr(Stdio::null())
    .stdout(Stdio::piped())
    .spawn()?;
  let mut bytes = Vec::new();
  let read = process
    .stdout
    .take()
    .ok_or_else(|| io::Error::other("missing child pipe"))
    .and_then(|pipe| {
      pipe.take(limit as u64 + 1).read_to_end(&mut bytes)
    });
  if read.is_err() || bytes.len() > limit {
    let _ = process.kill();
  }
  let status = process.wait()?;
  read?;
  if bytes.len() > limit {
    return Err(io::Error::new(
      io::ErrorKind::InvalidData,
      "oversized child response",
    ));
  }
  Ok((status, bytes))
}
