#![cfg(target_os = "linux")]

use sousarc_layout::{
  Build, BuildInfo, Environment, GitInfo, Layout, Mode, Paths,
  Role, SCHEMA_VERSION, signature,
};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use std::{
  fs,
  io::Write,
  os::unix::fs::{PermissionsExt, symlink},
  path::{Path, PathBuf},
  process::{Command, Output},
  time::{Duration, Instant},
};
use tempfile::TempDir;

const AUTHORITY: &str = "sousarc-v3-preview-authority.service";
const CONTENT: &str = "sousarc-v3-preview-content.service";
const HEADER: &str =
  "cargo xtask preview の起動に失敗しました。";

struct Fixture {
  workspace: TempDir,
  deployment: PathBuf,
}

impl Fixture {
  fn new() -> Self {
    Self::with_root(".sousarc/dev")
  }

  fn with_root(relative: &str) -> Self {
    let workspace = tempfile::tempdir().unwrap();
    let deployment = workspace.path().join(relative);
    let fixture = Self {
      workspace,
      deployment,
    };
    let root = fixture.root();
    for dir in
      ["crates/xtask", "fake-bin", "home", "runtime", "web"]
    {
      directory(&root.join(dir), 0o755);
    }
    for file in ["Cargo.toml", "crates/xtask/Cargo.toml"] {
      fs::write(root.join(file), "").unwrap();
    }

    let cert_dir = root.join("certs");
    success(
      Command::new(env!("CARGO_BIN_EXE_xtask"))
        .current_dir(root)
        .arg("dev-certs")
        .arg(&cert_dir),
    );
    let empty = root.join("uninstalled");
    directory(&fixture.deployment, 0o700);
    signature::stage_keys(
      &empty,
      &fixture.deployment,
      &Role::ALL,
    )
    .unwrap();
    for role in Role::ALL {
      let layout = fixture.layout(role);
      for path in [
        layout.bin(),
        layout.share(),
        layout.info(),
        layout.dictionaries(),
        layout.keys(),
        layout.keys().join("public"),
        layout.product_keys(),
        layout.product_keys().join("public"),
      ] {
        directory(&path, 0o755);
      }
      for path in [
        layout.keys().join("private"),
        layout.product_keys().join("private"),
      ] {
        directory(&path, 0o500);
      }
      for path in [layout.config_dir(), layout.tls()] {
        directory(&path, 0o750);
      }
      for path in [
        layout.data(),
        layout.db(),
        layout.connect_keys(),
        layout.connect_keys().join("public"),
        layout.connect_keys().join("private"),
        layout.log(),
        layout.cache(),
      ] {
        directory(&path, 0o700);
      }
      let certs = match role {
        Role::Authority => {
          &["authority.pem", "authority.key", "client-ca.pem"][..]
        }
        Role::Content => &[
          "web.pem",
          "web.key",
          "authority-ca.pem",
          "client.pem",
          "client.key",
          "public-ca.pem",
        ],
      };
      for name in certs {
        write(
          &layout.tls().join(name),
          &fs::read(cert_dir.join(name)).unwrap(),
          0o640,
        );
      }
      if role == Role::Authority {
        directory(&layout.images(), 0o700);
      } else {
        for path in [
          layout.assets(),
          layout.assets().join("images"),
          layout.assets().join("fonts"),
          layout.assets().join("sounds"),
          layout.frontend(),
          layout.frontend().join("assets"),
        ] {
          directory(&path, 0o755);
        }
        for file in
          ["index.html", "assets/app.js", "assets/app.wasm"]
        {
          write(
            &layout.frontend().join(file),
            b"previous",
            0o644,
          );
        }
        write(
          &layout.web_info(),
          &fixture.build_info(role, "web"),
          0o644,
        );
      }
      let info = fixture.build_info(role, "all");
      write(&layout.build_info(), &info, 0o644);
      // A harmless executable with the exact signed build-info bytes
      // appended allows the systemd mock to exercise /proc/PID/exe checks.
      fs::copy("/bin/bash", layout.executable()).unwrap();
      fs::OpenOptions::new()
        .append(true)
        .open(layout.executable())
        .unwrap()
        .write_all(&info)
        .unwrap();
      mode(&layout.executable(), 0o755);
      signature::sign(&empty, &fixture.deployment, role)
        .unwrap();
    }
    fixture.database("fjall");
    fixture.content_config(18443, "");
    fixture.script("systemctl", SYSTEMCTL);
    fixture.script("systemd-run", SYSTEMD_RUN);
    fixture
  }

  fn root(&self) -> &Path {
    self.workspace.path()
  }

  fn layout(&self, role: Role) -> Layout {
    Layout::new(&self.deployment, role)
  }

