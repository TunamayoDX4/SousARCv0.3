use self::Kind::{Directory, File};
use crate::{RollbackFailed, build, parent};
use anyhow::{Context, Result, ensure};
use clap::Args;
use std::{
  env::consts::EXE_SUFFIX,
  ffi::OsString,
  fs, io,
  path::{self, Component, Path, PathBuf},
};
use tempfile::TempDir;

#[derive(Args)]
pub(crate) struct Options {
  /// Optimize the server binaries and default to target/release.
  #[arg(long)]
  release: bool,
  /// Directory for both executables (empty or omitted: target/debug or target/release).
  #[arg(long, value_name = "DIR")]
  bin_out_dir: Option<OsString>,
  /// Directory for index.html and assets/ (empty or omitted: web/dist).
  #[arg(long, value_name = "DIR")]
  web_out_dir: Option<OsString>,
}

impl Options {
  pub(crate) fn from_input(
    release: bool,
    bin: &str,
    web: &str,
  ) -> Self {
    Self {
      release,
      bin_out_dir: Some(bin.into()),
      web_out_dir: Some(web.into()),
    }
  }

  fn outputs(&self, root: &Path) -> Outputs {
    // Parse as OsString so --bin-out-dir "" and a blank menu field agree.
    let resolve = |value: &Option<OsString>, default: &str| {
      value
        .as_deref()
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join(default))
    };
    Outputs {
      bin: resolve(
        &self.bin_out_dir,
        if self.release {
          "target/release"
        } else {
          "target/debug"
        },
      ),
      web: resolve(&self.web_out_dir, "web/dist"),
    }
  }

  pub(crate) fn summary(&self, root: &Path) -> String {
    let outputs = self.outputs(root);
    format!(
      "アップデート（{}）\nバイナリ出力先  {}\nWeb 出力先  {}\n{}、{}、index.html、assets/ を置き換えます。\nサーバーの停止・起動は行いません。",
      if self.release { "release" } else { "debug" },
      path::absolute(&outputs.bin)
        .unwrap_or(outputs.bin)
        .display(),
      path::absolute(&outputs.web)
        .unwrap_or(outputs.web)
        .display(),
      build::SERVERS[0],
      build::SERVERS[1],
    )
  }

  pub(crate) fn run(&self, root: &Path) -> Result<()> {
    let outputs = self.outputs(root).checked(root)?;
    let binaries = build::servers(root, self.release, true)?;
    let web = build::web(root)?;
    // A build may take minutes. Recheck before staging into the output directories.
    let outputs = outputs.checked(root)?;
    outputs.install(&binaries, &web.path().join("dist"))?;
    println!(
      "バイナリを更新しました  {}",
      outputs.bin.display()
    );
    println!("Web を更新しました  {}", outputs.web.display());
    println!(
      "起動中のサーバーに反映するには再起動してください。"
    );
    Ok(())
  }
}

struct Outputs {
  bin: PathBuf,
  web: PathBuf,
}

impl Outputs {
  fn binaries(&self) -> [PathBuf; 2] {
    build::SERVERS
      .map(|name| self.bin.join(format!("{name}{EXE_SUFFIX}")))
  }

  fn checked(self, root: &Path) -> Result<Self> {
    let outputs = Self {
      bin: output_dir(&self.bin)?,
      web: output_dir(&self.web)?,
    };
    let Self { bin, web } = &outputs;
    ensure!(
      !bin.starts_with(web),
      "Web の公開先にバイナリを配置できません（{}）",
      bin.display()
    );
    ensure!(
      web != &root.join("web"),
      "Web のソースを上書きできません（{}）",
      web.display()
    );
    for dir in [bin, web] {
      for build_dir in [
        build::ISOLATED_TARGET,
        "web/node_modules",
        "web/src/generated",
      ] {
        ensure!(
          !dir.starts_with(root.join(build_dir)),
          "ビルド作業用ディレクトリには出力できません（{}）",
          dir.display()
        );
      }
    }
    for binary in outputs.binaries() {
      File.exists(&binary)?;
      ensure!(
        !web.starts_with(&binary),
        "Web の出力先とバイナリが競合します（{}）",
        binary.display()
      );
    }
    File.exists(&web.join("index.html"))?;
    Directory.exists(&web.join("assets"))?;
    Ok(outputs)
  }

  fn install(
    &self,
    binaries: &[PathBuf; 2],
    dist: &Path,
  ) -> Result<()> {
    for dir in [&self.bin, &self.web] {
      fs::create_dir_all(dir)
        .with_context(|| format!("Create {}", dir.display()))?;
    }
    let mut changes = Vec::new();
    for (dest, source) in
      self.binaries().into_iter().zip(binaries)
    {
      changes.push(Replacement::prepare(dest, source, File)?);
    }
    // Switch the entry point last. Other files in the Web root are not managed.
    changes.push(Replacement::prepare(
      self.web.join("assets"),
      &dist.join("assets"),
      Directory,
    )?);
    changes.push(Replacement::prepare(
      self.web.join("index.html"),
      &dist.join("index.html"),
      File,
    )?);
    publish(changes)
  }
}

// Check existing components without creating directories before the build.
fn output_dir(dir: &Path) -> Result<PathBuf> {
  let mut resolved = PathBuf::new();
  for component in path::absolute(dir)?.components() {
    match component {
      Component::ParentDir => {
        resolved.pop();
      }
      Component::Normal(_) => {
        resolved.push(component);
        Directory.exists(&resolved)?;
      }
      _ => resolved.push(component),
    }
  }
  Ok(resolved)
}

