#![cfg(target_os = "linux")]

use sousarc_log_reader::{
  Export, Extracted, Manifest, Permission,
};
use sousarc_log_schema::Timestamp;
use std::process::Command;
use std::{fs, os::unix::fs::PermissionsExt};

const LOGS: &str = env!("CARGO_BIN_EXE_sousarc-logs");

#[test]
fn cli_diagnostics_are_fixed_and_non_tty_fails_closed() {
  let run = |args: &[&str]| {
    Command::new(LOGS).args(args).output().unwrap()
  };
  for args in [
    &[][..],
    &["--root", "relative"],
    &["--root", "/tmp/../private"],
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
  let result = run(&["--root", "/private"]);
  assert_eq!(result.status.code(), Some(1));
  assert!(result.stdout.is_empty());
  assert!(result.stderr == "対話端末が必要です。標準入力と標準出力を確認してください。\n".as_bytes());
  for flag in ["--help", "--version"] {
    let result = run(&[flag]);
    assert!(result.status.success());
    assert!(
      !result.stdout.is_empty() && result.stderr.is_empty()
    );
  }
}

#[test]
fn expired_detail_is_removed_in_static_and_paused_views() {
  for mode in ["static", "paused"] {
    let root = tempfile::tempdir().unwrap();
    let base = root.path().join("var/log/sousarc");
    let stage = base.join(".content");
    let write = |path: &std::path::Path, bytes: &[u8]| {
      fs::write(path, bytes).unwrap();
      fs::set_permissions(
        path,
        fs::Permissions::from_mode(0o400),
      )
      .unwrap();
    };
    fs::create_dir_all(&stage).unwrap();
    for dir in [
      root.path().to_owned(),
      root.path().join("var"),
      root.path().join("var/log"),
      base.clone(),
      stage.clone(),
    ] {
      fs::set_permissions(
        dir,
        fs::Permissions::from_mode(0o700),
      )
      .unwrap();
    }
    write(&root.path().join("grant.json"), br#"{
      "version":1,"revision":1,"audit":false,"fields":"all",
      "expires":"2099-01-01T00:00:00.000Z","start":"2000-01-01T00:00:00.000Z","end":"2099-01-01T00:00:00.000Z",
      "inputs":[{"service":"content","files":["application.log"]}]
    }"#);
    let permit = Permission::open(root.path()).unwrap();
    let target =
      permit.checked().unwrap().targets().next().unwrap();
    let row = include_str!(
      "../../../doc/research/server-logging/spec/fixtures.md"
    )
    .lines()
    .find(|l| {
      l.starts_with('{')
        && l.contains("HTTP_5XX")
        && l.contains("full")
    })
    .unwrap();
    let until = Timestamp::from_millis(
      Timestamp::now().unwrap().millis() + 1500,
    )
    .unwrap();
    let mut export = Export {
      integrity: Default::default(),
      lines: vec![Extracted {
        target,
        line: format!("{row}\n").into_bytes(),
      }],
    };
    for (dir, deadline) in [
      (base.join("content"), until),
      (stage.join("next"), permit.checked().unwrap().expires()),
    ] {
      fs::create_dir(&dir).unwrap();
      fs::set_permissions(
        &dir,
        fs::Permissions::from_mode(0o700),
      )
      .unwrap();
      let bytes = export
        .lines
        .first()
        .map_or(&[][..], |r| r.line.as_slice());
      write(&dir.join("application.log"), bytes);
      let manifest = Manifest::prepare(
        &permit,
        target.service,
        &fs::File::open(&dir).unwrap(),
        deadline,
        &export,
        None,
      )
      .unwrap();
      write(
        &dir.join(Manifest::NAME),
        &manifest.encode().unwrap(),
      );
      export.lines.clear();
    }
    let result = Command::new("python3")
      .args([
        "-I",
        "-B",
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/pty.py"),
        LOGS,
        mode,
      ])
      .arg(root.path())
      .output()
      .unwrap();
    assert!(result.status.success(), "PTY 期限試験失敗 {mode}");
    assert!(
      result.stdout.is_empty() && result.stderr.is_empty()
    );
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
