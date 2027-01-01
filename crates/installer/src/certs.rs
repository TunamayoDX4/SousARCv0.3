mod pair;
mod server;
#[cfg(test)]
mod tests;

pub(crate) use pair::generate_ed25519;
pub(crate) use server::{
  stage_https, stage_internal, validate_public_host,
};

use crate::{
  RollbackFailed, check_absent, config::regular_file_exists,
};
use anyhow::{Context, Result, ensure};
use sousarc_layout::{Layout, Role, check_path};
use std::{
  fs,
  path::{Path, PathBuf},
};

#[cfg(windows)]
use std::process::Command;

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

pub fn generate(dir: &Path) -> Result<()> {
  crate::staging::outside_build_output(&std::path::absolute(
    dir,
  )?)?;
  prepare(dir)?;
  let destinations = OUTPUTS.map(|name| dir.join(name));
  generate_files(dir, &destinations, |scratch| {
    issue(scratch, Profile::Development)
  })?;
  crate::diagnostic::Progress::DevCertificates.send()?;
  Ok(())
}

// Only the explicitly requested files leave the private scratch
// directory. Hard links publish without replacing a racing writer.
fn generate_files(
  dir: &Path,
  destinations: &[PathBuf],
  generate: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
  let plan = crate::conflict::Plan::files(destinations)?;
  let stage = crate::staging::stage_in(dir)?;
  generate(stage.path())?;
  for dest in destinations {
    fs::create_dir_all(crate::parent(dest))?;
  }
  plan.replace(|| {
    for (index, dest) in destinations.iter().enumerate() {
      if let Err(error) = publish(stage.path(), dest) {
        let mut failed = false;
        for path in destinations[..index].iter().rev() {
          failed |= fs::remove_file(path).is_err();
        }
        if failed {
          return Err(error.context(RollbackFailed));
        }
        return Err(error).with_context(|| {
          format!("Publish {}", crate::display::path(dest))
        });
      }
    }
    Ok(())
  })
}

fn publish(scratch: &Path, dest: &Path) -> Result<()> {
  let name = dest.file_name().context("Missing file name")?;
  let source = scratch.join(name);
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    let mode = if name == pair::PUBLIC { 0o644 } else { 0o600 };
    fs::set_permissions(
      &source,
      fs::Permissions::from_mode(mode),
    )?;
  }
  fs::hard_link(source, dest)?;
  Ok(())
}

/// The two TLS directories together hold a single issuance. In particular,
/// a subsequent installation of the other service must use the original CAs.
const INTERNAL: [(Role, &[&str]); 2] = [
  (
    Role::Authority,
    &["authority.pem", "authority.key", "client-ca.pem"],
  ),
  (
    Role::Content,
    &["authority-ca.pem", "client.pem", "client.key"],
  ),
];

const HTTPS: (Role, &[&str]) =
  (Role::Content, &["web.pem", "web.key", "public-ca.pem"]);

const DEPLOYED: [(Role, &[&str]); 3] =
  [INTERNAL[0], INTERNAL[1], HTTPS];

pub(crate) fn stage_development(
  existing: &Path,
  stage: &Path,
  generate_when_absent: bool,
) -> Result<Vec<PathBuf>> {
  let mut missing = false;
  let mut count = 0;
  for (role, names) in DEPLOYED {
    let tls = Layout::new(existing, role).tls();
    for name in names {
      let path = tls.join(name);
      if regular_file_exists(&path)? {
        count += 1;
      } else {
        missing = true;
      }
    }
  }
  if !missing
    || (count > 0 && configured_tls_present(existing)?)
  {
    return Ok(Vec::new());
  }
  if !generate_when_absent {
    ensure!(
      count == 0,
      "Incomplete development TLS set. Restore the original missing files."
    );
    return Ok(Vec::new());
  }

  stage_tls(stage, &DEPLOYED, |scratch| {
    issue(scratch, Profile::Development)
  })
}

