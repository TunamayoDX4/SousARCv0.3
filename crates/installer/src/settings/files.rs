//! Read and commit standalone TOML files. Deployments use their own
//! publication transaction, but compare the same source snapshots.
use super::{Revision, Source};
use crate::{RollbackFailed, config, display, parent, staging};
use anyhow::{Context, Result, bail, ensure};
use sousarc_layout::{Layout, Role, absolute_root};
use std::{
  fs::{self, File},
  io::Write,
  path::{Path, PathBuf},
};
use tempfile::{NamedTempFile, TempDir};

fn read(path: &Path) -> Result<Option<String>> {
  if !config::regular_file_exists(path)? {
    return Ok(None);
  }
  let file = File::open(path).with_context(|| {
    format!("設定を開けません {}", display::path(path))
  })?;
  let metadata = file.metadata()?;
  ensure!(metadata.is_file(), "通常の設定ファイルが必要です。");
  #[cfg(unix)]
  {
    use std::os::unix::fs::MetadataExt;
    ensure!(
      metadata.nlink() == 1,
      "ハードリンクは使用できません {}",
      display::path(path)
    );
  }
  std::io::read_to_string(file)
    .map(Some)
    .with_context(|| {
      format!(
        "UTF-8 の設定を読めません {}",
        display::path(path)
      )
    })
}

impl Source {
  pub(crate) fn at_root(
    root: &Path,
    role: Role,
  ) -> Result<Self> {
    let path = Layout::new(root, role).config();
    Ok(Self {
      role,
      original: read(&path)?,
      path,
    })
  }

  pub(crate) fn check_current(&self) -> Result<()> {
    ensure!(
      read(&self.path)? == self.original,
      "編集中に設定が変更されました。再読み込みしてください {}",
      display::path(&self.path)
    );
    Ok(())
  }
}

fn config_path(base: &Path, role: Role, flat: bool) -> PathBuf {
  let path = Layout::new(base, role).config();
  if flat {
    base.join(
      path.file_name().expect("layout has a TOML filename"),
    )
  } else {
    path
  }
}

pub(super) fn create(
  base: &Path,
  flat: bool,
  roles: &[Role],
) -> Result<Vec<Source>> {
  let root = absolute_root(base)?;
  crate::staging::outside_build_output(&root)?;
  ensure!(
    root.parent().is_some(),
    "設定の新規作成先に / は使用できません。"
  );
  roles
    .iter()
    .map(|&role| {
      let path = config_path(&root, role, flat);
      let original = read(&path)?;
      Ok(Source {
        role,
        path,
        original,
      })
    })
    .collect()
}

fn detect_role(
  path: &Path,
  text: &str,
  role: Option<Role>,
) -> Result<Role> {
  let named = Role::ALL.into_iter().find(|&r| {
    path.file_name() == Layout::new("", r).config().file_name()
  });
  if let Some(named) = named {
    ensure!(
      role.is_none_or(|r| r == named),
      "指定とファイル名のサーバー種別が異なります。"
    );
    return Ok(named);
  }
  if let Some(role) = role {
    return Ok(role);
  }
  // A Content file also has [authority] for shared limits.
  if let Ok(table) = text.parse::<toml::Table>() {
    let content = table.contains_key("content");
    let authority = table.contains_key("storage")
      || table.contains_key("auth")
      || table
        .get("authority")
        .and_then(|a| a.get("listen"))
        .is_some();
    match (authority, content) {
      (false, true) => return Ok(Role::Content),
      (true, false) => return Ok(Role::Authority),
      _ => {}
    }
  }
  bail!(
    "サーバー種別を判定できません。--role authority または --role content を指定してください。"
  )
}

pub(crate) fn existing(
  path: &Path,
  role: Option<Role>,
) -> Result<Vec<Source>> {
  let path = absolute_root(path)?;
  if path.is_dir() {
    // These are exactly the two layouts offered by config create.
    // Never merge a deployment and a separate set of drafts.
    let mut files = Vec::new();
    for flat in [false, true] {
      let mut batch = Vec::new();
      for r in Role::ALL {
        if role.is_some_and(|role| role != r) {
          continue;
        }
        let file = config_path(&path, r, flat);
        if let Some(text) = read(&file)? {
          batch.push(Source {
            role: r,
            path: file,
            original: Some(text),
          });
        }
      }
      if !batch.is_empty() {
        ensure!(
          files.is_empty(),
          crate::diagnostic::Cause::AmbiguousSettings
        );
        files = batch;
      }
    }
    ensure!(
      !files.is_empty(),
      "指定したディレクトリに対象の設定がありません {}",
      display::path(&path)
    );
    Ok(files)
  } else {
    let text = read(&path)?.with_context(|| {
      format!("設定がありません {}", display::path(&path))
    })?;
    let role = detect_role(&path, &text, role)?;
    Ok(vec![Source {
      role,
      path,
      original: Some(text),
    }])
  }
}

