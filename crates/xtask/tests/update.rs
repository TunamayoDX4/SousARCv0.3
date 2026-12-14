#![cfg(unix)]

use std::{
  fs,
  os::unix::fs::PermissionsExt,
  path::Path,
  process::{Command, Output},
};
use tempfile::TempDir;

fn workspace() -> TempDir {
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
      "cargo",
      r#"
case " $* " in
  *" --target-dir $PWD/target/xtask/build "*) ;;
  *) exit 10 ;;
esac
case " $* " in
  *" --release "*) profile=release ;;
  *) profile=debug ;;
esac
for name in sousarc-authority sousarc-content; do
  printf '%s' "$profile" > "$name"
  printf '{"reason":"compiler-artifact","target":{"kind":["bin"],"name":"%s"},"executable":"%s/%s"}\n' "$name" "$PWD" "$name"
done
"#,
    ),
    (
      "npm",
      r#"
[ "$1" != ci ] || exit 0
for dist do :; done
/bin/mkdir -p "$dist/assets"
printf 'new' > "$dist/index.html"
printf 'new' > "$dist/assets/new.js"
if [ "$MODE" != missing-wasm ]; then
  printf 'new' > "$dist/assets/new.wasm"
fi
"#,
    ),
  ] {
    let tool = root.join("tools").join(name);
    fs::write(&tool, format!("#!/bin/sh\nset -eu\n{body}"))
      .unwrap();
    fs::set_permissions(
      tool,
      fs::Permissions::from_mode(0o700),
    )
    .unwrap();
  }
  tmp
}

fn update(root: &Path, args: &[&str], mode: &str) -> Output {
  Command::new(env!("CARGO_BIN_EXE_xtask"))
    .current_dir(root)
    .env_clear()
    .env("PATH", root.join("tools"))
    .env("CARGO", "cargo")
    .env("MODE", mode)
    .arg("update")
    .args(args)
    .output()
    .unwrap()
}

#[test]
fn creates_outputs_and_defaults_each_empty_or_omitted_path() {
  for (args, bin, web, profile) in [
    (vec![], "target/debug", "web/dist", "debug"),
    (
      vec!["--bin-out-dir", "", "--web-out-dir=", "--release"],
      "target/release",
      "web/dist",
      "release",
    ),
    (
      vec!["--bin-out-dir", "配備 先/bin"],
      "配備 先/bin",
      "web/dist",
      "debug",
    ),
    (
      vec!["--web-out-dir", "公開 Web"],
      "target/debug",
      "公開 Web",
      "debug",
    ),
  ] {
    let tmp = workspace();
    let root = tmp.path();
    let output = update(root, &args, "");
    assert!(output.status.success(), "{output:?}");
    for name in ["sousarc-authority", "sousarc-content"] {
      assert_eq!(
        fs::read_to_string(root.join(bin).join(name)).unwrap(),
        profile
      );
    }
    for name in
      ["index.html", "assets/new.js", "assets/new.wasm"]
    {
      assert_eq!(
        fs::read_to_string(root.join(web).join(name)).unwrap(),
        "new"
      );
    }
    assert_eq!(
      root.join("web/dist").exists(),
      web == "web/dist"
    );
    assert_eq!(
      root.join("target/debug").exists(),
      bin == "target/debug"
    );
  }
}

#[test]
fn validates_build_before_replacing_only_managed_entries() {
  let tmp = workspace();
  let root = tmp.path();
  fs::create_dir_all(root.join("bin")).unwrap();
  fs::create_dir_all(root.join("public/assets")).unwrap();
  let managed = [
    "bin/sousarc-authority",
    "bin/sousarc-content",
    "public/index.html",
    "public/assets/old.js",
  ];
  let other =
    ["bin/authority.toml", "bin/other", "public/keep.txt"];
  for path in managed.into_iter().chain(other) {
    fs::write(root.join(path), "old").unwrap();
  }
  let args = [
    "--bin-out-dir",
    "bin",
    "--web-out-dir",
    "public",
    "--release",
  ];
  let failure = update(root, &args, "missing-wasm");
  assert!(!failure.status.success());
  assert!(
    String::from_utf8_lossy(&failure.stderr)
      .contains("Missing JavaScript or WASM")
  );
  for path in managed {
    assert_eq!(
      fs::read_to_string(root.join(path)).unwrap(),
      "old"
    );
  }
  let output = update(root, &args, "");
  assert!(output.status.success(), "{output:?}");
  for path in &managed[..2] {
    assert_eq!(
      fs::read_to_string(root.join(path)).unwrap(),
      "release"
    );
  }
  assert_eq!(
    fs::read(root.join("public/index.html")).unwrap(),
    b"new"
  );
  assert!(root.join("public/assets/new.js").is_file());
  assert!(!root.join("public/assets/old.js").exists());
  for path in other {
    assert_eq!(
      fs::read_to_string(root.join(path)).unwrap(),
      "old"
    );
  }
  assert!(!root.join("target/release").exists());
  assert!(!root.join("web/dist").exists());
}

#[test]
fn rejects_collisions_and_links_before_building() {
  use std::os::unix::fs::symlink;
  let tmp = workspace();
  let root = tmp.path();
  fs::create_dir(root.join("bin")).unwrap();
  fs::create_dir(root.join("dist")).unwrap();
  symlink("missing", root.join("bin/sousarc-content")).unwrap();
  symlink("../web", root.join("dist/assets")).unwrap();
  symlink("web", root.join("link")).unwrap();
  for (bin, web) in [
    ("bin", "public"),
    ("other", "dist"),
    ("link/subdir", "public"),
    ("other", "link/"),
    ("other", "web"),
    ("public", "public"),
    ("public/assets/bin", "public"),
    ("other", "other/sousarc-authority"),
    ("target/xtask/build/debug", "public"),
  ] {
    let output = update(
      root,
      &["--bin-out-dir", bin, "--web-out-dir", web],
      "",
    );
    assert!(!output.status.success(), "{bin} {web}");
    assert!(
      !root.join("sousarc-authority").exists(),
      "{bin} {web}"
    );
  }
  assert!(root.join("dist/assets").is_symlink());
  assert!(root.join("bin/sousarc-content").is_symlink());
}
