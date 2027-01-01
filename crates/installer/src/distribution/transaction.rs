use crate::{
  RollbackFailed, parent, permissions::Policy,
  settings::Revision, staging,
};
use anyhow::{Context, Result, ensure};
use sousarc_layout::check_path;
use sousarc_layout::{Layout, Role};
use std::{
  collections::BTreeSet,
  fs, io,
  path::{Path, PathBuf},
};
use tempfile::TempDir;

pub(super) struct Entry {
  pub relative: PathBuf,
  pub replace: bool,
}

/// Copy a regular tree, rejecting links at every level. The caller owns the
/// destination and never overlays it on an existing tree.
pub(super) fn copy(source: &Path, dest: &Path) -> Result<()> {
  check_path(source)?;
  let meta = source.symlink_metadata()?;
  fs::create_dir_all(parent(dest))?;
  if meta.is_dir() {
    staging::copy_tree(source, dest)
  } else {
    ensure!(
      meta.is_file(),
      "通常ファイルが必要です {}",
      source.display()
    );
    fs::copy(source, dest)
      .with_context(|| format!("Copy {}", source.display()))?;
    Ok(())
  }
}

pub(super) fn walk(
  path: &Path,
  f: &impl Fn(&Path) -> Result<()>,
) -> Result<()> {
  let kind = path.symlink_metadata()?.file_type();
  ensure!(
    kind.is_file() || kind.is_dir(),
    "不正なファイル形式 {}",
    path.display()
  );
  if kind.is_dir() {
    for entry in fs::read_dir(path)? {
      walk(&entry?.path(), f)?;
    }
  }
  f(path)
}

/// The only directories made read-only by packaging are the private-key
/// directories. Restore owner write access *inside temporary trees only*.
pub(super) struct Scratch(pub TempDir);

impl Scratch {
  pub fn path(&self) -> &Path {
    self.0.path()
  }
}

impl Drop for Scratch {
  fn drop(&mut self) {
    #[cfg(unix)]
    {
      use std::os::unix::fs::PermissionsExt;
      let root = self.path();
      let keys = Layout::new(root, Role::Authority).keys();
      for dir in [
        keys.join("private"),
        keys.join("authority/private"),
        keys.join("content/private"),
      ] {
        if check_path(&dir).is_ok() && dir.is_dir() {
          let _ = fs::set_permissions(
            dir,
            fs::Permissions::from_mode(0o700),
          );
        }
      }
    }
  }
}

// A prepared item is on the destination filesystem, even when /usr, /etc
// and /var are independent mounts. Never rename a shared OS directory.
struct Change {
  dest: PathBuf,
  new: PathBuf,
  temp: Scratch,
  replace: bool,
  runtime: bool,
  saved: Option<PathBuf>,
  installed: bool,
}

impl Change {
  fn prepare(
    root: &Path,
    stage: &Path,
    entry: &Entry,
    policy: &Policy,
  ) -> Result<Self> {
    let dest = root.join(&entry.relative);
    let temp = Scratch(staging::stage_in(parent(&dest))?);
    let new = temp.path().join(&entry.relative);
    staging::recovery_record(temp.path(), &dest)?;
    copy(&stage.join(&entry.relative), &new)?;
    walk(&new, &|path| policy.apply(temp.path(), path))?;
    let runtime = Role::ALL.iter().any(|&role| {
      let layout = Layout::new("", role);
      entry.relative == layout.data()
        || entry.relative == layout.log()
    });
    Ok(Self {
      dest,
      new,
      temp,
      replace: entry.replace,
      runtime,
      saved: None,
      installed: false,
    })
  }

  fn install(
    &mut self,
    plan: &mut crate::conflict::Plan,
  ) -> Result<()> {
    check_path(&self.dest)?;
    if plan.check(&self.dest)? {
      ensure!(
        self.replace,
        "既存の配置を上書きできません {}",
        self.dest.display()
      );
      let old = self.dest.symlink_metadata()?;
      let new = self.new.symlink_metadata()?;
      ensure!(
        (old.is_file() && new.is_file())
          || (old.is_dir() && new.is_dir()),
        "ファイル形式の不一致 {}",
        self.dest.display()
      );
      let previous = plan.previous(
        &self.dest,
        self.temp.path().join("previous"),
      )?;
      fs::rename(&self.dest, &previous)?;
      self.saved = Some(previous);
    }
    // An operator may install a key between the existence check and
    // publication. Linking a new regular file never replaces a late arrival.
    if self.new.is_file() {
      fs::hard_link(&self.new, &self.dest)?;
      self.installed = true;
      fs::remove_file(&self.new)?;
      return Ok(());
    }
    fs::rename(&self.new, &self.dest)?;
    self.installed = true;
    Ok(())
  }