  fn build_info(&self, role: Role, target: &str) -> Vec<u8> {
    serde_json::to_vec(&BuildInfo {
      schema_version: SCHEMA_VERSION,
      ssdf_schema_version: Some(sousarc_ssdf::SCHEMA_VERSION),
      log_schema_version: (target != "web")
        .then_some(sousarc_layout::LOG_SCHEMA_VERSION),
      component: role,
      version: env!("CARGO_PKG_VERSION").into(),
      git: GitInfo {
        commit: "0".repeat(40),
        branch: Some("fixture".into()),
        dirty: false,
      },
      environment: Environment {
        os: "linux".into(),
        arch: std::env::consts::ARCH.into(),
        rustc: "rustc test".into(),
        cargo: "cargo test".into(),
        target: format!(
          "{}-unknown-linux-gnu",
          std::env::consts::ARCH
        ),
      },
      built_at: "2026-01-01T00:00:00Z".into(),
      build: Build {
        command: "build".into(),
        mode: Mode::Development,
        target: target.into(),
        release: role == Role::Content,
        destination: self.deployment.display().to_string(),
      },
      paths: Paths::for_role(role),
    })
    .unwrap()
  }

  fn database(&self, driver: &str) {
    write(
      &self.layout(Role::Authority).config(),
      format!(
        "[auth]\npublic_origin = \"https://localhost:18443\"\nrp_id = \"localhost\"\n[authority]\nlisten = \"127.0.0.1:19443\"\ncert = \"tls/authority.pem\"\nkey = \"tls/authority.key\"\nclient_ca = \"tls/client-ca.pem\"\n[storage]\ndriver = {driver:?}\n"
      ).as_bytes(),
      0o640,
    );
  }

  fn database_env(&self) -> PathBuf {
    self
      .layout(Role::Authority)
      .config_dir()
      .join("database.env")
  }

  fn content_config(&self, port: u16, extra: &str) {
    write(
      &self.layout(Role::Content).config(),
      format!(
        "[content]\nlisten = \"127.0.0.1:{port}\"\ncert = \"tls/web.pem\"\nkey = \"tls/web.key\"\nauthority_url = \"https://localhost:19443\"\nauthority_ca = \"tls/authority-ca.pem\"\nclient_cert = \"tls/client.pem\"\nclient_key = \"tls/client.key\"\n{extra}"
      ).as_bytes(),
      0o640,
    );
  }

  fn script(&self, name: &str, body: &str) {
    write(
      &self.root().join("fake-bin").join(name),
      format!("#!/bin/sh\nset -eu\nPREVIEW_ROOT=$TMPDIR\nread -r PREVIEW_MODE < \"$TMPDIR/mode\"\nread -r PREVIEW_DEPLOYMENT < \"$TMPDIR/deployment\"\n[ -z \"${{SOUSARC_DATABASE_URL-}}${{RUST_LOG-}}${{HTTPS_PROXY-}}\" ]\n{body}\n").as_bytes(),
      0o700,
    );
  }

  fn environment(&self, program: &Path, mode: &str) -> Command {
    fs::write(self.root().join("mode"), format!("{mode}\n"))
      .unwrap();
    fs::write(
      self.root().join("deployment"),
      format!("{}\n", self.deployment.display()),
    )
    .unwrap();
    let mut command = Command::new(program);
    command
      .current_dir(self.root())
      .env_clear()
      .env("PATH", self.root().join("fake-bin"))
      .env("HOME", self.root().join("home"))
      .env("XDG_RUNTIME_DIR", self.root().join("runtime"))
      .env("TMPDIR", self.root())
      .env("SOUSARC_DATABASE_URL", "SENSITIVE_DB")
      .env("RUST_LOG", "trace")
      .env("HTTPS_PROXY", "SENSITIVE_PROXY")
      .env("GIT_CONFIG_NOSYSTEM", "1");
    command
  }

  fn command(&self, action: &str, mode: &str) -> Command {
    let mut command = self.environment(
      Path::new(env!("CARGO_BIN_EXE_xtask")),
      mode,
    );
    command.args([
      "preview",
      action,
      "--on-conflict",
      "backup",
    ]);
    let relative =
      self.deployment.strip_prefix(self.root()).unwrap();
    if relative != Path::new(".sousarc/dev") {
      command.env("SOUSARC_ROOT_DIR", relative);
    }
    command
  }

  fn fake_build(&self) {
    // The real prepare_preview compiles, stages, signs and installs.
    // Only the external build processes are replaced.
    symlink("/usr/bin/git", self.root().join("fake-bin/git"))
      .unwrap();
    for args in [
      &["init", "--quiet"][..],
      &[
        "-c",
        "user.name=Preview Fixture",
        "-c",
        "user.email=preview@example.invalid",
        "commit",
        "--quiet",
        "--allow-empty",
        "--no-gpg-sign",
        "-m",
        "Fixture",
      ],
    ] {
      success(
        self
          .environment(Path::new("/usr/bin/git"), "")
          .args(args),
      );
    }
    self.script(
      "rustc",
      &format!(
        "printf 'rustc 1.90.0\\nhost: {}\\n'",
        sousarc_layout::BuildInfo::NATIVE_TARGET,
      ),
    );
    self.script("cargo", CARGO);
    self.script("npm", NPM);
    self.script("curl", CURL);
  }

  fn unit_file(&self, unit: &str, field: &str) -> PathBuf {
    self
      .root()
      .join("runtime")
      .join(format!("{unit}.{field}"))
  }

  fn state(&self, unit: &str) -> String {
    fs::read_to_string(self.unit_file(unit, "state"))
      .unwrap_or_else(|_| "inactive\n".into())
  }

