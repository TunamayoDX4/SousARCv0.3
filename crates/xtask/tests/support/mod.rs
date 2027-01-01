//! Exercise the real xtask CLI and file transactions in disposable workspaces.
//! Only the external compilers, git, and TLS issuer are simulated.
use std::{
  fs,
  os::unix::fs::PermissionsExt,
  path::Path,
  process::{Command, Output},
};
use tempfile::TempDir;

pub struct Project(TempDir);

impl Project {
  pub fn new() -> Self {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    for dir in ["crates/xtask", "web", "tools"] {
      fs::create_dir_all(root.join(dir)).unwrap();
    }
    for path in ["Cargo.toml", "crates/xtask/Cargo.toml"] {
      fs::write(root.join(path), "").unwrap();
    }
    for (name, body) in [
      (
        "git",
        r#"
case "$1" in
  rev-parse) printf '%040d\n' 1 ;;
  symbolic-ref) echo refs/heads/main ;;
  status) ;;
  *) exit 1 ;;
esac
"#,
      ),
      ("rustc", "printf 'rustc 1.90.0\\nhost: test-target\\n'"),
      (
        "cargo",
        r#"
printf 'SENSITIVE_CARGO_STDERR\n' >&2
if [ "$1" = "--version" ]; then echo 'cargo 1.90.0'; exit 0; fi
case " $* " in
  *" --target test-target --target-dir $PWD/target/xtask/build "*) ;;
  *) exit 10 ;;
esac
printf '%s\n' "$*" >> "$PWD/compiled"
printf '%s\n' '{"reason":"compiler-message","message":{"rendered":"SENSITIVE_CARGO_STDOUT"}}'
if [ "$MODE" = broken-build ]; then exit 17; fi
if [ "$MODE" = edit-config ]; then
  echo '# concurrent edit' >> "$PWD/app/etc/sousarc/authority/authority-server.toml"
fi
case " $* " in
 *" -p sousarc-logs "*)
   case " $* " in *" --bin sousarc-logs --locked "*) ;; *) exit 11 ;; esac
   case " $* " in *" --release "*) ;; *) exit 12 ;; esac
   [ -z "${SOUSARC_BUILD_INFO_AUTHORITY-}${SOUSARC_BUILD_INFO_CONTENT-}" ]
   printf 'logs:%s' "$MODE" > sousarc-logs
   artifact=$(printf '{"reason":"compiler-artifact","target":{"kind":["bin"],"name":"sousarc-logs"},"executable":"%s/sousarc-logs"}' "$PWD")
   if [ "$MODE" = missing-logs ]; then exit 0; fi
   printf '%s\n' "$artifact"
   if [ "$MODE" = duplicate-logs ]; then printf '%s\n' "$artifact"; fi
   exit 0 ;;
 *" -p sousarc-installer "*)
   printf 'installer' > sousarc-installer
   printf '{"reason":"compiler-artifact","target":{"kind":["bin"],"name":"sousarc-installer"},"executable":"%s/sousarc-installer"}\n' "$PWD"
   exit 0 ;;
esac
for name in sousarc-authority sousarc-content; do
  case " $* " in *" -p $name "*) ;; *) continue ;; esac
  case "$name" in
    sousarc-authority) json=$SOUSARC_BUILD_INFO_AUTHORITY ;;
    sousarc-content) json=$SOUSARC_BUILD_INFO_CONTENT ;;
  esac
  if [ "$MODE" = missing-info ]; then json=missing; fi
  printf 'native:%s:%s' "$MODE" "$json" > "$name-server"
  printf '{"reason":"compiler-artifact","target":{"kind":["bin"],"name":"%s-server"},"executable":"%s/%s-server"}\n' "$name" "$PWD" "$name"
done
"#,
      ),
      (
        "npm",
        r#"
if [ "$1" = ci ]; then exit 0; fi
for dist do :; done
/bin/mkdir -p "$dist/assets"
printf '%s' "$MODE" > "$dist/index.html"
printf 'new' > "$dist/assets/new.js"
if [ "$MODE" != missing-wasm ]; then
  printf 'new' > "$dist/assets/new.wasm"
fi
"#,
      ),
      (
        "openssl",
        r#"
printf issued > "$tools/../issued"
while [ "$#" -gt 0 ]; do
  case "$1" in
    -keyout|-out) shift; printf '%s' "$MODE" > "$1" ;;
  esac
  shift
done
"#,
      ),
    ] {
      let tool = root.join("tools").join(name);
      let body = body.replace(
        "test-target",
        sousarc_layout::BuildInfo::NATIVE_TARGET,
      );
      fs::write(&tool, format!("#!/bin/sh\nset -eu\ntools=${{0%/*}}\nread -r MODE < \"$tools/../mode\"\n[ -z \"${{SOUSARC_DATABASE_URL-}}${{SOUSARC_EXTERNAL_API_TOKEN-}}${{RUST_LOG-}}${{HTTPS_PROXY-}}\" ]\n{body}"))
        .unwrap();
      fs::set_permissions(
        tool,
        fs::Permissions::from_mode(0o700),
      )
      .unwrap();
    }
    fs::write(root.join("mode"), "first\n").unwrap();
    Project(tmp)
  }

  pub fn root(&self) -> &Path {
    self.0.path()
  }

  pub fn command(&self) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
    command
      .current_dir(self.root())
      .env_clear()
      .env("PATH", self.root().join("tools"))
      .env("CARGO", "cargo")
      .env("SOUSARC_DATABASE_URL", "SENSITIVE_DB")
      .env("SOUSARC_EXTERNAL_API_TOKEN", "SENSITIVE_TOKEN")
      .env("RUST_LOG", "trace")
      .env("HTTPS_PROXY", "SENSITIVE_PROXY");
    command
  }

  pub fn run(
    &self,
    args: &[&str],
    mode: &str,
    success: bool,
  ) -> Output {
    fs::write(self.root().join("mode"), format!("{mode}\n"))
      .unwrap();
    let mut cmd = self.command();
    cmd.args(args);
    if matches!(args.first(), Some(&"update" | &"dev-build"))
      && !args.contains(&"--on-conflict")
    {
      cmd.args(["--on-conflict", "overwrite"]);
    }
    let output = cmd.output().unwrap();
    for stream in [&output.stdout, &output.stderr] {
      let text = String::from_utf8_lossy(stream);
      assert!(!text.contains("SENSITIVE_"));
      assert!(!text.contains(self.root().to_str().unwrap()));
    }
    assert_eq!(output.status.success(), success);
    output
  }

  pub fn ok(&self, args: &[&str]) {
    self.run(args, "first", true);
  }

  pub fn fail(&self, args: &[&str]) {
    self.run(args, "first", false);
  }
}

impl Drop for Project {
  fn drop(&mut self) {
    // Directories protecting signing keys are deliberately 0500 in a real
    // installation. Restore owner write access only in our test workspace.
    fn unlock(path: &Path) {
      if path.file_name().is_some_and(|n| n == "private") {
        fs::set_permissions(
          path,
          fs::Permissions::from_mode(0o700),
        )
        .unwrap();
      }
      for item in fs::read_dir(path).unwrap() {
        let item = item.unwrap();
        if item.file_type().unwrap().is_dir() {
          unlock(&item.path());
        }
      }
    }
    unlock(self.root());
  }
}
