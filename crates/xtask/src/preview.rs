use crate::{PreviewAction, RollbackFailed, build, lock, run};
use anyhow::{Context, Result, anyhow, bail, ensure};
use serde::Deserialize;
use std::{
  env, fs,
  os::unix::fs::MetadataExt,
  path::{Path, PathBuf},
  process::Command,
  thread,
  time::{Duration, Instant},
};

const UNITS: [&str; 2] = [
  "sousarc-v3-preview-authority.service",
  "sousarc-v3-preview-content.service",
];

#[derive(Deserialize)]
struct Config {
  content: Content,
}

#[derive(Deserialize)]
struct Content {
  ui_dir: PathBuf,
}

struct Unit {
  loaded: bool,
  state: String,
  directory: PathBuf,
  pid: u32,
}

struct Preview {
  root: PathBuf,
  settings: PathBuf,
}

pub(crate) fn execute(
  root: &Path,
  action: PreviewAction,
) -> Result<()> {
  let settings = PathBuf::from(
    env::var_os("HOME")
      .context("HOME is required for the systemd preview")?,
  )
  .join(".config/sousarc-v3");
  let preview = Preview {
    root: root.canonicalize()?,
    settings,
  };
  if matches!(action, PreviewAction::Status) {
    return preview.status();
  }

  let runtime = env::var_os("XDG_RUNTIME_DIR")
    .map(PathBuf::from)
    .unwrap_or_else(|| preview.settings.clone());
  let _lock = lock(&runtime.join("sousarc-v3-preview.lock"))?;
  let units = preview.states()?;
  let previous =
    units.each_ref().map(|unit| unit.state == "active");
  match action {
    PreviewAction::Start | PreviewAction::Restart => {
      preview.check_paths()?;
      let result = (|| -> Result<()> {
        if matches!(action, PreviewAction::Restart) {
          preview.stop_all()?;
        }
        preview.start_selected([true, true])?;
        preview.wait_for_state([true, true])
      })();
      if let Err(error) = result {
        return preview.report_failure(
          error,
          preview.restore_state(previous),
        );
      }
      Ok(())
    }
    PreviewAction::Stop => preview.stop_all(),
    PreviewAction::Deploy => preview.deploy(&units, previous),
    PreviewAction::Status => unreachable!(),
  }
}

impl Preview {
  fn config(&self) -> PathBuf {
    self.settings.join("local-postgres.toml")
  }

  fn bin_dir(&self) -> PathBuf {
    self.root.join("target/debug")
  }

  fn binaries(&self) -> [PathBuf; 2] {
    build::SERVERS.map(|name| self.bin_dir().join(name))
  }

  fn dist(&self) -> PathBuf {
    self.root.join("web/dist")
  }

  fn ca(&self) -> PathBuf {
    self.root.join("examples/certs/public-ca.pem")
  }

  fn check_paths(&self) -> Result<()> {
    for path in self.binaries().into_iter().chain([
      self.config(),
      self.settings.join("database.env"),
    ]) {
      ensure!(
        path.is_file(),
        "Preview file is missing: {}",
        path.display()
      );
    }
    let config_file = self.config();
    ensure!(
      self
        .dist()
        .symlink_metadata()
        .is_ok_and(|metadata| metadata.is_dir()),
      "Expected a regular Web directory at {}",
      self.dist().display()
    );
    let config: Config =
      sousarc_transport::settings(&config_file)?;
    let ui = sousarc_transport::relative(
      &config_file,
      &config.content.ui_dir,
    );
    ensure!(
      ui.canonicalize().with_context(|| format!(
        "Resolve content.ui_dir {}",
        ui.display()
      ))?
        == self.dist().canonicalize()?,
      "Preview content.ui_dir must point to {}",
      self.dist().display()
    );
    build::check_dist(&self.dist())
  }

  fn unit(index: usize) -> Result<Unit> {
    let output = Command::new("systemctl")
      .args([
        "--user",
        "show",
        "-p",
        "LoadState",
        "-p",
        "ActiveState",
        "-p",
        "WorkingDirectory",
        "-p",
        "MainPID",
        "--",
        UNITS[index],
      ])
      .output()
      .context("Query systemd user session")?;
    ensure!(
      output.status.success(),
      "Query {}: {} {}",
      UNITS[index],
      output.status,
      String::from_utf8_lossy(&output.stderr).trim()
    );
    let properties = String::from_utf8(output.stdout)?;
    let property = |name| {
      properties
        .lines()
        .filter_map(|line| line.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value)
        .with_context(|| {
          format!("{} has no {name} property", UNITS[index])
        })
    };
    let loaded = match property("LoadState")? {
      "loaded" => true,
      "not-found" => false,
      other => bail!("{} has LoadState={other}", UNITS[index]),
    };
    Ok(Unit {
      loaded,
      state: property("ActiveState")?.to_owned(),
      directory: PathBuf::from(property("WorkingDirectory")?),
      pid: property("MainPID")?
        .parse()
        .context("Invalid systemd MainPID")?,
    })
  }

