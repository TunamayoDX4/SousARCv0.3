mod build;
mod certs;
mod compile;
mod config;
mod distribution;
mod interactive;
mod menu;
mod permissions;
#[cfg(target_os = "linux")]
mod preview;
mod tui;
mod update;
mod verify_external_api;
mod wizard;

use anyhow::{Context, Result, bail, ensure};
use clap::{Parser, Subcommand, ValueEnum};
use std::{
  env, fs,
  fs::{File, TryLockError},
  io::{self, IsTerminal},
  path::{Path, PathBuf},
  process::{Command, ExitCode},
};

#[cfg(target_os = "linux")]
use sousarc_startup::{StartupError, io_cause};

#[derive(Parser)]
#[command(
  name = "cargo xtask",
  bin_name = "cargo xtask",
  about = "SousARC build and deployment tools"
)]
struct Cli {
  #[command(subcommand)]
  task: Task,
}

#[derive(Subcommand)]
enum Task {
  /// Build the servers and Web client (or select one component).
  Build {
    #[arg(value_enum, default_value = "all")]
    component: Component,
    /// Optimize the native server binaries.
    #[arg(long)]
    release: bool,
    /// Put the Web client in a new directory instead of web/dist.
    #[arg(long, value_name = "DIR")]
    web_out_dir: Option<PathBuf>,
  },
  /// Build both servers and the Web client into a new deployment directory.
  Deploy {
    #[arg(long, value_name = "DIR")]
    dest: PathBuf,
    #[arg(long)]
    release: bool,
  },
  /// Build and replace both servers and the Web client without restarting services.
  Update(update::Options),
  /// Manage the existing Linux systemd user preview.
  Preview {
    #[command(subcommand)]
    action: PreviewAction,
  },
  /// Generate development certificates in the given directory.
  DevCerts { dir: PathBuf },
  /// Generate authority.toml and content.toml with local development defaults.
  GenConfig {
    dir: PathBuf,
    /// Choose storage and TLS settings interactively.
    #[arg(long)]
    interactive: bool,
  },
  /// Run the Rust, WASM and Node SSDF round-trip checks.
  TestWasm,
  /// Verify the deployed public document API over HTTPS.
  VerifyExternalApi(verify_external_api::Options),
}

#[derive(
  Clone, Copy, Debug, Hash, PartialEq, Eq, ValueEnum,
)]
enum Component {
  All,
  Servers,
  Web,
}

#[derive(
  Subcommand, Clone, Copy, Debug, Hash, PartialEq, Eq,
)]
enum PreviewAction {
  Start,
  Stop,
  Restart,
  Status,
  Deploy,
}

fn main() -> Result<ExitCode> {
  let interactive = env::args_os().nth(1).is_none()
    && io::stdin().is_terminal()
    && io::stdout().is_terminal();
  // Let Clap handle help and argument errors even outside the workspace.
  let task = if interactive {
    None
  } else {
    let cli = Cli::try_parse().unwrap_or_else(|error| {
      if env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new("verify-external-api"))
      {
        verify_external_api::safe_argument_error(error).exit();
      }
      error.exit()
    });
    Some(cli.task)
  };
  let result = (|| -> Result<()> {
    let root = workspace(task.as_ref())?;
    if let Some(task) = &task {
      return execute(&root, task);
    }
    if tui::available() {
      return menu::run(&root);
    }
    if let Some(task) = interactive::choose_task(
      &root,
      io::stdin().lock(),
      io::stdout().lock(),
    )? {
      execute(&root, &task)?;
    }
    Ok(())
  })();
  #[cfg(target_os = "linux")]
  if task.as_ref().is_none_or(is_preview_startup)
    && let Err(error) = &result
    && let Some(diagnostic) =
      error.downcast_ref::<StartupError>()
  {
    return Ok(diagnostic.report("cargo xtask preview"));
  }
  result.map(|()| ExitCode::SUCCESS)
}

#[cfg(target_os = "linux")]
fn is_preview_startup(task: &Task) -> bool {
  matches!(
    task,
    Task::Preview {
      action: PreviewAction::Start
        | PreviewAction::Restart
        | PreviewAction::Deploy,
    }
  )
}

