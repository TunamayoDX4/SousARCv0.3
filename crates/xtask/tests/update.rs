#![cfg(unix)]

mod support;

use sha2::{Digest, Sha256};
use sousarc_layout::{
  BuildInfo, DEFAULT_ROOT, Layout, Mode, Role,
};
use std::{
  fs,
  os::unix::fs::{MetadataExt, PermissionsExt, symlink},
  path::Path,
};
use support::Project;

fn mode(path: impl AsRef<Path>) -> u32 {
  path.as_ref().metadata().unwrap().permissions().mode()
    & 0o7777
}

fn inspect(layout: &Layout) -> BuildInfo {
  let info =
    BuildInfo::read(&layout.build_info(), layout.role())
      .unwrap();
  let exe = fs::read_to_string(layout.executable()).unwrap();
  assert!(exe.ends_with(
    &fs::read_to_string(layout.build_info()).unwrap()
  ));
  assert_eq!(mode(layout.executable()), 0o755);
  assert_eq!(mode(layout.build_info()), 0o644);
  assert_eq!(mode(layout.config()), 0o640);
  assert_eq!(mode(layout.config_dir()), 0o750);
  assert_eq!(mode(layout.keys().join("private")), 0o500);
  assert_eq!(
    mode(layout.keys().join("private/signature-priv.pem")),
    0o400
  );
  assert_eq!(
    mode(layout.keys().join("public/signature.pem")),
    0o644
  );
  for dir in [
    layout.db(),
    layout.connect_keys().join("private"),
    layout.connect_keys().join("public"),
    layout.log(),
    layout.cache(),
  ] {
    assert_eq!(mode(&dir), 0o700, "{dir:?}");
  }
  info
}

#[test]
fn separate_roles_preserve_keys_state_and_profile_on_update() {
  let p = Project::new();
  let dest = "配備 先";
  let root = p.root().join(dest);
  let a = Layout::new(&root, Role::Authority);
  let c = Layout::new(&root, Role::Content);
  p.ok(&["deploy", "authority", "--dest", dest, "--release"]);
  let info = inspect(&a);
  assert!(info.build.release);
  assert_eq!(info.build.mode, Mode::Deployment);
  assert_eq!(info.build.destination, root.to_str().unwrap());
  assert_eq!(info.build.target, "authority");
  assert!(a.images().is_dir());
  assert!(!c.executable().exists());
  assert!(!c.frontend().exists());
  assert!(!c.config().exists());
  assert!(!a.tls().join("authority.key").exists());
  assert!(
    !fs::read_to_string(p.root().join("compiled"))
      .unwrap()
      .contains("sousarc-content")
  );
  p.ok(&["verify", "--dest", dest]);
  p.fail(&["update", "content", "--dest", dest]);
  p.fail(&["deploy", "authority", "--dest", dest]);
  p.fail(&["dev-build", "authority", "--dest", dest]);
  let common = a.keys().join("private/signature-priv.pem");
  let original = fs::read(&common).unwrap();
  p.ok(&["deploy", "content", "--dest", dest]);
  assert_eq!(original, fs::read(&common).unwrap());
  assert!(inspect(&c).build.release);
  let keep = [
    a.tls().join("authority.key"),
    a.images().join("original"),
    a.db().join("original"),
    c.connect_keys().join("public/operator.pem"),
    a.cache().join("user"),
    c.log().join("existing"),
    c.dictionaries().join("dictionary"),
    c.assets().join("fonts/user"),
  ];
  for file in &keep {
    fs::write(file, "preserve").unwrap();
  }
  let previous_configs = [
    fs::read(a.config()).unwrap(),
    fs::read(c.config()).unwrap(),
  ];
  let before = fs::read(c.executable()).unwrap();
  p.run(
    &["update", "authority", "--dest", dest],
    "authority-update",
    true,
  );
  assert_eq!(before, fs::read(c.executable()).unwrap());
  p.run(&["update", "--dest", dest], "upgrade", true);
  assert_ne!(before, fs::read(c.executable()).unwrap());
  assert!(inspect(&a).build.release);
  assert!(inspect(&c).build.release);
  assert_eq!(
    fs::read(c.frontend().join("index.html")).unwrap(),
    b"upgrade"
  );
  assert_eq!(original, fs::read(common).unwrap());
  assert_eq!(
    previous_configs,
    [
      fs::read(a.config()).unwrap(),
      fs::read(c.config()).unwrap()
    ]
  );
  for file in keep {
    assert_eq!(fs::read(file).unwrap(), b"preserve");
  }
  assert!(!p.root().join("web/dist").exists());
  assert!(!p.root().join("target/debug").exists());
  p.ok(&["verify", "--dest", dest]);
}

