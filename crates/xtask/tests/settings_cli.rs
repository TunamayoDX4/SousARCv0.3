//! A copied installer must be able to administer settings without a checkout.
use sousarc_layout::{Layout, Role};
use std::{
  fs,
  path::Path,
  process::{Command, Output},
};

fn run(cwd: &Path, args: &[&str], success: bool) -> Output {
  let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
    .current_dir(cwd)
    .args(args)
    .output()
    .unwrap();
  assert_eq!(
    output.status.success(),
    success,
    "{args:?} {output:?}"
  );
  output
}

#[test]
fn config_cli_respects_layout_roles_and_noninteractive_use() {
  let temp = tempfile::tempdir().unwrap();
  let cwd = temp.path();
  run(
    cwd,
    &["config", "create", "content", "--dir", "flat"],
    true,
  );
  let path = cwd.join("flat/content-server.toml");
  let original = fs::read(&path).unwrap();
  assert!(!cwd.join("flat/authority-server.toml").exists());
  run(
    cwd,
    &["check", "config", "flat/content-server.toml"],
    true,
  );
  run(
    cwd,
    &["config", "create", "--dir", "flat", "--defaults"],
    false,
  );
  assert!(!cwd.join("flat/authority-server.toml").exists());
  run(
    cwd,
    &["config", "edit", "flat/content-server.toml"],
    false,
  );
  assert_eq!(fs::read(&path).unwrap(), original);
  run(
    cwd,
    &[
      "config",
      "create",
      "--dest",
      "no/new/root",
      "--interactive",
    ],
    false,
  );
  assert!(!cwd.join("no").exists());

  run(
    cwd,
    &["config", "create", "--dest", "prod", "--defaults"],
    true,
  );
  run(cwd, &["check", "config", "prod"], true);
  for role in Role::ALL {
    let layout = Layout::new(cwd.join("prod"), role);
    assert!(layout.config().is_file());
    assert!(!layout.executable().exists());
    assert!(!layout.tls().exists());
    assert!(!layout.db().exists());
    assert!(!layout.keys().exists());
  }
  assert!(!cwd.join("target").exists());
}

#[test]
fn open_both_creation_layouts_without_combining_unrelated_files()
 {
  let temp = tempfile::tempdir().unwrap();
  let cwd = temp.path();
  run(
    cwd,
    &["config", "create", "--dir", "drafts", "--defaults"],
    true,
  );
  let result = run(cwd, &["check", "config", "drafts"], true);
  let report = String::from_utf8_lossy(&result.stdout);
  assert!(report.contains("authority-server.toml"));
  assert!(report.contains("content-server.toml"));
  run(
    cwd,
    &[
      "config",
      "create",
      "authority",
      "--dest",
      "drafts",
      "--defaults",
    ],
    true,
  );
  let ambiguous =
    run(cwd, &["check", "config", "drafts"], false);
  assert!(
    String::from_utf8_lossy(&ambiguous.stderr)
      .contains("両方に設定")
  );
  run(
    cwd,
    &["check", "config", "drafts/authority-server.toml"],
    true,
  );
  run(
    cwd,
    &["check", "config", "drafts", "--role", "content"],
    true,
  );
}

#[test]
fn diagnostics_use_original_text_and_never_print_invalid_values()
 {
  let temp = tempfile::tempdir().unwrap();
  let cwd = temp.path();
  run(cwd, &["config", "create", "--dest", "root"], true);
  let path =
    Layout::new(cwd.join("root"), Role::Authority).config();
  let original = fs::read_to_string(&path).unwrap();
  for broken in [
    original.replace(
      "listen = \"127.0.0.1:9443\"",
      "listen = \"PRIVATE_VALUE\"",
    ),
    original.replace(
      "[auth.api_verifier]",
      "[auth.api_verifier]\nunknown = 'PRIVATE_VALUE'",
    ),
    original.replace(
      "[images]",
      "[images]\nunknown = 'PRIVATE_VALUE'",
    ),
    original.replace(
      "[images.storages.local]",
      "[images.storages.local]\nunknown = 'PRIVATE_VALUE'",
    ),
    "[authority]\nlisten = 'PRIVATE_VALUE".into(),
  ] {
    fs::write(&path, &broken).unwrap();
    let failure = run(cwd, &["check", "config", "root"], false);
    let output = format!(
      "{}{}",
      String::from_utf8_lossy(&failure.stdout),
      String::from_utf8_lossy(&failure.stderr)
    );
    assert!(output.contains("authority"), "{output}");
    assert!(!output.contains("PRIVATE_VALUE"), "{output}");
    run(
      cwd,
      &["check", "config", "root", "--role", "content"],
      true,
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), broken);
  }
}

#[cfg(unix)]
#[test]
fn sensitive_arguments_are_redacted_on_parse_and_file_errors() {
  let temp = tempfile::tempdir().unwrap();
  let path = temp
    .path()
    .join("demo://user:TRIAL_SECRET@example.invalid/dir");
  let args = path.to_str().unwrap();
  for (command, expected) in [
    (
      vec![
        "config",
        "create",
        "authority",
        "--dir",
        args,
        "--defaults",
      ],
      0,
    ),
    (
      vec![
        "config",
        "create",
        "authority",
        "--dir",
        args,
        "--defaults",
      ],
      1,
    ),
    (vec!["verify", "--dest", args], 1),
    (
      vec![
        "check",
        "startup",
        "https://u:TRIAL_SECRET@example.invalid",
      ],
      2,
    ),
    (vec!["check", "--help"], 0),
  ] {
    let result =
      std::process::Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(command)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(expected));
    for bytes in [result.stdout, result.stderr] {
      assert!(
        !String::from_utf8_lossy(&bytes)
          .contains("TRIAL_SECRET")
      );
    }
  }
}