  fn local_unit(&self, index: usize) -> Result<Unit> {
    let unit = Self::unit(index)?;
    if unit.loaded {
      let belongs_here = unit
        .directory
        .canonicalize()
        .is_ok_and(|path| path == self.root);
      ensure!(
        belongs_here,
        "{} belongs to a different working directory: {}",
        UNITS[index],
        unit.directory.display()
      );
    }
    Ok(unit)
  }

  fn states(&self) -> Result<[Unit; 2]> {
    let units = [self.local_unit(0)?, self.local_unit(1)?];
    for (name, unit) in UNITS.into_iter().zip(&units) {
      ensure!(
        matches!(
          unit.state.as_str(),
          "active" | "inactive" | "failed"
        ),
        "{name} is transitioning ({})",
        unit.state
      );
    }
    Ok(units)
  }

  fn status(&self) -> Result<()> {
    let mut all_active = true;
    for (index, name) in UNITS.into_iter().enumerate() {
      let unit = Self::unit(index)?;
      println!(
        "{name}: {} ({})",
        unit.state,
        unit.directory.display()
      );
      all_active &= unit.state == "active"
        && unit
          .directory
          .canonicalize()
          .is_ok_and(|path| path == self.root);
    }
    ensure!(
      all_active,
      "Both preview services are not active in this worktree"
    );
    Ok(())
  }

  fn start(&self, index: usize) -> Result<()> {
    let unit = self.local_unit(index)?;
    if unit.state == "active" {
      return Ok(());
    }
    let name = UNITS[index];
    if unit.loaded {
      return run(
        Command::new("systemctl")
          .args(["--user", "start", "--", name]),
        &format!("Start {name}"),
      );
    }
    let mut command = Command::new("systemd-run");
    command
      .args([
        "--user",
        "--property=Type=exec",
        "--expand-environment=no",
        "--unit",
      ])
      .arg(name)
      .arg("--working-directory")
      .arg(&self.root)
      .arg("--");
    let binary = self.bin_dir().join(build::SERVERS[index]);
    if index == 0 {
      command
        .args([
          "/bin/bash",
          "-c",
          r#"source "$1" && exec "$2" serve --config "$3""#,
          "sousarc-authority",
        ])
        .arg(self.settings.join("database.env"))
        .arg(binary)
        .arg(self.config());
    } else {
      command.arg(binary).arg("--config").arg(self.config());
    }
    run(&mut command, &format!("Register and start {name}"))
  }

  fn stop(&self, index: usize) -> Result<()> {
    let unit = self.local_unit(index)?;
    if unit.loaded && unit.state != "inactive" {
      let name = UNITS[index];
      run(
        Command::new("systemctl")
          .args(["--user", "stop", "--", name]),
        &format!("Stop {name}"),
      )?;
    }
    Ok(())
  }

  fn start_selected(&self, active: [bool; 2]) -> Result<()> {
    for (index, start) in active.into_iter().enumerate() {
      if start {
        self.start(index)?;
      }
    }
    Ok(())
  }

  fn stop_all(&self) -> Result<()> {
    self.stop(1)?;
    self.stop(0)
  }

  fn restore_state(&self, active: [bool; 2]) -> Result<()> {
    for index in (0..UNITS.len()).rev() {
      if !active[index] {
        self.stop(index)?;
      }
    }
    self.start_selected(active)?;
    self.wait_for_state(active)
  }