  fn assert_state(&self, expected: [&str; 2]) {
    for (unit, expected) in
      [AUTHORITY, CONTENT].into_iter().zip(expected)
    {
      assert_eq!(self.state(unit).trim(), expected);
    }
  }

  fn snapshot(&self) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    for role in Role::ALL {
      let layout = self.layout(role);
      for path in [
        layout.executable(),
        layout.build_info(),
        layout.manifest(),
        layout.manifest_signature(),
      ] {
        files.push((path.clone(), fs::read(path).unwrap()));
      }
      if role == Role::Content {
        for path in [
          layout.web_info(),
          layout.frontend().join("index.html"),
          layout.frontend().join("assets/app.js"),
          layout.frontend().join("assets/app.wasm"),
        ] {
          files.push((path.clone(), fs::read(path).unwrap()));
        }
      }
    }
    files
  }

  fn assert_backup(&self, previous: &[(PathBuf, Vec<u8>)]) {
    let backup_root =
      self.root().join("target/xtask/preview-backups");
    let backups: Vec<_> = fs::read_dir(backup_root)
      .unwrap()
      .map(|entry| entry.unwrap().path())
      .collect();
    assert_eq!(backups.len(), 1);
    let backup = &backups[0];
    for (path, bytes) in previous {
      assert_eq!(
        fs::read(
          backup
            .join(path.strip_prefix(&self.deployment).unwrap())
        )
        .unwrap(),
        *bytes
      );
    }
    assert!(!backup.join("etc").exists());
    assert!(!backup.join("var").exists());
    assert!(
      !Layout::new(backup, Role::Authority).keys().exists()
    );
  }
}

impl Drop for Fixture {
  fn drop(&mut self) {
    for unit in [AUTHORITY, CONTENT] {
      let pid_file = self.unit_file(unit, "pid");
      if let Ok(pid) = fs::read_to_string(pid_file) {
        let pid = pid.trim();
        if let Ok(exe) =
          fs::read_link(format!("/proc/{pid}/exe"))
          && exe.starts_with(&self.deployment)
        {
          let _ = Command::new("/bin/kill")
            .arg(pid)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        }
      }
    }
    // Only temporary private directories need write permission for cleanup.
    for layout in
      [self.layout(Role::Authority), self.layout(Role::Content)]
    {
      for path in [
        layout.keys().join("private"),
        layout.product_keys().join("private"),
      ] {
        if path.is_dir() {
          mode(&path, 0o700);
        }
      }
    }
  }
}

fn mode(path: &Path, value: u32) {
  fs::set_permissions(path, fs::Permissions::from_mode(value))
    .unwrap();
}

fn directory(path: &Path, value: u32) {
  fs::create_dir_all(path).unwrap();
  mode(path, value);
}

fn write(path: &Path, bytes: &[u8], value: u32) {
  fs::write(path, bytes).unwrap();
  mode(path, value);
}

const SYSTEMCTL: &str = r#"
for unit do :; done
file="$PREVIEW_ROOT/runtime/$unit"
state=inactive
load=not-found
directory=
exec_start=
environment_files=
pid=0
if [ -f "$file.state" ]; then
  read -r state < "$file.state"
  read -r directory < "$file.directory"
  read -r exec_start < "$file.exec"
  read -r environment_files < "$file.env"
  read -r pid < "$file.pid"
  load=loaded
fi
case "$2" in
  show)
    if [ "$PREVIEW_MODE" = query-failure ]; then
      echo SENSITIVE_STDOUT
      echo SENSITIVE_STDERR >&2
      exit 22
    fi
    printf 'LoadState=%s\nActiveState=%s\nWorkingDirectory=%s\nExecStart=%s\nMainPID=%s\n' "$load" "$state" "$directory" "$exec_start" "$pid"
    if [ "$PREVIEW_MODE" = early-failure ] && [ "$state" = active ] && [ "$unit" = sousarc-v3-preview-authority.service ]; then
      if [ -e "$file.observed" ]; then
        printf 'failed\n' > "$file.state"
      else
        : > "$file.observed"
      fi
    fi
    # systemd 259 omits the entire property when the list is empty,
    # even with --all. A missing value is different from a duplicate.
    case "$PREVIEW_MODE" in
      env-missing) ;;
      env-duplicate) printf 'EnvironmentFiles=\nEnvironmentFiles=\n';;
      env-empty) printf 'EnvironmentFiles=\n';;
      *) if [ -n "$environment_files" ]; then printf 'EnvironmentFiles=%s\n' "$environment_files"; fi ;;
    esac
    ;;
  stop)
    printf 'stop %s\n' "$unit" >> "$PREVIEW_ROOT/runtime/operations"
    if [ "$PREVIEW_MODE" = restore-failure ]; then
      echo SENSITIVE_STDOUT
      echo SENSITIVE_STDERR >&2
      exit 24
    fi
    if [ "$pid" != 0 ]; then kill "$pid"; fi
    printf '0\n' > "$file.pid"
    if [ "$PREVIEW_MODE" != early-failure ] || [ "$state" != failed ]; then
      printf 'inactive\n' > "$file.state"
    fi
    ;;
  start)
    printf 'start %s\n' "$unit" >> "$PREVIEW_ROOT/runtime/operations"
    if [ "$PREVIEW_MODE" = deploy-inactive ]; then
      printf 'inactive\n' > "$file.state"
      exit 0
    fi
    if [ "$PREVIEW_MODE" = deploy-fail-content ] && [ "$unit" = sousarc-v3-preview-content.service ]; then
      exit 23
    fi
    read -r binary < "$file.binary"
    [ -p "$file.wait" ] || /bin/mkfifo "$file.wait"
    "$binary" -c 'read -r -t 120 -u 3' 3<> "$file.wait" >/dev/null 2>&1 &
    printf '%s\n' "$!" > "$file.pid"
    printf 'active\n' > "$file.state"
    ;;
  *) exit 90 ;;
