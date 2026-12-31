#![cfg(target_os = "linux")]

use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::process::Command;

const LOGS: &str = env!("CARGO_BIN_EXE_sousarc-logs");

#[test]
fn cli_diagnostics_are_fixed_and_non_tty_fails_closed() {
  let run = |args: &[&str]| {
    Command::new(LOGS).args(args).output().unwrap()
  };
  for args in [
    &[][..],
    &["--root", ""],
    &["--root", ".."],
    &["--root", "/tmp/../private"],
    &["--root", "relative/../private"],
    &["--root", "/view", "sample-private-value"],
    &["--view-root", "/view"],
    &["view-logs", "--root", "/view"],
    &["--root", "/view", "--role", "sample-private-value"],
    &["--root", "/view", "--file", "sample-private-value"],
    &[
      "--root",
      "/view",
      "--role",
      "content",
      "--file",
      "conn_content.log",
    ],
    &["--root", "/view", "--audit"],
  ] {
    let result = run(args);
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    assert!(result.stderr == "引数が不正です。sousarc-logs --help を参照してください。\n".as_bytes());
  }
  for root in [".", "/", "relative", "/private"] {
    let result = run(&["--root", root]);
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    assert!(result.stderr == "対話端末が必要です。標準入力と標準出力を確認してください。\n".as_bytes());
  }
  for flag in ["--help", "--version"] {
    let result = run(&[flag]);
    assert!(result.status.success());
    assert!(
      !result.stdout.is_empty() && result.stderr.is_empty()
    );
    if flag == "--help" {
      let help = std::str::from_utf8(&result.stdout).unwrap();
      assert!(help.contains("JSONL v1"));
      assert!(help.contains("--root ROOT"));
      assert!(help.contains("直近") && help.contains("全世代"));
    }
  }
}

#[test]
fn linux_pty() {
  // Linux の PTY と termios を Python 標準ライブラリで操作する。
  // 端末記録を試験の失敗診断へ転記しない。
  let result = Command::new("python3")
    .args([
      "-I",
      "-B",
      concat!(env!("CARGO_MANIFEST_DIR"), "/tests/pty.py"),
      LOGS,
    ])
    .output()
    .unwrap();
  assert!(result.status.success(), "PTY 試験失敗");
  assert!(result.stdout.is_empty() && result.stderr.is_empty());
}
