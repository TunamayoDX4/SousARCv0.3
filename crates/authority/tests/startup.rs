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
      assert!(result.status.success(), "{stderr}");
      assert_eq!(result.stdout, embedded.as_bytes());
      assert!(stderr.is_empty());
    }
    None => {
      assert_eq!(result.status.code(), Some(1), "{stderr}");
      assert!(result.stdout.is_empty());
      assert!(
        stderr.contains("ビルド情報がありません"),
        "{stderr}"
      );
      assert_eq!(
        stderr.matches("の起動に失敗しました。").count(),
        1,
        "{stderr}"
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
      assert_eq!(result.status.code(), Some(1), "{stderr}");
      assert_eq!(
        stderr.matches("の起動に失敗しました。").count(),
        1,
        "{stderr}"
      );
      assert!(stderr.contains("ビルド情報"));
      assert!(stderr.contains("工程　"));
      assert!(stderr.contains("修正　"));
      assert!(!stderr.contains(root.to_str().unwrap()));
      assert!(!stderr.contains("user"));
      assert!(
        !stderr.contains("TOKIO_WORKER_THREADS"),
        "{stderr}"
      );
      assert!(!stderr.contains("private-value"), "{stderr}");
      assert!(result.stdout.is_empty());
      assert!(!root.exists());
    }
  }
}