esac
"#;

const SYSTEMD_RUN: &str = r#"
environment_file=
while [ "$#" -gt 0 ]; do
  case "$1" in
    --unit) shift; unit="$1" ;;
    --working-directory) shift; directory="$1" ;;
    --property=EnvironmentFile=*) environment_file="${1#--property=EnvironmentFile=}" ;;
    --) shift; break ;;
  esac
  shift
done
binary="$1"
shift
[ "$directory" = "$PREVIEW_ROOT" ]
case "$unit" in
  sousarc-v3-preview-authority.service)
    [ "$binary" = "$PREVIEW_DEPLOYMENT/usr/bin/sousarc-authority-server" ]
    [ "$1" = serve ]
    shift
    args=" serve"
    ;;
  sousarc-v3-preview-content.service)
    [ "$binary" = "$PREVIEW_DEPLOYMENT/usr/bin/sousarc-content-server" ]
    [ -z "$environment_file" ]
    args=
    ;;
  *) exit 92 ;;
esac
[ "$#" -eq 1 ]
[ "$1" = "--sousarc-root-dir=$PREVIEW_DEPLOYMENT" ]
args="$args $1"
printf 'register %s\n' "$unit" >> "$PREVIEW_ROOT/runtime/operations"
case "$PREVIEW_MODE:$unit" in
  timeout:*) state=activating ;;
  deploy-inactive:*) state=inactive ;;
  restore-*:sousarc-v3-preview-content.service|deploy-fail-content:sousarc-v3-preview-content.service)
    echo SENSITIVE_STDOUT
    echo SENSITIVE_STDERR >&2
    exit 23
    ;;
  *) state=active ;;
esac
file="$PREVIEW_ROOT/runtime/$unit"
printf '%s\n' "$directory" > "$file.directory"
printf '{ path=%s ; argv[]=%s%s ; ignore_errors=no ; start_time=[n/a] ; stop_time=[n/a] ; pid=0 ; code=(null) ; status=0 }\n' "$binary" "$binary" "$args" > "$file.exec"
if [ -n "$environment_file" ]; then
  printf '%s (ignore_errors=no)\n' "$environment_file" > "$file.env"
else
  printf '\n' > "$file.env"
fi
printf '%s\n' "$binary" > "$file.binary"
pid=0
if [ "$state" = active ]; then
  [ -p "$file.wait" ] || /bin/mkfifo "$file.wait"
  "$binary" -c 'read -r -t 120 -u 3' 3<> "$file.wait" >/dev/null 2>&1 &
  pid=$!
fi
printf '%s\n' "$pid" > "$file.pid"
printf '%s\n' "$state" > "$file.state"
"#;

const CARGO: &str = r#"
if [ "$1" = --version ]; then printf 'cargo 1.90.0\n'; exit 0; fi
[ "$1" = build ]
shift
roles=
profile=debug
while [ "$#" -gt 0 ]; do
  case "$1" in
    --release) profile=release ;;
    --target-dir) shift; dest="$1" ;;
    --target) shift; target="$1" ;;
    -p) shift; roles="$roles $1" ;;
  esac
  shift
done
for package in $roles; do
  case "$package" in
    sousarc-logs)
      [ "$profile" = release ]
      exe="$dest/$target/$profile/$package"
      /bin/mkdir -p "$dest/$target/$profile"
      printf 'mock viewer' > "$exe"
      printf '{"reason":"compiler-artifact","target":{"kind":["bin"],"name":"sousarc-logs"},"executable":"%s"}\n' "$exe"
      continue ;;
    sousarc-authority) info="$SOUSARC_BUILD_INFO_AUTHORITY" ;;
    sousarc-content) info="$SOUSARC_BUILD_INFO_CONTENT" ;;
    *) exit 93 ;;
  esac
  case "$package/$profile" in
    sousarc-authority/debug|sousarc-content/release) ;;
    *) exit 94 ;;
  esac
  exe="$dest/$target/$profile/$package-server"
  /bin/mkdir -p "$dest/$target/$profile"
  /bin/cp /bin/bash "$exe"
  printf '%s' "$info" >> "$exe"
  printf '{"reason":"compiler-artifact","target":{"kind":["bin"],"name":"%s-server"},"executable":"%s"}\n' "$package" "$exe"
done
"#;

const NPM: &str = r#"
[ "$1" != ci ] || exit 0
for dest do :; done
/bin/mkdir -p "$dest/assets"
for file in "$dest/index.html" "$dest/assets/app.js" "$dest/assets/app.wasm"; do
  printf 'new' > "$file"
done
"#;

