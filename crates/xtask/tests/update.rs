#![cfg(unix)]

use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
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

#[cfg(target_os = "linux")]
use sousarc_layout::{LogsPaths, signature};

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
    assert_eq!(mode(&dir), 0o700);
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
  assert_eq!(info.build.destination, ".");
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
  fs::set_permissions(
    c.log().join("existing"),
    fs::Permissions::from_mode(0o600),
  )
  .unwrap();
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
    assert!(output.lines().any(|line| {
      line.starts_with(role.binary())
        && line.contains("release")
        && line.ends_with("command=dev-build target=servers")
    }));
  }
  assert!(output.lines().any(|line| line.starts_with("web ")
    && line.contains("debug")
    && line.ends_with("command=dev-build target=web")));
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
  assert!(output.status.success());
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
    assert!(!path.exists());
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
  let mut repeat = args.to_vec();
  repeat.extend(["--on-conflict", "backup"]);
  p.run(&repeat, "second", true);
  let saved = fs::read_dir(p.root())
    .unwrap()
    .flatten()
    .find(|f| {
      f.file_name()
        .to_string_lossy()
        .starts_with(".sousarc-backup.")
    })
    .unwrap()
    .path()
    .join("bundle");
  assert!(
    fs::read(saved.join("sousarc-bundle.json")).unwrap()
      != fs::read(root.join("sousarc-bundle.json")).unwrap()
  );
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
  // An unattended update must reject a one-sided mount before
  // compiling or trying to repair either service's file.
  let content = Layout::new(&root, Role::Content).config();
  let original = fs::read_to_string(&content).unwrap();
  let mounted = original.replace(
    "[content]",
    "[content]\npublic_url = 'https://localhost:8443/apps/arc'",
  );
  fs::write(&content, &mounted).unwrap();
  p.fail(&["update", "--dest", "app"]);
  assert_eq!(fs::read_to_string(&content).unwrap(), mounted);
  assert_eq!(fs::read_to_string(auth.config()).unwrap(), old);
  assert_eq!(
    fs::read(p.root().join("compiled")).unwrap(),
    compiled
  );
  fs::write(&content, &original).unwrap();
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
      && !stderr.contains("must-be-reviewed")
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

#[test]
fn local_update_detects_edits_during_compilation() {
  let p = Project::new();
  p.ok(&["deploy", "authority", "--dest", "app"]);
  let a = Layout::new(p.root().join("app"), Role::Authority);
  let original = fs::read(a.executable()).unwrap();
  p.run(&["update", "--dest", "app"], "edit-config", false);
  assert_eq!(original, fs::read(a.executable()).unwrap());
  assert!(
    fs::read_to_string(a.config())
      .unwrap()
      .ends_with("# concurrent edit\n")
  );
  p.ok(&["verify", "--dest", "app"]);
}

