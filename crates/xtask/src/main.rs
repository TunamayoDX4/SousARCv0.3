mod archive;
mod build;
mod check_log_output;
mod compile;
mod delivery;
#[cfg(target_os = "linux")]
mod preview;
mod verify_external_api;

use anyhow::{Context, Result, ensure};
use clap::{CommandFactory, Parser, Subcommand};
#[cfg(target_os = "linux")]
use sousarc_installer::display;
use sousarc_installer::{
  FileLock, RollbackFailed, Submission, Task as Shared,
  check_absent,
  diagnostic::{self, Diagnostic, Stage},
  distribution::{self, Component, Target},
  lock, menu, parent, sensitive_path, tui,
};
#[cfg(target_os = "linux")]
use sousarc_startup::{StartupError, io_cause};
use std::{
  env,
  path::{Path, PathBuf},
  process::{Command, ExitCode},
};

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
  #[command(flatten)]
  Common(Shared),
  /// Build into a development root (default: .sousarc/dev).
  ///
  /// The content component includes Web. The servers component builds both
  /// server binaries and the web component builds only the frontend.
  /// Linux server builds also deploy the compatible log viewer.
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
  /// Prepare artifacts for installation into the system root.
  Prepare {
    #[arg(value_enum, default_value = "all")]
    target: Target,
    /// Output directory for a new or replacement bundle.
    #[arg(long, value_name = "DIR")]
    out: PathBuf,
    /// Optimize the native server binaries.
    #[arg(long)]
    release: bool,
  },
  /// Manage the existing Linux systemd user preview.
  Preview {
    #[command(subcommand)]
    action: PreviewAction,
  },
  /// Generate authority-server.toml and content-server.toml in the role directories under DIR/etc/sousarc/.
  GenConfig {
    dir: PathBuf,
    /// Choose storage and TLS settings interactively.
    #[arg(long)]
    interactive: bool,
  },
  /// Run the Rust, WASM and Node SSDF round-trip checks.
  TestWasm,
  /// Reject unreviewed Rust diagnostic and logging output.
  CheckLogOutput,
  /// Verify the deployed public document API over HTTPS.
  VerifyExternalApi(verify_external_api::Options),
}

impl Task {
  fn without_workspace(&self) -> bool {
    matches!(self, Self::Common(action) if !action.requires_source())
  }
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

fn main() -> ExitCode {
  sousarc_startup::install_panic_hook();
  let mut stage = Stage::Tool;
  let result = sousarc_startup::catch_startup_panic(
    std::panic::AssertUnwindSafe(|| run_cli(&mut stage)),
  );
  match result {
    Ok(Ok(code)) => code,
    Ok(Err(error))
      if error
        .is::<sousarc_installer::conflict::Cancelled>() =>
    {
      ExitCode::SUCCESS
    }
    Ok(Err(error)) => {
      if let Some(report) =
        error.downcast_ref::<check_log_output::Report>()
      {
        return report_violations(report);
      }
      Diagnostic::new(stage, &error).report()
    }
    Err(error) => error.report("cargo xtask"),
  }
}

#[expect(
  clippy::disallowed_methods,
  reason = "Only file locations and fixed output rule names"
)]
fn report_violations(
  report: &check_log_output::Report,
) -> ExitCode {
  use std::io::Write;
  let _ = write!(std::io::stderr().lock(), "{report}");
  ExitCode::FAILURE
}