const CURL: &str = r#"
[ "$1" != --version ] || exit 0
for url do :; done
found_ca=no
for arg do
  if [ "$arg" = "$PREVIEW_DEPLOYMENT/etc/sousarc/content/tls/public-ca.pem" ]; then
    found_ca=yes
  fi
done
[ "$found_ca" = yes ]
case "$url" in
  https://127.0.0.1:18443/api/v1/auth/me) printf 401 ;;
  https://127.0.0.1:18443/) printf 200 ;;
  *) exit 91 ;;
esac
"#;

fn success(command: &mut Command) {
  let output = command.output().unwrap();
  assert!(output.status.success());
}

fn diagnostic(output: Output) -> String {
  assert_eq!(output.status.code(), Some(1));
  let stderr = String::from_utf8(output.stderr).unwrap();
  assert!(stderr.starts_with(HEADER));
  assert_eq!(stderr.matches(HEADER).count(), 1);
  assert_eq!(
    stderr
      .lines()
      .filter(|line| line.starts_with("工程　"))
      .count(),
    1
  );
  assert!(stderr.contains("修正　"));
  assert!(!stderr.contains("SENSITIVE_"));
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
    assert!(error.contains("別の xtask がロックを保持"));
    assert!(error.contains("実行中の xtask の完了を待って"));
    assert!(!error.contains(path.to_str().unwrap()));
    assert!(!error.contains(fixture.root().to_str().unwrap()));
    // A parallel test may briefly inherit the descriptor between fork
    // and exec. Release the open-file-description lock explicitly.
    lock.unlock().unwrap();
  }
  let error = diagnostic(
    fixture
      .command("restart", "")
      .env_remove("HOME")
      .output()
      .unwrap(),
  );
  assert!(error.contains("設定項目　HOME"));

  fixture.content_config(
    18443,
    "ui_dir = \"SENSITIVE_UI_SETTING\"\n",
  );
  let error = diagnostic(
    fixture.command("restart", "").output().unwrap(),
  );
  assert!(error.contains("設定項目　content.ui_dir"));
  fixture.content_config(18443, "");

  fixture.database("postgresql");
  let error =
    diagnostic(fixture.command("start", "").output().unwrap());
  assert!(error.contains("database.env"));
  fixture.database("fjall");

  let ca = fixture
    .layout(Role::Content)
    .tls()
    .join("public-ca.pem");
  fs::remove_file(&ca).unwrap();
  let error =
    diagnostic(fixture.command("deploy", "").output().unwrap());
  assert!(error.contains("公開 HTTPS 証明書に対応する CA"));
  assert!(!error.contains("public-ca.pem"));
  assert!(!error.contains(fixture.root().to_str().unwrap()));
  write(&ca, b"test TLS", 0o640);
  let error =
    diagnostic(fixture.command("deploy", "").output().unwrap());
  assert!(error.contains("curl をインストール"));

  let tls = fixture
    .layout(Role::Authority)
    .tls()
    .join("client-ca.pem");
  fs::remove_file(&tls).unwrap();
  let error =
    diagnostic(fixture.command("start", "").output().unwrap());
  assert!(error.contains("設定項目　authority.client_ca"));
  write(&tls, b"test TLS", 0o640);

  fs::remove_file(fixture.layout(Role::Authority).executable())
    .unwrap();
  let error =
    diagnostic(fixture.command("start", "").output().unwrap());
  assert!(error.contains("cargo xtask dev-build"));
  assert!(!error.contains("usr/bin/sousarc-authority-server"));
  assert!(
    !error.contains(fixture.deployment.to_str().unwrap())
  );
  assert!(!fixture.root().join("runtime/operations").exists());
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
    error.contains("systemctl の照会が失敗")
      && !error.contains("22")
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
    assert!(error.contains("systemd-run の実行に失敗"));
    assert!(error.contains("ユニットの状態を確認"));
    assert!(!error.contains(CONTENT));
    assert!(!error.contains("23"));
    assert!(!error.contains(fixture.root().to_str().unwrap()));
    assert!(error.contains(note));
    if mode == "restore-failure" {
      assert!(
        !error.contains(AUTHORITY) && !error.contains("24")
      );
    } else {
      fixture.assert_state(["inactive", "inactive"]);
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
  assert!(error.contains("工程　プレビューの起動・停止待ち"));
  assert!(error.contains("ユニットの起動・停止が失敗した原因"));
  assert!(!error.contains("activating"));
  assert!(
    !error.contains(AUTHORITY) && !error.contains(CONTENT)
  );
  assert!(
    error.contains("5 秒") && error.contains("復元しました")
  );
}