#[test]
fn extracted_archives_supply_offline_install_and_selective_update()
 {
  use flate2::read::GzDecoder;
  let p = Project::new();
  let offline = tempfile::tempdir().unwrap();
  let root = offline.path();
  for (version, target) in
    [("old", "all"), ("new", "all"), ("partial", "authority")]
  {
    let out = format!("{version}.tar.gz");
    p.run(&["installer", target, "--out", &out], version, true);
    let archive = fs::File::open(p.root().join(out)).unwrap();
    tar::Archive::new(GzDecoder::new(archive))
      .unpack(root.join(version))
      .unwrap();
  }
  let invoke = |args: &[&str], expect_success| {
    let output = p
      .command()
      .current_dir(root)
      .env("PATH", "/nonexistent")
      .args(args)
      .args(["--dest", "app", "--on-conflict", "overwrite"])
      .output()
      .unwrap();
    assert_eq!(output.status.success(), expect_success);
  };
  let a = Layout::new(root.join("app"), Role::Authority);
  let c = Layout::new(root.join("app"), Role::Content);
  let old = "old/sousarc-installer/payload";
  let new = "new/sousarc-installer/payload";
  let partial = "partial/sousarc-installer/payload";
  let digest = format!(
    "{:x}",
    Sha256::digest(
      fs::read(root.join(new).join("sousarc-bundle.json"))
        .unwrap()
    )
  );
  invoke(&["update", "--from", old], false);
  invoke(&["deploy", "authority", "--from", old], true);
  let previous = fs::read(a.executable()).unwrap();
  let key = a.keys().join("private/signature-priv.pem");
  let original_key = fs::read(&key).unwrap();
  let config = format!(
    "{}\n# local settings\n",
    fs::read_to_string(a.config()).unwrap()
  );
  fs::write(a.config(), &config).unwrap();
  fs::write(a.db().join("marker"), "preserve").unwrap();
  invoke(&["update", "all", "--from", new], false);
  invoke(
    &["update", "--from", old, "--sha256", &digest],
    false,
  );
  assert_eq!(previous, fs::read(a.executable()).unwrap());
  invoke(&["update", "--from", new, "--sha256", &digest], true);
  assert!(!c.executable().exists());
  let updated = fs::read(a.executable()).unwrap();
  assert_ne!(previous, updated);
  assert!(updated.starts_with(b"native:new:"));
  #[cfg(target_os = "linux")]
  assert_eq!(
    fs::read(root.join("app").join(LogsPaths::EXECUTABLE))
      .unwrap(),
    b"logs:new"
  );
  invoke(&["deploy", "content", "--from", old], true);
  let page = c.frontend().join("index.html");
  invoke(&["update", "content", "--from", partial], false);
  assert_eq!(fs::read_to_string(&page).unwrap(), "old");
  invoke(&["update", "content", "--from", new], true);
  assert_eq!(fs::read_to_string(&page).unwrap(), "new");
  assert_eq!(updated, fs::read(a.executable()).unwrap());
  assert_eq!(original_key, fs::read(key).unwrap());
  assert_eq!(config, fs::read_to_string(a.config()).unwrap());
  assert_eq!(
    fs::read_to_string(a.db().join("marker")).unwrap(),
    "preserve"
  );
  invoke(&["verify"], true);
}

#[test]
fn legacy_update_adds_only_missing_logging_directories_and_preserves_state()
 {
  let p = Project::new();
  p.ok(&["deploy", "--dest", "app"]);
  let root = p.root().join("app");
  for role in Role::ALL {
    let layout = Layout::new(&root, role);
    let text = fs::read_to_string(layout.config()).unwrap();
    let mut old = String::new();
    let mut logging = false;
    for line in text.split_inclusive('\n') {
      if line.starts_with('[') {
        logging = line.starts_with("[logging");
      }
      if !logging {
        old.push_str(line);
      }
    }
    fs::write(layout.config(), &old).unwrap();
    let mut dirs: Vec<_> =
      layout.logging_directories().collect();
    for dir in dirs.iter().rev() {
      assert_eq!(mode(dir), 0o700);
      fs::remove_dir(dir).unwrap();
    }
    let names = [
      "application.log",
      "db.log",
      "error.log",
      "user_important_ops.log",
      "user_security_ops.log",
      if role == Role::Authority {
        "conn_content.log"
      } else {
        "conn_authority.log"
      },
    ];
    for name in names {
      let path = layout.log().join(name);
      fs::write(&path, b"existing log").unwrap();
      fs::set_permissions(
        &path,
        fs::Permissions::from_mode(0o600),
      )
      .unwrap();
    }
    p.ok(&["update", role.name(), "--dest", "app"]);
    assert!(
      fs::read_to_string(layout.config()).unwrap() == old
    );
    for dir in &dirs {
      assert_eq!(mode(dir), 0o700);
    }
    assert_eq!(
      layout.data().join("log-keys").exists(),
      role == Role::Authority
    );
    assert_eq!(
      layout.data().join("log-admin/used").is_dir(),
      role == Role::Authority
    );
    dirs.push(layout.db());
    let mut files = Vec::new();
    for dir in dirs {
      let file = dir.join("existing");
      fs::write(&file, b"reserved").unwrap();
      fs::set_permissions(
        &file,
        fs::Permissions::from_mode(0o600),
      )
      .unwrap();
      files.push(file);
    }
    files.extend(names.map(|name| layout.log().join(name)));
    let previous: Vec<_> = files
      .iter()
      .map(|file| {
        let meta = file.metadata().unwrap();
        (
          meta.ino(),
          meta.uid(),
          meta.gid(),
          meta.mode(),
          fs::read(file).unwrap(),
        )
      })
      .collect();
    p.ok(&["update", role.name(), "--dest", "app"]);
    for (file, (ino, uid, gid, mode, bytes)) in
      files.iter().zip(previous)
    {
      let meta = file.metadata().unwrap();
      assert_eq!(
        (meta.ino(), meta.uid(), meta.gid(), meta.mode()),
        (ino, uid, gid, mode)
      );
      assert!(fs::read(file).unwrap() == bytes);
    }
    assert!(
      fs::read_to_string(layout.config()).unwrap() == old
    );
  }
  p.ok(&["verify", "--dest", "app"]);
}