// gen-config may supply just one suite and point at operator-managed
// files for the other. In that case the nine localhost names are not
// the inventory. Reuse a complete configured set.
fn configured_tls_present(root: &Path) -> Result<bool> {
  for role in Role::ALL {
    let path = Layout::new(root, role).config();
    if !regular_file_exists(&path)? {
      return Ok(false);
    }
    let text = fs::read_to_string(&path)?;
    let Ok(settings) =
      sousarc_config::validate(role, &path, &text)
    else {
      return Ok(false);
    };
    if !settings.tls.iter().all(|(_, file)| file.is_file()) {
      return Ok(false);
    }
  }
  Ok(true)
}

// A path from the other suite may resolve to a new file only after
// publication, e.g. through a previously dangling symlink.
pub(crate) fn check_separation(
  issued: impl Iterator<Item = PathBuf>,
  external: &[PathBuf],
) -> Result<()> {
  let other = external
    .iter()
    .filter_map(|path| path.canonicalize().ok())
    .collect::<Vec<_>>();
  for path in issued {
    ensure!(
      !other.contains(&path.canonicalize()?),
      crate::diagnostic::Cause::Duplicate
    );
  }
  Ok(())
}

fn local_groups(
  choices: crate::config::TlsChoices,
) -> &'static [(Role, &'static [&'static str])] {
  use crate::config::Certificates::{Existing, Generate};
  match (choices.internal, choices.https) {
    (Existing, Existing) => &[],
    (Generate, Generate) => &DEPLOYED,
    (Generate, Existing) => &INTERNAL,
    (Existing, Generate) => &[HTTPS],
  }
}

pub(crate) fn local_outputs(
  existing: &Path,
  choices: crate::config::TlsChoices,
) -> Vec<PathBuf> {
  local_groups(choices)
    .iter()
    .flat_map(|&(role, names)| {
      let tls = Layout::new(existing, role).tls();
      names.iter().map(move |name| tls.join(name))
    })
    .collect()
}

pub(crate) fn stage_local_choices(
  stage: &Path,
  choices: crate::config::TlsChoices,
) -> Result<Vec<PathBuf>> {
  use crate::config::Certificates::Generate;
  let files = local_groups(choices);
  if files.is_empty() {
    return Ok(Vec::new());
  }
  stage_tls(stage, files, |dir| {
    if choices.https == Generate {
      issue_web(dir, Profile::Development)?;
    }
    if choices.internal == Generate {
      issue_internal(dir, Profile::Development)?;
    }
    Ok(())
  })
}

fn stage_tls(
  stage: &Path,
  files: &[(Role, &[&str])],
  generate: impl FnOnce(&Path) -> Result<()>,
) -> Result<Vec<PathBuf>> {
  let mut destinations = Vec::new();
  for &(role, names) in files {
    let tls = Layout::new(stage, role).tls();
    for name in names {
      let dest = tls.join(name);
      check_path(&dest)?;
      check_absent(&dest)?;
      destinations.push(dest);
    }
  }

  generate_files(stage, &destinations, generate)?;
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
    #[cfg(windows)]
    restrict_stage(dir)?;
  }
  let metadata = dir.symlink_metadata()?;
  ensure!(
    metadata.is_dir(),
    "Choose a regular output directory"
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
  let (status, identity) = crate::child::capture(
    crate::child::command("whoami.exe")
      .args(["/user", "/fo", "csv", "/nh"]),
    8192,
  )
  .context("Read current Windows user SID")?;
  ensure!(status.success(), "whoami failed");
  let identity = String::from_utf8_lossy(&identity);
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
  icacls(
    crate::child::command("icacls.exe")
      .arg(path)
      .arg("/grant:r")
      .arg(format!("*{sid}:(OI)(CI)F")),
    "Grant certificate staging access to the current user",
  )?;
  icacls(
    crate::child::command("icacls.exe")
      .arg(path)
      .arg("/inheritancelevel:r"),
    "Remove inherited permissions from certificate staging",
  )
}

#[cfg(windows)]
fn icacls(command: &mut Command, step: &str) -> Result<()> {
  let status = command
    .stdin(std::process::Stdio::null())
    .stdout(std::process::Stdio::null())
    .stderr(std::process::Stdio::null())
    .status()
    .with_context(|| format!("{step}: icacls.exe"))?;
  ensure!(status.success(), "{step}: {status}");
  Ok(())
}

