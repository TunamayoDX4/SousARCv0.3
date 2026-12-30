#![cfg(unix)]

#[cfg(target_os = "linux")]
use std::{fs, process::Stdio};
use std::{os::unix::process::CommandExt, process::Command};

fn installer() -> Command {
  let mut command =
    Command::new(env!("CARGO_BIN_EXE_sousarc-installer"));
  command
    .arg0("PrivateProgram")
    .env("RUST_LOG", "trace")
    .env("RUST_BACKTRACE", "full")
    .env("RUST_LIB_BACKTRACE", "1")
    .env("SOUSARC_DATABASE_URL", "PrivateEnv");
  command
}

#[test]
fn parse_and_operation_failures_are_fixed_and_help_is_separate()
{
  let tmp = tempfile::tempdir().unwrap();
  for (args, status) in [
    (&["update", "--unexpected", "PrivateArgument"][..], 2),
    (&["verify", "--dest", "PrivatePath"], 1),
    (&["check", "config", "PrivatePath"], 1),
  ] {
    let output = installer()
      .current_dir(tmp.path())
      .args(args)
      .output()
      .unwrap();
    assert_eq!(output.status.code(), Some(status));
    assert!(output.stdout.is_empty());
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(
      !text.contains("Private") && !text.contains("backtrace")
    );
    assert_eq!(
      text
        .matches(if status == 2 {
          "引数が不正"
        } else {
          "工程　"
        })
        .count(),
      1
    );
  }
  let help =
    installer().args(["verify", "--help"]).output().unwrap();
  assert!(help.status.success() && help.stderr.is_empty());
  let text = String::from_utf8_lossy(&help.stdout);
  assert!(text.contains("--dest") && !text.contains("Private"));
  for args in [
    &["verify", "--dest", "PrivateArgument", "--help"][..],
    &["help", "verify"],
  ] {
    let help = installer().args(args).output().unwrap();
    assert!(help.status.success() && help.stderr.is_empty());
    let text = String::from_utf8_lossy(&help.stdout);
    assert!(
      text.contains("--dest") && !text.contains("Private")
    );
  }
}

#[cfg(target_os = "linux")]
#[test]
fn failed_help_write_returns_failure_once() {
  let output = installer()
    .arg("--help")
    .stdout(Stdio::from(fs::File::create("/dev/full").unwrap()))
    .output()
    .unwrap();
  assert_eq!(output.status.code(), Some(1));
  let text = String::from_utf8_lossy(&output.stderr);
  assert_eq!(text.matches("工程　").count(), 1);
  assert!(
    !text.contains("Private") && !text.contains("backtrace")
  );
}
