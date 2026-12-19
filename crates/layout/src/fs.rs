use anyhow::{Context, Result, bail, ensure};
use std::{
  io::ErrorKind,
  path::{self, Component, Path, PathBuf},
};

/// Reject links, including dangling links, in a managed path. Callers that
/// create a file also use create_new or stage under an owned directory.
pub fn check_path(path: &Path) -> Result<()> {
  let mut seen = PathBuf::new();
  for component in path.components() {
    ensure!(
      !matches!(component, Component::ParentDir),
      "管理パスに .. は使えません {}",
      path.display()
    );
    seen.push(component);
    if !matches!(component, Component::Normal(_)) {
      continue;
    }
    match seen.symlink_metadata() {
      Ok(meta) => {
        ensure!(
          !meta.is_symlink(),
          "シンボリックリンクは使用できません {}",
          seen.display()
        );
        #[cfg(windows)]
        {
          use std::os::windows::fs::MetadataExt;
          ensure!(
            meta.file_attributes() & 0x400 == 0,
            "再解析ポイントは使用できません {}",
            seen.display()
          );
        }
      }
      Err(error) if error.kind() == ErrorKind::NotFound => {}
      Err(error) => bail!(
        "パスを検査できません {} ({error})",
        seen.display()
      ),
    }
  }
  Ok(())
}

pub fn absolute_root(root: &Path) -> Result<PathBuf> {
  ensure!(
    !root.as_os_str().is_empty(),
    "ルートディレクトリが空です。"
  );
  let absolute = path::absolute(root)
    .context("ルートディレクトリを絶対パスにできません。")?;
  check_path(&absolute)?;
  Ok(absolute)
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn unsafe_roots() {
    assert!(absolute_root(Path::new("")).is_err());
    assert!(
      absolute_root(Path::new("missing/../etc")).is_err()
    );
    #[cfg(unix)]
    {
      let dir = tempfile::tempdir().unwrap();
      let link = dir.path().join("dangling");
      std::os::unix::fs::symlink("missing", &link).unwrap();
      assert!(check_path(&link.join("child")).is_err());
    }
  }
}