#[test]
fn postgres_uses_the_selected_root_and_fjall_needs_no_environment_file()
 {
  let fixture = Fixture::new();
  success(&mut fixture.command("start", ""));
  fixture.assert_state(["active", "active"]);
  assert!(!fixture.database_env().exists());
  assert_eq!(
    fs::read_to_string(fixture.unit_file(AUTHORITY, "env"))
      .unwrap(),
    "\n"
  );
  write(
    &fixture.database_env(),
    b"SOUSARC_DATABASE_URL=SENSITIVE_UNUSED\n",
    0o640,
  );
  success(&mut fixture.command("restart", ""));
  assert_eq!(
    fs::read_to_string(fixture.unit_file(AUTHORITY, "env"))
      .unwrap(),
    "\n"
  );
  success(&mut fixture.command("stop", ""));

  let fixture = Fixture::with_root("development root");
  fixture.database("postgresql");
  write(
    &fixture.database_env(),
    b"SOUSARC_DATABASE_URL=SENSITIVE_VALUE\n",
    0o640,
  );
  success(&mut fixture.command("start", ""));
  fixture.assert_state(["active", "active"]);
  assert_eq!(
    fs::read_to_string(fixture.unit_file(AUTHORITY, "env"))
      .unwrap(),
    format!(
      "{} (ignore_errors=no)\n",
      fixture.database_env().display()
    )
  );
  success(&mut fixture.command("status", ""));
  success(&mut fixture.command("restart", ""));
  fixture.assert_state(["active", "active"]);
  success(&mut fixture.command("stop", ""));
  fixture.assert_state(["inactive", "inactive"]);
}

#[test]
fn refuses_units_from_other_worktrees_or_deployment_roots() {
  let fixture = Fixture::new();
  success(&mut fixture.command("start", ""));
  let operations = fixture.root().join("runtime/operations");
  let original = fs::read(&operations).unwrap();
  let directory = fixture.unit_file(CONTENT, "directory");
  let other = fixture.root().join("other-worktree");
  fs::create_dir(&other).unwrap();
  fs::write(&directory, format!("{}\n", other.display()))
    .unwrap();
  let error = diagnostic(
    fixture.command("restart", "").output().unwrap(),
  );
  assert!(error.contains("別の worktree"));
  fs::write(
    &directory,
    format!("{}\n", fixture.root().display()),
  )
  .unwrap();
  let error = diagnostic(
    fixture
      .command("restart", "")
      .env("SOUSARC_ROOT_DIR", &other)
      .output()
      .unwrap(),
  );
  assert!(
    error.contains("実行パスまたは配備ルートが一致しません")
  );
  assert_eq!(fs::read(&operations).unwrap(), original);
  let exec = fixture.unit_file(CONTENT, "exec");
  let original_exec = fs::read_to_string(&exec).unwrap();
  for changed in [
    original_exec.replace(
      "usr/bin/sousarc-content-server",
      "usr/bin/other-server",
    ),
    original_exec.replace(
      &format!(
        "--sousarc-root-dir={}",
        fixture.deployment.display()
      ),
      &format!("--sousarc-root-dir={}", other.display()),
    ),
  ] {
    fs::write(&exec, changed).unwrap();
    let error = diagnostic(
      fixture.command("deploy", "").output().unwrap(),
    );
    assert!(
      error.contains("実行パスまたは配備ルートが一致しません")
    );
    for action in ["stop", "status"] {
      assert!(
        !fixture
          .command(action, "")
          .output()
          .unwrap()
          .status
          .success()
      );
    }
    assert_eq!(fs::read(&operations).unwrap(), original);
  }
  fs::write(&exec, original_exec).unwrap();
  success(&mut fixture.command("stop", ""));
}

#[test]
fn deployment_restores_artifacts_when_https_responds_but_units_are_inactive()
 {
  let fixture = Fixture::new();
  fixture.fake_build();
  let previous = fixture.snapshot();
  let error = diagnostic(
    fixture
      .command("deploy", "deploy-inactive")
      .output()
      .unwrap(),
  );
  assert!(error.contains("HTTPS は応答しました"));
  assert!(error.contains("復元しました"));
  fixture.assert_state(["inactive", "inactive"]);
  assert_eq!(fixture.snapshot(), previous);
  fixture.assert_backup(&previous);
  for role in Role::ALL {
    signature::verify(&fixture.deployment, role, true).unwrap();
  }
}

#[test]
fn deployment_restores_a_previously_running_service_after_start_failure()
 {
  let fixture = Fixture::new();
  fixture.fake_build();
  success(&mut fixture.command("start", ""));
  // Stop content using the isolated mock, leaving authority running.
  success(
    fixture
      .environment(Path::new("systemctl"), "")
      .env_remove("SOUSARC_DATABASE_URL")
      .env_remove("RUST_LOG")
      .env_remove("HTTPS_PROXY")
      .args(["--user", "stop", "--", CONTENT]),
  );
  fixture.assert_state(["active", "inactive"]);
  let previous = fixture.snapshot();

  let error = diagnostic(
    fixture
      .command("deploy", "deploy-fail-content")
      .output()
      .unwrap(),
  );
  assert!(
    error.contains("systemctl の実行に失敗")
      && !error.contains("23")
  );
  assert!(error.contains("復元しました"));
  fixture.assert_state(["active", "inactive"]);
  assert_eq!(fixture.snapshot(), previous);
  fixture.assert_backup(&previous);
  success(&mut fixture.command("stop", ""));
}

