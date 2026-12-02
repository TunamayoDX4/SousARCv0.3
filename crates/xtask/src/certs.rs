use crate::{RollbackFailed, check_absent};
use anyhow::{Context, Result, anyhow, ensure};
use std::{fs, path::Path, process::Command};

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
  println!(
    "Development certificates generated in {}",
    dir.display()
  );
  Ok(())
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
      return Err(error)
        .with_context(|| format!("Read {}", dir.display()));
    }
    builder
      .create(dir)
      .with_context(|| format!("Create {}", dir.display()))?;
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
fn restrict_stage(path: &Path) -> Result<()> {
  use std::os::unix::fs::PermissionsExt;
  fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
  Ok(())
}

#[cfg(windows)]
fn restrict_stage(path: &Path) -> Result<()> {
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