#[test]
fn verify_and_update_reject_unsafe_logs_without_repairing_them()
{
  let p = Project::new();
  p.ok(&["deploy", "--dest", "app"]);
  let root = p.root().join("app");
  let a = Layout::new(&root, Role::Authority);
  let c = Layout::new(&root, Role::Content);
  let before = fs::read(a.executable()).unwrap();
  let reject = || {
    p.fail(&["verify", "--dest", "app"]);
    p.fail(&["update", "authority", "--dest", "app"]);
    assert!(fs::read(a.executable()).unwrap() == before);
  };
  let item = a.log_maintenance().join("private-value");
  fs::write(&item, b"existing").unwrap();
  fs::set_permissions(&item, fs::Permissions::from_mode(0o644))
    .unwrap();
  reject();
  assert_eq!(mode(&item), 0o644);
  fs::set_permissions(&item, fs::Permissions::from_mode(0o600))
    .unwrap();
  let link = a.log().join("linked");
  fs::hard_link(&item, &link).unwrap();
  reject();
  fs::remove_file(&link).unwrap();
  std::os::unix::fs::symlink(&item, &link).unwrap();
  reject();
  fs::remove_file(&link).unwrap();
  fs::create_dir(c.data().join("log-keys")).unwrap();
  reject();
  fs::remove_dir(c.data().join("log-keys")).unwrap();
  fs::create_dir(c.data().join("log-admin")).unwrap();
  reject();
  fs::remove_dir(c.data().join("log-admin")).unwrap();
  let admin = a.log_admin().unwrap();
  let owner = admin.join("owner");
  fs::hard_link(&item, &owner).unwrap();
  reject();
  fs::remove_file(owner).unwrap();
  let used = admin.join("used");
  fs::set_permissions(&used, fs::Permissions::from_mode(0o750))
    .unwrap();
  reject();
  assert_eq!(mode(&used), 0o750);
  fs::set_permissions(&used, fs::Permissions::from_mode(0o700))
    .unwrap();
  assert!(fs::read(item).unwrap() == b"existing");
  p.ok(&["verify", "--dest", "app"]);
}

#[test]
fn failed_compiler_cannot_replay_cargo_or_environment_values() {
  let p = Project::new();
  let output = p.run(
    &["deploy", "--dest", "PrivatePath"],
    "broken-build",
    false,
  );
  assert_eq!(output.status.code(), Some(1));
  let error = String::from_utf8_lossy(&output.stderr);
  assert!(error.contains("ビルド"));
  for stream in [&output.stdout, &output.stderr] {
    assert!(
      !String::from_utf8_lossy(stream).contains("PrivatePath")
    );
  }
}