#[test]
fn successful_deploy_updates_signed_artifacts_and_preserves_config_keys_and_db()
 {
  let fixture = Fixture::new();
  fixture.fake_build();
  let previous = fixture.snapshot();
  let authority = fixture.layout(Role::Authority);
  let saved_db = authority.db().join("operator-data");
  write(&saved_db, b"DB", 0o600);
  let private =
    authority.keys().join("private/signature-priv.pem");
  let old_key = fs::read(&private).unwrap();
  let old_config = fs::read(authority.config()).unwrap();
  success(&mut fixture.command("start", ""));
  success(&mut fixture.command("deploy", ""));
  fixture.assert_state(["active", "active"]);
  fixture.assert_backup(&previous);
  assert_ne!(fixture.snapshot(), previous);
  for role in Role::ALL {
    let layout = fixture.layout(role);
    let info =
      BuildInfo::read(&layout.build_info(), role).unwrap();
    assert_eq!(info.build.command, "preview");
    assert_eq!(info.build.release, role == Role::Content);
    if role == Role::Content {
      let web =
        BuildInfo::read(&layout.web_info(), role).unwrap();
      assert!(web.build.release);
    }
    signature::verify(&fixture.deployment, role, true).unwrap();
  }
  assert_eq!(fs::read(&private).unwrap(), old_key);
  assert_eq!(fs::read(authority.config()).unwrap(), old_config);
  assert_eq!(fs::read(saved_db).unwrap(), b"DB");
  success(&mut fixture.command("stop", ""));
}

#[test]
fn dynamic_content_port_allows_start_but_blocks_deploy_before_build()
 {
  let fixture = Fixture::new();
  fixture.content_config(0, "");
  fixture.script("curl", CURL);
  let output = fixture.command("start", "").output().unwrap();
  assert!(output.status.success());
  assert!(
    String::from_utf8_lossy(&output.stderr)
      .contains("HTTPS 応答は未確認")
  );
  let operations = fixture.root().join("runtime/operations");
  let before = fs::read(&operations).unwrap();
  let error =
    diagnostic(fixture.command("deploy", "").output().unwrap());
  assert!(
    error.contains("content.listen")
      && error.contains("固定ポート")
  );
  assert_eq!(fs::read(&operations).unwrap(), before);
  fixture.assert_state(["active", "active"]);
  success(&mut fixture.command("stop", ""));
}

#[test]
fn deploy_rechecks_https_prerequisites_after_build_before_stop()
{
  let fixture = Fixture::new();
  fixture.fake_build();
  success(&mut fixture.command("start", ""));
  let operations = fixture.root().join("runtime/operations");
  let before = fs::read(&operations).unwrap();
  fixture.script(
    "npm",
    &format!("{NPM}\n/bin/rm \"$PREVIEW_ROOT/fake-bin/curl\""),
  );
  let error =
    diagnostic(fixture.command("deploy", "").output().unwrap());
  assert!(error.contains("curl をインストール"));
  assert_eq!(fs::read(&operations).unwrap(), before);
  fixture.assert_state(["active", "active"]);
  success(&mut fixture.command("stop", ""));
}

#[test]
fn invalid_deployment_is_rejected_before_service_changes() {
  let fixture = Fixture::new();
  fixture.fake_build();
  success(&mut fixture.command("start", ""));
  let operations = fixture.root().join("runtime/operations");
  let original = fs::read(&operations).unwrap();
  let manifest =
    fixture.layout(Role::Content).manifest_signature();
  write(&manifest, b"corrupt", 0o644);
  for action in ["restart", "deploy"] {
    let error =
      diagnostic(fixture.command(action, "").output().unwrap());
    assert!(error.contains("署名") || error.contains("検査"));
    assert_eq!(fs::read(&operations).unwrap(), original);
    fixture.assert_state(["active", "active"]);
  }
  success(&mut fixture.command("stop", ""));
}

#[test]
fn rejects_unsafe_deployment_root_before_querying_units() {
  let fixture = Fixture::new();
  let alias = fixture.root().join("alias");
  symlink(&fixture.deployment, &alias).unwrap();
  for root in [Path::new(""), Path::new("/"), &alias] {
    let error = diagnostic(
      fixture
        .command("restart", "query-failure")
        .env("SOUSARC_ROOT_DIR", root)
        .output()
        .unwrap(),
    );
    assert!(error.contains("設定項目　SOUSARC_ROOT_DIR"));
  }
  assert!(!fixture.root().join("runtime/operations").exists());
}

#[test]
fn environment_file_must_be_unambiguous_and_match_the_driver() {
  let fixture = Fixture::new();
  success(&mut fixture.command("start", "env-missing"));
  success(&mut fixture.command("status", "env-empty"));
  let error = diagnostic(
    fixture
      .command("restart", "env-duplicate")
      .output()
      .unwrap(),
  );
  assert!(error.contains("複数"));
  fixture.database("postgresql");
  write(&fixture.database_env(), b"TEST_CONFIG=example", 0o640);
  let error = diagnostic(
    fixture
      .command("restart", "env-missing")
      .output()
      .unwrap(),
  );
  assert!(error.contains("環境ファイル"));
  fixture.assert_state(["active", "active"]);
  success(&mut fixture.command("stop", "env-missing"));
}

#[test]
fn invalid_preview_paths_are_masked_before_any_service_change()
{
  let fixture = Fixture::new();
  for action in ["start", "restart", "deploy", "status", "stop"]
  {
    let output = fixture
      .command(action, "")
      .env(
        "SOUSARC_ROOT_DIR",
        "https://user:SENSITIVE_VALUE@example.invalid/../bad",
      )
      .output()
      .unwrap();
    assert!(!output.status.success());
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(!error.contains("SENSITIVE_"));
    assert!(
      error.contains("SOUSARC_ROOT_DIR")
        && error.contains("非表示")
    );
  }
  assert!(!fixture.root().join("runtime/operations").exists());
}

