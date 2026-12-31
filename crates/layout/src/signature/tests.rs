use super::*;
use anyhow::Result;
use std::fs;

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
  fs::create_dir_all(path.parent().unwrap())?;
  fs::write(path, bytes)?;
  Ok(())
}

fn server(layout: &Layout) -> Result<()> {
  write(&layout.executable(), b"server")?;
  // BuildInfo's semantic checks belong to the caller.
  write(&layout.build_info(), b"build info")
}

fn web(layout: &Layout) -> Result<()> {
  let frontend = layout.frontend();
  write(&frontend.join("index.html"), b"index")?;
  write(&frontend.join("assets/app.js"), b"js")?;
  write(&frontend.join("assets/app.wasm"), b"wasm")?;
  write(&frontend.join("assets/nested/style.css"), b"css")?;
  write(&layout.web_info(), b"web info")
}

fn new_stage(
  root: &Path,
  roles: &[Role],
) -> Result<tempfile::TempDir> {
  let stage = tempfile::tempdir()?;
  stage_keys(root, stage.path(), roles)?;
  Ok(stage)
}

fn remove_manifest(layout: &Layout) -> Result<()> {
  fs::remove_file(layout.manifest())?;
  fs::remove_file(layout.manifest_signature())?;
  Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn viewer_signature_binds_only_its_pair_and_requires_its_own_domain()
-> Result<()> {
  use crate::{BuildInfo, LogsBuildInfo, LogsPaths};
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;
  let parent = tempfile::tempdir()?;
  let existing = parent.path().join("missing");
  let stage = new_stage(&existing, &Role::ALL)?;
  let root = stage.path();
  let layout = Layout::new(root, Role::Authority);
  server(&layout)?;
  sign(&existing, root, Role::Authority)?;
  let [binary, info, manifest, sig] = LogsPaths::managed(root);
  write(&binary, b"viewer")?;
  write(
    &info,
    &LogsBuildInfo::generate(
      &binary,
      BuildInfo::NATIVE_TARGET,
    )?,
  )?;
  sign_logs(&existing, root)?;
  assert!(sign_logs(&existing, root).is_err());
  let verified = verify_logs(root)?;
  assert_eq!(
    verified.log_schema_version,
    crate::LOG_SCHEMA_VERSION
  );
  let signed: serde_json::Value =
    serde_json::from_slice(&fs::read(&manifest)?)?;
  let files = signed["files"].as_array().unwrap();
  assert_eq!(files.len(), 2);
  assert_eq!(
    files[0]["path"],
    format!("/{}", LogsPaths::EXECUTABLE)
  );
  assert_eq!(
    files[1]["path"],
    format!("/{}", LogsPaths::BUILD_INFO)
  );
  let previous = fs::read(&sig)?;
  let common = keys::common_signing_key(&existing, root)?;
  write(&sig, &common.sign(&fs::read(&manifest)?)?)?;
  assert!(verify_logs(root).is_err());
  write(&sig, &previous)?;
  fs::remove_file(
    layout.keys().join("private/signature-priv.pem"),
  )?;
  for item in [binary, info, manifest, sig] {
    let bytes = fs::read(&item)?;
    fs::remove_file(&item)?;
    assert!(verify_logs(root).is_err());
    write(&item, b"modified")?;
    assert!(verify_logs(root).is_err());
    verify(root, Role::Authority, true)?;
    write(&item, &bytes)?;
    verify_logs(root)?;
  }
  write(&layout.executable(), b"modified server")?;
  assert!(verify(root, Role::Authority, true).is_err());
  assert_eq!(verify_logs(root)?, verified);
  Ok(())
}

#[test]
fn reuse_keys_and_add_another_role() -> Result<()> {
  let parent = tempfile::tempdir()?;
  let existing = parent.path().join("missing");
  let initial = new_stage(&existing, &[Role::Authority])?;
  let authority = Layout::new(initial.path(), Role::Authority);
  server(&authority)?;
  sign(&existing, initial.path(), Role::Authority)?;
  verify(initial.path(), Role::Authority, true)?;
  fs::rename(initial.path(), &existing)?;

  let authority = Layout::new(&existing, Role::Authority);
  let common_secret =
    authority.keys().join("private/signature-priv.pem");
  let authority_secret = authority
    .product_keys()
    .join("private/as_product-priv.pem");
  let old_common = fs::read(&common_secret)?;
  let old_authority = fs::read(&authority_secret)?;

  let update = new_stage(&existing, &[Role::Authority])?;
  let update_layout =
    Layout::new(update.path(), Role::Authority);
  assert!(!update_layout.keys().exists());
  server(&update_layout)?;
  write(&update_layout.executable(), b"updated server")?;
  sign(&existing, update.path(), Role::Authority)?;
  for (source, destination) in [
    (update_layout.executable(), authority.executable()),
    (update_layout.build_info(), authority.build_info()),
    (update_layout.manifest(), authority.manifest()),
    (
      update_layout.manifest_signature(),
      authority.manifest_signature(),
    ),
  ] {
    fs::rename(source, destination)?;
  }
  verify(&existing, Role::Authority, true)?;
  assert!(old_common == fs::read(&common_secret)?);
  assert!(old_authority == fs::read(&authority_secret)?);

  let addition = new_stage(&existing, &[Role::Content])?;
  let content = Layout::new(addition.path(), Role::Content);
  assert!(
    !content
      .keys()
      .join("private/signature-priv.pem")
      .exists()
  );
  assert!(
    !content.keys().join("public/signature.pem").exists()
  );
  assert!(!content.keys().join("authority").exists());
  assert!(
    content
      .product_keys()
      .join("public/cs_product.pem.sig")
      .is_file()
  );
  // Calling again on the same temporary tree does not regenerate keys.
  stage_keys(&existing, addition.path(), &[Role::Content])?;
  server(&content)?;
  web(&content)?;
  sign(&existing, addition.path(), Role::Content)?;

  let installed = Layout::new(&existing, Role::Content);
  for (source, destination) in [
    (content.product_keys(), installed.product_keys()),
    (content.executable(), installed.executable()),
    (content.build_info(), installed.build_info()),
    (content.frontend(), installed.frontend()),
    (content.web_info(), installed.web_info()),
    (content.manifest(), installed.manifest()),
    (
      content.manifest_signature(),
      installed.manifest_signature(),
    ),
  ] {
    fs::rename(source, destination)?;
  }
  verify(&existing, Role::Content, true)?;
  verify(&existing, Role::Authority, true)?;
  assert!(old_common == fs::read(&common_secret)?);
  assert!(old_authority == fs::read(&authority_secret)?);
  Ok(())
}

#[test]
fn partial_content_is_valid_only_in_development() -> Result<()>
{
  let parent = tempfile::tempdir()?;
  let existing = parent.path().join("missing");
  for web_only in [true, false] {
    let stage = new_stage(&existing, &[Role::Content])?;
    let layout = Layout::new(stage.path(), Role::Content);
    if web_only {
      web(&layout)?;
    } else {
      server(&layout)?;
    }
    sign(&existing, stage.path(), Role::Content)?;
    verify(stage.path(), Role::Content, false)?;
    assert!(verify(stage.path(), Role::Content, true).is_err());

    if web_only {
      server(&layout)?;
    } else {
      web(&layout)?;
    }
    assert!(
      verify(stage.path(), Role::Content, false).is_err()
    );
    remove_manifest(&layout)?;
    sign(&existing, stage.path(), Role::Content)?;
    verify(stage.path(), Role::Content, true)?;
  }
  Ok(())
}

#[test]
fn missing_managed_files_are_rejected() -> Result<()> {
  let parent = tempfile::tempdir()?;
  let existing = parent.path().join("missing");
  let stage = new_stage(&existing, &Role::ALL)?;
  let authority = Layout::new(stage.path(), Role::Authority);
  assert!(
    sign(&existing, stage.path(), Role::Authority).is_err()
  );
  write(&authority.executable(), b"server")?;
  assert!(
    sign(&existing, stage.path(), Role::Authority).is_err()
  );
  assert!(!authority.manifest().exists());
  server(&authority)?;
  sign(&existing, stage.path(), Role::Authority)?;
  fs::remove_file(authority.build_info())?;
  assert!(
    verify(stage.path(), Role::Authority, false).is_err()
  );

  let content = Layout::new(stage.path(), Role::Content);
  assert!(
    sign(&existing, stage.path(), Role::Content).is_err()
  );
  server(&content)?;
  web(&content)?;
  fs::remove_file(content.web_info())?;
  assert!(
    sign(&existing, stage.path(), Role::Content).is_err()
  );
  web(&content)?;
  fs::remove_file(content.frontend().join("assets/app.wasm"))?;
  assert!(
    sign(&existing, stage.path(), Role::Content).is_err()
  );
  web(&content)?;
  fs::remove_file(content.frontend().join("index.html"))?;
  assert!(
    sign(&existing, stage.path(), Role::Content).is_err()
  );
  web(&content)?;
  fs::remove_file(content.frontend().join("assets/app.js"))?;
  assert!(
    sign(&existing, stage.path(), Role::Content).is_err()
  );
  assert!(!content.manifest().exists());
  web(&content)?;
  sign(&existing, stage.path(), Role::Content)?;
  verify(stage.path(), Role::Content, true)?;
  Ok(())
}

#[test]
fn rejects_missing_malformed_and_mismatched_existing_keys()
-> Result<()> {
  let parent = tempfile::tempdir()?;
  let missing = parent.path().join("missing");
  let stage = tempfile::tempdir()?;
  let existing = new_stage(&missing, &Role::ALL)?;
  let authority = Layout::new(existing.path(), Role::Authority);
  let content = Layout::new(existing.path(), Role::Content);

  // Even an unrequested existing role must have a complete valid key set.
  let cert = authority
    .product_keys()
    .join("public/as_product.pem.sig");
  let saved_cert = fs::read(&cert)?;
  fs::remove_file(&cert)?;
  assert!(
    stage_keys(existing.path(), stage.path(), &[Role::Content])
      .is_err()
  );
  write(&cert, &saved_cert)?;

  let private = authority
    .product_keys()
    .join("private/as_product-priv.pem");
  let saved_private = fs::read(&private)?;
  fs::remove_file(&private)?;
  write(&private, b"invalid pem")?;
  assert!(
    stage_keys(existing.path(), stage.path(), &[Role::Content])
      .is_err()
  );
  fs::copy(
    content
      .product_keys()
      .join("private/cs_product-priv.pem"),
    &private,
  )?;
  assert!(
    stage_keys(existing.path(), stage.path(), &[Role::Content])
      .is_err()
  );
  fs::remove_file(&private)?;
  write(&private, &saved_private)?;

  let common_public =
    authority.keys().join("public/signature.pem");
  let common_private =
    authority.keys().join("private/signature-priv.pem");
  fs::remove_file(&common_public)?;
  assert!(
    stage_keys(existing.path(), stage.path(), &[Role::Content])
      .is_err()
  );
  fs::remove_file(&common_private)?;
  assert!(
    stage_keys(existing.path(), stage.path(), &[Role::Content])
      .is_err()
  );
  assert!(fs::read_dir(stage.path())?.next().is_none());
  Ok(())
}

#[test]
fn rejects_signed_key_for_the_wrong_role() -> Result<()> {
  let parent = tempfile::tempdir()?;
  let missing = parent.path().join("missing");
  let stage = new_stage(&missing, &Role::ALL)?;
  let authority = Layout::new(stage.path(), Role::Authority);
  let content = Layout::new(stage.path(), Role::Content);
  server(&content)?;
  sign(&missing, stage.path(), Role::Content)?;
  verify(stage.path(), Role::Content, false)?;
  for (source, destination) in [
    ("public/as_product.pem", "public/cs_product.pem"),
    ("public/as_product.pem.sig", "public/cs_product.pem.sig"),
    (
      "private/as_product-priv.pem",
      "private/cs_product-priv.pem",
    ),
  ] {
    let destination = content.product_keys().join(destination);
    fs::remove_file(&destination)?;
    fs::copy(
      authority.product_keys().join(source),
      destination,
    )?;
  }
  assert!(verify(stage.path(), Role::Content, false).is_err());
  let next = tempfile::tempdir()?;
  assert!(
    stage_keys(stage.path(), next.path(), &[Role::Content])
      .is_err()
  );
  Ok(())
}

#[test]
fn rejects_artifact_manifest_and_algorithm_tampering()
-> Result<()> {
  let parent = tempfile::tempdir()?;
  let missing = parent.path().join("missing");
  let stage = new_stage(&missing, &[Role::Content])?;
  let layout = Layout::new(stage.path(), Role::Content);
  server(&layout)?;
  web(&layout)?;
  sign(&missing, stage.path(), Role::Content)?;
  verify(stage.path(), Role::Content, true)?;
  assert!(sign(&missing, stage.path(), Role::Content).is_err());

  for path in [
    layout.executable(),
    layout.build_info(),
    layout.web_info(),
    layout.frontend().join("assets/nested/style.css"),
    layout.manifest(),
    layout.manifest_signature(),
  ] {
    let saved = fs::read(&path)?;
    write(&path, b"changed bytes")?;
    assert!(verify(stage.path(), Role::Content, true).is_err());
    write(&path, &saved)?;
    verify(stage.path(), Role::Content, true)?;
  }

  let extra = layout.frontend().join("assets/extra.js");
  write(&extra, b"extra")?;
  assert!(verify(stage.path(), Role::Content, true).is_err());
  fs::remove_file(extra)?;

  let signature = fs::read(layout.manifest_signature())?;
  let mut value: serde_json::Value =
    serde_json::from_slice(&signature)?;
  value["algorithm"] = "unknown".into();
  write(
    &layout.manifest_signature(),
    &serde_json::to_vec(&value)?,
  )?;
  assert!(verify(stage.path(), Role::Content, true).is_err());
  write(&layout.manifest_signature(), &signature)?;

  // A valid cryptographic signature alone must not authorize arbitrary
  // paths, duplicated entries, the wrong role or an unsupported schema.
  let key =
    keys::signing_key(&missing, stage.path(), Role::Content)?;
  let original: serde_json::Value =
    serde_json::from_slice(&fs::read(layout.manifest())?)?;
  let mut invalid_path = original.clone();
  invalid_path["files"][0]["path"] = "/outside".into();
  let mut duplicate = original.clone();
  duplicate["files"]
    .as_array_mut()
    .unwrap()
    .push(original["files"][0].clone());
  let mut wrong_role = original.clone();
  wrong_role["role"] = "authority".into();
  let mut wrong_version = original.clone();
  wrong_version["schema_version"] = 2.into();
  for invalid in
    [invalid_path, duplicate, wrong_role, wrong_version]
  {
    let bytes = serde_json::to_vec(&invalid)?;
    write(&layout.manifest(), &bytes)?;
    write(&layout.manifest_signature(), &key.sign(&bytes)?)?;
    assert!(verify(stage.path(), Role::Content, true).is_err());
  }
  Ok(())
}

#[test]
fn verification_does_not_require_private_keys() -> Result<()> {
  let parent = tempfile::tempdir()?;
  let missing = parent.path().join("missing");
  let stage = new_stage(&missing, &[Role::Authority])?;
  let layout = Layout::new(stage.path(), Role::Authority);
  server(&layout)?;
  sign(&missing, stage.path(), Role::Authority)?;
  for dir in [
    layout.keys().join("private"),
    layout.product_keys().join("private"),
  ] {
    fs::remove_dir_all(&dir)?;
    #[cfg(unix)]
    std::os::unix::fs::symlink("missing", &dir)?;
  }
  verify(stage.path(), Role::Authority, true)?;
  let next = tempfile::tempdir()?;
  assert!(
    stage_keys(stage.path(), next.path(), &[Role::Authority])
      .is_err()
  );
  Ok(())
}

#[cfg(unix)]
#[test]
fn rejects_links_and_special_files() -> Result<()> {
  use std::os::unix::{fs::symlink, net::UnixListener};

  let parent = tempfile::tempdir()?;
  let missing = parent.path().join("missing");
  let stage = new_stage(&missing, &[Role::Content])?;
  let layout = Layout::new(stage.path(), Role::Content);
  server(&layout)?;
  web(&layout)?;

  let extra = layout.frontend().join("assets/extra");
  symlink("missing", &extra)?;
  assert!(sign(&missing, stage.path(), Role::Content).is_err());
  fs::remove_file(&extra)?;
  let socket = UnixListener::bind(&extra)?;
  assert!(sign(&missing, stage.path(), Role::Content).is_err());
  drop(socket);
  fs::remove_file(&extra)?;

  sign(&missing, stage.path(), Role::Content)?;
  symlink(layout.executable(), &extra)?;
  assert!(verify(stage.path(), Role::Content, true).is_err());
  fs::remove_file(&extra)?;
  fs::hard_link(layout.executable(), &extra)?;
  assert!(verify(stage.path(), Role::Content, true).is_err());
  fs::remove_file(&extra)?;
  verify(stage.path(), Role::Content, true)?;

  let public = layout.keys().join("public/signature.pem");
  let destination = parent.path().join("public.pem");
  fs::rename(&public, &destination)?;
  symlink(&destination, &public)?;
  assert!(verify(stage.path(), Role::Content, true).is_err());
  let next = tempfile::tempdir()?;
  assert!(
    stage_keys(stage.path(), next.path(), &[Role::Content])
      .is_err()
  );
  fs::remove_file(&public)?;
  fs::rename(&destination, &public)?;

  let root_link = parent.path().join("root-link");
  symlink(stage.path(), &root_link)?;
  assert!(verify(&root_link, Role::Content, true).is_err());
  assert!(
    stage_keys(&root_link, next.path(), &[Role::Content])
      .is_err()
  );
  assert!(
    stage_keys(&missing, &root_link, &[Role::Content]).is_err()
  );

  let secret = layout.keys().join("private/signature-priv.pem");
  let saved = parent.path().join("secret.pem");
  fs::rename(&secret, &saved)?;
  symlink(&saved, &secret)?;
  assert!(
    stage_keys(stage.path(), next.path(), &[Role::Content])
      .is_err()
  );
  verify(stage.path(), Role::Content, true)?;
  Ok(())
}

#[test]
fn rejects_deployment_with_all_keys_lost() -> Result<()> {
  let parent = tempfile::tempdir()?;
  let existing = parent.path().join("missing");
  let stage = new_stage(&existing, &[Role::Content])?;
  let layout = Layout::new(stage.path(), Role::Content);
  web(&layout)?;
  sign(&existing, stage.path(), Role::Content)?;
  fs::remove_dir_all(layout.keys())?;
  let next = tempfile::tempdir()?;
  assert!(
    stage_keys(stage.path(), next.path(), &[Role::Content])
      .is_err()
  );
  assert!(
    stage_keys(stage.path(), next.path(), &[Role::Authority])
      .is_err()
  );
  assert!(fs::read_dir(next.path())?.next().is_none());
  Ok(())
}

#[cfg(unix)]
#[test]
fn staged_secret_files_have_private_permissions() -> Result<()>
{
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;
  use std::os::unix::fs::PermissionsExt;

  let parent = tempfile::tempdir()?;
  let existing = parent.path().join("missing");
  let stage = new_stage(&existing, &Role::ALL)?;
  let layout = Layout::new(stage.path(), Role::Authority);
  for private in [
    layout.keys().join("private/signature-priv.pem"),
    layout
      .product_keys()
      .join("private/as_product-priv.pem"),
    Layout::new(stage.path(), Role::Content)
      .product_keys()
      .join("private/cs_product-priv.pem"),
  ] {
    assert_eq!(
      fs::metadata(&private)?.permissions().mode() & 0o777,
      0o400
    );
    assert_eq!(
      fs::metadata(private.parent().unwrap())?
        .permissions()
        .mode()
        & 0o777,
      0o700
    );
  }
  Ok(())
}
