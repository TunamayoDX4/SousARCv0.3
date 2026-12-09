#![cfg(target_os = "linux")]

use std::{
  fs,
  os::unix::fs::PermissionsExt,
  path::Path,
  process::{Command, Output},
  time::{Duration, Instant},
};
use tempfile::TempDir;

const AUTHORITY: &str = "sousarc-v3-preview-authority.service";
const CONTENT: &str = "sousarc-v3-preview-content.service";
const HEADER: &str =
  "cargo xtask preview の起動に失敗しました。";

struct Fixture(TempDir);

impl Fixture {
  fn new() -> Self {
    let fixture = Self(tempfile::tempdir().unwrap());
    let root = fixture.root();
    for dir in [
      "crates/xtask",
      "fake-bin",
      "home/.config/sousarc-v3",
      "runtime",
      "target/debug",
      "web/dist/assets",
      "examples/certs",
    ] {
      fs::create_dir_all(root.join(dir)).unwrap();
    }
    for file in [
      "Cargo.toml",
      "crates/xtask/Cargo.toml",
      "home/.config/sousarc-v3/database.env",
      "target/debug/sousarc-authority",
      "target/debug/sousarc-content",
      "web/dist/index.html",
      "web/dist/assets/app.js",
      "web/dist/assets/app.wasm",
    ] {
      fs::write(root.join(file), "previous").unwrap();
    }
    fixture.config("../../../web/dist");
    fixture.script("systemctl", SYSTEMCTL);
    fixture.script("systemd-run", SYSTEMD_RUN);
    fixture
  }

  fn root(&self) -> &Path {
    self.0.path()
  }

  fn config(&self, ui: &str) {
    fs::write(
      self
        .root()
        .join("home/.config/sousarc-v3/local-postgres.toml"),
      format!("[content]\nui_dir = {ui:?}\n"),
    )
    .unwrap();
  }

  fn script(&self, name: &str, body: &str) {
    let path = self.root().join("fake-bin").join(name);
    fs::write(&path, format!("#!/bin/sh\nset -eu\n{body}\n"))
      .unwrap();
    fs::set_permissions(
      path,
      fs::Permissions::from_mode(0o700),
    )
    .unwrap();
  }

  fn command(&self, action: &str, mode: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
    command
      .args(["preview", action])
      .current_dir(self.root())
      .env_clear()
      .env("PATH", self.root().join("fake-bin"))
      .env("HOME", self.root().join("home"))
      .env("XDG_RUNTIME_DIR", self.root().join("runtime"))
      .env("PREVIEW_ROOT", self.root())
      .env("PREVIEW_MODE", mode);
    command
  }
}

const SYSTEMCTL: &str = r#"
for unit do :; done
file="$PREVIEW_ROOT/runtime/$unit"
state=inactive
load=not-found
if [ -f "$file" ]; then
  read -r state < "$file"
  load=loaded
fi
case "$2" in
  show)
    if [ "$PREVIEW_MODE" = query-failure ]; then
      echo SENSITIVE_STDOUT
      echo SENSITIVE_STDERR >&2
      exit 22
    fi
    printf 'LoadState=%s\nActiveState=%s\nWorkingDirectory=%s\nMainPID=0\n' "$load" "$state" "$PREVIEW_ROOT"
    ;;
  stop)
    if [ "$PREVIEW_MODE" = restore-failure ]; then
      echo SENSITIVE_STDOUT
      echo SENSITIVE_STDERR >&2
      exit 24
    fi
    printf 'inactive\n' > "$file"
    ;;
  *) exit 90 ;;
esac
"#;

const SYSTEMD_RUN: &str = r#"
for arg do
  case "$arg" in *.service) unit="$arg"; break;; esac
done
case "$PREVIEW_MODE:$unit" in
  timeout:*) state=activating ;;
  deploy:*) state=inactive ;;
  *:sousarc-v3-preview-authority.service) state=active ;;
  *)
    echo SENSITIVE_STDOUT
    echo SENSITIVE_STDERR >&2
    exit 23
    ;;
esac
printf '%s\n' "$state" > "$PREVIEW_ROOT/runtime/$unit"
"#;

fn diagnostic(output: Output) -> String {
  assert_eq!(output.status.code(), Some(1), "{output:?}");
  let stderr = String::from_utf8(output.stderr).unwrap();
  assert!(stderr.starts_with(HEADER), "{stderr}");
  assert_eq!(stderr.matches(HEADER).count(), 1, "{stderr}");
  assert_eq!(
    stderr
      .lines()
      .filter(|line| line.starts_with("工程　"))
      .count(),
    1,
    "{stderr}"
  );
  assert!(!stderr.contains("SENSITIVE_"), "{stderr}");
  assert!(
    !String::from_utf8_lossy(&output.stdout)
      .contains("SENSITIVE_")
  );
  stderr
}