#[test]
fn preview_rejects_wrong_session_limits_before_stopping_units()
{
  let fixture = Fixture::new();
  success(&mut fixture.command("start", ""));
  let operations = fixture.root().join("runtime/operations");
  let before = fs::read(&operations).unwrap();
  let config = fixture.layout(Role::Authority).config();
  let invalid = fs::read_to_string(&config).unwrap().replace(
    "[authority]", "[authority]\nsession_idle_seconds=90\nsession_max_idle_seconds=80");
  write(&config, invalid.as_bytes(), 0o640);
  for action in ["restart", "deploy", "start"] {
    let error =
      diagnostic(fixture.command(action, "").output().unwrap());
    assert!(error.contains("authority.session_idle_seconds"));
    assert_eq!(fs::read(&operations).unwrap(), before);
    fixture.assert_state(["active", "active"]);
  }
  success(&mut fixture.command("stop", ""));
}

#[test]
fn preview_probes_the_local_listener_under_the_public_mount() {
  let fixture = Fixture::new();
  fixture.fake_build();
  let authority = fixture.layout(Role::Authority).config();
  let updated = fs::read_to_string(&authority)
    .unwrap()
    .replace("[auth]", "[auth]\npublic_path = \"/apps/arc\"");
  write(&authority, updated.as_bytes(), 0o640);
  fixture.content_config(
    18443,
    "public_url = \"https://localhost:18443/apps/arc/\"\n",
  );
  fixture.script(
    "curl",
    &CURL
      .replace("127.0.0.1:18443/", "127.0.0.1:18443/apps/arc/"),
  );
  success(&mut fixture.command("start", ""));
  let output = fixture.command("deploy", "").output().unwrap();
  assert!(output.status.success());
  assert!(
    String::from_utf8_lossy(&output.stdout)
      .contains("UI HTTP 200、未認証 API HTTP 401")
  );
  success(&mut fixture.command("stop", ""));
}

#[test]
fn preview_rechecks_tls_and_cross_service_constraints_before_stop()
 {
  let fixture = Fixture::new();
  success(&mut fixture.command("start", ""));
  let operations = fixture.root().join("runtime/operations");
  let before = fs::read(&operations).unwrap();
  let layout = fixture.layout(Role::Content);
  let config = layout.config();
  let original = fs::read_to_string(&config).unwrap();
  let client = layout.tls().join("client.key");
  let pem = fs::read(&client).unwrap();
  for invalid in [
    original.replace("localhost:19443", "localhost:0"),
    original
      .replace("localhost:19443", "localhost:19443/apps/.."),
    format!(
      "{original}\npublic_url = \"https://localhost:18443/apps/arc\"\n"
    ),
    // A valid but unrelated CA must fail before either unit is stopped.
    original
      .replace("tls/authority-ca.pem", "tls/public-ca.pem"),
    original.replace("127.0.0.1:18443", "127.0.0.1:19443"),
    format!(
      "{original}\n[authority]\nmax_relation_hops = 17\n"
    ),
    original.clone(),
  ] {
    write(&config, invalid.as_bytes(), 0o640);
    if invalid == original {
      write(
        &client,
        &fs::read(layout.tls().join("web.key")).unwrap(),
        0o640,
      );
    }
    for action in ["start", "restart", "deploy"] {
      let error = diagnostic(
        fixture.command(action, "").output().unwrap(),
      );
      // Invalid upstream URLs now fail when the configuration is read,
      // before startup can compare the two services.
      if invalid.contains("localhost:0") {
        assert!(error.contains("content.authority_url"));
        assert!(error.contains("ポートに 0"));
      } else if invalid.contains("/apps/..") {
        assert!(error.contains("content.authority_url"));
        assert!(error.contains("HTTPS オリジン"));
      } else {
        assert!(error.contains("check startup"));
      }
      if invalid.contains("public-ca.pem") {
        assert!(error.contains("check startup"));
        assert!(!error.contains("public-ca.pem"));
        assert!(
          !error.contains(fixture.root().to_str().unwrap())
        );
      }
      assert_eq!(fs::read(&operations).unwrap(), before);
      fixture.assert_state(["active", "active"]);
    }
  }
  write(&client, &pem, 0o640);
  success(&mut fixture.command("stop", ""));
}

#[test]
fn a_process_that_dies_after_exec_is_not_ready_without_https() {
  let fixture = Fixture::new();
  let error = diagnostic(
    fixture
      .command("start", "early-failure")
      .output()
      .unwrap(),
  );
  assert!(error.contains("起動直後"));
  assert!(error.contains("失敗記録"));
  assert!(!error.contains("復元できません"));
  fixture.assert_state(["failed", "inactive"]);
  for unit in [AUTHORITY, CONTENT] {
    assert_eq!(
      fs::read_to_string(fixture.unit_file(unit, "pid"))
        .unwrap()
        .trim(),
      "0"
    );
  }
  success(&mut fixture.command("start", ""));
  fixture.assert_state(["active", "active"]);
  success(&mut fixture.command("stop", ""));
}
