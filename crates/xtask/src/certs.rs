use crate::{
  RollbackFailed, check_absent, config::regular_file_exists,
};
use anyhow::{Context, Result, anyhow, ensure};
use sousarc_layout::{Layout, Role, check_path};
use std::{
  fs,
  path::{Path, PathBuf},
  process::Command,
};

const OUTPUTS: [&str; 9] = [
  "public-ca.pem",
  "web.pem",
  "web.key",
  "authority-ca.pem",
  "authority.pem",
  "authority.key",
  "client-ca.pem",
  "client.pem",
  "client.key",
];

pub(crate) fn generate(dir: &Path) -> Result<()> {
  crate::compile::outside_build_output(&std::path::absolute(
    dir,
  )?)?;
  generate_files(dir)?;
  println!(
    "Development certificates generated in {}",
    crate::display::path(dir)
  );
  Ok(())
}

fn generate_files(dir: &Path) -> Result<()> {
  prepare(dir)?;
  for name in OUTPUTS {
    check_absent(&dir.join(name))?;
  }
  let stage = tempfile::Builder::new()
    .prefix(".dev-certs.")
    .tempdir_in(dir)?;
  let scratch = stage.path();
  restrict_stage(scratch)?;
  for ca in ["public", "authority", "client"] {
    ca_cert(scratch, ca)?;
  }
  leaf(scratch, "web", "public", "serverAuth")?;
  leaf(scratch, "authority", "authority", "serverAuth")?;
  leaf(scratch, "client", "client", "clientAuth")?;

  #[cfg(unix)]
  for name in OUTPUTS {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(
      scratch.join(name),
      fs::Permissions::from_mode(0o600),
    )?;
  }

  for (index, name) in OUTPUTS.iter().enumerate() {
    let dest = dir.join(name);
    if let Err(error) = fs::hard_link(scratch.join(name), &dest)
    {
      let mut failures = Vec::new();
      for published in &OUTPUTS[..index] {
        let path = dir.join(published);
        if let Err(cleanup) = fs::remove_file(&path) {
          failures
            .push(format!("{}: {cleanup}", path.display()));
        }
      }
      if !failures.is_empty() {
        return Err(anyhow!(
          "Publish certificate file {}: {error}; remove newly generated files: {}",
          dest.display(),
          failures.join(", ")
        ).context(RollbackFailed));
      }
      return Err(error).with_context(|| {
        format!("Publish certificate file {}", dest.display())
      });
    }
  }
  Ok(())
}

/// The two TLS directories together hold a single issuance. In particular,
/// a subsequent installation of the other service must use the original CAs.
const DEPLOYED: [(Role, &[&str]); 2] = [
  (
    Role::Authority,
    &["authority.pem", "authority.key", "client-ca.pem"],
  ),
  (
    Role::Content,
    &[
      "web.pem",
      "web.key",
      "authority-ca.pem",
      "client.pem",
      "client.key",
      "public-ca.pem",
    ],
  ),
];

pub(crate) fn stage_development(
  existing: &Path,
  stage: &Path,
  generate_when_absent: bool,
) -> Result<Vec<PathBuf>> {
  let mut missing = Vec::new();
  let mut count = 0;
  for (role, names) in DEPLOYED {
    let tls = Layout::new(existing, role).tls();
    for name in names {
      let path = tls.join(name);
      if regular_file_exists(&path)? {
        count += 1;
      } else {
        missing.push(path);
      }
    }
  }
  if missing.is_empty() {
    return Ok(Vec::new());
  }
  ensure!(
    count == 0,
    "Incomplete development TLS set. Restore the original missing files: {}",
    missing
      .iter()
      .map(|path| path.display().to_string())
      .collect::<Vec<_>>()
      .join(", ")
  );

  if !generate_when_absent {
    return Ok(Vec::new());
  }

  let mut destinations = Vec::new();
  for (role, names) in DEPLOYED {
    let tls = Layout::new(stage, role).tls();
    for name in names {
      let dest = tls.join(name);
      check_path(&dest)?;
      check_absent(&dest)?;
      destinations.push(dest);
    }
  }

  let scratch = tempfile::Builder::new()
    .prefix(".tls.")
    .tempdir_in(stage)?;
  restrict_stage(scratch.path())?;
  generate_files(scratch.path())?;
  for dest in &destinations {
    fs::create_dir_all(
      dest.parent().context("Missing TLS directory")?,
    )?;
    let name =
      dest.file_name().context("Missing TLS file name")?;
    fs::hard_link(scratch.path().join(name), dest)
      .with_context(|| format!("Stage {}", dest.display()))?;
  }
  Ok(destinations)
}

