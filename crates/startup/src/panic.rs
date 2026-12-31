use crate::StartupError;
use std::{
  cell::Cell,
  io::Write,
  panic::{self, UnwindSafe},
};

thread_local! {
  static CATCHING_STARTUP: Cell<bool> = const { Cell::new(false) };
}

/// Install once at the beginning of main, before parsing arguments.
/// Only a startup panic caught on this same thread is reported by its caller.
pub fn install_panic_hook() {
  panic::set_hook(Box::new(|_| {
    if !CATCHING_STARTUP.try_with(Cell::get).unwrap_or(false) {
      emergency_notice();
    }
  }));
}

#[expect(
  clippy::disallowed_methods,
  reason = "Panic hook duplicates stderr to write a constant message"
)]
fn emergency_notice() {
  // Write directly to a duplicate of stderr. The normal stderr lock
  // may be held by the failing thread or a blocked writer.
  #[cfg(unix)]
  let stream = {
    use std::os::fd::AsFd;
    std::io::stderr().as_fd().try_clone_to_owned()
  };
  #[cfg(windows)]
  let stream = {
    use std::os::windows::io::AsHandle;
    std::io::stderr().as_handle().try_clone_to_owned()
  };
  #[cfg(any(unix, windows))]
  if let Ok(stream) = stream {
    let _ =
      std::fs::File::from(stream).write_all(b"SousARC PANIC\n");
  }
  #[cfg(not(any(unix, windows)))]
  let _ = std::io::stderr().write_all(b"SousARC PANIC\n");
}

/// Protect synchronous runtime construction without replacing the process
/// hook or silencing panics in concurrent tasks.
pub fn catch_startup_panic<T>(
  build: impl FnOnce() -> T + UnwindSafe,
) -> Result<T, StartupError> {
  let previous = CATCHING_STARTUP.replace(true);
  let result = panic::catch_unwind(build);
  CATCHING_STARTUP.set(previous);
  result.map_err(|_| {
    StartupError::new(
      "実行環境の初期化",
      "非同期ランタイムを開始できません。",
      "実行ユーザーのスレッド上限とシステムの空きメモリーを確認してください。",
    )
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::process::{Command, Stdio};

  #[test]
  fn panic_notice_is_fixed_and_caught_startup_is_reported_once()
  {
    const CHILD: &str = "SOUSARC_TEST_PANIC_HOOK";
    if std::env::var_os(CHILD).is_some() {
      install_panic_hook();
      let result = catch_startup_panic(|| {
        // A parallel panic must still reach the emergency hook.
        let worker =
          std::thread::spawn(|| panic!("private-worker"));
        assert!(worker.join().is_err());
        panic!("private-startup");
      });
      let error = result.unwrap_err();
      assert!(
        error.report("private-program")
          == std::process::ExitCode::FAILURE
      );
      assert!(
        panic::catch_unwind(|| panic!("private-later"))
          .is_err()
      );
      return;
    }
    let mut command =
      Command::new(std::env::current_exe().unwrap());
    command.args(["--exact", "panic::tests::panic_notice_is_fixed_and_caught_startup_is_reported_once"])
      .env(CHILD, "1")
      .env("RUST_BACKTRACE", "full")
      .env("RUST_LIB_BACKTRACE", "1")
      .env("RUST_LOG", "trace");
    let output = command.output().unwrap();
    assert!(output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(stderr.matches("SousARC PANIC\n").count(), 2);
    assert_eq!(
      stderr.matches("の起動に失敗しました。").count(),
      1
    );
    assert!(stderr.contains("工程　実行環境の初期化"));
    assert!(!stderr.contains("private-"));
    assert!(!stderr.contains("backtrace"));
    assert!(!stderr.contains(".rs:"));
    assert!(
      !String::from_utf8_lossy(&output.stdout)
        .contains("private-")
    );

    let mut child = command
      .stdout(Stdio::null())
      .stderr(Stdio::piped())
      .spawn()
      .unwrap();
    drop(child.stderr.take());
    assert!(child.wait().unwrap().success());
  }
}
