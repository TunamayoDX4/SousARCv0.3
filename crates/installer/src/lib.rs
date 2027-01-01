//! Shared terminal UI and deployment engine. No compiler or source tree required.
mod certs;
pub mod checks;
pub mod child;
pub mod commands;
mod config;
pub mod conflict;
pub mod diagnostic;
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
pub use certs::generate as generate_dev_certs;
use clap::{Args, Subcommand};
pub use config::generate as generate_config;
use distribution::{Operation, Options, Target};
use std::{
  fs,
  fs::{File, TryLockError},
  path::{Path, PathBuf},
};

#[derive(Args, Debug)]
pub struct InstallerArgs {
  #[arg(value_enum, default_value = "all")]
  pub target: Target,
  /// Output .tar.gz file.
  #[arg(long, value_name = "FILE")]
  pub out: PathBuf,
  /// Package development servers and Web (debug).
  #[arg(long, conflicts_with = "system")]
  pub debug: bool,
  /// Package release binaries for the Linux system root.
  #[arg(long)]
  pub system: bool,
}

#[derive(Subcommand)]
pub enum Task {
  /// Internal menu action. No destination has been selected yet.
  #[command(skip)]
  PrepareInstall { target: Target, debug: bool },
  /// Build a standalone deployment tool and its payload.
  Installer(InstallerArgs),
  /// Compile release servers, WebUI WASM and, on Linux, the log viewer by default.
  Build(request::BuildArgs),
  /// Install services. Defaults to a release production deployment.
  ///
  /// Only a trusted system payload can be applied to / as root.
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
  /// Only a trusted system payload can be applied to / as root.
  Update {
    #[command(flatten)]
    options: Options,
    /// Require the Linux log viewer. By default it is updated when compatible.
    #[arg(long)]
    with_logs: bool,
  },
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
    /// Require a compatible, signed log viewer even when all its files are absent.
    #[arg(long)]
    with_logs: bool,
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
  pub local: Option<distribution::LocalPayload>,
  digest: Option<String>,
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
      bail!(
        "Another process is already using {}",
        display::path(path)
      )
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

impl Task {
  pub fn requires_source(&self) -> bool {
    match self {
      Self::Deploy { options, .. }
      | Self::Update { options, .. } => {
        options.from.is_none()
          && !system_destination(&options.dest)
      }
      Self::PrepareInstall { .. }
      | Self::Build(_)
      | Self::Installer(_) => true,
      _ => false,
    }
  }
}

pub fn sensitive_path(path: &Path) -> bool {
  let absolute = std::path::absolute(path);
  display::path(absolute.as_deref().unwrap_or(path))
    == display::HIDDEN
}

/// Both front ends pass the same action here. The caller may provide an
/// adjacent payload for a standalone tool or a prebuilt temporary package.
pub fn execute(
  task: &Task,
  submission: &mut Submission,
  adjacent: Option<&Path>,
) -> Result<tui::Flow> {
  let path = match task {
    Task::Deploy { options, .. }
    | Task::Update { options, .. } => {
      let source = options
        .from
        .clone()
        .or_else(|| {
          submission
            .local
            .as_ref()
            .map(|p| p.dir.path().to_path_buf())
        })
        .or_else(|| adjacent.map(Path::to_owned))
        .context("準備物を --from DIR で指定してください。")?;
      ensure!(
        !sensitive_path(&source)
          && !sensitive_path(&options.dest),
        "準備物と配備先のパスを確認してください。入力値は非表示です。"
      );
      let operation = match task {
        Task::Deploy { tls, .. } => Operation::Install { tls },
        Task::Update { with_logs, .. } => Operation::Update {
          with_logs: *with_logs,
        },
        _ => unreachable!(),
      };
      return distribution::deploy(
        &source, options, operation, submission,
      );
    }
    Task::Verify { dest, .. }
    | Task::Keys(commands::KeyAction::Mtls { dest }) => {
      Some(dest)
    }
    Task::DevCerts { dir }
    | Task::Keys(commands::KeyAction::Ed25519 { dir }) => {
      Some(dir)
    }
    Task::Config(commands::ConfigAction::Create {
      dest,
      dir,
      ..
    }) => dest.as_ref().or(dir.as_ref()),
    Task::Config(commands::ConfigAction::Edit {
      path, ..
    }) => Some(path),
    _ => None,
  };
  let result = (|| {
    match task {
      Task::Config(action) => {
        return settings::manage(
          action,
          &mut submission.approved,
        );
      }
      Task::Check(check) => checks::run(check)?,
      Task::Keys(commands::KeyAction::Ed25519 { dir }) => {
        certs::generate_ed25519(dir)?
      }
      Task::Keys(commands::KeyAction::Mtls { dest }) => {
        distribution::issue_internal(dest)?
      }
      Task::DevCerts { dir } => certs::generate(dir)?,
      Task::Verify { dest, with_logs } => {
        distribution::verify(dest, *with_logs)?
      }
      _ => bail!("この操作は cargo xtask で実行してください。"),
    }
    Ok(tui::Flow::Done)
  })();
  if let Err(error) = &result
    && path.is_some_and(|p| sensitive_path(p))
    && !error.is::<RollbackFailed>()
    && !error.is::<conflict::Cancelled>()
  {
    return Err(anyhow::anyhow!(
      "処理が完了しませんでした。指定先は非表示です。パス、権限、既存ファイルを確認してください。"
    ));
  }
  result
}
