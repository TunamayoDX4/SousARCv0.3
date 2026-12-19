use crate::{absolute_root, check_path};
use anyhow::{Context, Result, ensure};
use std::{
  fs::{self, File, Metadata, OpenOptions},
  io::{ErrorKind, Write},
  path::Path,
};

fn metadata(path: &Path) -> Result<Option<Metadata>> {
  check_path(path)?;
  match path.symlink_metadata() {
    Ok(meta) => Ok(Some(meta)),
    Err(error) if error.kind() == ErrorKind::NotFound => {
      Ok(None)
    }
    Err(error) => Err(error).with_context(|| {
      format!("パスを検査できません {}", path.display())
    }),
  }
}

pub(super) fn is_file(path: &Path) -> Result<bool> {
  let Some(meta) = metadata(path)? else {
    return Ok(false);
  };
  ensure!(
    meta.is_file(),
    "通常ファイルが必要です {}",
    path.display()
  );
  #[cfg(unix)]
  {
    use std::os::unix::fs::MetadataExt;
    ensure!(
      meta.nlink() == 1,
      "ハードリンクは使用できません {}",
      path.display()
    );
  }
  Ok(true)
}

pub(super) fn is_dir(path: &Path) -> Result<bool> {
  let Some(meta) = metadata(path)? else {
    return Ok(false);
  };
  ensure!(
    meta.is_dir(),
    "ディレクトリが必要です {}",
    path.display()
  );
  Ok(true)
}

pub(super) fn check_roots(
  existing: &Path,
  stage: &Path,
) -> Result<()> {
  ensure!(
    absolute_root(existing)? != absolute_root(stage)?,
    "配備先と一時ルートは別のディレクトリが必要です。"
  );
  is_dir(existing)?;
  ensure!(is_dir(stage)?, "一時ルートがありません。");
  Ok(())
}

pub(super) fn require_file(path: &Path) -> Result<()> {
  ensure!(
    is_file(path)?,
    "ファイルがありません {}",
    path.display()
  );
  Ok(())
}

pub(super) fn open(path: &Path) -> Result<File> {
  require_file(path)?;
  File::open(path).with_context(|| {
    format!("ファイルを読めません {}", path.display())
  })
}

// These files are read before their contents can be authenticated.
pub(crate) fn read_limited(
  path: &Path,
  limit: u64,
) -> Result<Vec<u8>> {
  use std::io::Read;
  let mut bytes = Vec::new();
  open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
  ensure!(
    bytes.len() as u64 <= limit,
    "配備情報のサイズが上限を超えています {}",
    path.display()
  );
  Ok(bytes)
}

pub(super) fn read(path: &Path) -> Result<Vec<u8>> {
  read_limited(path, 64 * 1024)
}

pub(super) fn write_new(
  path: &Path,
  bytes: &[u8],
  mode: u32,
) -> Result<()> {
  check_path(path)?;
  let parent =
    path.parent().context("親ディレクトリがありません。")?;
  fs::create_dir_all(parent)?;
  // The private directory remains writable for staging and subsequent
  // installation. The installer applies the final 0500 directory mode.
  #[cfg(unix)]
  if mode == 0o400 {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(
      parent,
      fs::Permissions::from_mode(0o700),
    )?;
  }
  check_path(path)?;

  let mut options = OpenOptions::new();
  options.write(true).create_new(true);
  #[cfg(unix)]
  {
    use std::os::unix::fs::OpenOptionsExt;
    options.mode(mode);
  }
  #[cfg(not(unix))]
  let _ = mode;
  let mut file = options.open(path).with_context(|| {
    format!("ファイルを新規作成できません {}", path.display())
  })?;
  file.write_all(bytes)?;
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    file.set_permissions(fs::Permissions::from_mode(mode))?;
  }
  Ok(())
}