fn workspace(task: Option<&Task>) -> Result<PathBuf> {
  #[cfg(not(target_os = "linux"))]
  let _ = task;
  let directory = env::current_dir();
  #[cfg(target_os = "linux")]
  if task.is_some_and(is_preview_startup) {
    let repair = "SousARC の worktree に移動して cargo xtask preview を再実行してください。";
    let directory = directory.map_err(|error| {
      StartupError::new(
        "ワークスペースの確認",
        io_cause(&error),
        repair,
      )
    })?;
    return workspace_root(&directory)
      .map(Path::to_owned)
      .ok_or_else(|| {
        StartupError::new(
          "ワークスペースの確認",
          "SousARC のワークスペースが見つかりません。",
          repair,
        )
        .with_target(directory.display())
        .into()
      });
  }
  workspace_root(&directory?)
    .map(Path::to_owned)
    .context("Run cargo xtask from the SousARC workspace")
}

fn workspace_root(directory: &Path) -> Option<&Path> {
  directory.ancestors().find(|path| {
    path.join("Cargo.toml").is_file()
      && path.join("crates/xtask/Cargo.toml").is_file()
  })
}

fn execute(root: &Path, task: &Task) -> Result<()> {
  let _lock = match task {
    Task::DevCerts { .. }
    | Task::GenConfig { .. }
    | Task::VerifyExternalApi(_)
    | Task::Preview {
      action: PreviewAction::Status,
    } => None,
    Task::Preview { .. } if !cfg!(target_os = "linux") => None,
    #[cfg(target_os = "linux")]
    task if is_preview_startup(task) => {
      Some(preview::acquire_lock(
        &root.join("target/xtask/workspace.lock"),
        "ワークスペースのロック",
      )?)
    }
    _ => Some(lock(&root.join("target/xtask/workspace.lock"))?),
  };
  match task {
    Task::DevCerts { dir } => certs::generate(dir),
    Task::GenConfig { dir, interactive } => {
      config::generate(root, dir, *interactive)
    }
    Task::Build {
      component,
      release,
      web_out_dir,
    } => build::build(
      root,
      *component,
      *release,
      web_out_dir.as_deref(),
    ),
    Task::Deploy { dest, release } => {
      build::deploy(root, dest, *release)
    }
    Task::Update(options) => options.run(root),
    Task::TestWasm => build::test_wasm(root),
    Task::VerifyExternalApi(options) => {
      verify_external_api::run(options)
    }
    Task::Preview { action } => run_preview(root, *action),
  }
}

// The command could not restore artifacts or service state after failing.
// The interactive retry path must stop and report the recovery details.
#[derive(Debug)]
struct RollbackFailed;

impl std::fmt::Display for RollbackFailed {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.write_str("Automatic recovery failed")
  }
}

#[cfg(target_os = "linux")]
fn run_preview(
  root: &Path,
  action: PreviewAction,
) -> Result<()> {
  preview::execute(root, action)
}

#[cfg(not(target_os = "linux"))]
fn run_preview(_: &Path, _: PreviewAction) -> Result<()> {
  bail!("preview requires a Linux systemd user session")
}

fn cargo() -> Command {
  Command::new(
    env::var_os("CARGO").unwrap_or_else(|| "cargo".into()),
  )
}

fn run(command: &mut Command, step: &str) -> Result<()> {
  let status = command.status().with_context(|| {
    format!("{step}: could not run {:?}", command.get_program())
  })?;
  ensure!(status.success(), "{step}: {status}");
  Ok(())
}

fn lock(path: &Path) -> Result<File> {
  fs::create_dir_all(parent(path))?;
  let file = File::options()
    .write(true)
    .create(true)
    .truncate(false)
    .open(path)
    .with_context(|| format!("Open lock {}", path.display()))?;
  match file.try_lock() {
    Ok(()) => Ok(file),
    Err(TryLockError::WouldBlock) => {
      bail!("An xtask is already using {}", path.display())
    }
    Err(error) => Err(error)
      .with_context(|| format!("Lock {}", path.display())),
  }
}

fn parent(path: &Path) -> &Path {
  path
    .parent()
    .filter(|p| !p.as_os_str().is_empty())
    .unwrap_or_else(|| Path::new("."))
}

fn check_absent(path: &Path) -> Result<()> {
  match path.symlink_metadata() {
    Ok(_) => {
      bail!("Destination already exists: {}", path.display())
    }
    Err(error)
      if error.kind() == std::io::ErrorKind::NotFound =>
    {
      Ok(())
    }
    Err(error) => Err(error)
      .with_context(|| format!("Check {}", path.display())),
  }
}
