//! The administrator imports files as data. No code from a prepared tree
//! is run with install privileges, including for build-info inspection.
use crate::build;
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sousarc_layout::{
  BuildInfo, Layout, Mode, Role, check_path,
};
use std::{
  collections::BTreeMap,
  fs::{self, File},
  io::{self, Read, Write},
  path::{Component, Path},
};

const INDEX: &str = "sousarc-bundle.json";
const MAX_INDEX_SIZE: u64 = 16 * 1024 * 1024;
const BUFFER: usize = 128 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
  version: u32,
  roles: Vec<Role>,
  files: BTreeMap<String, String>,
}

fn copy_hash(
  mut file: File,
  mut output: impl Write,
) -> Result<String> {
  let mut hasher = Sha256::new();
  let mut buf = vec![0; BUFFER];
  loop {
    let count = file.read(&mut buf)?;
    if count == 0 {
      break;
    }
    output.write_all(&buf[..count])?;
    hasher.update(&buf[..count]);
  }
  Ok(format!("{:x}", hasher.finalize()))
}

/// Metadata search is a consistency check, not a trust decision. Verification
/// at service startup also compares the actual compiled constant byte for byte.
pub(super) fn check_embedded(layout: &Layout) -> Result<()> {
  let bytes = BuildInfo::read_bytes(&layout.build_info())?;
  ensure!(!bytes.is_empty(), "empty build-info");
  let finder = memchr::memmem::Finder::new(&bytes);
  let mut file = File::open(layout.executable())?;
  let mut data = vec![0; BUFFER + bytes.len()];
  let mut overlap = 0;
  loop {
    let count = file.read(&mut data[overlap..])?;
    ensure!(
      count != 0,
      "{} に対応するビルド情報が見つかりません。",
      layout.executable().display()
    );
    let end = overlap + count;
    if finder.find(&data[..end]).is_some() {
      return Ok(());
    }
    overlap = end.min(bytes.len() - 1);
    data.copy_within(end - overlap..end, 0);
  }
}

fn add_files(
  index: &mut Index,
  root: &Path,
  dir: &Path,
) -> Result<()> {
  for entry in fs::read_dir(dir)? {
    let entry = entry?;
    let path = entry.path();
    let kind = entry.file_type()?;
    if kind.is_dir() {
      add_files(index, root, &path)?;
    } else {
      ensure!(
        kind.is_file(),
        "Unexpected file type at {}",
        path.display()
      );
      let name = path
        .strip_prefix(root)?
        .to_str()
        .context("non-UTF-8 artifact path")?
        .replace('\\', "/");
      ensure!(
        index
          .files
          .insert(
            name,
            copy_hash(File::open(path)?, io::sink())?
          )
          .is_none(),
        "duplicate artifact"
      );
    }
  }
  Ok(())
}

pub(super) fn write(
  root: &Path,
  roles: &[Role],
) -> Result<String> {
  let mut index = Index {
    version: 1,
    roles: roles.to_vec(),
    files: BTreeMap::new(),
  };
  check_metadata(root, roles)?;
  add_files(&mut index, root, root)?;
  let bytes = serde_json::to_vec_pretty(&index)?;
  ensure!(
    bytes.len() as u64 <= MAX_INDEX_SIZE,
    "bundle index is too large"
  );
  File::create_new(root.join(INDEX))?.write_all(&bytes)?;
  Ok(format!("{:x}", Sha256::digest(bytes)))
}

fn check_metadata(root: &Path, roles: &[Role]) -> Result<()> {
  for &role in roles {
    let layout = Layout::new(root, role);
    let info = BuildInfo::read(&layout.build_info(), role)?;
    let target =
      if roles.len() == 1 { role.name() } else { "all" };
    ensure!(
      info.build.mode == Mode::System
        && info.build.destination == "/"
        && info.build.target == target
        && info.build.command == "prepare",
      "invalid system bundle"
    );
    ensure!(
      info.environment.os == std::env::consts::OS
        && info.environment.arch == std::env::consts::ARCH,
      "prepared bundle is for a different platform"
    );
    check_embedded(&layout)?;
    if role == Role::Content {
      let web = BuildInfo::read(&layout.web_info(), role)?;
      ensure!(
        web.build.target == "web"
          && web.build.mode == Mode::System
          && web.build.command == "prepare"
          && web.build.release == info.build.release
          && web.build.destination == "/"
          && web.schema_version == info.schema_version
          && web.ssdf_schema_version
            == info.ssdf_schema_version
          && web.version == info.version
          && web.environment == info.environment
          && web.built_at == info.built_at
          && web.git == info.git,
        "invalid Web build metadata"
      );
      build::check_dist(&layout.frontend())?;
    }
  }
  Ok(())
}

fn allowed(name: &str, roles: &[Role]) -> bool {
  if name.is_empty()
    || name.contains('\\')
    || name
      .split('/')
      .any(|part| matches!(part, "" | "." | ".."))
    || !Path::new(name)
      .components()
      .all(|c| matches!(c, Component::Normal(_)))
  {
    return false;
  }
  let path = Path::new(name);
  roles.iter().any(|&role| {
    let layout = Layout::new("", role);
    path == layout.executable()
      || path == layout.build_info()
      || (role == Role::Content
        && (path == layout.web_info()
          || (path.starts_with(layout.frontend())
            && path != layout.frontend())))
  })
}

