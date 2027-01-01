#![cfg(unix)]

use sousarc_test_assertions::assert_eq_redacted as assert_eq;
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
    if !at_install {
      let settings =
        settings.replace("authority.example.test", "127.0.0.1");
      fs::write(c.config(), &settings).unwrap();
      let previous =
        files.each_ref().map(|p| fs::read(p).unwrap());
      let rotate = |choice| {
        p.ok(&[
          "keys",
          "mtls",
          "--dest",
          name,
          "--on-conflict",
          choice,
        ])
      };
      rotate("cancel");
      for (path, bytes) in files.iter().zip(&previous) {
        assert!(fs::read(path).unwrap() == *bytes);
      }
      rotate("backup");
      let backup = |dir: &Path| {
        let paths = fs::read_dir(dir)
          .unwrap()
          .flatten()
          .map(|e| e.path())
          .filter(|p| {
            p.file_name()
              .unwrap()
              .to_string_lossy()
              .starts_with(".sousarc-backup.")
          })
          .collect::<Vec<_>>();
        assert!(paths.len() == 1);
        assert_eq!(mode(&paths[0]), 0o700);
        paths[0].clone()
      };
      assert!(
        backup(&a.tls()).file_name()
          == backup(&c.tls()).file_name()
      );
      for (file, bytes) in files.iter().zip(&previous) {
        let saved = backup(file.parent().unwrap())
          .join(file.file_name().unwrap());
        assert!(fs::read(saved).unwrap() == *bytes);
        assert!(fs::read(file).unwrap() != *bytes);
        assert_eq!(mode(file), 0o640);
      }
      let verify = || {
        std::process::Command::new("openssl")
          .args([
            "verify",
            "-purpose",
            "sslserver",
            "-verify_ip",
            "127.0.0.1",
            "-CAfile",
          ])
          .arg(&files[5])
          .arg(&files[0])
          .output()
          .unwrap()
          .status
          .success()
      };
      assert!(verify());
      fs::remove_file(&files[4]).unwrap();
      rotate("overwrite");
      assert!(files.iter().all(|p| p.is_file()) && verify());
      assert!(
        backup(&a.tls()).file_name()
          == backup(&c.tls()).file_name()
      );
      assert_eq!(
        fs::metadata(c.tls().join("operator.pem"))
          .unwrap()
          .ino(),
        ino
      );
      p.ok(&["verify", "--dest", name]);
    }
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
    // Compilation precedes configuration, but issuance must wait for validation.
    assert!(p.root().join("compiled").is_file());
    assert!(!p.root().join("issued").exists());
    assert!(
      !a.executable().exists() && !c.executable().exists()
    );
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
    String::from_utf8_lossy(&failed.stderr)
      .contains("--on-conflict")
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
  assert!(result.status.success());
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

#[test]
fn browser_https_is_independent_and_uses_the_public_origin() {
  let p = Project::new();
  real_issuer(&p);
  for (name, internal) in
    [("web_only", "existing"), ("both", "generate")]
  {
    let root = p.root().join(name);
    let a = Layout::new(&root, Role::Authority);
    let c = Layout::new(&root, Role::Content);
    p.ok(&["gen-config", name]);
    let authority = fs::read_to_string(a.config())
      .unwrap()
      .replace("localhost", "books.home.arpa");
    fs::write(a.config(), &authority).unwrap();
    let mut content = fs::read_to_string(c.config())
      .unwrap()
      .replace("localhost:9443", "private.example.test:9443");
    if internal == "existing" {
      content =
        content.replace("tls/client.key", "tls/brought.key");
      fs::create_dir_all(c.tls()).unwrap();
      fs::set_permissions(
        c.tls(),
        fs::Permissions::from_mode(0o750),
      )
      .unwrap();
      fs::write(c.tls().join("brought.key"), "operator")
        .unwrap();
    }
    fs::write(c.config(), &content).unwrap();
    p.ok(&[
      "deploy",
      "--dest",
      name,
      "--internal-tls",
      internal,
      "--public-https",
      "generate",
    ]);
    assert_eq!(
      fs::read_to_string(a.config()).unwrap(),
      authority
    );
    assert_eq!(
      fs::read_to_string(c.config()).unwrap(),
      content
    );
    if internal == "existing" {
      assert_eq!(fs::read_dir(a.tls()).unwrap().count(), 0);
      assert_eq!(fs::read_dir(c.tls()).unwrap().count(), 4);
      assert_eq!(
        fs::read_to_string(c.tls().join("brought.key"))
          .unwrap(),
        "operator"
      );
    } else {
      assert_eq!(fs::read_dir(a.tls()).unwrap().count(), 3);
      assert_eq!(fs::read_dir(c.tls()).unwrap().count(), 6);
    }
    let web = c.tls();
    let verify = |host: &str, ca: &str| {
      std::process::Command::new("openssl")
        .current_dir(&web)
        .args([
          "verify",
          "-purpose",
          "sslserver",
          "-verify_hostname",
          host,
          "-trusted",
          ca,
          "web.pem",
        ])
        .output()
        .unwrap()
        .status
        .success()
    };
    assert!(verify("books.home.arpa", "public-ca.pem"));
    assert!(!verify("private.example.test", "public-ca.pem"));
    assert!(!verify("localhost", "public-ca.pem"));
    if internal == "generate" {
      assert!(!verify("books.home.arpa", "authority-ca.pem"));
    }
    let files = ["web.pem", "web.key", "public-ca.pem"]
      .map(|f| web.join(f));
    let unchanged = files.each_ref().map(|path| {
      assert_eq!(mode(path), 0o640);
      fs::read(path).unwrap()
    });
    p.ok(&["update", "--dest", name]);
    for (path, data) in files.iter().zip(unchanged) {
      assert!(fs::read(path).unwrap() == data);
    }
  }
}