fn prepare(dir: &Path) -> Result<()> {
  let mut builder = fs::DirBuilder::new();
  builder.recursive(true);
  #[cfg(unix)]
  {
    use std::os::unix::fs::DirBuilderExt;
    builder.mode(0o700);
  }
  if let Err(error) = dir.symlink_metadata() {
    if error.kind() != std::io::ErrorKind::NotFound {
      return Err(error).with_context(|| {
        format!("Read {}", crate::display::path(dir))
      });
    }
    builder.create(dir).with_context(|| {
      format!("Create {}", crate::display::path(dir))
    })?;
  }
  let metadata = dir.symlink_metadata()?;
  ensure!(
    metadata.is_dir(),
    "Choose a regular directory for the certificates"
  );
  #[cfg(unix)]
  {
    use std::os::unix::fs::MetadataExt;
    // geteuid has no arguments and is safe to call in any process.
    let owner = unsafe { libc::geteuid() };
    ensure!(
      metadata.uid() == owner && metadata.mode() & 0o077 == 0,
      "Choose a new directory or one owned by the current user with mode 0700"
    );
  }
  Ok(())
}

#[cfg(unix)]
pub(crate) fn restrict_stage(path: &Path) -> Result<()> {
  use std::os::unix::fs::PermissionsExt;
  fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
  Ok(())
}

#[cfg(windows)]
pub(crate) fn restrict_stage(path: &Path) -> Result<()> {
  let identity = Command::new("whoami.exe")
    .args(["/user", "/fo", "csv", "/nh"])
    .output()
    .context("Read current Windows user SID")?;
  ensure!(
    identity.status.success(),
    "whoami failed: {}",
    identity.status
  );
  let identity = String::from_utf8_lossy(&identity.stdout);
  let sid = identity
    .split('"')
    .find(|field| {
      field.strip_prefix("S-1-").is_some_and(|suffix| {
        !suffix.is_empty()
          && suffix
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'-')
      })
    })
    .context("No SID in whoami output")?;
  crate::run(
    Command::new("icacls.exe")
      .arg(path)
      .arg("/grant:r")
      .arg(format!("*{sid}:(OI)(CI)F")),
    "Grant certificate staging access to the current user",
  )?;
  crate::run(
    Command::new("icacls.exe")
      .arg(path)
      .arg("/inheritancelevel:r"),
    "Remove inherited permissions from certificate staging",
  )
}

fn openssl(
  dir: &Path,
  step: &str,
  args: &[&str],
) -> Result<()> {
  let output = Command::new("openssl")
    .current_dir(dir)
    .args(args)
    .output()
    .with_context(|| format!("{step}: start OpenSSL"))?;
  ensure!(
    output.status.success(),
    "{step}: {}\n{}",
    output.status,
    String::from_utf8_lossy(&output.stderr)
  );
  Ok(())
}

fn ca_cert(dir: &Path, name: &str) -> Result<()> {
  openssl(
    dir,
    &format!("Generate {name} development CA"),
    &[
      "req",
      "-x509",
      "-newkey",
      "rsa:3072",
      "-nodes",
      "-sha256",
      "-days",
      "3650",
      "-subj",
      &format!("/CN=SousARC development {name} CA"),
      "-addext",
      "basicConstraints=critical,CA:TRUE",
      "-addext",
      "keyUsage=critical,keyCertSign,cRLSign",
      "-keyout",
      &format!("{name}-ca.key"),
      "-out",
      &format!("{name}-ca.pem"),
    ],
  )
}

fn leaf(
  dir: &Path,
  name: &str,
  ca: &str,
  usage: &str,
) -> Result<()> {
  openssl(
    dir,
    &format!("Generate {name} certificate request"),
    &[
      "req",
      "-new",
      "-newkey",
      "rsa:2048",
      "-nodes",
      "-sha256",
      "-subj",
      "/CN=localhost",
      "-keyout",
      &format!("{name}.key"),
      "-out",
      &format!("{name}.csr"),
    ],
  )?;
  let mut extensions = format!(
    "basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage={usage}\n"
  );
  if usage == "serverAuth" {
    extensions
      .push_str("subjectAltName=DNS:localhost,IP:127.0.0.1\n");
  }
  fs::write(dir.join(format!("{name}.ext")), extensions)?;
  openssl(
    dir,
    &format!("Sign {name} certificate"),
    &[
      "x509",
      "-req",
      "-sha256",
      "-days",
      "825",
      "-in",
      &format!("{name}.csr"),
      "-CA",
      &format!("{ca}-ca.pem"),
      "-CAkey",
      &format!("{ca}-ca.key"),
      "-CAcreateserial",
      "-extfile",
      &format!("{name}.ext"),
      "-out",
      &format!("{name}.pem"),
    ],
  )
}