  fn restore(&self) -> io::Result<()> {
    if self.installed {
      // Newly published runtime directories start empty. Preserve a
      // writer's files in place even if post-publication checks fail.
      if self.runtime {
        walk(&self.dest, &|path| {
          ensure!(
            path.symlink_metadata()?.is_dir(),
            "実行時データを保護しました。"
          );
          Ok(())
        })
        .map_err(io::Error::other)?;
      }
      if self.new.try_exists()? {
        // The original link in the private staging area could not be removed.
        fs::remove_file(&self.dest)?;
      } else {
        fs::rename(&self.dest, &self.new)?;
      }
    }
    if let Some(previous) = &self.saved {
      if self.dest.symlink_metadata().is_ok() {
        return Err(io::ErrorKind::AlreadyExists.into());
      }
      fs::rename(previous, &self.dest)?;
    }
    Ok(())
  }
}

fn make_parents(
  root: &Path,
  dir: &Path,
  policy: &Policy,
  created: &mut Vec<PathBuf>,
) -> Result<()> {
  check_path(dir)?;
  let mut path = root.to_owned();
  for part in dir.strip_prefix(root)?.components() {
    path.push(part);
    if path.try_exists()? {
      ensure!(
        path.is_dir(),
        "ディレクトリが必要です {}",
        path.display()
      );
      #[cfg(unix)]
      if root == Path::new("/") {
        use std::os::unix::fs::MetadataExt;
        let meta = path.symlink_metadata()?;
        ensure!(
          meta.uid() == 0 && meta.mode() & 0o022 == 0,
          "安全でない既存の配置先 {}",
          path.display()
        );
      }
    } else {
      crate::staging::create_private_dir(&path)?;
      created.push(path.clone());
      policy.apply(root, &path)?;
    }
  }
  Ok(())
}

pub(super) fn publish(
  root: &Path,
  stage: &Path,
  entries: &[Entry],
  policy: &Policy,
  revisions: &[Revision],
  mut plan: crate::conflict::Plan,
  validate: impl FnOnce() -> Result<()>,
) -> Result<()> {
  let mut paths = BTreeSet::new();
  for entry in entries {
    ensure!(
      paths.insert(&entry.relative),
      "配置項目が重複しています {}",
      entry.relative.display()
    );
  }
  let mut created = Vec::new();
  let mut changes = Vec::new();
  let result = (|| -> Result<()> {
    for entry in entries {
      let dest = root.join(&entry.relative);
      make_parents(root, parent(&dest), policy, &mut created)?;
      changes.push(
        Change::prepare(root, stage, entry, policy)
          .with_context(|| {
            format!("配備準備 {}", dest.display())
          })?,
      );
    }
    // Preparing the destination-side copies can take time. Check all
    // snapshots again before the first publication, including settings
    // that do not need a new file.
    for revision in revisions {
      revision.source.check_current()?;
    }
    for change in &mut changes {
      if let Some(revision) =
        revisions.iter().find(|r| r.source.path == change.dest)
      {
        revision.source.check_current()?;
      }
      change.install(&mut plan).with_context(|| {
        format!("配置 {}", change.dest.display())
      })?;
    }
    for revision in revisions.iter().filter(|r| !r.changed()) {
      revision.source.check_current()?;
    }
    validate()
  })();
  let Err(error) = result else {
    return plan.finish();
  };
  let mut failed = false;
  for mut change in changes.into_iter().rev() {
    if change.restore().is_err() {
      failed = true;
      change.temp.0.disable_cleanup(true);
    }
  }
  for path in created.iter().rev() {
    failed |= fs::remove_dir(path).is_err();
  }
  if failed {
    return Err(error.context(RollbackFailed));
  }
  Err(error)
}

#[cfg(test)]
mod tests {
  fn approved(
    root: &Path,
    entries: &[Entry],
  ) -> Result<crate::conflict::Plan> {
    let _choice = crate::conflict::select(
      crate::conflict::Choice::Overwrite,
    );
    crate::conflict::Plan::review(
      entries.iter().map(|e| root.join(&e.relative)),
    )
  }
  use super::*;
  use anyhow::bail;
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  #[test]
  fn failure_after_publication_restores_files_and_removes_new_entries()
  -> Result<()> {
    let root = tempfile::tempdir()?;
    let stage = tempfile::tempdir()?;
    let policy = Policy::new(false, &Role::ALL)?;
    let auth = Layout::new("", Role::Authority);
    let content = Layout::new("", Role::Content);
    let items = [
      auth.executable(),
      content.executable(),
      content.frontend(),
      content.manifest(),
    ];
    for item in &items {
      fs::create_dir_all(stage.path().join(parent(item)))?;
      if item == &content.frontend() {
        fs::create_dir(stage.path().join(item))?;
        fs::write(
          stage.path().join(item).join("index.html"),
          "new",
        )?;
      } else {
        fs::write(stage.path().join(item), "new")?;
      }
    }
    fs::create_dir_all(root.path().join(auth.bin()))?;
    fs::write(root.path().join(auth.executable()), "old")?;
    fs::create_dir_all(root.path().join(content.frontend()))?;
    let previous =
      root.path().join(content.frontend()).join("old.js");
    fs::write(&previous, "old")?;
    let entries = items.map(|relative| Entry {
      relative,
      replace: true,
    });
    let error = publish(
      root.path(),
      stage.path(),
      &entries,
      &policy,
      &[],
      approved(root.path(), &entries)?,
      || {
        assert!(
          root.path().join(content.executable()).is_file()
        );
        bail!("bad verification")
      },
    )
    .unwrap_err();
    assert!(error.to_string().contains("bad verification"));
    assert_eq!(
      fs::read(root.path().join(auth.executable()))?,
      b"old"
    );
    assert_eq!(fs::read(previous)?, b"old");
    assert!(!root.path().join(content.executable()).exists());
    assert!(!root.path().join(auth.info()).exists());
    Ok(())
  }