fn openssl(
  dir: &Path,
  step: &str,
  args: &[&str],
) -> Result<Vec<u8>> {
  let mut command = crate::child::command("openssl");
  command.current_dir(dir).args(args);
  let (status, bytes) = if (args.contains(&"-pubout")
    && !args.contains(&"-out"))
    || args.contains(&"-text")
    || args.contains(&"-text_pub")
  {
    crate::child::capture(&mut command, 16 * 1024)?
  } else {
    (command.status()?, Vec::new())
  };
  ensure!(status.success(), "{step}: OpenSSL failed");
  Ok(bytes)
}

#[derive(Clone, Copy)]
enum Profile<'a> {
  Development,
  Https { san: &'a str },
  Internal { san: &'a str },
}

fn issue(dir: &Path, profile: Profile<'_>) -> Result<()> {
  if !matches!(profile, Profile::Internal { .. }) {
    issue_web(dir, profile)?;
  }
  if !matches!(profile, Profile::Https { .. }) {
    issue_internal(dir, profile)?;
  }
  Ok(())
}

fn issue_web(dir: &Path, profile: Profile<'_>) -> Result<()> {
  ca_cert(dir, "public", profile)?;
  leaf(dir, "web", "public", "serverAuth", profile)?;
  fs::remove_file(dir.join("public-ca.key"))
    .context("Remove temporary HTTPS CA key")
}

fn issue_internal(
  dir: &Path,
  profile: Profile<'_>,
) -> Result<()> {
  for (name, usage) in
    [("authority", "serverAuth"), ("client", "clientAuth")]
  {
    ca_cert(dir, name, profile)?;
    leaf(dir, name, name, usage, profile)?;
    fs::remove_file(dir.join(format!("{name}-ca.key")))
      .context("Remove temporary CA key")?;
  }
  Ok(())
}

// Keep the RSA digest explicit. Ed25519 takes no digest.
fn sign(
  dir: &Path,
  profile: Profile<'_>,
  step: &str,
  args: &[&str],
) -> Result<()> {
  let mut args = args.to_vec();
  if !matches!(profile, Profile::Internal { .. }) {
    args.push("-sha256");
  }
  openssl(dir, step, &args)?;
  Ok(())
}

fn ca_cert(
  dir: &Path,
  name: &str,
  profile: Profile<'_>,
) -> Result<()> {
  let (key, kind) = match profile {
    Profile::Development => ("rsa:3072", "development"),
    Profile::Https { .. } => ("rsa:3072", "HTTPS"),
    Profile::Internal { .. } => ("ED25519", "internal"),
  };
  sign(
    dir,
    profile,
    &format!("Generate {name} {kind} CA"),
    &[
      "req",
      "-x509",
      "-newkey",
      key,
      "-nodes",
      "-days",
      "3650",
      "-subj",
      &format!("/CN=SousARC {kind} {name} CA"),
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
  profile: Profile<'_>,
) -> Result<()> {
  let (key, subject, key_usage, san) = match profile {
    Profile::Development => (
      "rsa:2048",
      "/CN=localhost".to_owned(),
      "digitalSignature,keyEncipherment",
      "DNS:localhost,IP:127.0.0.1",
    ),
    Profile::Https { san } => (
      "rsa:2048",
      "/CN=SousARC HTTPS".to_owned(),
      "digitalSignature,keyEncipherment",
      san,
    ),
    Profile::Internal { san } => (
      "ED25519",
      format!("/CN=SousARC internal {name}"),
      "digitalSignature",
      san,
    ),
  };
  sign(
    dir,
    profile,
    &format!("Generate {name} certificate request"),
    &[
      "req",
      "-new",
      "-newkey",
      key,
      "-nodes",
      "-subj",
      &subject,
      "-keyout",
      &format!("{name}.key"),
      "-out",
      &format!("{name}.csr"),
    ],
  )?;
  let mut extensions = format!(
    "basicConstraints=critical,CA:FALSE\nkeyUsage=critical,{key_usage}\nextendedKeyUsage={usage}\n"
  );
  if usage == "serverAuth" {
    extensions.push_str(&format!("subjectAltName={san}\n"));
  }
  fs::write(dir.join(format!("{name}.ext")), extensions)?;
  sign(
    dir,
    profile,
    &format!("Sign {name} certificate"),
    &[
      "x509",
      "-req",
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
