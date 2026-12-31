use crate::{Capture, Expected, Failure, Secrets};
use nix::fcntl::{FcntlArg, OFlag, fcntl};
use std::{
  io::{ErrorKind, Read},
  os::unix::{io::AsFd, process::CommandExt},
  path::Path,
  process::{Child, Command, ExitStatus, Stdio},
  time::{Duration, Instant},
};

/// テスト用の子だけを独立したプロセスグループに置く。
/// stdout と stderr は各 limit バイトまで。失敗時は捕捉結果を破棄する。
pub fn capture_command(
  command: &mut Command,
  timeout: Duration,
  limit: usize,
) -> Result<(i32, Capture), Failure> {
  let start = Instant::now();
  // A concurrent fork can retain a writable descriptor for a
  // just-created fixture until exec. Retry only before it starts.
  // The original deadline covers both launch and pipe collection.
  let mut delays = [2, 4, 8, 16, 32, 64].into_iter();
  let mut child = loop {
    if start.elapsed() >= timeout {
      return Err(Failure::Timeout);
    }
    match command
      .process_group(0)
      .stdin(Stdio::null())
      .stdout(Stdio::piped())
      .stderr(Stdio::piped())
      .spawn()
    {
      Ok(child) => break child,
      Err(e) if e.kind() == ErrorKind::ExecutableFileBusy => {
        let ms = delays.next().ok_or(Failure::CaptureIo)?;
        std::thread::sleep(
          Duration::from_millis(ms)
            .min(timeout.saturating_sub(start.elapsed())),
        );
      }
      Err(_) => return Err(Failure::CaptureIo),
    }
  };
  let result = collect(
    &mut child,
    timeout.saturating_sub(start.elapsed()),
    limit,
  );
  if result.is_err() {
    // SAFETY: process_group(0) で作った子専用のグループ。回収前の子の PID を使う。
    if let Ok(group) = libc::pid_t::try_from(child.id()) {
      unsafe { libc::killpg(group, libc::SIGKILL) };
    }
    let _ = child.kill();
    let _ = child.wait();
  }
  let (status, captured) = result?;
  Ok((status.code().ok_or(Failure::ExitStatus)?, captured))
}

fn nonblocking(pipe: impl AsFd) -> Result<(), Failure> {
  let flags = fcntl(&pipe, FcntlArg::F_GETFL)
    .map_err(|_| Failure::CaptureIo)?;
  let flags =
    OFlag::from_bits_retain(flags) | OFlag::O_NONBLOCK;
  fcntl(pipe, FcntlArg::F_SETFL(flags))
    .map_err(|_| Failure::CaptureIo)?;
  Ok(())
}

fn drain(
  pipe: &mut impl Read,
  data: &mut Vec<u8>,
  limit: usize,
) -> Result<bool, Failure> {
  let mut buffer = [0; 8192];
  match pipe.read(&mut buffer) {
    Ok(0) => Ok(true),
    Ok(size) => {
      if size > limit.saturating_sub(data.len()) {
        return Err(Failure::Limit);
      }
      data.extend_from_slice(&buffer[..size]);
      Ok(false)
    }
    Err(error)
      if matches!(
        error.kind(),
        ErrorKind::WouldBlock | ErrorKind::Interrupted
      ) =>
    {
      Ok(false)
    }
    Err(_) => Err(Failure::CaptureIo),
  }
}

fn collect(
  child: &mut Child,
  timeout: Duration,
  limit: usize,
) -> Result<(ExitStatus, Capture), Failure> {
  let start = Instant::now();
  let mut stdout =
    child.stdout.take().ok_or(Failure::CaptureIo)?;
  let mut stderr =
    child.stderr.take().ok_or(Failure::CaptureIo)?;
  nonblocking(&stdout)?;
  nonblocking(&stderr)?;
  let (mut out, mut err) = (Vec::new(), Vec::new());
  loop {
    if start.elapsed() >= timeout {
      return Err(Failure::Timeout);
    }
    let before = out.len() + err.len();
    let out_done = drain(&mut stdout, &mut out, limit)?;
    let err_done = drain(&mut stderr, &mut err, limit)?;
    // 両方の EOF まで PID を保持する。子孫がパイプを保持しても期限で止める。
    if out_done
      && err_done
      && let Some(status) =
        child.try_wait().map_err(|_| Failure::CaptureIo)?
    {
      let mut captured = Capture::default();
      captured.add("stdout", out)?;
      captured.add("stderr", err)?;
      return Ok((status, captured));
    }
    if before == out.len() + err.len() {
      std::thread::sleep(Duration::from_millis(2));
    }
  }
}

/// Q03 の help と不正引数だけを実行する。固定文の出現と反対側の空出力も照合する。
pub fn check_cli(
  binary: &Path,
  help: &[u8],
  usage_error: &[u8],
) -> Result<(), Failure> {
  let mut secrets = Secrets::default();
  for value in [
    "SYNTHETIC_PROGRAM",
    "SYNTHETIC_ROOT",
    "SYNTHETIC_BAD_ARG",
  ] {
    secrets.add(value)?;
  }
  for (arg, expected, stream, empty, token) in [
    ("--help", 0, "stdout", "stderr", help),
    (
      "--SYNTHETIC_BAD_ARG",
      2,
      "stderr",
      "stdout",
      usage_error,
    ),
  ] {
    let mut command = Command::new(binary);
    command
      .arg0("SYNTHETIC_PROGRAM")
      .arg(arg)
      .env_clear()
      .envs([
        ("SOUSARC_ROOT_DIR", "/SYNTHETIC_ROOT"),
        ("RUST_LOG", "trace"),
        ("RUST_BACKTRACE", "full"),
        ("RUST_LIB_BACKTRACE", "1"),
        ("LANG", "C"),
        ("NO_COLOR", "1"),
      ]);
    let (code, captured) = capture_command(
      &mut command,
      Duration::from_secs(5),
      1024 * 1024,
    )?;
    if code != expected {
      return Err(Failure::ExitStatus);
    }
    captured.check(
      &["stdout", "stderr"],
      &secrets,
      &[Expected {
        stream,
        token,
        count: 1,
      }],
    )?;
    captured.exact(empty, b"")?;
  }
  Ok(())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
  use super::*;
  use std::fs;

  #[test]
  fn busy_fixture_starts_after_the_writable_copy_closes() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("fixture");
    fs::copy("/bin/true", &path).unwrap();
    let writable =
      fs::OpenOptions::new().write(true).open(&path).unwrap();
    let mut command = Command::new(&path);
    assert!(matches!(
      capture_command(
        &mut command,
        Duration::from_millis(4),
        128
      ),
      Err(Failure::Timeout)
    ));
    // Model another thread's fork holding the write descriptor
    // until exec. Releasing it must allow this command to start.
    let closer = std::thread::spawn(move || {
      std::thread::sleep(Duration::from_millis(24));
      drop(writable);
    });
    let result = capture_command(
      &mut command,
      Duration::from_secs(3),
      128,
    );
    closer.join().unwrap();
    assert!(matches!(result, Ok((0, _))));
  }
}
