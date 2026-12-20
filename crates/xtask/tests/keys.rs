#![cfg(unix)]

mod support;

use sousarc_layout::{Layout, Role};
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

// Keep the simulated compilers, but issue and load real certificates.
fn real_issuer(p: &Project) {
  let exe =
    std::env::split_paths(&std::env::var_os("PATH").unwrap())
      .map(|dir| dir.join("openssl"))
      .find(|path| path.is_file())
      .expect("OpenSSL is required");
  let stub = p.root().join("tools/openssl");
  fs::remove_file(&stub).unwrap();
  symlink(exe.canonicalize().unwrap(), stub).unwrap();
}

#[test]
fn internal_tls_is_opt_in_and_independent_of_public_https() {
  let p = Project::new();
  real_issuer(&p);
  for (name, at_install) in [("paired", true), ("later", false)]
  {
    let root = p.root().join(name);
    let a = Layout::new(&root, Role::Authority);
    let c = Layout::new(&root, Role::Content);
    p.ok(&["gen-config", name]);
    let settings = fs::read_to_string(c.config())
      .unwrap()
      .replace(
        "https://localhost:9443",
        "https://authority.example.test:9443",
      )
      .replace("tls/web.pem", "tls/operator.pem");
    fs::write(c.config(), &settings).unwrap();
    fs::create_dir_all(c.tls()).unwrap();
    fs::set_permissions(
      c.tls(),
      fs::Permissions::from_mode(0o750),
    )
    .unwrap();
    let public = c.tls().join("operator.pem");
    fs::write(&public, "operator").unwrap();
    let ino = fs::metadata(&public).unwrap().ino();
    let issue = ["keys", "mtls", "--dest", name];
    if at_install {
      p.ok(&[
        "deploy",
        "--dest",
        name,
        "--internal-tls",
        "generate",
      ]);
    } else {
      p.ok(&[
        "deploy",
        "--dest",
        name,
        "--internal-tls",
        "existing",
      ]);
      assert!(!a.tls().join("authority.pem").exists());
      p.ok(&issue);
    }
    assert_eq!(fs::read_dir(a.tls()).unwrap().count(), 3);
    assert_eq!(fs::read_dir(c.tls()).unwrap().count(), 4);
    let files = [
      a.tls().join("authority.pem"),
      a.tls().join("authority.key"),
      a.tls().join("client-ca.pem"),
      c.tls().join("client.pem"),
      c.tls().join("client.key"),
      c.tls().join("authority-ca.pem"),
    ];
    let original = files.each_ref().map(|path| {
      assert_eq!(mode(path), 0o640);
      fs::read(path).unwrap()
    });
    for host in ["authority.example.test", "localhost"] {
      let verify = std::process::Command::new("openssl")
        .args([
          "verify",
          "-purpose",
          "sslserver",
          "-verify_hostname",
          host,
          "-CAfile",
        ])
        .arg(&files[5])
        .arg(&files[0])
        .output()
        .unwrap();
      assert_eq!(verify.status.success(), host != "localhost");
    }
    p.fail(&issue);
    p.ok(&["update", "--dest", name]);
    for (file, bytes) in files.iter().zip(original) {
      assert!(fs::read(file).unwrap() == bytes);
    }
    assert_eq!(
      fs::read_to_string(&public).unwrap(),
      "operator"
    );
    assert_eq!(fs::metadata(public).unwrap().ino(), ino);
    assert_eq!(
      fs::read_to_string(c.config()).unwrap(),
      settings
    );
    assert!(!c.tls().join("public-ca.pem").exists());
    assert!(!c.tls().join("web.key").exists());
  }
}

