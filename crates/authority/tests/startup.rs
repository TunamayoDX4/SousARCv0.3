use std::process::Command;

fn binary() -> Command {
  Command::new(env!("CARGO_BIN_EXE_sousarc-authority-server"))
}

#[test]
fn build_info_does_not_require_a_subcommand_or_runtime() {
  let result = binary()
    .args(["--build-info", "--sousarc-root-dir", "../invalid"])
    .env("TOKIO_WORKER_THREADS", "private-value")
    .output()
    .unwrap();
  let stderr = String::from_utf8(result.stderr).unwrap();
  match option_env!("SOUSARC_BUILD_INFO_AUTHORITY") {
    Some(embedded) => {
      assert!(result.status.success());
      assert!(result.stdout == embedded.as_bytes());
      assert!(stderr.is_empty());
    }
    None => {
      assert_eq!(result.status.code(), Some(1));
      assert!(result.stdout.is_empty());
      assert!(stderr.contains("ビルド情報がありません"));
      assert_eq!(
        stderr.matches("の起動に失敗しました。").count(),
        1
      );
    }
  }
  assert!(!stderr.contains("private-value"));
  assert!(!stderr.contains("../invalid"));
}

#[test]
fn a_subcommand_is_required_and_old_config_argument_is_removed()
{
  for args in [&[][..], &["serve", "--config", "old.toml"][..]]
  {
    let result = binary().args(args).output().unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
  }
}

#[test]
fn every_command_requires_a_valid_deployment_before_starting_runtime()
 {
  let dir = tempfile::tempdir().unwrap();
  let root = dir.path().join("missing");
  for args in [
    &["serve"][..],
    &["audit-lookup"][..],
    &["audit-keys"][..],
    &["seed-sprites", "--owner-file"][..],
    &["seed-sprites", "--owner", "user"][..],
    &["reindex", "--owner", "user"][..],
  ] {
    // Global arguments are accepted on either side of the command.
    for root_first in [true, false] {
      let mut command = binary();
      if root_first {
        command.arg("--sousarc-root-dir").arg(&root).args(args);
      } else {
        command.args(args).arg("--sousarc-root-dir").arg(&root);
      }
      let result = command
        .env("TOKIO_WORKER_THREADS", "private-value")
        .output()
        .unwrap();
      let stderr = String::from_utf8(result.stderr).unwrap();
      assert_eq!(result.status.code(), Some(1));
      assert_eq!(
        stderr.matches("の起動に失敗しました。").count(),
        1
      );
      assert!(stderr.contains("ビルド情報"));
      assert!(stderr.contains("工程　"));
      assert!(stderr.contains("修正　"));
      assert!(!stderr.contains(root.to_str().unwrap()));
      assert!(!stderr.contains("user"));
      assert!(!stderr.contains("TOKIO_WORKER_THREADS"));
      assert!(!stderr.contains("private-value"));
      assert!(result.stdout.is_empty());
      assert!(!root.exists());
    }
  }
}

#[test]
fn fixed_help_and_invalid_arguments_never_replay_environment_or_values()
 {
  let secret = "private-cli-canary";
  for args in [
    &["--help"][..],
    &["serve", "--help"][..],
    &["audit-keys", "--help"][..],
  ] {
    let result = binary()
      .args(args)
      .env("SOUSARC_ROOT_DIR", secret)
      .output()
      .unwrap();
    assert!(result.status.success());
    assert!(result.stderr.is_empty());
    let help = String::from_utf8(result.stdout).unwrap();
    assert!(help.contains("--owner-file"));
    assert!(help.contains("log-admin/owner"));
    assert!(help.contains("audit-lookup"));
    assert!(help.contains("audit-keys"));
    assert!(!help.contains("view-logs"));
    assert!(!help.contains("--view-root"));
    assert!(!help.contains(secret));
  }
  for args in [
    &["serve", secret][..],
    &["serve", "--view-root", secret][..],
    &["--view-root", secret, "serve"][..],
    &["--build-info", "serve"][..],
    &["--build-info", "audit-keys"][..],
    &["view-logs"][..],
    &["view-logs", "--help"][..],
    &["view-logs", "--view-root", "/private-cli-canary"][..],
    &[
      "--sousarc-root-dir",
      secret,
      "view-logs",
      "--view-root",
      "/private-cli-canary",
    ][..],
    &["view-logs", "--view-root", "relative"][..],
    &["view-logs", "--view-root", "/"][..],
    &["view-logs", "--view-root", "/view/../other"][..],
    &["seed-sprites", "--owner", secret, "--owner-file"][..],
    &["reindex", "--owner", secret, "--owner-file"][..],
    &["seed-sprites", "--owner-file", secret][..],
    &["reindex", "--owner-file", secret][..],
    &["reindex", "--owner", secret, "--bad"][..],
    &["audit-lookup", "--operator", secret][..],
    &["audit-keys", "--reason", secret][..],
    &["audit-lookup", secret][..],
    &["audit-keys", secret][..],
    &["view-logs", "--view-root", secret, secret][..],
  ] {
    let result = binary()
      .args(args)
      .env("SOUSARC_ROOT_DIR", secret)
      .output()
      .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    let diagnostic = String::from_utf8(result.stderr).unwrap();
    assert!(!diagnostic.contains(secret));
    assert_eq!(diagnostic.lines().count(), 1);
    assert!(diagnostic.contains("--help"));
  }
}
