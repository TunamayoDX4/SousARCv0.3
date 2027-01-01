use super::{BuildArgs, Resource};
use crate::build::{
  ISOLATED_TARGET, PROTECTED_WORKSPACE_DIRS, target_base,
};
use anyhow::{Context, Result, ensure};
use sousarc_layout::{Layout, Role, absolute_root, check_path};
use std::{
  fs::{self, OpenOptions},
  io::Write,
  path::{Path, PathBuf},
};
use tempfile::TempDir;

use sousarc_installer::staging::MARKER;
const MARKER_TEXT: &[u8] = b"SousARC compile artifacts v1\n";

pub(crate) use sousarc_installer::staging::outside_build_output;
pub(super) struct Output {
  pub(super) root: PathBuf,
  _lock: crate::FileLock,
}

fn overlaps(a: &Path, b: &Path) -> bool {
  a.starts_with(b) || b.starts_with(a)
}

pub(crate) fn check_location(
  workspace: &Path,
  root: &Path,
) -> Result<()> {
  if let Some(parent) = root.parent() {
    outside_build_output(parent)?;
  }
  ensure!(
    !workspace.starts_with(root)
      && !overlaps(root, &target_base(workspace)?)
      && !overlaps(root, &workspace.join(ISOLATED_TARGET)),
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

  Ok(())
}

impl Output {
  pub(super) fn open(
    workspace: &Path,
    out: &Path,
  ) -> Result<Self> {
    let root = absolute_root(out)?;
    check_location(workspace, &root)?;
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
    validate_tree(&root, false)?;
    Ok(Self {
      root,
      _lock: crate::FileLock(lock),
    })
  }

  // Fail before starting Cargo or wasm-pack, then recheck at publication
  // because directories can change during compilation.
  pub(super) fn check_replacements(
    &self,
    args: &BuildArgs,
  ) -> Result<()> {
    for (resource, name) in
      [(Resource::Tests, "tests"), (Resource::Wasm, "wasm")]
    {
      let path = self.root.join(name);
      if args.selected(resource) && path.try_exists()? {
        validate_tree(&path, true)?;
      }
    }
    Ok(())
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
    self.publish_with(stage, paths, |from, to| {
      fs::rename(from, to)
    })
  }

  fn publish_with(
    &self,
    stage: TempDir,
    paths: &[PathBuf],
    rename: impl Fn(&Path, &Path) -> std::io::Result<()>,
  ) -> Result<()> {
    let backup = stage.path().join("previous");
    fs::create_dir(&backup)?;
    sousarc_installer::staging::recovery_record(
      stage.path(),
      &self.root,
    )?;
    for relative in paths {
      let from = stage.path().join(relative);
      let to = self.root.join(relative);
      check_path(&to)?;
      validate_tree(&from, false)?;
      if to.try_exists()? {
        ensure!(
          from.is_dir() == to.is_dir(),
          "Artifact path has the wrong type: {}",
          to.display()
        );
        validate_tree(&to, true)?;
      }
      fs::create_dir_all(
        backup.join(relative).parent().unwrap(),
      )?;
    }

    let mut plan = sousarc_installer::conflict::Plan::review(
      paths.iter().map(|path| self.root.join(path)),
    )?;
    let mut moved = Vec::new();
    let result = (|| -> Result<()> {
      for relative in paths {
        let to = self.root.join(relative);
        check_path(&to)?;
        fs::create_dir_all(to.parent().unwrap())?;
        let previous = if plan.check(&to)? {
          let saved =
            plan.previous(&to, backup.join(relative))?;
          rename(&to, &saved)?;
          Some(saved)
        } else {
          None
        };
        moved.push((relative, previous, false));
        rename(&stage.path().join(relative), &to)?;
        moved.last_mut().unwrap().2 = true;
      }
      Ok(())
    })();
    if let Err(error) = result {
      let mut failed = false;
      for (relative, previous, installed) in
        moved.into_iter().rev()
      {
        let to = self.root.join(relative);
        let restored = (|| -> Result<()> {
          if installed {
            rename(&to, &stage.path().join(relative))?;
          }
          if let Some(saved) = previous {
            rename(&saved, &to)?;
          }
          Ok(())
        })();
        failed |= restored.is_err();
      }
      if failed {
        let _ = stage.keep();
        return Err(error.context(crate::RollbackFailed));
      }
      return Err(error.context("Publish compile artifacts"));
    }
    plan.finish()
  }
}

fn validate_tree(path: &Path, replacing: bool) -> Result<()> {
  check_path(path)?;
  // Existing worktrees may already have nested deployments or draft TOML
  // files. Refuse publication before moving any previous artifact.
  if replacing {
    ensure!(
      ![
        "etc/sousarc",
        "usr/share/sousarc",
        "var/lib/sousarc",
        "sousarc-bundle.json",
        "database.env",
        MARKER
      ]
      .into_iter()
      .any(|suffix| path.ends_with(suffix))
        && !path.extension().is_some_and(|extension| {
          ["toml", "pem", "key"].into_iter().any(|protected| {
            extension.eq_ignore_ascii_case(protected)
          })
        }),
      "置換対象に配備または設定が含まれています。別の出力先を選択してください。"
    );
  }
  let file_type = path.symlink_metadata()?.file_type();
  if file_type.is_dir() {
    for entry in fs::read_dir(path)? {
      validate_tree(&entry?.path(), replacing)?;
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

#[cfg(test)]
mod tests {
  use super::*;
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  #[test]
  fn keep_nested_installations_and_settings_on_rebuild()
  -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path().join("artifacts");
    let output = Output::open(temp.path(), &root)?;
    let paths = [PathBuf::from("wasm"), PathBuf::from("tests")];
    let first = root.join("wasm/previous");
    fs::create_dir_all(first.parent().unwrap())?;
    fs::write(&first, "before")?;
    for sensitive in [
      "etc/sousarc/authority/authority-server.toml",
      "usr/share/sousarc/info/build-info-web.json",
      "var/lib/sousarc/authority/db/example",
      "content-server.toml",
      "existing.TOML",
      "tls/authority.key",
      "client.pem",
      "database.env",
      "sousarc-bundle.json",
      MARKER,
    ] {
      let path = root.join("tests/nested").join(sensitive);
      assert!(outside_build_output(&path).is_err());
      assert!(Output::open(temp.path(), &path).is_err());
      fs::create_dir_all(path.parent().unwrap())?;
      fs::write(&path, "preserved")?;
      output.check_replacements(&BuildArgs::default())?;
      assert!(
        output
          .check_replacements(&BuildArgs {
            resources: vec![Resource::Tests],
            ..Default::default()
          })
          .is_err()
      );
      let stage = output.stage()?;
      for name in &paths {
        fs::create_dir_all(stage.path().join(name))?;
      }
      assert!(output.publish(stage, &paths).is_err());
      assert_eq!(fs::read_to_string(&path)?, "preserved");
      assert_eq!(fs::read_to_string(&first)?, "before");
      fs::remove_dir_all(root.join("tests/nested"))?;
    }
    Ok(())
  }

  #[test]
  fn one_failed_restore_does_not_prevent_other_restores()
  -> Result<()> {
    let _choice = sousarc_installer::conflict::select(
      sousarc_installer::conflict::Choice::Overwrite,
    );
    let temp = tempfile::tempdir()?;
    let root = temp.path().join("artifacts");
    let output = Output::open(temp.path(), &root)?;
    let stage = output.stage()?;
    let backup = stage.path().join("previous");
    let files =
      [PathBuf::from("authority"), PathBuf::from("content")];
    for file in &files {
      fs::write(root.join(file), "old")?;
      fs::write(stage.path().join(file), "new")?;
    }
    let error = output
      .publish_with(stage, &files, |from, to| {
        if to == root.join("content") {
          return Err(std::io::Error::other(
            "simulated publication and recovery errors",
          ));
        }
        fs::rename(from, to)
      })
      .unwrap_err();
    assert!(error.is::<crate::RollbackFailed>());
    let diagnostic =
      sousarc_installer::diagnostic::Diagnostic::new(
        sousarc_installer::diagnostic::Stage::Build,
        &error,
      )
      .to_string();
    assert!(diagnostic.contains("再実行を停止"));
    assert!(!diagnostic.contains("simulated"));
    assert!(
      !diagnostic
        .contains(backup.parent().unwrap().to_str().unwrap())
    );
    assert_eq!(
      fs::read_to_string(root.join("authority"))?,
      "old"
    );
    assert_eq!(
      fs::read_to_string(backup.join("content"))?,
      "old"
    );
    Ok(())
  }
}