#[test]
fn https_preflight_protects_operator_files_and_rejects_custom_paths()
 {
  let p = Project::new();
  let root = p.root().join("app");
  let a = Layout::new(&root, Role::Authority);
  let c = Layout::new(&root, Role::Content);
  let both = [
    "deploy",
    "--dest",
    "app",
    "--internal-tls",
    "generate",
    "--public-https",
    "generate",
  ];
  p.ok(&["gen-config", "app"]);
  let config = fs::read_to_string(c.config()).unwrap();
  for invalid in [
    config.replace("tls/web.pem", "tls/operator.pem"),
    config.replace("tls/web.key", "tls/operator.key"),
    config.replace("tls/client.key", "tls/web.key"),
    config.replace("tls/authority-ca.pem", "tls/public-ca.pem"),
  ] {
    fs::write(c.config(), &invalid).unwrap();
    p.fail(&[
      "deploy",
      "--dest",
      "app",
      "--public-https",
      "generate",
    ]);
    assert_eq!(
      fs::read_to_string(c.config()).unwrap(),
      invalid
    );
  }
  fs::write(c.config(), config).unwrap();
  fs::create_dir_all(c.tls()).unwrap();
  for file in ["web.key", "public-ca.pem", "web.pem"] {
    let path = c.tls().join(file);
    fs::write(&path, "operator").unwrap();
    p.fail(&both);
    assert_eq!(fs::read_to_string(&path).unwrap(), "operator");
    fs::remove_file(path).unwrap();
  }
  symlink("missing", c.tls().join("web.pem")).unwrap();
  p.fail(&both);
  // Compilation precedes configuration, but issuance must wait for validation.
  assert!(p.root().join("compiled").is_file());
  assert!(!p.root().join("issued").exists());
  assert!(c.tls().join("web.pem").is_symlink());
  assert!(!a.tls().exists() && !c.executable().exists());
}

#[test]
fn https_only_needs_a_known_public_dns_name_and_content() {
  let p = Project::new();
  let root = p.root().join("app");
  for target in ["authority", "content"] {
    p.fail(&[
      "deploy",
      target,
      "--dest",
      "app",
      "--public-https",
      "generate",
    ]);
  }
  p.fail(&[
    "deploy",
    "--debug",
    "--dest",
    "app",
    "--public-https",
    "generate",
  ]);
  p.fail(&[
    "update",
    "--dest",
    "app",
    "--public-https",
    "generate",
  ]);
  p.fail(&[
    "deploy",
    "--dest",
    "app",
    "--public-https",
    "generate",
    "--public-host",
    "other.example",
  ]);
  let standalone = |host| {
    [
      "deploy",
      "content",
      "--dest",
      "app",
      "--public-https",
      "generate",
      "--public-host",
      host,
    ]
  };
  for name in [
    "127.0.0.1",
    "user@domain",
    "https://a.test",
    "a,DNS:other",
    "host:8443",
    "host\nkeyUsage=keyCertSign",
  ] {
    p.fail(&standalone(name));
  }
  assert!(!root.exists());
  // Compilation precedes configuration, but issuance must wait for validation.
  assert!(p.root().join("compiled").is_file());
  assert!(!p.root().join("issued").exists());
  p.fail(&standalone("books.example"));
  assert!(p.root().join("issued").exists());
  assert!(!Layout::new(&root, Role::Content).config().exists());
  real_issuer(&p);
  p.ok(&standalone("books.example"));
  assert!(!Layout::new(&root, Role::Authority).tls().exists());
  assert_eq!(
    fs::read_dir(Layout::new(&root, Role::Content).tls())
      .unwrap()
      .count(),
    3
  );
}

#[test]
fn public_issuance_rolls_back_if_an_internal_path_aliases_the_web_key()
 {
  let p = Project::new();
  real_issuer(&p);
  let root = p.root().join("app");
  let a = Layout::new(&root, Role::Authority);
  let c = Layout::new(&root, Role::Content);
  p.ok(&["gen-config", "app"]);
  let settings = fs::read_to_string(c.config())
    .unwrap()
    .replace("tls/client.key", "tls/../tls/web.key");
  fs::write(c.config(), &settings).unwrap();
  let failed = p.run(
    &["deploy", "--dest", "app", "--public-https", "generate"],
    "internal-alias",
    false,
  );
  assert!(
    String::from_utf8_lossy(&failed.stderr).contains("重複")
  );
  assert!(
    !a.tls().exists()
      && !c.tls().exists()
      && !c.executable().exists()
  );
  assert_eq!(fs::read_to_string(c.config()).unwrap(), settings);
}
