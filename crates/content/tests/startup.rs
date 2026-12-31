use std::{
  env,
  process::{self, Command, ExitCode},
};

#[test]
fn invalid_worker_threads_reports_a_safe_repair_once() {
  // Test the shared runtime constructor in a separate test process.
  // The server itself must pass deployment verification before calling it.
  const CHILD: &str = "SOUSARC_TEST_RUNTIME_CHILD";
  if env::var_os(CHILD).is_some() {
    let error =
      sousarc_transport::startup_runtime().unwrap_err();
    assert!(
      error.report("sousarc-content-server")
        == ExitCode::FAILURE
    );
    process::exit(1);
  }
  for value in ["0", "fixture-runtime-value"] {
    let output = Command::new(env::current_exe().unwrap())
      .env(CHILD, "1")
      .env("TOKIO_WORKER_THREADS", value)
      .args([
        "--exact",
        "invalid_worker_threads_reports_a_safe_repair_once",
      ])
      .output()
      .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = std::str::from_utf8(&output.stderr)
      .expect("invalid stderr encoding");
    assert_eq!(
      stderr
        .matches(
          "sousarc-content-server の起動に失敗しました。"
        )
        .count(),
      1
    );
    assert!(stderr.contains("工程　実行環境の初期化"));
    assert!(stderr.contains("設定項目　TOKIO_WORKER_THREADS"));
    assert!(stderr.contains("修正　1 以上の整数"));
    assert!(!stderr.contains(value));
  }
}

#[test]
fn deployment_is_verified_before_runtime_initialization() {
  let root = tempfile::tempdir().unwrap();
  let output =
    Command::new(env!("CARGO_BIN_EXE_sousarc-content-server"))
      .env("TOKIO_WORKER_THREADS", "fixture-runtime-value")
      .arg("--sousarc-root-dir")
      .arg(root.path())
      .output()
      .unwrap();
  assert_eq!(output.status.code(), Some(1));
  assert!(output.stdout.is_empty());
  let stderr = std::str::from_utf8(&output.stderr)
    .expect("invalid stderr encoding");
  assert_eq!(
    stderr
      .matches("sousarc-content-server の起動に失敗しました。")
      .count(),
    1
  );
  if option_env!("SOUSARC_BUILD_INFO_CONTENT").is_none() {
    assert!(stderr.contains("ビルド情報がありません"));
  } else {
    assert!(stderr.contains("ビルド情報を読み取れません"));
  }
  assert!(stderr.contains("工程　"));
  assert!(stderr.contains("修正　"));
  assert!(!stderr.contains(root.path().to_str().unwrap()));
  assert!(!stderr.contains("TOKIO_WORKER_THREADS"));
  assert!(!stderr.contains("fixture-runtime-value"));
}

#[test]
fn build_info_does_not_require_a_deployment_or_runtime() {
  let root = tempfile::tempdir().unwrap();
  let output =
    Command::new(env!("CARGO_BIN_EXE_sousarc-content-server"))
      .env("TOKIO_WORKER_THREADS", "fixture-runtime-value")
      .arg("--sousarc-root-dir")
      .arg(root.path())
      .arg("--build-info")
      .output()
      .unwrap();
  match option_env!("SOUSARC_BUILD_INFO_CONTENT") {
    Some(embedded) => {
      assert!(output.status.success());
      assert!(output.stderr.is_empty());
      assert!(output.stdout == embedded.as_bytes());
    }
    None => {
      assert_eq!(output.status.code(), Some(1));
      assert!(output.stdout.is_empty());
      let stderr = std::str::from_utf8(&output.stderr)
        .expect("invalid stderr encoding");
      assert!(stderr.contains("ビルド情報がありません"));
      assert!(stderr.contains("工程　ビルド情報の確認"));
      assert!(stderr.contains("修正　"));
      assert!(!stderr.contains(root.path().to_str().unwrap()));
      assert!(!stderr.contains("fixture-runtime-value"));
    }
  }
}