fn run_cli(stage: &mut Stage) -> Result<ExitCode> {
  let interactive =
    env::args_os().nth(1).is_none() && tui::has_terminal();
  let (task, choice) = if interactive {
    *stage = Stage::Menu;
    ensure!(tui::available(), "対話端末が必要です。");
    (None, None)
  } else {
    let (cli, choice): (Cli, _) =
      match diagnostic::parse(Cli::command()) {
        Ok(cli) => cli,
        Err(code) => return Ok(code),
      };
    *stage = match &cli.task {
      Task::Common(task) => task.stage(),
      Task::Preview { .. } => Stage::Preview,
      Task::GenConfig { .. } => Stage::Settings,
      Task::VerifyExternalApi(_) => Stage::ExternalApi,
      Task::CheckLogOutput => Stage::Check,
      _ => Stage::Build,
    };
    (Some(cli.task), choice)
  };
  let result = (|| -> Result<()> {
    let root = workspace(task.as_ref())?;
    if let Some(task) = &task {
      let _choice =
        choice.map(sousarc_installer::conflict::select);
      return execute(&root, task).map(|_| ());
    }
    menu::run(&root, false, Cli::command(), |task, state| {
      execute_shared(&root, task, state)
    })
  })();
  #[cfg(target_os = "linux")]
  if task.as_ref().is_some_and(is_preview_startup)
    && let Err(error) = &result
    && !error.is::<RollbackFailed>()
    && !error.is::<sousarc_installer::checks::Report>()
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

fn execute_shared(
  root: &Path,
  task: &Shared,
  state: &mut Submission,
) -> Result<tui::Flow> {
  if !task.requires_source() {
    return sousarc_installer::execute(task, state, None);
  }
  let lock_workspace = || {
    lock(&root.join("target/xtask/workspace.lock"))
      .map(FileLock)
  };
  match task {
    Shared::PrepareInstall { target, debug } => {
      let _lock = lock_workspace()?;
      let plan =
        distribution::SourcePlan::install(*target, *debug);
      state.local = Some(delivery::package(root, plan)?);
    }
    Shared::Build(args) => {
      check_output(&args.output(root))?;
      let _lock = lock_workspace()?;
      compile::standalone(root, args)?;
    }
    Shared::Installer(args) => {
      check_output(&args.out)?;
      let _lock = lock_workspace()?;
      archive::create(root, args)?;
    }
    Shared::Deploy { options, .. }
    | Shared::Update { options, .. } => {
      ensure!(
        !options.interactive || tui::available(),
        "設定の編集には対話端末が必要です。"
      );
      check_output(&options.dest)?;
      let dest = sousarc_layout::absolute_root(&options.dest)?;
      delivery::check_destination(root, &dest)?;
      if state.local.is_none() {
        let _lock = lock_workspace()?;
        state.local =
          Some(delivery::prepare_local(root, &dest, task)?);
      }
      // Once the private payload exists, only the destination lock is needed.
      return sousarc_installer::execute(task, state, None);
    }
    _ => unreachable!(),
  }
  Ok(tui::Flow::Done)
}

fn check_output(path: &Path) -> Result<()> {
  ensure!(
    !sensitive_path(path),
    "出力先に資格情報などを含めないでください。入力値は非表示です。"
  );
  Ok(())
}

fn execute(root: &Path, task: &Task) -> Result<tui::Flow> {
  if let Task::Common(action) = task {
    return execute_shared(
      root,
      action,
      &mut Submission::default(),
    );
  }
  let _lock = match task {
    Task::CheckLogOutput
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
    Task::Common(_) => unreachable!(),
    Task::GenConfig { dir, interactive } => {
      let saved = sousarc_installer::generate_config(
        root,
        dir,
        *interactive,
      );
      if sensitive_path(dir)
        && !saved.as_ref().is_err_and(|e| {
          e.is::<sousarc_installer::conflict::Cancelled>()
            || e.is::<RollbackFailed>()
        })
      {
        saved.map_err(|_| {
          anyhow::anyhow!(
            "設定生成に失敗しました。指定先は非表示です。"
          )
        })
      } else {
        saved
      }
    }
    Task::DevBuild {
      component,
      release,
      dest,
    } => {
      let path = dest.clone().unwrap_or_else(|| {
        root.join(sousarc_layout::DEFAULT_ROOT)
      });
      check_output(&path)?;
      delivery::develop(root, &path, *component, *release)
    }
    Task::Prepare {
      target,
      out,
      release,
    } => {
      check_output(out)?;
      delivery::prepare(root, out, *target, *release)
    }
    Task::TestWasm => build::test_wasm(root),
    Task::CheckLogOutput => check_log_output::check(root),
    Task::VerifyExternalApi(options) => {
      verify_external_api::run(options)
    }
    Task::Preview { action } => run_preview(root, *action),
  }?;
  Ok(tui::Flow::Done)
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
  anyhow::bail!("preview requires a Linux systemd user session")
}

fn cargo() -> Command {
  sousarc_installer::child::command(
    env::var_os("CARGO").unwrap_or_else(|| "cargo".into()),
  )
}

fn run(command: &mut Command, _step: &str) -> Result<()> {
  use sousarc_installer::diagnostic::Cause;
  let status = command
    .stdin(std::process::Stdio::null())
    .stdout(std::process::Stdio::null())
    .stderr(std::process::Stdio::null())
    .status()
    .context(Cause::BuildProcess)?;
  ensure!(status.success(), Cause::BuildProcess);
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use clap::ValueEnum;
  use distribution::Options;
  fn common(args: &[&str]) -> Shared {
    let Task::Common(task) = parse(args) else {
      panic!("expected shared command")
    };
    task
  }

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
    let Shared::Build(args) = common(&["build"]) else {
      panic!("expected a standalone build");
    };
    assert!(!args.debug);
    assert!(args.selected(Authority) && args.selected(Content));
    assert!(args.selected(Wasm) && !args.selected(Tests));
    assert!(args.selected(Logs) == cfg!(target_os = "linux"));
    let Shared::Build(args) = common(&[
      "build", "content", "tests", "--debug", "--out",
      "out dir",
    ]) else {
      panic!("expected a standalone build");
    };
    assert!(args.debug);
    assert!(args.resources == [Content, Tests]);
    assert!(args.out.unwrap() == Path::new("out dir"));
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
      let task = common(&[command, "--dest", "production"]);
      assert!(
        matches!(task, Shared::Update { .. })
          == (command == "update")
      );
      assert!(task.requires_source());
      assert!(
        matches!(task, Shared::Deploy { options, .. } | Shared::Update { options, .. } if options.target.is_none() && !options.release && options.from.is_none() && options.sha256.is_none() && options.dest == Path::new("production"))
      );
      for &target in Target::value_variants() {
        assert!(
          matches!(common(&[command, target.label(), "--dest", "production", "--release"]), Shared::Deploy { options, .. } | Shared::Update { options, .. } if options.target == Some(target) && options.release)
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
      let task = common(args);
      assert!(matches!(task, Shared::Check(_)));
      assert!(!task.requires_source());
    }
    assert!(matches!(
      common(&[
        "deploy",
        "--dest",
        "dir",
        "--debug",
        "--interactive"
      ]),
      Shared::Deploy {
        tls: distribution::TlsOptions {
          internal_tls: None,
          public_https: None,
          public_host: None
        },
        debug: true,
        options: Options {
          interactive: true,
          ..
        }
      }
    ));
    assert!(matches!(
      common(&["update", "--dest", "dir", "--interactive"]),
      Shared::Update {
        with_logs: false,
        options: Options {
          interactive: true,
          target: None,
          ..
        }
      }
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
      &["deploy", "--with-logs", "--dest", "dir"],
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
        .is_err()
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
        matches!(task, Task::Common(Shared::Deploy { options, .. } | Shared::Update { options, .. }) if options.target.is_none() && !options.release && options.from.as_deref() == Some(Path::new("bundle")) && options.sha256.as_deref() == Some(digest.as_str()))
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
      matches!(task, Task::Common(Shared::Verify { ref dest, with_logs: false }) if dest == Path::new("production"))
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
        .contains("配備済みのサーバーがありません")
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
        error.to_string().contains("sousarc-bundle.json")
      );
      let error =
        execute(root, &parse(&[command, "--dest", dest_arg]))
          .unwrap_err();
      assert!(error.to_string().contains("already using"));
    }
    for task in [
      parse(&["build"]),
      parse(&["dev-build"]),
      parse(&["prepare", "--out", dest_arg]),
      parse(&["installer", "--out", dest_arg]),
    ] {
      let error = execute(root, &task).unwrap_err();
      assert!(error.to_string().contains("already using"));
    }
    assert!(!dest.exists());
    Ok(())
  }
}