// Traverse from an open directory, never following a link introduced between
// validation and copy. Avoid blocking on devices or FIFOs.
#[cfg(target_os = "linux")]
fn source(root: &Path, name: &str) -> Result<File> {
  use nix::fcntl::{OFlag, openat};
  use nix::sys::stat::Mode;
  use std::os::unix::fs::MetadataExt;
  let mut handle = File::open("/")?;
  let path = root.join(name);
  let mut parts = path.components().peekable();
  ensure!(
    parts.next() == Some(Component::RootDir),
    "invalid source root"
  );
  while let Some(part) = parts.next() {
    let Component::Normal(segment) = part else {
      bail!("invalid source path")
    };
    let mut flags = OFlag::O_RDONLY
      | OFlag::O_CLOEXEC
      | OFlag::O_NOFOLLOW
      | OFlag::O_NONBLOCK;
    if parts.peek().is_some() {
      flags |= OFlag::O_DIRECTORY;
    }
    handle = File::from(openat(
      &handle,
      segment,
      flags,
      Mode::empty(),
    )?);
  }
  let metadata = handle.metadata()?;
  ensure!(
    metadata.is_file() && metadata.nlink() == 1,
    "expected regular non-linked artifact {name}"
  );
  Ok(handle)
}

#[cfg(not(target_os = "linux"))]
fn source(_: &Path, _: &str) -> Result<File> {
  bail!("システムルートへの適用は Linux に対応しています。")
}

pub(super) fn import(
  root: &Path,
  stage: &Path,
  expected: Option<&str>,
) -> Result<Vec<Role>> {
  check_path(root)?;
  let mut data = Vec::new();
  source(root, INDEX)?
    .take(MAX_INDEX_SIZE + 1)
    .read_to_end(&mut data)?;
  ensure!(
    data.len() as u64 <= MAX_INDEX_SIZE,
    "bundle index is too large"
  );
  let digest = format!("{:x}", Sha256::digest(&data));
  if let Some(expected) = expected {
    ensure!(
      digest == expected,
      "準備時の SHA-256 と一致しません。"
    );
  }
  let index: Index = serde_json::from_slice(&data)
    .context("invalid prepared bundle")?;
  ensure!(
    index.version == 1
      && matches!(
        index.roles.as_slice(),
        [Role::Authority]
          | [Role::Content]
          | [Role::Authority, Role::Content]
      ),
    "invalid prepared targets"
  );
  for (name, hash) in &index.files {
    ensure!(
      allowed(name, &index.roles),
      "unexpected path in prepared bundle"
    );
    let dest = stage.join(name);
    fs::create_dir_all(
      dest.parent().context("missing destination")?,
    )?;
    let actual =
      copy_hash(source(root, name)?, File::create_new(&dest)?)?;
    ensure!(
      &actual == hash,
      "準備後にファイルが変更されました。{}",
      dest.display()
    );
  }
  check_metadata(stage, &index.roles)?;
  println!("準備物の SHA-256  {digest}");
  Ok(index.roles)
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn reject_unmanaged_or_ambiguous_inputs() {
    for name in [
      "",
      "../usr/bin/other",
      "etc/passwd",
      "/usr/bin/sousarc-content-server",
      "usr/share/sousarc/frontend/../../keys/file",
      "usr/share/sousarc/frontend//file",
      "usr/share/sousarc/frontend/.",
      "usr/bin/sousarc-authority-server/extra",
      "usr/share/sousarc/frontend/link\\file",
    ] {
      assert!(!allowed(name, &Role::ALL), "{name}");
    }
    assert!(allowed(
      "usr/share/sousarc/frontend/assets/a.js",
      &Role::ALL
    ));
    assert!(!allowed(
      "usr/share/sousarc/frontend/assets/a.js",
      &[Role::Authority]
    ));
  }

  #[test]
  fn finds_embedded_data_crossing_a_chunk_boundary()
  -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let layout = Layout::new(tmp.path(), Role::Authority);
    fs::create_dir_all(layout.bin())?;
    fs::create_dir_all(layout.info())?;
    let mut file = File::create(layout.executable())?;
    file.write_all(&vec![0; BUFFER - 2])?;
    file.write_all(b"abcd")?;
    fs::write(layout.build_info(), b"abcd")?;
    check_embedded(&layout)?;
    fs::write(layout.build_info(), b"abx")?;
    assert!(check_embedded(&layout).is_err());
    Ok(())
  }

  #[cfg(target_os = "linux")]
  #[test]
  fn never_follow_input_links() -> Result<()> {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("file"), "test")?;
    std::os::unix::fs::symlink(
      "file",
      dir.path().join("link"),
    )?;
    assert!(source(dir.path(), "link").is_err());
    fs::hard_link(
      dir.path().join("file"),
      dir.path().join("hard"),
    )?;
    assert!(source(dir.path(), "hard").is_err());
    Ok(())
  }
}