#[test]
fn debug_deployment_is_development_and_preserves_mixed_profiles()
 {
  let p = Project::new();
  let root = p.root().join("dev");
  let a = Layout::new(&root, Role::Authority);
  let c = Layout::new(&root, Role::Content);
  p.ok(&["deploy", "authority", "--debug", "--dest", "dev"]);
  assert_eq!(inspect(&a).build.mode, Mode::Development);
  assert!(!inspect(&a).build.release);
  assert!(a.tls().join("authority.key").is_file());
  p.fail(&["deploy", "authority", "--debug", "--dest", "dev"]);
  p.fail(&["deploy", "content", "--dest", "dev"]);
  p.ok(&["deploy", "content", "--debug", "--dest", "dev"]);
  p.ok(&["update", "content", "--dest", "dev", "--release"]);
  p.run(&["update", "--dest", "dev"], "mixed", true);
  assert!(!inspect(&a).build.release);
  assert!(inspect(&c).build.release);
  assert_eq!(inspect(&c).build.mode, Mode::Development);
  p.ok(&["verify", "--dest", "dev"]);
}

#[test]
fn verify_reports_independent_web_changes_and_refuses_concurrent_publication()
 {
  let p = Project::new();
  let root = p.root().join(DEFAULT_ROOT);
  p.ok(&["dev-build", "servers", "--release"]);
  p.ok(&["dev-build", "web"]);
  let verify = &["verify", "--dest", DEFAULT_ROOT];
  let result = p.run(verify, "verify", true);
  let output = String::from_utf8(result.stdout).unwrap();
  for role in Role::ALL {
    assert!(
      output.lines().any(|line| line
        .starts_with(role.binary())
        && line.contains("release")
        && line.ends_with("command=dev-build target=servers")),
      "{output}"
    );
  }
  assert!(
    output.lines().any(|line| line.starts_with("web ")
      && line.contains("debug")
      && line.ends_with("command=dev-build target=web")),
    "{output}"
  );
  let guard = fs::File::open(root).unwrap();
  guard.try_lock().unwrap();
  p.fail(verify);
  p.fail(&["dev-build", "web"]);
  guard.unlock().unwrap();
  p.ok(verify);
}

#[test]
fn development_splits_web_and_servers_in_either_order() {
  for (first, second) in
    [("web", "servers"), ("servers", "web"), ("web", "all")]
  {
    let p = Project::new();
    let root = p.root().join(DEFAULT_ROOT);
    let c = Layout::new(&root, Role::Content);
    let a = Layout::new(&root, Role::Authority);
    p.ok(&["dev-build", first]);
    assert_eq!(c.frontend().exists(), first == "web");
    assert_eq!(a.executable().exists(), first == "servers");
    assert_eq!(c.executable().exists(), first == "servers");
    assert_eq!(
      p.root().join("compiled").exists(),
      first == "servers"
    );
    p.fail(&["verify", "--dest", DEFAULT_ROOT]);
    let unchanged = if first == "web" {
      c.web_info()
    } else {
      c.executable()
    };
    let inode = unchanged.metadata().unwrap().ino();
    let original = fs::read(&unchanged).unwrap();
    p.run(&["dev-build", second], "second", true);
    if second != "all" {
      assert_eq!(inode, unchanged.metadata().unwrap().ino());
      assert_eq!(original, fs::read(unchanged).unwrap());
    }
    assert_eq!(inspect(&a).build.mode, Mode::Development);
    assert_eq!(inspect(&c).build.mode, Mode::Development);
    for path in [
      a.tls().join("authority.key"),
      c.tls().join("client.pem"),
    ] {
      assert_eq!(mode(&path), 0o640);
      assert_eq!(fs::read(path).unwrap(), b"first");
    }
    p.ok(&["verify", "--dest", DEFAULT_ROOT]);
  }
}

#[test]
fn accepts_pre_generated_settings_and_keeps_the_development_tls_pair()
 {
  let p = Project::new();
  let root = p.root().join("local");
  let a = Layout::new(&root, Role::Authority);
  let c = Layout::new(&root, Role::Content);
  p.ok(&["gen-config", "local"]);
  let config = fs::read(a.config()).unwrap();
  p.ok(&["dev-build", "content", "--dest", "local"]);
  assert!(!a.executable().exists());
  assert_eq!(
    fs::read(c.tls().join("client.pem")).unwrap(),
    b"first"
  );
  p.run(
    &["dev-build", "authority", "--dest", "local"],
    "second",
    true,
  );
  assert_eq!(config, fs::read(a.config()).unwrap());
  assert_eq!(
    fs::read(a.tls().join("authority.key")).unwrap(),
    b"first"
  );
  let output = p
    .command()
    .current_dir(&root)
    .args(["verify", "--dest", "."])
    .output()
    .unwrap();
  assert!(output.status.success(), "{output:?}");
}