/// Use a private staging directory on the destination filesystem.
/// Preserve the previous inode until every selected role is installed.
struct Staged<'a> {
  change: &'a Revision,
  dir: TempDir,
  temp: Option<NamedTempFile>,
  previous: PathBuf,
}

impl<'a> Staged<'a> {
  fn prepare(
    change: &'a Revision,
    created: &mut Vec<PathBuf>,
  ) -> Result<Self> {
    let dest = &change.source.path;
    config::create_dirs(parent(dest), created)?;
    let dir = staging::stage_in(parent(dest))?;
    staging::recovery_record(dir.path(), dest)?;
    let mut temp = NamedTempFile::new_in(dir.path())?;
    temp.write_all(change.text.as_bytes())?;
    if change.source.original.is_some() {
      let old = dest.symlink_metadata()?;
      ensure!(old.is_file(), "通常の設定ファイルが必要です。");
      #[cfg(unix)]
      {
        use nix::unistd::{Gid, Uid, fchown};
        use std::os::unix::fs::MetadataExt;
        let new = temp.as_file().metadata()?;
        if old.uid() != new.uid() || old.gid() != new.gid() {
          fchown(
            temp.as_file(),
            Some(Uid::from_raw(old.uid())),
            Some(Gid::from_raw(old.gid())),
          )?;
        }
      }
      temp.as_file().set_permissions(old.permissions())?;
    } else {
      #[cfg(unix)]
      {
        use std::os::unix::fs::PermissionsExt;
        temp
          .as_file()
          .set_permissions(fs::Permissions::from_mode(0o640))?;
      }
    }
    temp.as_file().sync_all()?;
    Ok(Self {
      change,
      previous: dir.path().join("previous"),
      dir,
      temp: Some(temp),
    })
  }

  fn install(&mut self) -> Result<()> {
    let src = &self.change.source;
    src.check_current()?;
    let temp =
      self.temp.take().context("設定は既に配置済みです。")?;
    if src.original.is_some() {
      fs::hard_link(&src.path, &self.previous)?;
      if let Err(error) = temp.persist(&src.path) {
        // A permanent backup must not leave a second link to the live TOML.
        fs::remove_file(&self.previous)
          .context(RollbackFailed)?;
        return Err(error.into());
      }
    } else {
      temp.persist_noclobber(&src.path)?;
    }
    Ok(())
  }

  fn restore(&self) -> Result<()> {
    let src = &self.change.source;
    ensure!(
      read(&src.path)?.as_ref() == Some(&self.change.text),
      "配置直後に設定が変更されました。"
    );
    if src.original.is_some() {
      fs::rename(&self.previous, &src.path)?;
    } else {
      fs::remove_file(&src.path)?;
    }
    Ok(())
  }
}

#[cfg(test)]
pub(super) fn save(files: &[Revision]) -> Result<()> {
  commit(files, false, || Ok(()))
}

pub(super) fn commit(
  files: &[Revision],
  create: bool,
  check: impl FnOnce() -> Result<()>,
) -> Result<()> {
  let mut plan = crate::conflict::Plan::files(
    &files
      .iter()
      .filter(|f| create || f.changed())
      .map(|f| f.source.path.clone())
      .collect::<Vec<_>>(),
  )?;
  let mut dirs = Vec::new();
  let mut staged = Vec::new();
  let mut installed = 0;
  let result = (|| -> Result<()> {
    for file in files {
      file.source.check_current()?;
      if create || file.changed() {
        staged.push(Staged::prepare(file, &mut dirs)?);
      }
    }
    for change in &mut staged {
      let dest = &change.change.source.path;
      if plan.check(dest)? {
        change.previous =
          plan.previous(dest, change.previous.clone())?;
      }
      change.install().with_context(|| {
        format!(
          "設定を保存できません {}",
          display::path(&change.change.source.path)
        )
      })?;
      installed += 1;
    }
    check()
  })();
  let Err(error) = result else {
    return plan.finish();
  };
  let mut failed = false;
  for file in staged[..installed].iter_mut().rev() {
    if file.restore().is_err() {
      failed = true;
      file.dir.disable_cleanup(true);
    }
  }
  drop(staged);
  for path in dirs.iter().rev() {
    failed |= fs::remove_dir(path).is_err();
  }
  if failed {
    return Err(error.context(RollbackFailed));
  }
  Err(error)
}

