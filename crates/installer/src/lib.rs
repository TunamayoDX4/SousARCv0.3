//! Shared terminal UI and deployment engine. No compiler or source tree required.
mod certs;
pub mod checks;
pub mod commands;
mod config;
pub mod display;
pub mod distribution;
mod interactive;
pub mod menu;
mod permissions;
pub mod request;
mod settings;
pub mod staging;
pub mod tui;
mod wizard;

use anyhow::{Context, Result, bail, ensure};
use clap::{Args, Subcommand};
use distribution::{Options, Target};
use std::{fs, fs::{File, TryLockError}, path::{Path,PathBuf}};

#[derive(Args, Debug)]
pub struct InstallerArgs {
    #[arg(value_enum, default_value="all")]
    pub target: Target,
    /// New .tar.gz file to write.
    #[arg(long, value_name="FILE")]
    pub out: PathBuf,
    /// Package development servers and Web (debug).
    #[arg(long, conflicts_with="system")]
    pub debug: bool,
    /// Package release binaries for the Linux system root.
    #[arg(long)]
    pub system: bool,
}

#[derive(Subcommand)]
pub enum Task {
  /// Build a standalone deployment tool and its payload.
  Installer(InstallerArgs),
  /// Compile artifacts only. Defaults to release servers and WebUI WASM.
  Build(request::BuildArgs),
  /// Install services. Defaults to a release production deployment.
  ///
  /// For --dest /, run a trusted built xtask as root with --from DIR.
  Deploy {
    #[command(flatten)]
    options: Options,
    /// Install a development root with debug binaries and development TLS.
    #[arg(long, conflicts_with_all = ["release", "from"])]
    debug: bool,
    #[command(flatten)]
    tls: distribution::TlsOptions,
  },
  /// Update installed services without restarting them.
  ///
  /// For --dest /, run a trusted built xtask as root with --from DIR.
  Update(Options),
  /// Create or edit service settings.
  #[command(subcommand)]
  Config(commands::ConfigAction),
  /// Read-only checks for settings, startup, signed SSDF versions and systemd.
  #[command(subcommand)]
  Check(commands::Check),
  /// Verify all installed services, signatures, keys and permissions.
  Verify {
    #[arg(long, value_name = "DIR")]
    dest: PathBuf,
  },
  /// Generate standalone keys or internal mutual TLS certificates.
  #[command(subcommand)]
  Keys(commands::KeyAction),
  /// Generate development certificates in the given directory.
  DevCerts { dir: PathBuf },
}
pub fn system_destination(dest: &Path) -> bool {
  std::path::absolute(dest)
    .is_ok_and(|path| path.parent().is_none())
}

#[derive(Default)]
pub struct Submission {
  approved: Option<Vec<settings::Revision>>,
  installed: Option<distribution::Installed>,
  tls: Option<distribution::TlsOptions>,
}

// The command could not restore artifacts or service state after failing.
// The interactive retry path must stop and report the recovery details.
#[derive(Debug)]
pub struct RollbackFailed;

impl std::fmt::Display for RollbackFailed {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.write_str("Automatic recovery failed")
  }
}

// A parallel spawn can briefly inherit a duplicate of this descriptor
// between fork and exec. Explicitly release our lock before reacquiring
// it (in particular when switching from inspection to publication).
pub struct FileLock(pub File);

impl Drop for FileLock {
  fn drop(&mut self) {
    let _ = self.0.unlock();
  }
}

pub fn lock(path: &Path) -> Result<File> {
  fs::create_dir_all(parent(path))?;
  let file = File::options()
    .write(true)
    .create(true)
    .truncate(false)
    .open(path)
    .with_context(|| {
      format!("Open lock {}", display::path(path))
    })?;
  match file.try_lock() {
    Ok(()) => Ok(file),
    Err(TryLockError::WouldBlock) => {
      bail!("An xtask is already using {}", display::path(path))
    }
    Err(error) => Err(error)
      .with_context(|| format!("Lock {}", display::path(path))),
  }
}

pub fn parent(path: &Path) -> &Path {
  path
    .parent()
    .filter(|p| !p.as_os_str().is_empty())
    .unwrap_or_else(|| Path::new("."))
}

pub fn check_absent(path: &Path) -> Result<()> {
  match path.symlink_metadata() {
    Ok(_) => {
      bail!(
        "Destination already exists: {}",
        display::path(path)
      )
    }
    Err(error)
      if error.kind() == std::io::ErrorKind::NotFound =>
    {
      Ok(())
    }
    Err(error) => Err(error).with_context(|| {
      format!("Check {}", display::path(path))
    }),
  }
}

