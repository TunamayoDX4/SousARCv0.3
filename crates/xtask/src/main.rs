mod build;
mod certs;
mod checks;
mod commands;
mod compile;
mod config;
mod display;
mod distribution;
mod interactive;
mod menu;
mod permissions;
#[cfg(target_os = "linux")]
mod preview;
mod settings;
mod tui;
mod verify_external_api;
mod wizard;

use anyhow::{Context, Result, bail, ensure};
use clap::{CommandFactory, Parser, Subcommand};
use distribution::{Component, Operation, Options, Target};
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
  /// Compile artifacts only. Defaults to release servers and WebUI WASM.
  Build(compile::BuildArgs),
  /// Build into a development root (default: .sousarc/dev).
  ///
  /// The content component includes Web. The servers component builds both
  /// server binaries and the web component builds only the frontend.
  DevBuild {
    #[arg(value_enum, default_value = "all")]
    component: Component,
    /// Optimize the native server binaries.
    #[arg(long)]
    release: bool,
    /// Development root.
    #[arg(long, value_name = "DIR")]
    dest: Option<PathBuf>,
  },
  /// Install services. Defaults to a release production deployment.
  ///
  /// For --dest /, run a trusted built xtask as root with --from DIR.
  Deploy {
    #[command(flatten)]
    options: Options,
    /// Install a development root with debug binaries and development TLS.
    #[arg(long, conflicts_with_all = ["release", "from"])]
    debug: bool,
    /// Internal TLS for a two-service deployment (default: existing). Supply public HTTPS separately.
    #[arg(long, value_enum, conflicts_with = "debug")]
    internal_tls: Option<config::Certificates>,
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
  /// Prepare artifacts for installation into the system root.
  Prepare {
    #[arg(value_enum, default_value = "all")]
    target: Target,
    /// New directory in which to prepare the bundle.
    #[arg(long, value_name = "DIR")]
    out: PathBuf,
    /// Optimize the native server binaries.
    #[arg(long)]
    release: bool,
  },
  /// Verify all installed services, signatures, keys and permissions.
  Verify {
    #[arg(long, value_name = "DIR")]
    dest: PathBuf,
  },
  /// Manage the existing Linux systemd user preview.
  Preview {
    #[command(subcommand)]
    action: PreviewAction,
  },
  /// Generate standalone keys or internal mutual TLS certificates.
  #[command(subcommand)]
  Keys(commands::KeyAction),
  /// Generate development certificates in the given directory.
  DevCerts { dir: PathBuf },
  /// Generate authority-server.toml and content-server.toml in the role directories under DIR/etc/sousarc/.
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

impl Task {
  fn without_workspace(&self) -> bool {
    match self {
      Self::Deploy { options, .. } | Self::Update(options) => {
        options.from.is_some()
          || system_destination(&options.dest)
      }
      Self::Verify { .. }
      | Self::Keys(_)
      | Self::Config(_)
      | Self::Check(_) => true,
      _ => false,
    }
  }
}

fn system_destination(dest: &Path) -> bool {
  std::path::absolute(dest)
    .is_ok_and(|path| path.parent().is_none())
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
  if interactive && !tui::available() {
    eprintln!(
      "この端末では対話メニューと設定エディタを利用できません。TUI 対応端末で cargo xtask を実行するか、引数を指定してください。"
    );
    Cli::command().print_long_help()?;
    return Ok(ExitCode::FAILURE);
  }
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
      // Unexpected values are included in clap diagnostics. Test the
      // original OS arguments before quoting, escaping or normalizing them.
      if error.use_stderr()
        && env::args_os().skip(1).any(|arg| display::path(Path::new(&arg)) == display::HIDDEN)
      {
        clap::Error::raw(error.kind(),
          "引数が不正です。入力値は非表示です。cargo xtask help で引数を確認してください。\n"
        ).exit();
      }
      error.exit()
    });
    Some(cli.task)
  };
  let result = (|| -> Result<()> {
    let root = workspace(task.as_ref())?;
    if let Some(task) = &task {
      return execute(&root, task).map(|_| ());
    }
    menu::run(&root)
  })();
  #[cfg(target_os = "linux")]
  if task.as_ref().is_some_and(is_preview_startup)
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
  if task.is_some_and(Task::without_workspace) {
    // Bundles, settings and diagnostics do not require a source tree.
    return Ok(PathBuf::new());
  }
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
        .with_target(display::path(&directory))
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