#[test]
fn rejects_failed_build_tampering_and_missing_keys_before_publication()
 {
  let p = Project::new();
  let c = Layout::new(p.root().join("app"), Role::Content);
  let update = ["update", "--dest", "app"];
  p.ok(&["deploy", "content", "--dest", "app"]);
  let current = fs::read(c.executable()).unwrap();
  let config = fs::read(c.config()).unwrap();
  let config_inode = c.config().metadata().unwrap().ino();
  for failure in ["missing-info", "missing-wasm"] {
    p.run(&update, failure, false);
    assert_eq!(current, fs::read(c.executable()).unwrap());
    assert_eq!(config, fs::read(c.config()).unwrap());
    assert_eq!(
      config_inode,
      c.config().metadata().unwrap().ino()
    );
    p.ok(&["verify", "--dest", "app"]);
  }
  let page = c.frontend().join("index.html");
  let saved = fs::read(&page).unwrap();
  fs::write(&page, "edited").unwrap();
  p.fail(&["verify", "--dest", "app"]);
  p.fail(&update);
  fs::write(&page, saved).unwrap();
  p.ok(&["verify", "--dest", "app"]);
  let dir = c.product_keys().join("private");
  fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))
    .unwrap();
  fs::remove_file(dir.join("cs_product-priv.pem")).unwrap();
  fs::set_permissions(&dir, fs::Permissions::from_mode(0o500))
    .unwrap();
  p.fail(&update);
  assert!(!dir.join("cs_product-priv.pem").exists());
  assert_eq!(current, fs::read(c.executable()).unwrap());
  assert_eq!(config, fs::read(c.config()).unwrap());
}

#[test]
fn failed_new_deployment_preserves_pre_generated_settings() {
  let p = Project::new();
  let root = p.root().join("app");
  p.ok(&["gen-config", "app"]);
  let a = Layout::new(&root, Role::Authority);
  let c = Layout::new(&root, Role::Content);
  let before = fs::read(a.config()).unwrap();
  let other = fs::read(c.config()).unwrap();
  let inode = a.config().metadata().unwrap().ino();
  p.run(
    &["deploy", "authority", "--debug", "--dest", "app"],
    "missing-info",
    false,
  );
  assert_eq!(fs::read(a.config()).unwrap(), before);
  assert_eq!(a.config().metadata().unwrap().ino(), inode);
  assert_eq!(fs::read(c.config()).unwrap(), other);
  for path in
    [a.executable(), a.data(), a.keys(), a.tls(), c.tls()]
  {
    assert!(!path.exists(), "{path:?}");
  }
}

#[test]
fn protects_workspace_legacy_layout_and_symlink_targets() {
  let p = Project::new();
  let root = p.root();
  fs::create_dir_all(root.join("legacy/bin")).unwrap();
  fs::write(root.join("legacy/bin/sousarc-authority"), "old")
    .unwrap();
  symlink("web", root.join("link")).unwrap();
  fs::create_dir_all(root.join("app/etc")).unwrap();
  symlink(root.join("web"), root.join("app/etc/sousarc"))
    .unwrap();
  for dest in [
    "web",
    "link/bin",
    "crates",
    "target/xtask/build/child",
    "legacy",
    ".",
    "../other",
  ] {
    p.fail(&["deploy", "--dest", dest]);
  }
  p.fail(&["update", "--dest", "legacy"]);
  p.fail(&[
    "update",
    "--bin-out-dir",
    "bin",
    "--web-out-dir",
    "dist",
  ]);
  assert!(!root.join("compiled").exists());
  p.fail(&["deploy", "--dest", "app"]);
  assert!(
    fs::read_dir(root.join("web")).unwrap().next().is_none()
  );
  assert_eq!(
    fs::read(root.join("legacy/bin/sousarc-authority"))
      .unwrap(),
    b"old"
  );
}

#[test]
fn preparation_contains_only_public_artifacts_and_a_pinnable_index()
 {
  let p = Project::new();
  let args =
    ["prepare", "content", "--out", "bundle", "--release"];
  let output = p.run(&args, "first", true);
  let root = p.root().join("bundle");
  let c = Layout::new(&root, Role::Content);
  let index =
    fs::read(root.join("sousarc-bundle.json")).unwrap();
  let hash = format!("{:x}", Sha256::digest(index));
  assert!(
    String::from_utf8(output.stdout)
      .unwrap()
      .contains(&hash)
  );
  let info =
    BuildInfo::read(&c.build_info(), Role::Content).unwrap();
  assert_eq!(info.build.mode, Mode::System);
  assert_eq!(info.build.destination, "/");
  assert!(info.build.release);
  assert!(c.executable().is_file());
  assert!(c.frontend().is_dir());
  for path in [
    c.keys(),
    c.config(),
    c.data(),
    Layout::new(&root, Role::Authority).executable(),
  ] {
    assert!(!path.exists());
  }
  p.fail(&args);
  p.fail(&["deploy", "--from", "bundle", "--dest", "other"]);
  assert!(!p.root().join("other").exists());
}