#[derive(Clone, Copy)]
enum Kind {
  File,
  Directory,
}

impl Kind {
  // A dangling link is an invalid entry, not a missing one.
  fn exists(self, path: &Path) -> Result<bool> {
    let meta = match path.symlink_metadata() {
      Ok(meta) => meta,
      Err(error) if error.kind() == io::ErrorKind::NotFound => {
        return Ok(false);
      }
      Err(error) => {
        return Err(error).with_context(|| {
          format!("Check {}", path.display())
        });
      }
    };
    ensure!(
      !meta.is_symlink(),
      "シンボリックリンクは更新先に指定できません（{}）",
      path.display()
    );
    match self {
      File => ensure!(
        meta.is_file(),
        "Expected a regular file at {}",
        path.display()
      ),
      Directory => ensure!(
        meta.is_dir(),
        "Expected a directory at {}",
        path.display()
      ),
    }
    Ok(true)
  }
}

// Each entry stages its new and previous versions on the destination filesystem.
struct Replacement {
  dest: PathBuf,
  stage: TempDir,
  kind: Kind,
  saved: bool,
  installed: bool,
}

impl Replacement {
  fn prepare(
    dest: PathBuf,
    source: &Path,
    kind: Kind,
  ) -> Result<Self> {
    let stage = build::stage_in(parent(&dest))?;
    let new = stage.path().join("new");
    match kind {
      Directory => build::copy_tree(source, &new)?,
      File => {
        fs::copy(source, &new).with_context(|| {
          format!("Stage {}", dest.display())
        })?;
      }
    }
    Ok(Self {
      dest,
      stage,
      kind,
      saved: false,
      installed: false,
    })
  }

  fn install(&mut self) -> Result<()> {
    if self.kind.exists(&self.dest)? {
      fs::rename(
        &self.dest,
        self.stage.path().join("previous"),
      )?;
      self.saved = true;
    }
    fs::rename(self.stage.path().join("new"), &self.dest)?;
    self.installed = true;
    Ok(())
  }

  fn restore(&self) -> io::Result<()> {
    if self.installed {
      fs::rename(&self.dest, self.stage.path().join("new"))?;
    }
    if self.saved {
      fs::rename(
        self.stage.path().join("previous"),
        &self.dest,
      )?;
    }
    Ok(())
  }
}

fn publish(mut changes: Vec<Replacement>) -> Result<()> {
  for change in &mut changes {
    if let Err(error) = change.install() {
      let error = error
        .context(format!("Install {}", change.dest.display()));
      return Err(rollback(changes, error));
    }
  }
  Ok(())
}

fn rollback(
  changes: Vec<Replacement>,
  error: anyhow::Error,
) -> anyhow::Error {
  let mut failures = Vec::new();
  for change in changes.into_iter().rev() {
    if let Err(restore) = change.restore() {
      failures.push(format!(
        "{} を復元できませんでした（{restore}）。退避先は {} です。",
        change.dest.display(),
        change.stage.keep().display(),
      ));
    }
  }
  if failures.is_empty() {
    error
  } else {
    error
      .context(failures.join("\n"))
      .context(RollbackFailed)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn late_failure_restores_files_and_assets_and_removes_new_entries()
  -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let file = root.join("source");
    fs::write(&file, "new")?;
    let old = root.join("authority");
    let missing = root.join("content");
    let assets = root.join("assets");
    let index = root.join("index.html");
    fs::write(&old, "old")?;
    fs::create_dir(&assets)?;
    fs::write(assets.join("old.js"), "old")?;
    fs::write(&index, "old")?;
    let new_assets = root.join("new-assets");
    fs::create_dir(&new_assets)?;
    fs::write(new_assets.join("new.js"), "new")?;
    let changes = vec![
      Replacement::prepare(old.clone(), &file, File)?,
      Replacement::prepare(missing.clone(), &file, File)?,
      Replacement::prepare(
        assets.clone(),
        &new_assets,
        Directory,
      )?,
      Replacement::prepare(index.clone(), &file, File)?,
    ];
    // Fail the last rename after the previous index has been moved aside.
    fs::remove_file(changes[3].stage.path().join("new"))?;
    let error = publish(changes).unwrap_err();
    assert!(!error.is::<RollbackFailed>());
    assert_eq!(fs::read(old)?, b"old");
    assert!(!missing.exists());
    assert_eq!(fs::read(assets.join("old.js"))?, b"old");
    assert!(!assets.join("new.js").exists());
    assert_eq!(fs::read(index)?, b"old");
    assert!(fs::read_dir(root)?.all(|entry| {
      !entry
        .unwrap()
        .file_name()
        .to_string_lossy()
        .starts_with(".deploy.")
    }));
    Ok(())
  }

  #[test]
  fn failed_restore_reports_and_keeps_the_backup() -> Result<()>
  {
    let tmp = tempfile::tempdir()?;
    let source = tmp.path().join("source");
    let dest = tmp.path().join("dest");
    fs::write(&source, "new")?;
    fs::write(&dest, "old")?;
    let mut change =
      Replacement::prepare(dest.clone(), &source, File)?;
    change.install()?;
    let stage = change.stage.path().to_owned();
    fs::create_dir(stage.join("new"))?;
    let error =
      rollback(vec![change], anyhow::anyhow!("install failed"));
    assert!(error.is::<RollbackFailed>());
    assert!(
      format!("{error:#}").contains(stage.to_str().unwrap())
    );
    assert_eq!(fs::read(stage.join("previous"))?, b"old");
    Ok(())
  }
}