#[derive(Default)]
struct Submission {
  approved: Option<Vec<settings::Revision>>,
  installed: Option<distribution::Installed>,
  internal_tls: Option<config::Certificates>,
}

fn execute(root: &Path, task: &Task) -> Result<tui::Flow> {
  execute_submission(root, task, &mut Submission::default())
}

fn execute_submission(
  root: &Path,
  task: &Task,
  submission: &mut Submission,
) -> Result<tui::Flow> {
  // The build writes a destination into metadata and invokes subprocesses
  // whose progress reports we do not control. Do not forward a credential-
  // shaped argument to either. Read-only operations retain path semantics.
  let (path, build) = match task {
    Task::Build(args) => (Some(args.output(root)), true),
    Task::DevBuild { dest, .. } => (
      dest.clone().or_else(|| {
        Some(root.join(sousarc_layout::DEFAULT_ROOT))
      }),
      true,
    ),
    Task::Deploy { options, .. } | Task::Update(options) => {
      if let Some(from) = &options.from {
        ensure!(
          !sensitive_path(from),
          "準備物のパスを確認してください。入力値は非表示です。"
        );
      }
      (Some(options.dest.clone()), true)
    }
    Task::Prepare { out, .. } => (Some(out.clone()), true),
    Task::Verify { dest } => (Some(dest.clone()), false),
    Task::Keys(commands::KeyAction::Mtls { dest }) => {
      (Some(dest.clone()), false)
    }
    Task::GenConfig { dir, .. }
    | Task::DevCerts { dir }
    | Task::Keys(commands::KeyAction::Ed25519 { dir }) => {
      (Some(dir.clone()), false)
    }
    Task::Config(commands::ConfigAction::Create {
      dest,
      dir,
      ..
    }) => (dest.clone().or_else(|| dir.clone()), false),
    Task::Config(commands::ConfigAction::Edit {
      path, ..
    }) => (Some(path.clone()), false),
    _ => (None, false),
  };
  let mask = path.as_deref().is_some_and(sensitive_path);
  ensure!(
    !(mask && build),
    "出力先に資格情報などを含めないでください。入力値は非表示です。"
  );
  let result = execute_action(root, task, submission);
  if !mask {
    return result;
  }
  result.map_err(|error| {
    let filtered = anyhow::anyhow!("処理が完了しませんでした。指定先は非表示です。パス、権限、既存ファイルを確認してください。");
    if error.is::<RollbackFailed>() {
      filtered.context("自動復元が完了していません。再試行せず退避先を確認してください。").context(RollbackFailed)
    } else { filtered }
  })
}

fn sensitive_path(path: &Path) -> bool {
  let absolute = std::path::absolute(path);
  display::path(absolute.as_deref().unwrap_or(path))
    == display::HIDDEN
}