#[test]
fn noninteractive_updates_refuse_repairs_before_the_build() {
  let p = Project::new();
  let root = p.root().join("app");
  let auth = Layout::new(&root, Role::Authority);
  p.fail(&[
    "deploy",
    "--dest",
    "absent/child",
    "--interactive",
  ]);
  assert!(!p.root().join("absent").exists());
  p.ok(&["deploy", "--dest", "app"]);
  p.ok(&["check", "ssdf", "--dest", "app"]);
  let before = fs::read(auth.build_info()).unwrap();
  let compiled = fs::read(p.root().join("compiled")).unwrap();
  let old = fs::read_to_string(auth.config()).unwrap();
  let bad = old.replace(
    "[auth.api_verifier]",
    "[auth.api_verifier]\nunsupported = 'must-be-reviewed'",
  );
  fs::write(auth.config(), &bad).unwrap();
  p.fail(&["update", "--dest", "app", "--interactive"]);
  let output =
    p.run(&["update", "--dest", "app"], "invalid", false);
  let stderr = String::from_utf8_lossy(&output.stderr);
  assert!(
    stderr.contains("--interactive")
      && !stderr.contains("must-be-reviewed"),
    "{stderr}"
  );
  assert_eq!(fs::read_to_string(auth.config()).unwrap(), bad);
  assert_eq!(fs::read(auth.build_info()).unwrap(), before);
  assert_eq!(
    fs::read(p.root().join("compiled")).unwrap(),
    compiled
  );
  let ok = old
    .replace(
      "session_idle_seconds = 86400\n",
      "# omitted, use default\n",
    )
    .replace("[authority]", "[authority]\nextra = 'allowed'");
  fs::write(auth.config(), &ok).unwrap();
  let inode = auth.config().metadata().unwrap().ino();
  p.ok(&["update", "--dest", "app"]);
  assert_eq!(fs::read_to_string(auth.config()).unwrap(), ok);
  assert_eq!(auth.config().metadata().unwrap().ino(), inode);
  p.ok(&["check", "config", "app"]);
  p.ok(&["check", "ssdf", "--dest", "app"]);
}

#[test]
fn update_inherits_a_separately_built_web_profile() {
  let p = Project::new();
  let layout = Layout::new(p.root().join("app"), Role::Content);
  let web = || {
    BuildInfo::read(&layout.web_info(), Role::Content)
      .unwrap()
      .build
      .release
  };
  p.ok(&["dev-build", "servers", "--release", "--dest", "app"]);
  p.ok(&["dev-build", "web", "--dest", "app"]);
  assert!(!web());
  p.ok(&["update", "--dest", "app"]);
  assert!(
    BuildInfo::read(&layout.build_info(), Role::Content)
      .unwrap()
      .build
      .release
  );
  assert!(!web());
  p.ok(&["update", "--dest", "app", "--release"]);
  assert!(web());
}

#[test]
fn adding_debug_service_preserves_external_tls_and_adds_only_new_files()
 {
  let p = Project::new();
  let root = p.root().join("external");
  let a = Layout::new(&root, Role::Authority);
  let c = Layout::new(&root, Role::Content);
  p.ok(&[
    "config",
    "create",
    "authority",
    "--dest",
    "external",
    "--defaults",
  ]);
  let text = fs::read_to_string(a.config())
    .unwrap()
    .replace("tls/", "other/");
  fs::write(a.config(), &text).unwrap();
  p.ok(&[
    "deploy",
    "authority",
    "--debug",
    "--dest",
    "external",
  ]);
  assert!(a.tls().is_dir());
  assert!(!a.tls().join("authority.pem").exists());
  let own = a.tls().join("operator.pem");
  fs::write(&own, "keep").unwrap();
  p.ok(&["deploy", "content", "--debug", "--dest", "external"]);
  assert_eq!(fs::read_to_string(a.config()).unwrap(), text);
  assert_eq!(fs::read_to_string(&own).unwrap(), "keep");
  assert!(a.tls().join("authority.pem").is_file());
  assert!(c.tls().join("web.pem").is_file());
  p.ok(&["verify", "--dest", "external"]);
}