  fn wait_for_state(&self, active: [bool; 2]) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
      let units = [self.local_unit(0)?, self.local_unit(1)?];
      let ready =
        units.iter().zip(active).all(|(unit, active)| {
          if active {
            unit.state == "active"
          } else {
            unit.state == "inactive"
          }
        });
      if ready {
        match self.check_running_binaries(&units) {
          Ok(()) => return Ok(()),
          Err(error) if Instant::now() >= deadline => {
            return Err(error);
          }
          Err(_) => {}
        }
      }
      ensure!(
        Instant::now() < deadline,
        "Preview services did not reach the requested state: {} / {}",
        units[0].state,
        units[1].state
      );
      thread::sleep(Duration::from_millis(100));
    }
  }

  fn report_failure(
    &self,
    error: anyhow::Error,
    restore: Result<()>,
  ) -> Result<()> {
    match restore {
      Ok(()) if error.is::<RollbackFailed>() => {
        // Restoring the whole preview also restores its Web client.
        Err(anyhow!(
          "Previous preview state restored\n{error:#}"
        ))
      }
      Ok(()) => {
        Err(error.context("Previous preview state restored"))
      }
      Err(restore) => {
        let _ = self.status();
        Err(anyhow!(
          "{error:#}\nRestoring the preview failed: {restore:#}"
        ).context(RollbackFailed))
      }
    }
  }

  fn check_running_binaries(
    &self,
    units: &[Unit; 2],
  ) -> Result<()> {
    for ((name, unit), binary) in
      UNITS.into_iter().zip(units).zip(self.binaries())
    {
      if unit.state == "active" {
        let running =
          fs::metadata(format!("/proc/{}/exe", unit.pid))
            .with_context(|| {
              format!("Locate running binary for {name}")
            })?;
        let expected = fs::metadata(&binary)?;
        ensure!(
          running.dev() == expected.dev()
            && running.ino() == expected.ino(),
          "{name} is not running the on-disk file {}. Run preview restart using the intended artifacts first.",
          binary.display()
        );
      }
    }
    Ok(())
  }

  fn deploy(
    &self,
    units: &[Unit; 2],
    previous: [bool; 2],
  ) -> Result<()> {
    self.check_paths()?;
    self.check_running_binaries(units)?;
    ensure!(
      self.ca().is_file(),
      "Missing preview CA: {}",
      self.ca().display()
    );
    run(
      Command::new("curl")
        .arg("--version")
        .stdout(std::process::Stdio::null()),
      "Check curl",
    )?;
    let binaries = build::servers(&self.root, false, true)?;
    let web = build::web(&self.root)?;
    let bin_stage = self.stage_binaries(&binaries)?;
    let units = self.states()?;
    ensure!(
      units.each_ref().map(|unit| unit.state == "active")
        == previous,
      "Preview service state changed during the build. Retry the deployment."
    );
    self.check_paths()?;
    self.check_running_binaries(&units)?;
    let backup = self.backup()?;
    println!(
      "Previous preview artifacts: {}",
      backup.display()
    );

    if let Err(error) = self.stop_all() {
      return self
        .report_failure(error, self.restore_state(previous));
    }
    let result = self
      .install(bin_stage.path(), &web.path().join("dist"))
      .and_then(|()| self.start_selected([true, true]))
      .and_then(|()| self.check_https());
    if let Err(error) = result {
      return self.report_failure(
        error,
        self.rollback(&backup, previous),
      );
    }
    println!(
      "Preview HTTPS is ready at https://localhost:8443/"
    );
    Ok(())
  }

  fn backup(&self) -> Result<PathBuf> {
    let dest = self.root.join("target/xtask/preview-backups");
    fs::create_dir_all(&dest)?;
    let backup = tempfile::Builder::new()
      .prefix("previous-")
      .tempdir_in(&dest)?;
    fs::create_dir(backup.path().join("bin"))?;
    for (name, source) in
      build::SERVERS.into_iter().zip(self.binaries())
    {
      fs::copy(&source, backup.path().join("bin").join(name))
        .with_context(|| {
        format!("Back up {}", source.display())
      })?;
    }
    build::copy_tree(
      &self.dist(),
      &backup.path().join("web/dist"),
    )?;
    Ok(backup.keep())
  }

  fn stage_binaries(
    &self,
    sources: &[PathBuf; 2],
  ) -> Result<tempfile::TempDir> {
    let stage = build::stage_in(&self.bin_dir())?;
    for (name, source) in
      build::SERVERS.into_iter().zip(sources)
    {
      fs::copy(source, stage.path().join(name)).with_context(
        || format!("Stage {}", source.display()),
      )?;
    }
    Ok(stage)
  }

  fn install(&self, bin: &Path, web: &Path) -> Result<()> {
    for (name, dest) in
      build::SERVERS.into_iter().zip(self.binaries())
    {
      fs::rename(bin.join(name), &dest).with_context(|| {
        format!("Install {}", dest.display())
      })?;
    }
    build::replace_dist(web, &self.dist())
  }

  fn rollback(
    &self,
    backup: &Path,
    previous: [bool; 2],
  ) -> Result<()> {
    self.stop_all()?;
    let bin = self.stage_binaries(
      &build::SERVERS.map(|name| backup.join("bin").join(name)),
    )?;
    let web = build::stage_in(&self.root.join("web"))?;
    let dist = web.path().join("dist");
    build::copy_tree(&backup.join("web/dist"), &dist)?;
    self.install(bin.path(), &dist)?;
    self.start_selected(previous)?;
    self.wait_for_state(previous)
  }

  fn check_https(&self) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
      let response = self.response_code("/");
      let api = self.response_code("/api/v1/auth/me");
      match (response, api) {
        (Ok(200), Ok(401)) => {
          let units = self.states()?;
          ensure!(
            units.iter().all(|unit| unit.state == "active"),
            "Both preview units must be active"
          );
          return self.check_running_binaries(&units);
        }
        (ui, api) if Instant::now() >= deadline => {
          bail!(
            "Preview HTTPS did not return 200/401: UI {ui:?}, API {api:?}"
          );
        }
        _ => thread::sleep(Duration::from_millis(250)),
      }
    }
  }

  fn response_code(&self, path: &str) -> Result<u16> {
    let output = Command::new("curl")
      .args([
        "-q",
        "--silent",
        "--show-error",
        "--noproxy",
        "*",
        "--max-time",
        "2",
        "--output",
        "/dev/null",
        "--write-out",
        "%{http_code}",
        "--ipv4",
        "--cacert",
      ])
      .arg(self.ca())
      .arg(format!("https://localhost:8443{path}"))
      .output()
      .context("Run curl")?;
    ensure!(
      output.status.success(),
      "curl: {}",
      String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(String::from_utf8(output.stdout)?.trim().parse()?)
  }
}
