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
    assert!(output.status.code() == Some(status));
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

#[test]
fn config_conflicts_apply_to_the_whole_batch() {
  use std::fs;
  let tmp = tempfile::tempdir().unwrap();
  let run = |args: &[&str]| {
    installer()
      .current_dir(tmp.path())
      .args([
        "config",
        "create",
        "--dir",
        "draft",
        "--defaults",
      ])
      .args(args)
      .output()
      .unwrap()
  };
  assert!(run(&[]).status.success());
  let dir = tmp.path().join("draft");
  let a = dir.join("authority-server.toml");
  let c = dir.join("content-server.toml");
  let defaults = fs::read(&a).unwrap();
  fs::remove_file(&c).unwrap();
  fs::File::options()
    .write(true)
    .open(&a)
    .unwrap()
    .set_len(0)
    .unwrap();
  assert!(!run(&[]).status.success());
  assert!(run(&["--on-conflict", "cancel"]).status.success());
  assert!(!c.exists() && a.metadata().unwrap().len() == 0);
  assert!(run(&["--on-conflict", "backup"]).status.success());
  assert!(c.exists() && fs::read(&a).unwrap() == defaults);
  let backups = || {
    fs::read_dir(&dir)
      .unwrap()
      .flatten()
      .map(|e| e.path())
      .filter(|p| p.is_dir())
      .collect::<Vec<_>>()
  };
  let previous = backups();
  assert!(previous.len() == 1);
  assert!(
    previous[0]
      .join(a.file_name().unwrap())
      .metadata()
      .unwrap()
      .len()
      == 0
  );
  assert!(!previous[0].join(c.file_name().unwrap()).exists());
  assert!(
    run(&["--on-conflict", "overwrite"]).status.success()
  );
  assert!(backups() == previous);
}