#[test]
fn internal_tls_rejects_partial_sets_custom_paths_and_wrong_targets()
 {
  let p = Project::new();
  let root = p.root().join("app");
  let a = Layout::new(&root, Role::Authority);
  let c = Layout::new(&root, Role::Content);
  let issue = ["keys", "mtls", "--dest", "app"];
  let generate =
    ["deploy", "--dest", "app", "--internal-tls", "generate"];
  p.fail(&issue);
  p.fail(&[
    "deploy",
    "authority",
    "--dest",
    "app",
    "--internal-tls",
    "generate",
  ]);
  p.fail(&[
    "deploy",
    "--debug",
    "--dest",
    "app",
    "--internal-tls",
    "generate",
  ]);
  p.fail(&[
    "update",
    "--dest",
    "app",
    "--internal-tls",
    "generate",
  ]);
  assert!(!root.exists());
  p.ok(&["gen-config", "app"]);
  let initial = fs::read_to_string(c.config()).unwrap();
  for invalid in [
    initial.replace("tls/client.key", "tls/elsewhere.key"),
    initial.replace("tls/web.key", "tls/client.key"),
    initial.replace("localhost:9443", "localhost:0"),
  ] {
    fs::write(c.config(), &invalid).unwrap();
    p.fail(&generate);
    assert_eq!(
      fs::read_to_string(c.config()).unwrap(),
      invalid
    );
    assert!(!p.root().join("compiled").exists());
  }
  fs::write(c.config(), initial).unwrap();
  // The simulated OpenSSL emits invalid material. Nothing can be published.
  p.fail(&generate);
  assert!(!a.executable().exists() && !a.tls().exists());
  p.ok(&["deploy", "authority", "--dest", "app"]);
  p.fail(&issue);
  p.ok(&["deploy", "content", "--dest", "app"]);
  p.fail(&issue);
  real_issuer(&p);
  let first = a.tls().join("authority.pem");
  fs::write(&first, "existing").unwrap();
  let failed = p.run(&issue, "partial", false);
  assert!(
    String::from_utf8_lossy(&failed.stderr).contains("復元")
  );
  assert_eq!(fs::read_to_string(&first).unwrap(), "existing");
  fs::remove_file(&first).unwrap();
  symlink("dangling", &first).unwrap();
  p.fail(&issue);
  assert!(first.is_symlink());
  assert_eq!(fs::read_dir(c.tls()).unwrap().count(), 0);
  p.ok(&["verify", "--dest", "app"]);
}

#[test]
fn internal_tls_rolls_back_if_public_https_resolves_to_a_new_key()
 {
  let p = Project::new();
  real_issuer(&p);
  let root = p.root().join("app");
  let a = Layout::new(&root, Role::Authority);
  let c = Layout::new(&root, Role::Content);
  p.ok(&["gen-config", "app"]);
  let settings = fs::read_to_string(c.config())
    .unwrap()
    .replace("tls/web.key", "tls/../tls/client.key");
  fs::write(c.config(), &settings).unwrap();
  let failed = p.run(
    &["deploy", "--dest", "app", "--internal-tls", "generate"],
    "public-alias",
    false,
  );
  assert!(
    String::from_utf8_lossy(&failed.stderr).contains("重複")
  );
  assert!(!a.executable().exists() && !c.executable().exists());
  assert!(!a.tls().exists() && !c.tls().exists());
  p.ok(&["deploy", "--dest", "app"]);
  let public = c.tls().join("web.pem");
  fs::write(&public, "operator").unwrap();
  let failed = p.run(
    &["keys", "mtls", "--dest", "app"],
    "public-alias",
    false,
  );
  assert!(
    String::from_utf8_lossy(&failed.stderr).contains("重複")
  );
  assert_eq!(fs::read_dir(a.tls()).unwrap().count(), 0);
  assert_eq!(fs::read_dir(c.tls()).unwrap().count(), 1);
  assert_eq!(fs::read_to_string(public).unwrap(), "operator");
  assert_eq!(fs::read_to_string(c.config()).unwrap(), settings);
  p.ok(&["verify", "--dest", "app"]);
}

#[test]
fn standalone_keys_work_without_source_or_deployment() {
  let p = Project::new();
  real_issuer(&p);
  let dest = tempfile::tempdir().unwrap();
  let run = || {
    p.command()
      .current_dir(dest.path())
      .args(["keys", "ed25519", "--dir", "pair"])
      .output()
      .unwrap()
  };
  let result = run();
  assert!(result.status.success(), "{result:?}");
  for stream in [result.stdout, result.stderr] {
    assert!(
      !String::from_utf8_lossy(&stream).contains("-----BEGIN")
    );
  }
  let pair = dest.path().join("pair");
  let private = pair.join("ed25519-private.pem");
  assert_eq!(mode(&pair), 0o700);
  assert_eq!(mode(&private), 0o600);
  assert_eq!(mode(pair.join("ed25519-public.pem")), 0o644);
  let bytes = fs::read(&private).unwrap();
  assert!(!run().status.success());
  assert!(fs::read(private).unwrap() == bytes);
  assert_eq!(fs::read_dir(&pair).unwrap().count(), 2);
}