#[test]
#[cfg(target_os = "linux")]
fn closed_build_info_output_returns_one_safe_failure() {
  if option_env!("SOUSARC_BUILD_INFO_CONTENT").is_none() {
    return;
  }
  let output =
    Command::new(env!("CARGO_BIN_EXE_sousarc-content-server"))
      .arg("--build-info")
      .stdout(std::fs::File::create("/dev/full").unwrap())
      .output()
      .unwrap();
  assert_eq!(output.status.code(), Some(1));
  let stderr = std::str::from_utf8(&output.stderr)
    .expect("invalid stderr encoding");
  assert_eq!(
    stderr.matches("の起動に失敗しました。").count(),
    1
  );
  assert!(stderr.contains("工程　ビルド情報の確認"));
  assert!(stderr.contains("標準出力の接続先"));
  assert!(!stderr.contains("/dev/full"));
}

#[test]
fn config_option_is_removed() {
  let output =
    Command::new(env!("CARGO_BIN_EXE_sousarc-content-server"))
      .args(["--config", "unused.toml"])
      .output()
      .unwrap();
  assert_eq!(output.status.code(), Some(2));
  assert!(
    std::str::from_utf8(&output.stderr)
      .expect("invalid stderr encoding")
      .contains("--config")
  );
  assert!(
    !output.stderr.windows(10).any(|s| s == b"unused.toml")
  );
}

#[test]
fn cli_uses_only_fixed_help_and_diagnostics() {
  for (args, expected) in [
    (&["--help"][..], 0),
    (&["-h"], 0),
    (&["--help", "view-logs"], 2),
    (&["-h", "SYNTHETIC_EXTRA"], 2),
    (&["--help", "--view-root", "/SYNTHETIC_PRIVATE"], 2),
    (&["--SYNTHETIC_BAD_ARG"], 2),
    (&["SYNTHETIC_EXTRA"], 2),
    (&["--", "SYNTHETIC_EXTRA"], 2),
    (&["--build-info", "SYNTHETIC_EXTRA"], 2),
    (&["--view-root", "/SYNTHETIC_PRIVATE"], 2),
    (&["view-logs"], 2),
    (&["view-logs", "--help"], 2),
    (&["view-logs", "--view-root", "SYNTHETIC_PRIVATE"], 2),
    (
      &[
        "view-logs",
        "--view-root",
        "/SYNTHETIC_PRIVATE/../view",
      ],
      2,
    ),
    (
      &["--build-info", "view-logs", "--view-root", "/view"],
      2,
    ),
    (
      &[
        "--sousarc-root-dir",
        "/SYNTHETIC_ROOT",
        "view-logs",
        "--view-root",
        "/SYNTHETIC_PRIVATE",
      ],
      2,
    ),
  ] {
    let mut command = Command::new(env!(
      "CARGO_BIN_EXE_sousarc-content-server"
    ));
    #[cfg(unix)]
    std::os::unix::process::CommandExt::arg0(
      &mut command,
      "SYNTHETIC_PROGRAM",
    );
    let output = command
      .env("SOUSARC_ROOT_DIR", "/SYNTHETIC_ROOT")
      .env("RUST_BACKTRACE", "full")
      .env("RUST_LIB_BACKTRACE", "1")
      .env("RUST_LOG", "trace")
      .args(args)
      .output()
      .unwrap();
    assert!(output.status.code() == Some(expected));
    assert_eq!(output.stdout.is_empty(), expected != 0);
    assert_eq!(output.stderr.is_empty(), expected == 0);
    for stream in [&output.stdout, &output.stderr] {
      assert!(!stream.windows(10).any(|s| s == b"SYNTHETIC_"));
    }
    if expected == 0 {
      let help = std::str::from_utf8(&output.stdout)
        .expect("invalid help encoding");
      assert!(help.contains("sousarc-content-server"));
      assert!(help.contains("--sousarc-root-dir"));
      assert!(help.contains("--build-info"));
      assert!(help.contains("--help"));
      assert!(!help.contains("view-logs"));
      assert!(!help.contains("--view-root"));
    } else {
      let stderr = std::str::from_utf8(&output.stderr)
        .expect("invalid stderr encoding");
      assert!(
        stderr
          == "sousarc-content-server の引数が不正です。--config は廃止されました。--help で用法を確認してください。\n"
      );
    }
  }
}