  #[cfg(unix)]
  #[test]
  fn failed_restore_keeps_a_private_record_without_replaying_the_location()
  -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir()?;
    let stage = tempfile::tempdir()?;
    let policy = Policy::new(false, &Role::ALL)?;
    let path = Layout::new("", Role::Authority).executable();
    let destination = root.path().join(&path);
    fs::create_dir_all(parent(&destination))?;
    fs::create_dir_all(parent(&stage.path().join(&path)))?;
    fs::write(&destination, b"old")?;
    fs::write(stage.path().join(&path), b"new")?;
    let error = publish(
      root.path(),
      stage.path(),
      &[Entry {
        relative: path,
        replace: true,
      }],
      &policy,
      &[],
      {
        let _choice = crate::conflict::select(
          crate::conflict::Choice::Overwrite,
        );
        crate::conflict::Plan::files(std::slice::from_ref(
          &destination,
        ))?
      },
      || {
        fs::remove_file(&destination)?;
        bail!("PrivateValue")
      },
    )
    .unwrap_err();
    assert!(error.is::<RollbackFailed>());
    let text = crate::diagnostic::Diagnostic::new(
      crate::diagnostic::Stage::Update,
      &error,
    )
    .to_string();
    assert!(text.contains("再実行を停止"));
    assert!(
      !text.contains("PrivateValue")
        && !text.contains(root.path().to_str().unwrap())
    );
    let saved = fs::read_dir(parent(&destination))?
      .filter_map(|entry| entry.ok())
      .find(|entry| entry.path().join("recovery.json").exists())
      .unwrap()
      .path();
    assert_eq!(
      saved.metadata()?.permissions().mode() & 0o777,
      0o700
    );
    let record = saved.join("recovery.json");
    assert_eq!(
      record.metadata()?.permissions().mode() & 0o777,
      0o600
    );
    let data: serde_json::Value =
      serde_json::from_slice(&fs::read(record)?)?;
    assert!(
      data["destination"]
        == destination.to_string_lossy().as_ref()
    );
    assert!(fs::read(saved.join("previous"))? == b"old");
    Ok(())
  }

  #[test]
  fn rollback_preserves_new_runtime_files_and_restores_the_viewer()
  -> Result<()> {
    use sousarc_layout::LogsPaths;
    let root = tempfile::tempdir()?;
    let stage = tempfile::tempdir()?;
    let policy = Policy::new(false, &Role::ALL)?;
    let layout = Layout::new("", Role::Authority);
    let runtime =
      [layout.db(), layout.log(), layout.log_keys().unwrap()];
    for dir in &runtime {
      fs::create_dir_all(stage.path().join(dir))?;
    }
    let mut entries = vec![
      Entry {
        relative: layout.data(),
        replace: false,
      },
      Entry {
        relative: layout.log(),
        replace: false,
      },
    ];
    let viewer = LogsPaths::managed(Path::new(""));
    for path in &viewer {
      fs::create_dir_all(stage.path().join(parent(path)))?;
      fs::File::create(stage.path().join(path))?;
      entries.push(Entry {
        relative: path.clone(),
        replace: false,
      });
    }
    let error = publish(
      root.path(),
      stage.path(),
      &entries,
      &policy,
      &[],
      approved(root.path(), &entries)?,
      || {
        for dir in &runtime {
          fs::File::create(
            root.path().join(dir).join("existing"),
          )?;
        }
        bail!("verification failure")
      },
    )
    .unwrap_err();
    assert!(error.is::<RollbackFailed>());
    for dir in runtime {
      assert!(root.path().join(dir).join("existing").is_file());
    }
    assert!(
      viewer
        .iter()
        .all(|item| !root.path().join(item).exists())
    );
    Ok(())
  }
}