#[cfg(test)]
mod tests {
  use super::*;
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  fn changes(
    sources: Vec<Source>,
    text: &str,
  ) -> Vec<Revision> {
    sources
      .into_iter()
      .map(|source| Revision {
        source,
        text: text.to_owned(),
      })
      .collect()
  }

  #[test]
  fn both_paths_conflicts_and_restoration() -> Result<()> {
    let _choice = crate::conflict::select(
      crate::conflict::Choice::Overwrite,
    );
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("root");
    let new =
      changes(create(&root, false, &Role::ALL)?, "initial");
    assert!(
      commit(&new, false, || bail!("test failure")).is_err()
    );
    assert!(!root.exists());
    save(&new)?;
    assert!(
      create(&root, false, &Role::ALL)?
        .iter()
        .all(|s| s.original.is_some())
    );
    let files = existing(&root, None)?;
    assert_eq!(files.len(), 2);
    let first = files[0].path.clone();
    let second = files[1].path.clone();
    let pair = changes(files, "next");
    assert!(
      commit(&pair, false, || bail!("test failure")).is_err()
    );
    assert_eq!(fs::read_to_string(&first)?, "initial");
    assert_eq!(fs::read_to_string(&second)?, "initial");
    fs::write(&second, "concurrent change")?;
    assert!(save(&pair).is_err());
    assert_eq!(fs::read_to_string(&first)?, "initial");
    assert_eq!(
      fs::read_to_string(&second)?,
      "concurrent change"
    );
    let flat = tmp.path().join("flat");
    save(&changes(
      create(&flat, true, &[Role::Content])?,
      "flat",
    ))?;
    assert_eq!(
      fs::read_to_string(flat.join("content-server.toml"))?,
      "flat"
    );
    assert!(!flat.join("etc").exists());
    Ok(())
  }

  #[test]
  fn failed_public_url_save_restores_both_original_files()
  -> Result<()> {
    let _choice = crate::conflict::select(
      crate::conflict::Choice::Overwrite,
    );
    use crate::settings::{
      Form, Tab, draft::Draft, operations,
    };
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let initial =
      Draft::new(create(root, false, &Role::ALL)?)?.review()?;
    save(&initial.files)?;
    let mut draft = Draft::new(existing(root, None)?)?;
    draft.set(
      Tab::Role(Role::Content),
      "content.public_url",
      "https://localhost:8443/apps/arc/",
    )?;
    let review = draft.review()?;
    operations::validate(&review.files)?;
    let error = commit(&review.files, false, || {
      for revision in &review.files {
        assert!(revision.changed());
        assert_eq!(
          fs::read_to_string(&revision.source.path)?,
          revision.text
        );
      }
      bail!("simulated publication failure")
    })
    .unwrap_err();
    assert!(
      error.to_string() == "simulated publication failure"
    );
    for file in &initial.files {
      assert_eq!(
        fs::read_to_string(&file.source.path)?,
        file.text
      );
    }
    Ok(())
  }

  #[test]
  fn single_file_detection_distinguishes_shared_limits()
  -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let file = tmp.path().join("custom.toml");
    fs::write(
      &file,
      "[content]\n[authority]\nmax_document_bytes=123",
    )?;
    assert_eq!(existing(&file, None)?[0].role, Role::Content);
    fs::write(&file, "[auth]\n[authority]")?;
    assert_eq!(existing(&file, None)?[0].role, Role::Authority);
    fs::write(&file, "[unrelated]")?;
    assert!(existing(&file, None).is_err());
    Ok(())
  }

  #[cfg(unix)]
  #[test]
  fn edit_preserves_permissions_and_refuses_links() -> Result<()>
  {
    let _choice = crate::conflict::select(
      crate::conflict::Choice::Overwrite,
    );
    use std::os::unix::fs::{
      MetadataExt, PermissionsExt, symlink,
    };
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("authority-server.toml");
    fs::write(&path, "file")?;
    fs::set_permissions(
      &path,
      fs::Permissions::from_mode(0o600),
    )?;
    let owner = path.metadata()?.uid();
    let files = changes(existing(&path, None)?, "next");
    save(&files)?;
    assert_eq!(path.metadata()?.mode() & 0o777, 0o600);
    assert_eq!(path.metadata()?.uid(), owner);
    let link = tmp.path().join("linked");
    symlink(&path, &link)?;
    assert!(existing(&link, None).is_err());
    fs::remove_file(&link)?;
    fs::hard_link(&path, &link)?;
    assert!(existing(&link, None).is_err());
    Ok(())
  }
}