#[cfg(target_os = "linux")]
#[test]
fn updates_include_the_viewer_and_check_all_four_files() {
  let p = Project::new();
  let root = p.root().join("app");
  let files = LogsPaths::managed(&root);
  let [binary, info, manifest, sig] = &files;
  p.ok(&["deploy", "authority", "--dest", "app", "--debug"]);
  assert_eq!(mode(binary), 0o755);
  for path in [info, manifest, sig] {
    assert_eq!(mode(path), 0o644);
  }
  assert_eq!(fs::read(binary).unwrap(), b"logs:first");
  let before = files
    .each_ref()
    .map(|file| file.metadata().unwrap().ino());
  p.run(
    &["deploy", "content", "--debug", "--dest", "app"],
    "new",
    true,
  );
  let c = Layout::new(&root, Role::Content);
  let content = fs::read(c.executable()).unwrap();
  let update = ["update", "authority", "--dest", "app"];
  // Adding a role keeps the already installed viewer.
  assert_eq!(
    before,
    files
      .each_ref()
      .map(|file| file.metadata().unwrap().ino())
  );
  p.run(&update, "new", true);
  assert_eq!(fs::read(binary).unwrap(), b"logs:new");
  signature::verify_logs(&root).unwrap();
  let updated = files
    .each_ref()
    .map(|file| file.metadata().unwrap().ino());
  assert!(
    before.iter().zip(updated).all(|(old, new)| *old != new)
  );
  for failure in ["missing-logs", "duplicate-logs"] {
    p.run(&update, failure, false);
    assert_eq!(
      updated,
      files
        .each_ref()
        .map(|file| file.metadata().unwrap().ino())
    );
  }
  p.run(
    &["update", "authority", "--dest", "app", "--with-logs"],
    "changed",
    true,
  );
  for (file, old) in files.iter().zip(updated) {
    assert_ne!(old, file.metadata().unwrap().ino());
  }
  assert_eq!(fs::read(binary).unwrap(), b"logs:changed");
  assert_eq!(fs::read(c.executable()).unwrap(), content);
  signature::verify_logs(&root).unwrap();
  let verify = ["verify", "--dest", "app"];
  let output = p.run(&verify, "verify", true);
  assert!(
    String::from_utf8(output.stdout)
      .unwrap()
      .contains("sousarc-logs")
  );
  for path in &files {
    let old = mode(path);
    fs::set_permissions(
      path,
      fs::Permissions::from_mode(0o666),
    )
    .unwrap();
    p.fail(&verify);
    p.fail(&update);
    assert_eq!(mode(path), 0o666);
    fs::set_permissions(path, fs::Permissions::from_mode(old))
      .unwrap();
    let backup = p.root().join("backup");
    fs::rename(path, &backup).unwrap();
    p.fail(&verify);
    p.fail(&update);
    symlink(&backup, path).unwrap();
    p.fail(&verify);
    fs::remove_file(path).unwrap();
    fs::rename(&backup, path).unwrap();
  }
  p.ok(&verify);
  let required = ["verify", "--dest", "app", "--with-logs"];
  p.ok(&required);
  // A server-only deployment and the loss of all viewer files look
  // identical on disk. Check the operator's explicit requirement.
  for path in &files {
    fs::remove_file(path).unwrap();
  }
  p.ok(&verify);
  p.fail(&required);
  p.run(&["update", "--dest", "app"], "restored", true);
  p.ok(&required);
  assert_eq!(fs::read(binary).unwrap(), b"logs:restored");
}

