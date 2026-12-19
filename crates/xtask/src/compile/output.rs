use crate::build::{
  ISOLATED_TARGET, PROTECTED_WORKSPACE_DIRS, target_dir,
};
use anyhow::{Context, Result, ensure};
use sousarc_layout::{Layout, Role, absolute_root, check_path};
use std::{
  fs::{self, OpenOptions},
  io::Write,
  path::{Path, PathBuf},
};
use tempfile::TempDir;

const MARKER: &str = ".sousarc-compile";
const MARKER_TEXT: &[u8] = b"SousARC compile artifacts v1\n";

pub(super) struct Output {
  pub(super) root: PathBuf,
  _lock: crate::FileLock,
}

fn overlaps(a: &Path, b: &Path) -> bool {
  a.starts_with(b) || b.starts_with(a)
}

impl Output {
  pub(super) fn open(
    workspace: &Path,
    out: &Path,
  ) -> Result<Self> {
    let root = absolute_root(out)?;
    ensure!(
      !workspace.starts_with(&root)
        && !overlaps(&root, &target_dir(workspace)?)
        && !overlaps(&root, &workspace.join(ISOLATED_TARGET)),
      "Output overlaps the workspace or Cargo target: {}",
      root.display()
    );
    for source in PROTECTED_WORKSPACE_DIRS {
      ensure!(
        !root.starts_with(workspace.join(source)),
        "Output is inside a source or deployment directory: {}",
        root.display()
      );
    }
    for ancestor in
      root.ancestors().filter(|p| p.parent().is_some())
    {
      for role in Role::ALL {
        let layout = Layout::new(ancestor, role);
        ensure!(
          !layout.build_info().exists()
            && !layout.web_info().exists()
            && !layout.config().exists(),
          "Output is inside a deployment: {}",
          ancestor.display()
        );
      }
    }

    fs::create_dir_all(&root).with_context(|| {
      format!("Create output directory {}", root.display())
    })?;
    let marker = root.join(MARKER);
    check_path(&marker)?;
    let lock = if marker.try_exists()? {
      ensure!(
        marker.is_file(),
        "Invalid output marker {}",
        marker.display()
      );
      let file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&marker)?;
      file.try_lock().context("Output is already in use")?;
      ensure!(
        fs::read(&marker)? == MARKER_TEXT,
        "Invalid output marker {}",
        marker.display()
      );
      file
    } else {
      ensure!(
        fs::read_dir(&root)?.next().is_none(),
        "Output directory must be empty or a previous compile output: {}",
        root.display()
      );
      let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&marker)?;
      file.try_lock().context("Output is already in use")?;
      file.write_all(MARKER_TEXT)?;
      file
    };
    validate_tree(&root)?;
    Ok(Self {
      root,
      _lock: crate::FileLock(lock),
    })
  }

  pub(super) fn stage(&self) -> Result<TempDir> {
    Ok(
      tempfile::Builder::new()
        .prefix(".build.")
        .tempdir_in(&self.root)?,
    )
  }

  // Compile every requested resource first. Then replace only those resources,
  // keeping backups until all replacements succeed.
  pub(super) fn publish(
    &self,
    stage: TempDir,
    paths: &[PathBuf],
  ) -> Result<()> {
    let backup = stage.path().join("previous");
    fs::create_dir(&backup)?;
    for relative in paths {
      let from = stage.path().join(relative);
      let to = self.root.join(relative);
      check_path(&to)?;
      validate_tree(&from)?;
      if to.try_exists()? {
        ensure!(
          from.is_dir() == to.is_dir(),
          "Artifact path has the wrong type: {}",
          to.display()
        );
        validate_tree(&to)?;
      }
      fs::create_dir_all(to.parent().unwrap())?;
      fs::create_dir_all(
        backup.join(relative).parent().unwrap(),
      )?;
    }

    let mut moved = Vec::new();
    let result = (|| -> Result<()> {
      for relative in paths {
        let to = self.root.join(relative);
        let had_previous = to.try_exists()?;
        if had_previous {
          fs::rename(&to, backup.join(relative))?;
        }
        moved.push((relative, had_previous, false));
        fs::rename(stage.path().join(relative), &to)?;
        moved.last_mut().unwrap().2 = true;
      }
      Ok(())
    })();
    if let Err(error) = result {
      for (relative, had_previous, installed) in
        moved.into_iter().rev()
      {
        let to = self.root.join(relative);
        let restored = (|| -> Result<()> {
          if installed {
            fs::rename(&to, stage.path().join(relative))?;
          }
          if had_previous {
            fs::rename(backup.join(relative), &to)?;
          }
          Ok(())
        })();
        if let Err(restore_error) = restored {
          let saved = stage.keep();
          return Err(error.context(format!(
            "Could not restore previous artifacts ({restore_error}); backups in {}",
            saved.display()
          )));
        }
      }
      return Err(error.context("Publish compile artifacts"));
    }
    Ok(())
  }
}

fn validate_tree(path: &Path) -> Result<()> {
  check_path(path)?;
  let file_type = path.symlink_metadata()?.file_type();
  if file_type.is_dir() {
    for entry in fs::read_dir(path)? {
      validate_tree(&entry?.path())?;
    }
  } else {
    ensure!(
      file_type.is_file(),
      "Expected a regular file: {}",
      path.display()
    );
  }
  Ok(())
}
