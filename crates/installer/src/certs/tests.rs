use super::*;

#[cfg(unix)]
fn mode(path: &Path) -> u32 {
  use std::os::unix::fs::MetadataExt;
  path.metadata().unwrap().mode() & 0o7777
}

#[test]
fn standalone_pair_is_private_and_never_replaced() -> Result<()>
{
  let root = tempfile::tempdir()?;
  let dir = root.path().join("new/keys");
  generate_ed25519(&dir)?;
  let private = dir.join("ed25519-private.pem");
  let public = dir.join("ed25519-public.pem");
  assert_eq!(fs::read_dir(&dir)?.count(), 2);
  assert!(
    fs::read(&private)?
      .starts_with(b"-----BEGIN PRIVATE KEY-----")
  );
  assert!(
    fs::read(&public)?
      .starts_with(b"-----BEGIN PUBLIC KEY-----")
  );
  let info = openssl(
    &dir,
    "Inspect public key",
    &[
      "pkey",
      "-pubin",
      "-in",
      pair::PUBLIC,
      "-text_pub",
      "-noout",
    ],
  )?;
  assert!(
    String::from_utf8(info)?
      .to_ascii_uppercase()
      .contains("ED25519")
  );
  #[cfg(unix)]
  {
    assert_eq!(mode(&dir), 0o700);
    assert_eq!(mode(&private), 0o600);
    assert_eq!(mode(&public), 0o644);
  }
  let original = fs::read(&private)?;
  fs::remove_file(&public)?;
  assert!(generate_ed25519(&dir).is_err());
  assert!(original == fs::read(private)?);
  assert!(!public.exists());
  Ok(())
}

#[test]
fn late_conflict_keeps_the_other_writers_file() -> Result<()> {
  let root = tempfile::tempdir()?;
  let dir = root.path();
  let private = dir.join("ed25519-private.pem");
  let public = dir.join("ed25519-public.pem");
  let result = generate_files(
    dir,
    &[private.clone(), public.clone()],
    |scratch| {
      fs::write(scratch.join("ed25519-private.pem"), "one")?;
      fs::write(scratch.join("ed25519-public.pem"), "two")?;
      fs::write(&public, "existing")?;
      Ok(())
    },
  );
  assert!(result.is_err());
  assert!(!private.exists());
  assert_eq!(fs::read_to_string(public)?, "existing");
  assert_eq!(fs::read_dir(dir)?.count(), 1);
  Ok(())
}

#[test]
fn failed_generation_cleans_scratch_and_hides_openssl_output()
-> Result<()> {
  let root = tempfile::tempdir()?;
  let dir = root.path();
  let result =
    generate_files(dir, &[dir.join("key")], |scratch| {
      fs::write(scratch.join("key"), "partial")?;
      openssl(
        scratch,
        "Read key",
        &["pkey", "-in", "secret-marker"],
      )?;
      Ok(())
    });
  let message = format!("{:#}", result.unwrap_err());
  assert!(message.contains("Read key"));
  assert!(!message.contains("secret-marker"));
  assert_eq!(fs::read_dir(dir)?.count(), 0);
  Ok(())
}

#[cfg(unix)]
#[test]
fn reject_insecure_directories_and_links() -> Result<()> {
  use std::os::unix::fs::{PermissionsExt, symlink};
  let root = tempfile::tempdir()?;
  let dir = root.path().join("keys");
  fs::create_dir(&dir)?;
  fs::set_permissions(&dir, fs::Permissions::from_mode(0o755))?;
  assert!(generate_ed25519(&dir).is_err());
  assert_eq!(mode(&dir), 0o755);
  restrict_stage(&dir)?;
  let link = root.path().join("link");
  symlink(&dir, &link)?;
  assert!(generate_ed25519(&link.join("subdir")).is_err());
  assert!(!dir.join("subdir").exists());
  symlink("missing", dir.join(pair::PUBLIC))?;
  assert!(generate_ed25519(&dir).is_err());
  assert_eq!(fs::read_dir(&dir)?.count(), 1);
  assert!(dir.join(pair::PUBLIC).is_symlink());
  Ok(())
}