#[test]
fn preflight_reports_the_missing_input_or_invalid_setting() {
  let fixture = Fixture::new();
  for path in [
    "target/xtask/workspace.lock",
    "runtime/sousarc-v3-preview.lock",
  ] {
    let path = fixture.root().join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let lock = fs::File::create(&path).unwrap();
    lock.try_lock().unwrap();
    let error = diagnostic(
      fixture.command("start", "").output().unwrap(),
    );
    assert!(
      error.contains("別の xtask がロックを保持"),
      "{error}"
    );
    assert!(
      error.contains(&path.display().to_string()),
      "{error}"
    );
  }
  let error = diagnostic(
    fixture
      .command("restart", "")
      .env_remove("HOME")
      .output()
      .unwrap(),
  );
  assert!(error.contains("設定項目　HOME"), "{error}");

  fixture.config("SENSITIVE_UI_SETTING");
  let error = diagnostic(
    fixture.command("restart", "").output().unwrap(),
  );
  assert!(
    error.contains("設定項目　content.ui_dir"),
    "{error}"
  );
  assert!(
    error.contains("対象　") && error.contains("web/dist"),
    "{error}"
  );

  fixture.config("../../../web/dist");
  let error =
    diagnostic(fixture.command("deploy", "").output().unwrap());
  assert!(error.contains("public-ca.pem"), "{error}");
  fs::write(
    fixture.root().join("examples/certs/public-ca.pem"),
    "",
  )
  .unwrap();
  let error =
    diagnostic(fixture.command("deploy", "").output().unwrap());
  assert!(error.contains("対象　curl"), "{error}");

  fs::remove_file(
    fixture.root().join("target/debug/sousarc-authority"),
  )
  .unwrap();
  let error =
    diagnostic(fixture.command("start", "").output().unwrap());
  assert!(
    error.contains("target/debug/sousarc-authority"),
    "{error}"
  );
}

#[test]
fn command_errors_discard_child_output_and_preserve_the_original_failure()
 {
  let fixture = Fixture::new();
  let error = diagnostic(
    fixture
      .command("restart", "query-failure")
      .output()
      .unwrap(),
  );
  assert!(
    error.contains("systemctl") && error.contains("22"),
    "{error}"
  );
  for action in ["stop", "status"] {
    let output = fixture
      .command(action, "query-failure")
      .output()
      .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(
      !String::from_utf8_lossy(&output.stderr).contains(HEADER)
    );
  }

  for (mode, note) in [
    (
      "restore-failure",
      "プレビューを操作前の状態に復元できませんでした。",
    ),
    (
      "restore-success",
      "プレビューを操作前の状態に復元しました。",
    ),
  ] {
    let fixture = Fixture::new();
    let error = diagnostic(
      fixture.command("start", mode).output().unwrap(),
    );
    assert!(
      error
        .contains("対象　sousarc-v3-preview-content.service"),
      "{error}"
    );
    assert!(
      error.contains("systemd-run") && error.contains("23"),
      "{error}"
    );
    assert!(
      error.contains(&format!(
        "journalctl --user -u {CONTENT} -n 80 --no-pager"
      )),
      "{error}"
    );
    assert!(error.contains(note), "{error}");
    if mode == "restore-failure" {
      assert!(
        error.contains(AUTHORITY) && error.contains("24"),
        "{error}"
      );
    } else {
      assert_eq!(
        fs::read_to_string(
          fixture.root().join("runtime").join(AUTHORITY)
        )
        .unwrap(),
        "inactive\n"
      );
    }
  }
}

#[test]
fn startup_wait_reports_the_units_after_five_seconds() {
  let fixture = Fixture::new();
  let start = Instant::now();
  let error = diagnostic(
    fixture.command("start", "timeout").output().unwrap(),
  );
  assert!(start.elapsed() >= Duration::from_secs(5));
  for unit in [AUTHORITY, CONTENT] {
    assert!(
      error.contains(&format!("{unit}（状態 activating")),
      "{error}"
    );
    assert!(
      error.contains(&format!(
        "journalctl --user -u {unit} -n 80 --no-pager"
      )),
      "{error}"
    );
  }
  assert!(
    error.contains("5 秒") && error.contains("復元しました"),
    "{error}"
  );
}

#[test]
fn deployment_restores_artifacts_when_https_responds_but_units_are_inactive()
 {
  let fixture = Fixture::new();
  fs::write(
    fixture.root().join("examples/certs/public-ca.pem"),
    "",
  )
  .unwrap();
  for name in ["sousarc-authority", "sousarc-content"] {
    fs::write(fixture.root().join(name), "new").unwrap();
  }
  fixture.script("cargo", r#"
for name in sousarc-authority sousarc-content; do
  printf '{"reason":"compiler-artifact","target":{"kind":["bin"],"name":"%s"},"executable":"%s/%s"}\n' "$name" "$PREVIEW_ROOT" "$name"
done
"#);
  fixture.script("npm", r#"
[ "$1" != ci ] || exit 0
for dest do :; done
/bin/mkdir -p "$dest/assets"
for file in "$dest/index.html" "$dest/assets/app.js" "$dest/assets/app.wasm"; do
  printf 'new' > "$file"
done
"#);
  fixture.script(
    "curl",
    r#"
[ "$1" != --version ] || exit 0
for url do :; done
case "$url" in
  */api/v1/auth/me) printf 401 ;;
  */) printf 200 ;;
  *) exit 91 ;;
esac
"#,
  );
  let error = diagnostic(
    fixture
      .command("deploy", "deploy")
      .env("CARGO", "cargo")
      .output()
      .unwrap(),
  );
  assert!(error.contains("HTTPS は応答しました"), "{error}");
  assert!(error.contains("復元しました"), "{error}");
  for file in [
    "target/debug/sousarc-authority",
    "target/debug/sousarc-content",
    "web/dist/index.html",
  ] {
    assert_eq!(
      fs::read_to_string(fixture.root().join(file)).unwrap(),
      "previous"
    );
  }
}
