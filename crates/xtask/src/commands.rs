//! Command arguments also used by the interactive menu.
use crate::distribution::Target;
use clap::{Args, Subcommand, ValueEnum};
use sousarc_layout::Role;
use std::path::PathBuf;

#[derive(Debug, Subcommand)]
pub(crate) enum ConfigAction {
  /// Create new settings. Opens the editor on an interactive terminal.
  Create {
    #[arg(value_enum, default_value = "all")]
    target: Target,
    /// Write under DIR/etc/sousarc/<role>/.
    #[arg(
      long,
      value_name = "DIR",
      required_unless_present = "dir",
      conflicts_with = "dir"
    )]
    dest: Option<PathBuf>,
    /// Write directly under DIR.
    #[arg(
      long,
      value_name = "DIR",
      required_unless_present = "dest"
    )]
    dir: Option<PathBuf>,
    /// Use the template without opening the editor.
    #[arg(long, conflicts_with = "interactive")]
    defaults: bool,
    /// Require an interactive terminal for editing.
    #[arg(long)]
    interactive: bool,
  },
  /// Edit a deployment root, settings directory or individual TOML file in the TUI.
  Edit {
    path: PathBuf,
    /// Select one service, or disambiguate a nonstandard file name.
    #[arg(long, value_enum)]
    role: Option<Role>,
  },
}

#[derive(Debug, Subcommand)]
pub(crate) enum KeyAction {
  /// Create an unencrypted PKCS#8 private key and a matching SPKI public key (PEM).
  Ed25519 {
    /// New or owner-only directory. Existing keys are never overwritten.
    #[arg(long, value_name = "DIR")]
    dir: PathBuf,
  },
  /// Issue internal TLS certificates for two installed services. Leaves public HTTPS alone.
  Mtls {
    /// Deployment root with both services and default internal TLS paths.
    #[arg(long, value_name = "DIR")]
    dest: PathBuf,
  },
}

#[derive(Debug, Subcommand)]
pub(crate) enum Check {
  /// Validate the original TOML for a file, settings directory or deployment root.
  Config {
    path: PathBuf,
    /// Select one service, or disambiguate a nonstandard file name.
    #[arg(long, value_enum)]
    role: Option<Role>,
  },
  /// Inspect signatures, configuration and runtime paths without starting services.
  Startup {
    #[arg(long, value_name = "DIR")]
    dest: PathBuf,
  },
  /// Compare signed SSDF schema versions of installed servers and Web.
  Ssdf {
    #[arg(long, value_name = "DIR")]
    dest: PathBuf,
  },
  /// Query Linux systemd service status without changing it.
  Systemd(Systemd),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Scope {
  Preview,
  System,
}

#[derive(Debug, Args)]
pub(crate) struct Systemd {
  /// User preview units or production system units.
  #[arg(long, value_enum, default_value = "preview")]
  pub scope: Scope,
  /// Check only this service (default: both).
  #[arg(long, value_enum)]
  pub role: Option<Role>,
  /// Override the system unit sousarc-authority.service.
  #[arg(long, value_name = "NAME")]
  pub authority_unit: Option<String>,
  /// Override the system unit sousarc-content.service.
  #[arg(long, value_name = "NAME")]
  pub content_unit: Option<String>,
}