#[test]
fn internal_issues_only_six_files_for_dns_ipv4_and_ipv6()
-> Result<()> {
  for (host, option) in [
    ("api-1.example.test", "-verify_hostname"),
    ("192.0.2.10", "-verify_ip"),
    ("2001:db8::1", "-verify_ip"),
  ] {
    let root = tempfile::tempdir()?;
    let stage = root.path();
    stage_internal(stage, host)?;
    assert_eq!(fs::read_dir(stage)?.count(), 1);
    let authority = Layout::new(stage, Role::Authority).tls();
    let content = Layout::new(stage, Role::Content).tls();
    let check = crate::child::command("openssl")
      .args([
        "verify",
        "-purpose",
        "sslserver",
        option,
        host,
        "-trusted",
      ])
      .arg(content.join("authority-ca.pem"))
      .arg(authority.join("authority.pem"))
      .output()?;
    assert!(check.status.success());
    for (role, leaf, ca) in [
      (Role::Authority, "authority", "client"),
      (Role::Content, "client", "authority"),
    ] {
      let tls = Layout::new(stage, role).tls();
      assert_eq!(fs::read_dir(&tls)?.count(), 3);
      let key = tls.join(format!("{leaf}.key"));
      assert!(key.is_file());
      #[cfg(unix)]
      assert_eq!(mode(&key), 0o600);
      for (file, days) in [
        (format!("{leaf}.pem"), 825),
        (format!("{ca}-ca.pem"), 3650),
      ] {
        check_certificate(&tls, &file, days)?;
      }
    }
  }
  Ok(())
}

fn check_certificate(
  tls: &Path,
  file: &str,
  days: i32,
) -> Result<()> {
  let info = openssl(
    tls,
    "Inspect certificate",
    &["x509", "-in", file, "-noout", "-text"],
  )?;
  assert!(
    String::from_utf8(info)?
      .to_ascii_uppercase()
      .contains("ED25519")
  );
  let valid = |days: i32| {
    let seconds = (days * 86400).to_string();
    openssl(
      tls,
      "Check validity",
      &["x509", "-in", file, "-noout", "-checkend", &seconds],
    )
    .is_ok()
  };
  assert!(valid(days - 1));
  assert!(!valid(days + 1));
  Ok(())
}

#[test]
fn internal_leaves_build_and_public_https_alone() -> Result<()>
{
  let root = tempfile::tempdir()?;
  let stage = root.path();
  let tls = Layout::new(stage, Role::Content).tls();
  fs::create_dir_all(&tls)?;
  let artifact = stage.join("artifact");
  fs::write(&artifact, "build")?;
  let web = tls.join("web.key");
  fs::write(&web, "existing")?;
  stage_internal(stage, "localhost")?;
  assert_eq!(fs::read_to_string(artifact)?, "build");
  assert_eq!(fs::read_to_string(web)?, "existing");
  assert!(!tls.join("web.pem").exists());
  assert!(!tls.join("public-ca.pem").exists());
  assert!(stage_internal(stage, "localhost").is_err());
  Ok(())
}

#[test]
fn unsafe_hosts_do_not_enter_extensions_or_diagnostics()
-> Result<()> {
  let root = tempfile::tempdir()?;
  for host in [
    "",
    "a..b",
    "-bad",
    "bad-",
    "bad_test",
    "a b",
    "*.test",
    "999.999.999.999",
    "[::1]",
    "a:8443",
    "a\nkeyUsage=keyCertSign",
    "a,DNS:extra",
    "a\r#b",
    "a$ENV::HOME",
    "a\0b",
    "secret@host",
    "a/host",
    &"a".repeat(64),
    &"host.".repeat(52),
  ] {
    let error = stage_internal(root.path(), host).unwrap_err();
    assert!(!format!("{error:#}").contains("secret"));
  }
  assert_eq!(fs::read_dir(root.path())?.count(), 0);
  Ok(())
}