fn execute_action(
  root: &Path,
  task: &Task,
  submission: &mut Submission,
) -> Result<tui::Flow> {
  let _lock = match task {
    task if task.without_workspace() => None,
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
  }
  .map(FileLock);
  match task {
    Task::Build(args) => compile::standalone(root, args),
    Task::Config(action) => {
      return settings::manage(
        action,
        &mut submission.approved,
      );
    }
    Task::Check(check) => checks::run(check),
    Task::Keys(commands::KeyAction::Ed25519 { dir }) => {
      certs::generate_ed25519(dir)
    }
    Task::Keys(commands::KeyAction::Mtls { dest }) => {
      distribution::issue_internal(dest)
    }
    Task::DevCerts { dir } => certs::generate(dir),
    Task::GenConfig { dir, interactive } => {
      config::generate(root, dir, *interactive)
    }
    Task::DevBuild {
      component,
      release,
      dest,
    } => distribution::develop(
      root,
      dest.as_deref(),
      *component,
      *release,
    ),
    Task::Deploy {
      options,
      debug,
      internal_tls,
    } => {
      return distribution::deploy(
        root,
        options,
        Operation::Install {
          debug: *debug,
          internal_tls: *internal_tls,
        },
        submission,
      );
    }
    Task::Update(options) => {
      return distribution::deploy(
        root,
        options,
        Operation::Update,
        submission,
      );
    }
    Task::Prepare {
      target,
      out,
      release,
    } => distribution::prepare(root, out, *target, *release),
    Task::Verify { dest } => distribution::verify(dest),
    Task::TestWasm => build::test_wasm(root),
    Task::VerifyExternalApi(options) => {
      verify_external_api::run(options)
    }
    Task::Preview { action } => run_preview(root, *action),
  }?;
  Ok(tui::Flow::Done)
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

// A parallel spawn can briefly inherit a duplicate of this descriptor
// between fork and exec. Explicitly release our lock before reacquiring
// it (in particular when switching from inspection to publication).
struct FileLock(File);

impl Drop for FileLock {
  fn drop(&mut self) {
    let _ = self.0.unlock();
  }
}

fn lock(path: &Path) -> Result<File> {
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

fn parent(path: &Path) -> &Path {
  path
    .parent()
    .filter(|p| !p.as_os_str().is_empty())
    .unwrap_or_else(|| Path::new("."))
}

fn check_absent(path: &Path) -> Result<()> {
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

#[cfg(test)]
mod tests {
  use super::*;
  use clap::ValueEnum;

  fn parse(args: &[&str]) -> Task {
    Cli::try_parse_from(
      std::iter::once("xtask").chain(args.iter().copied()),
    )
    .unwrap()
    .task
  }

  #[test]
  fn standalone_build_defaults_and_resource_groups() {
    use compile::Resource::*;
    let Task::Build(args) = parse(&["build"]) else {
      panic!("expected a standalone build");
    };
    assert!(!args.debug);
    assert!(args.selected(Authority) && args.selected(Content));
    assert!(args.selected(Wasm) && !args.selected(Tests));
    let Task::Build(args) = parse(&[
      "build", "content", "tests", "--debug", "--out",
      "out dir",
    ]) else {
      panic!("expected a standalone build");
    };
    assert!(args.debug);
    assert_eq!(args.resources, [Content, Tests]);
    assert_eq!(args.out.unwrap(), Path::new("out dir"));
  }

  #[test]
  fn build_and_prepare_select_supported_targets() {
    assert!(matches!(
      parse(&["dev-build"]),
      Task::DevBuild {
        component: Component::All,
        release: false,
        dest: None
      }
    ));
    for &component in Component::value_variants() {
      assert!(
        matches!(parse(&["dev-build", component.label(), "--dest", "dev root", "--release"]), Task::DevBuild { component: selected, release: true, dest: Some(dest) } if selected == component && dest == Path::new("dev root"))
      );
    }
    assert!(
      matches!(parse(&["prepare", "--out", "bundle"]), Task::Prepare { target: Target::All, release: false, out } if out == Path::new("bundle"))
    );
    for &target in Target::value_variants() {
      assert!(
        matches!(parse(&["prepare", target.label(), "--out", "bundle", "--release"]), Task::Prepare { target: selected, release: true, out } if selected == target && out == Path::new("bundle"))
      );
    }
  }

  #[test]
  fn deployment_commands_preserve_defaults_and_explicit_options()
   {
    for command in ["deploy", "update"] {
      let task = parse(&[command, "--dest", "production"]);
      assert_eq!(
        matches!(task, Task::Update(_)),
        command == "update"
      );
      assert!(!task.without_workspace());
      assert!(
        matches!(task, Task::Deploy { options, .. } | Task::Update(options) if options.target.is_none() && !options.release && options.from.is_none() && options.sha256.is_none() && options.dest == Path::new("production"))
      );
      for &target in Target::value_variants() {
        assert!(
          matches!(parse(&[command, target.label(), "--dest", "production", "--release"]), Task::Deploy { options, .. } | Task::Update(options) if options.target == Some(target) && options.release)
        );
      }
    }
  }

  #[test]
  fn checks_and_interactive_installation_arguments() {
    for args in [
      &[
        "check",
        "config",
        "settings.toml",
        "--role",
        "content",
      ][..],
      &["check", "startup", "--dest", "dir"],
      &["check", "ssdf", "--dest", "dir"],
      &[
        "check",
        "systemd",
        "--scope",
        "system",
        "--authority-unit",
        "authority.service",
      ],
    ] {
      let task = parse(args);
      assert!(matches!(task, Task::Check(_)));
      assert!(task.without_workspace());
    }
    assert!(matches!(
      parse(&[
        "deploy",
        "--dest",
        "dir",
        "--debug",
        "--interactive"
      ]),
      Task::Deploy {
        internal_tls: None,
        debug: true,
        options: Options {
          interactive: true,
          ..
        }
      }
    ));
    assert!(matches!(
      parse(&["update", "--dest", "dir", "--interactive"]),
      Task::Update(Options {
        interactive: true,
        target: None,
        ..
      })
    ));
  }

  #[test]
  fn old_flags_and_invalid_targets_are_rejected() {
    for args in [
      &["build", "--web-out-dir", "dir"][..],
      &["build", "--debug", "--release"],
      &["build", "servers"],
      &["build", "--dest", "dir"],
      &["config", "create"],
      &["config", "create", "--dest", "p", "--dir", "q"],
      &[
        "config",
        "create",
        "--dest",
        "p",
        "--defaults",
        "--interactive",
      ],
      &["config", "edit", "p", "--role", "invalid"],
      &["check", "config"],
      &["check", "startup"],
      &["check", "ssdf"],
      &["check", "systemd", "--scope", "user"],
      &["update", "--dest", "dir", "--bin-out-dir", "bin"],
      &["update", "--dest", "dir", "--web-out-dir", "web"],
      &["deploy", "web", "--dest", "dir"],
      &["deploy", "--debug", "--release", "--dest", "dir"],
      &["deploy", "--debug", "--dest", "/", "--from", "dir"],
      &["update", "--debug", "--dest", "dir"],
      &["update", "servers", "--dest", "dir"],
      &["prepare", "servers", "--out", "dir"],
      &["deploy", "--dest", "dir", "--sha256", "hex"],
      &[
        "deploy",
        "--dest",
        "/",
        "--release",
        "--from",
        "bundle",
      ],
      &["deploy"],
      &["update"],
      &["prepare"],
      &["verify"],
    ] {
      assert!(
        Cli::try_parse_from(
          std::iter::once("xtask").chain(args.iter().copied())
        )
        .is_err(),
        "accepted {args:?}"
      );
    }
  }

  #[test]
  fn source_independent_commands_skip_workspace_lookup()
  -> Result<()> {
    let digest = "a".repeat(64);
    for command in ["deploy", "update"] {
      let task = parse(&[
        command, "--dest", "/", "--from", "bundle", "--sha256",
        &digest,
      ]);
      assert!(task.without_workspace());
      assert!(workspace(Some(&task))?.as_os_str().is_empty());
      assert!(
        matches!(task, Task::Deploy { options, .. } | Task::Update(options) if options.target.is_none() && !options.release && options.from.as_deref() == Some(Path::new("bundle")) && options.sha256.as_deref() == Some(digest.as_str()))
      );
      #[cfg(unix)]
      assert!(
        parse(&[command, "--dest", "/"]).without_workspace()
      );
    }
    let task = parse(&["verify", "--dest", "production"]);
    for args in [
      &["config", "create", "--dest", "p"][..],
      &[
        "config",
        "create",
        "authority",
        "--dir",
        "p",
        "--defaults",
      ],
      &["config", "edit", "p", "--role", "content"],
    ] {
      assert!(parse(args).without_workspace());
    }
    assert!(
      matches!(task, Task::Verify { ref dest } if dest == Path::new("production"))
    );
    assert!(workspace(Some(&task))?.as_os_str().is_empty());
    Ok(())
  }

  #[test]
  #[cfg(unix)]
  fn releasing_a_lock_does_not_wait_for_inherited_descriptors()
  -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("lock");
    let guard = FileLock(lock(&path)?);
    let _duplicate = guard.0.try_clone()?;
    assert!(lock(&path).is_err());
    drop(guard);
    let _next = FileLock(lock(&path)?);
    Ok(())
  }

  #[test]
  fn workspace_lock_remains_required_only_for_source_operations()
  -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let _locked =
      lock(&root.join("target/xtask/workspace.lock"))?;
    let dest = root.join("missing");
    let dest_arg = dest.to_str().context("test path")?;
    let error =
      execute(root, &parse(&["verify", "--dest", dest_arg]))
        .unwrap_err();
    assert!(
      error
        .to_string()
        .contains("配備済みのサーバーがありません"),
      "{error:#}"
    );
    for command in ["deploy", "update"] {
      let error = execute(
        root,
        &parse(&[
          command, "--dest", dest_arg, "--from", "bundle",
        ]),
      )
      .unwrap_err();
      assert!(
        error.to_string().contains("--from は / への配備専用"),
        "{error:#}"
      );
      let error =
        execute(root, &parse(&[command, "--dest", dest_arg]))
          .unwrap_err();
      assert!(
        error.to_string().contains("already using"),
        "{error:#}"
      );
    }
    for task in [
      parse(&["build"]),
      parse(&["dev-build"]),
      parse(&["prepare", "--out", dest_arg]),
    ] {
      let error = execute(root, &task).unwrap_err();
      assert!(
        error.to_string().contains("already using"),
        "{error:#}"
      );
    }
    assert!(!dest.exists());
    Ok(())
  }
}