#[cfg(target_os = "linux")]
#[test]
fn legacy_signed_servers_need_a_compatible_upgrade_before_adding_the_viewer()
 {
  use flate2::read::GzDecoder;
  let p = Project::new();
  let root = p.root().join("app");
  p.ok(&["installer", "all", "--out", "legacy.tar.gz"]);
  let archive =
    fs::File::open(p.root().join("legacy.tar.gz")).unwrap();
  tar::Archive::new(GzDecoder::new(archive))
    .unpack(p.root().join("legacy"))
    .unwrap();
  let old = "legacy/sousarc-installer/payload";
  let payload = p.root().join(old);
  let index_path = payload.join("sousarc-bundle.json");
  let mut index: serde_json::Value =
    serde_json::from_slice(&fs::read(&index_path).unwrap())
      .unwrap();
  index["version"] = 2.into();
  index.as_object_mut().unwrap().remove("logs");
  for name in [LogsPaths::EXECUTABLE, LogsPaths::BUILD_INFO] {
    fs::remove_file(payload.join(name)).unwrap();
    index["files"].as_object_mut().unwrap().remove(name);
  }
  for role in Role::ALL {
    let layout = Layout::new(&payload, role);
    let mut info =
      BuildInfo::read(&layout.build_info(), role).unwrap();
    info.log_schema_version = None;
    let bytes = serde_json::to_vec(&info).unwrap();
    let mut binary = b"legacy:".to_vec();
    binary.extend(&bytes);
    for (path, data) in [
      (layout.build_info(), bytes),
      (layout.executable(), binary),
    ] {
      fs::write(&path, &data).unwrap();
      let name =
        path.strip_prefix(&payload).unwrap().to_str().unwrap();
      index["files"][name] =
        format!("{:x}", Sha256::digest(&data)).into();
    }
  }
  fs::write(&index_path, serde_json::to_vec(&index).unwrap())
    .unwrap();
  p.ok(&["deploy", "--dest", "app", "--from", old]);
  p.ok(&["verify", "--dest", "app"]);
  let viewer = root.join(LogsPaths::EXECUTABLE);
  assert!(!viewer.exists());
  p.fail(&[
    "update",
    "--dest",
    "app",
    "--from",
    old,
    "--with-logs",
  ]);
  let a = Layout::new(&root, Role::Authority);
  let old_exe = fs::read(a.executable()).unwrap();
  let failed = p.run(
    &["update", "authority", "--dest", "app", "--with-logs"],
    "new",
    false,
  );
  assert_eq!(failed.status.code(), Some(1));
  assert!(
    String::from_utf8(failed.stderr)
      .unwrap()
      .contains("ログ形式")
  );
  assert_eq!(old_exe, fs::read(a.executable()).unwrap());
  assert!(!viewer.exists());
  p.ok(&["update", "authority", "--dest", "app"]);
  assert!(!viewer.exists());
  let current = fs::read(a.executable()).unwrap();
  p.ok(&["update", "content", "--dest", "app"]);
  assert_eq!(fs::read(a.executable()).unwrap(), current);
  signature::verify_logs(&root).unwrap();
  p.fail(&[
    "update",
    "authority",
    "--dest",
    "app",
    "--from",
    old,
  ]);
  assert_eq!(fs::read(a.executable()).unwrap(), current);
  p.ok(&["verify", "--dest", "app"]);
}

#[cfg(target_os = "linux")]
#[test]
fn development_restores_the_viewer_only_when_building_a_server()
{
  let p = Project::new();
  let root = p.root().join(DEFAULT_ROOT);
  p.ok(&["dev-build"]);
  let files = LogsPaths::managed(&root);
  for path in &files {
    fs::remove_file(path).unwrap();
  }
  p.ok(&["dev-build", "web"]);
  assert!(files.iter().all(|file| !file.exists()));
  p.run(&["dev-build", "authority"], "added", true);
  assert_eq!(fs::read(&files[0]).unwrap(), b"logs:added");
  signature::verify_logs(&root).unwrap();
  p.run(&["dev-build", "web"], "web", true);
  assert_eq!(fs::read(&files[0]).unwrap(), b"logs:added");
  p.run(&["dev-build", "servers"], "refreshed", true);
  assert_eq!(fs::read(&files[0]).unwrap(), b"logs:refreshed");
  p.ok(&["verify", "--with-logs", "--dest", DEFAULT_ROOT]);
}

#[test]
fn redeployment_reviews_artifacts_together_and_preserves_runtime_state()
 {
  let p = Project::new();
  let root = p.root().join("again");
  let c = Layout::new(&root, Role::Content);
  let deploy = ["deploy", "--dest", "again"];
  p.ok(&deploy);
  let page = c.frontend().join("index.html");
  let original = fs::read(&page).unwrap();
  let marker = c.db().join("marker");
  fs::File::create_new(&marker).unwrap();
  let run = |choice, mode| {
    let mut args = deploy.to_vec();
    args.extend(["--on-conflict", choice]);
    p.run(&args, mode, true)
  };
  run("cancel", "cancelled");
  assert_eq!(fs::read(&page).unwrap(), original);
  run("backup", "second");
  assert_eq!(fs::read(&page).unwrap(), b"second");
  let saved = fs::read_dir(c.frontend().parent().unwrap())
    .unwrap()
    .flatten()
    .find(|e| {
      e.file_name()
        .to_string_lossy()
        .starts_with(".sousarc-backup.")
    })
    .unwrap()
    .path()
    .join(c.frontend().file_name().unwrap())
    .join("index.html");
  assert_eq!(fs::read(&saved).unwrap(), original);
  run("overwrite", "third");
  assert_eq!(fs::read(page).unwrap(), b"third");
  assert_eq!(fs::read(saved).unwrap(), original);
  assert!(marker.is_file());
  p.ok(&["verify", "--dest", "again"]);
}
