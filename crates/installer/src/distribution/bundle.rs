//! The administrator imports files as data. No code from a prepared tree
//! is run with install privileges, including for build-info inspection.
use crate::staging;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sousarc_layout::{
  BuildInfo, Layout, LogsBuildInfo, LogsPaths, Mode, Role,
  absolute_root, check_path,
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

pub(super) struct Contents {
  pub version: u32,
  pub servers: Vec<(Role, bool)>,
  pub web: Option<bool>,
  pub logs: Option<LogsBuildInfo>,
  pub mode: Mode,
  pub digest: String,
}

type Files = BTreeMap<String, String>;

#[derive(Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Index {
  V1 {
    version: u32,
    roles: Vec<Role>,
    #[serde(deserialize_with = "read_files")]
    files: Files,
  },
  V2 {
    version: u32,
    servers: Vec<(Role, bool)>,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    web: Option<bool>,
    mode: Mode,
    #[serde(deserialize_with = "read_files")]
    files: Files,
  },
  V3 {
    version: u32,
    servers: Vec<(Role, bool)>,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    web: Option<bool>,
    logs: bool,
    mode: Mode,
    #[serde(deserialize_with = "read_files")]
    files: Files,
  },
}

// A plain BTreeMap would silently replace a repeated path.
fn read_files<'de, D: serde::Deserializer<'de>>(
  deserializer: D,
) -> Result<Files, D::Error> {
  use serde::de::{Error, MapAccess, Visitor};
  struct UniqueFiles;
  impl<'de> Visitor<'de> for UniqueFiles {
    type Value = Files;

    fn expecting(
      &self,
      f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
      f.write_str("a map of unique artifact paths to hashes")
    }

    fn visit_map<A: MapAccess<'de>>(
      self,
      mut map: A,
    ) -> Result<Files, A::Error> {
      let mut files = Files::new();
      while let Some((path, hash)) = map.next_entry()? {
        if files.insert(path, hash).is_some() {
          return Err(A::Error::custom(
            "duplicate artifact path",
          ));
        }
      }
      Ok(files)
    }
  }
  deserializer.deserialize_map(UniqueFiles)
}

struct Selection {
  roles: Vec<Role>,
  web: bool,
  logs: bool,
  mode: Mode,
}

impl Index {
  fn selection(&self) -> Result<Selection> {
    let (roles, web, logs, mode) = match self {
      Self::V1 { version, roles, .. } => {
        ensure!(*version == 1, "invalid bundle version");
        (
          roles.clone(),
          roles.contains(&Role::Content),
          false,
          Mode::System,
        )
      }
      Self::V2 {
        version,
        servers,
        web,
        mode,
        ..
      } => {
        ensure!(*version == 2, "invalid bundle version");
        (
          servers.iter().map(|&(role, _)| role).collect(),
          web.is_some(),
          false,
          *mode,
        )
      }
      Self::V3 {
        version,
        servers,
        web,
        logs,
        mode,
        ..
      } => {
        ensure!(
          *version == 3
            && *logs
            && !servers.is_empty()
            && cfg!(target_os = "linux"),
          "閲覧ツール付きの配布物は Linux のサーバーと Release 版が必要です。"
        );
        (
          servers.iter().map(|&(role, _)| role).collect(),
          web.is_some(),
          true,
          *mode,
        )
      }
    };
    ensure!(
      match (roles.as_slice(), web) {
        ([Role::Authority], false)
        | ([Role::Content], true)
        | ([Role::Authority, Role::Content], true) => true,
        ([], true)
        | ([Role::Content], false)
        | ([Role::Authority, Role::Content], false) => {
          mode == Mode::Development
        }
        _ => false,
      },
      "invalid bundle targets"
    );
    Ok(Selection {
      roles,
      web,
      logs,
      mode,
    })
  }

  fn files(&self) -> &Files {
    match self {
      Self::V1 { files, .. }
      | Self::V2 { files, .. }
      | Self::V3 { files, .. } => files,
    }
  }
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

pub fn write(root: &Path, roles: &[Role]) -> Result<String> {
  write_index(
    root,
    Index::V1 {
      version: 1,
      roles: roles.to_vec(),
      files: Files::new(),
    },
  )
}

pub fn write_v2(
  root: &Path,
  servers: &[(Role, bool)],
  web: Option<bool>,
  mode: Mode,
) -> Result<String> {
  write_index(
    root,
    Index::V2 {
      version: 2,
      servers: servers.to_vec(),
      web,
      mode,
      files: Files::new(),
    },
  )
}

pub fn write_v3(
  root: &Path,
  servers: &[(Role, bool)],
  web: Option<bool>,
  mode: Mode,
) -> Result<String> {
  write_index(
    root,
    Index::V3 {
      version: 3,
      servers: servers.to_vec(),
      web,
      logs: true,
      mode,
      files: Files::new(),
    },
  )
}

fn write_index(
  root: &Path,
  mut index: Index,
) -> Result<String> {
  let root = absolute_root(root)?;
  let selection = index.selection()?;
  let files = match &mut index {
    Index::V1 { files, .. }
    | Index::V2 { files, .. }
    | Index::V3 { files, .. } => files,
  };
  visit_files(&root, &selection, |name| {
    ensure!(name != INDEX, "bundle index already exists");
    let hash = copy_hash(source(&root, &name)?, io::sink())?;
    ensure!(
      files.insert(name, hash).is_none(),
      "duplicate artifact"
    );
    Ok(())
  })?;
  let bytes = serde_json::to_vec_pretty(&index)?;
  ensure!(
    bytes.len() as u64 <= MAX_INDEX_SIZE,
    "bundle index is too large"
  );
  let digest = format!("{:x}", Sha256::digest(&bytes));
  check_metadata(&root, &selection, &index, digest.clone())?;
  File::create_new(root.join(INDEX))?.write_all(&bytes)?;
  Ok(digest)
}

fn check_metadata(
  root: &Path,
  selection: &Selection,
  index: &Index,
  digest: String,
) -> Result<Contents> {
  let Selection {
    roles,
    web,
    logs,
    mode,
  } = selection;
  let mut servers = Vec::new();
  let mut web_release = None;
  let mut first: Option<BuildInfo> = None;
  let partial = roles.contains(&Role::Content) != *web;
  let destination =
    if *mode == Mode::System { "/" } else { "." };
  let target = match roles.as_slice() {
    [role] => role.name(),
    _ if partial => "servers",
    _ => "all",
  };
  for (role, is_web) in roles
    .iter()
    .copied()
    .map(|role| (role, false))
    .chain(web.then_some((Role::Content, true)))
  {
    let layout = Layout::new(root, role);
    let path = if is_web {
      layout.web_info()
    } else {
      layout.build_info()
    };
    let bytes = BuildInfo::read_bytes(&path)?;
    if *logs {
      BuildInfo::check_public(&bytes, role)?;
    }
    let info = BuildInfo::decode(&bytes, role)?;
    let build = &info.build;
    ensure!(
      build.mode == *mode
        && build.destination == destination
        && build.target == if is_web { "web" } else { target },
      "invalid bundle build metadata"
    );
    ensure!(
      match build.command.as_str() {
        "prepare" => !partial,
        "deploy" | "update" =>
          !partial && *mode != Mode::System,
        "preview" => !partial && *mode == Mode::Development,
        "dev-build" => *mode == Mode::Development,
        _ => false,
      },
      "invalid bundle command"
    );
    ensure!(
      info.environment.os == std::env::consts::OS
        && info.environment.arch == std::env::consts::ARCH,
      "prepared bundle is for a different platform"
    );
    if let Some(first) = &first {
      ensure!(
        info.schema_version == first.schema_version
          && info.ssdf_schema_version
            == first.ssdf_schema_version
          && info.version == first.version
          && info.environment == first.environment
          && info.built_at == first.built_at
          && info.git == first.git
          && build.command == first.build.command,
        "inconsistent bundle metadata"
      );
    }
    if is_web {
      staging::check_dist(&layout.frontend())?;
      web_release = Some(build.release);
    } else {
      check_embedded(&layout)?;
      servers.push((role, build.release));
    }
    if first.is_none() {
      first = Some(info);
    }
  }
  let version = match index {
    Index::V1 { .. } => {
      ensure!(
        web_release.is_none()
          || servers.last().map(|&(_, release)| release)
            == web_release,
        "invalid Web build metadata"
      );
      1
    }
    Index::V2 {
      servers: expected,
      web,
      ..
    }
    | Index::V3 {
      servers: expected,
      web,
      ..
    } => {
      ensure!(
        servers == *expected && web_release == *web,
        "invalid bundle profiles"
      );
      if *logs { 3 } else { 2 }
    }
  };
  let logs = if *logs {
    let info = LogsBuildInfo::read(root)?;
    ensure!(
      first
        .is_some_and(|server| server.version == info.version),
      "サーバーと閲覧ツールの配布版が一致しません。"
    );
    Some(info)
  } else {
    None
  };
  Ok(Contents {
    version,
    servers,
    web: web_release,
    logs,
    mode: *mode,
    digest,
  })
}

fn visit_files(
  root: &Path,
  selection: &Selection,
  mut visit: impl FnMut(String) -> Result<()>,
) -> Result<()> {
  let mut dirs = vec![root.to_owned()];
  let layout = Layout::new("", Role::Content);
  while let Some(dir) = dirs.pop() {
    check_path(&dir)?;
    for entry in fs::read_dir(dir)? {
      let entry = entry?;
      let path = entry.path();
      check_path(&path)?;
      let kind = entry.file_type()?;
      let relative = path.strip_prefix(root)?;
      let name = relative
        .to_str()
        .context("non-UTF-8 artifact path")?
        .replace(std::path::MAIN_SEPARATOR, "/");
      if kind.is_dir() {
        ensure!(
          valid_path(&name),
          "invalid artifact path: {name}"
        );
        ensure!(
          layout.info().starts_with(relative)
            || (!selection.roles.is_empty()
              && layout.bin().starts_with(relative))
            || (selection.web
              && relative.starts_with(layout.frontend())),
          "unexpected directory in bundle: {}",
          path.display()
        );
        dirs.push(path);
        continue;
      }
      ensure!(
        kind.is_file(),
        "Unexpected file type at {}",
        path.display()
      );
      ensure!(
        name == INDEX || allowed(&name, selection),
        "unexpected path in bundle: {name}"
      );
      visit(name)?;
    }
  }
  Ok(())
}

fn valid_path(name: &str) -> bool {
  !name.contains(['\\', ':', '\0'])
    && name
      .split('/')
      .all(|part| !matches!(part, "" | "." | ".."))
    && Path::new(name)
      .components()
      .all(|c| matches!(c, Component::Normal(_)))
}

fn allowed(name: &str, selection: &Selection) -> bool {
  if !valid_path(name) {
    return false;
  }
  let path = Path::new(name);
  if selection.logs
    && matches!(
      name,
      LogsPaths::EXECUTABLE | LogsPaths::BUILD_INFO
    )
  {
    return true;
  }
  selection.roles.iter().any(|&role| {
    let layout = Layout::new("", role);
    path == layout.executable() || path == layout.build_info()
  }) || (selection.web && {
    let layout = Layout::new("", Role::Content);
    path == layout.web_info()
      || (path.starts_with(layout.frontend())
        && path != layout.frontend())
  })
}

// Traverse from an open directory, never following a link introduced between
// validation and copy. Avoid blocking on devices or FIFOs.
#[cfg(unix)]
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
      anyhow::bail!("invalid source path")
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

#[cfg(windows)]
fn source(root: &Path, name: &str) -> Result<File> {
  use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
  const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
  const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
  let path = root.join(name);
  check_path(&path)?;
  let file = fs::OpenOptions::new()
    .read(true)
    .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
    .open(path)?;
  let metadata = file.metadata()?;
  ensure!(
    metadata.is_file()
      && metadata.file_attributes()
        & FILE_ATTRIBUTE_REPARSE_POINT
        == 0
      && single_link(&file)?,
    "expected regular non-linked artifact {name}"
  );
  Ok(file)
}

// MetadataExt::number_of_links is unstable. Query the open handle so
// the link count belongs to the file that will actually be copied.
#[cfg(windows)]
fn single_link(file: &File) -> Result<bool> {
  use std::os::windows::io::{AsRawHandle, RawHandle};
  #[repr(C)]
  #[derive(Default)]
  struct FileStandardInfo {
    allocation_size: i64,
    end_of_file: i64,
    number_of_links: u32,
    delete_pending: u8,
    directory: u8,
  }
  #[link(name = "kernel32")]
  unsafe extern "system" {
    fn GetFileInformationByHandleEx(
      handle: RawHandle,
      class: u32,
      info: *mut FileStandardInfo,
      size: u32,
    ) -> i32;
  }
  let mut info = FileStandardInfo::default();
  // SAFETY: file owns the live handle, and class 1 (FileStandardInfo)
  // writes at most the supplied size into this repr(C) buffer.
  let ok = unsafe {
    GetFileInformationByHandleEx(
      file.as_raw_handle(),
      1,
      &mut info,
      size_of::<FileStandardInfo>() as u32,
    )
  };
  if ok == 0 {
    return Err(io::Error::last_os_error().into());
  }
  Ok(info.number_of_links == 1)
}

/// Only a previously generated bundle can be replaced as a unit.
pub fn check_output(root: &Path) -> Result<()> {
  if root.try_exists()? && fs::read_dir(root)?.next().is_some()
  {
    let scratch = tempfile::tempdir()?;
    load(root, scratch.path(), None)?;
  }
  Ok(())
}

pub(super) fn import(
  root: &Path,
  stage: &Path,
  expected: Option<&str>,
) -> Result<Contents> {
  let contents = load(root, stage, expected)?;
  crate::diagnostic::Progress::Index(
    crate::diagnostic::Fingerprint::new(&contents.digest)?,
  )
  .send()?;
  Ok(contents)
}

fn load(
  root: &Path,
  stage: &Path,
  expected: Option<&str>,
) -> Result<Contents> {
  let root = absolute_root(root)?;
  check_path(stage)?;
  ensure!(
    fs::read_dir(stage)?.next().is_none(),
    "bundle staging directory is not empty"
  );
  let mut data = Vec::new();
  source(&root, INDEX)
    .with_context(|| {
      format!(
        "配布物の索引を開けません {}",
        root.join(INDEX).display()
      )
    })?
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
  ensure!(
    data.iter().find(|b| !b.is_ascii_whitespace())
      == Some(&b'{'),
    "invalid bundle index"
  );
  let index: Index = serde_json::from_slice(&data)
    .context("invalid prepared bundle")?;
  let selection = index.selection()?;
  ensure!(
    selection.mode != Mode::System || cfg!(target_os = "linux"),
    "システムルートへの適用は Linux に対応しています。"
  );
  visit_files(&root, &selection, |name| {
    ensure!(
      name == INDEX || index.files().contains_key(&name),
      "unlisted artifact: {name}"
    );
    Ok(())
  })?;
  for (name, hash) in index.files() {
    ensure!(
      allowed(name, &selection),
      "unexpected path in bundle: {name}"
    );
    let dest = stage.join(name);
    fs::create_dir_all(
      dest.parent().context("missing destination")?,
    )?;
    let actual = copy_hash(
      source(&root, name)?,
      File::create_new(&dest)?,
    )?;
    ensure!(
      actual == *hash,
      "準備後にファイルが変更されました。{}",
      dest.display()
    );
  }
  check_metadata(stage, &selection, &index, digest)
}

#[cfg(test)]
mod tests {
  use super::*;
  use sousarc_layout::{
    Build, Environment, GitInfo, Paths, SCHEMA_VERSION,
  };
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  const BOTH: [(Role, bool); 2] =
    [(Role::Authority, true), (Role::Content, false)];

  fn artifacts(
    root: &Path,
    servers: &[(Role, bool)],
    web: Option<bool>,
    mode: Mode,
    command: &str,
  ) -> Result<()> {
    let info = |role, target: &str, release| BuildInfo {
      schema_version: SCHEMA_VERSION,
      ssdf_schema_version: Some(1),
      log_schema_version: (target != "web")
        .then_some(sousarc_layout::LOG_SCHEMA_VERSION),
      component: role,
      version: "0.3.0".into(),
      git: GitInfo {
        commit: "0".repeat(40),
        branch: None,
        dirty: false,
      },
      environment: Environment {
        os: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
        rustc: "rustc 1.90.0".into(),
        cargo: "cargo 1.90.0".into(),
        target: BuildInfo::NATIVE_TARGET.into(),
      },
      built_at: "2026-01-01T00:00:00Z".into(),
      build: Build {
        command: command.into(),
        mode,
        target: target.into(),
        release,
        destination: if mode == Mode::System {
          "/"
        } else {
          "."
        }
        .into(),
      },
      paths: Paths::for_role(role),
    };
    for &(role, release) in servers {
      let layout = Layout::new(root, role);
      let target = match servers {
        [_] => role.name(),
        _ if web.is_none() => "servers",
        _ => "all",
      };
      let bytes =
        serde_json::to_vec(&info(role, target, release))?;
      fs::create_dir_all(layout.bin())?;
      fs::create_dir_all(layout.info())?;
      fs::write(layout.executable(), &bytes)?;
      fs::write(layout.build_info(), bytes)?;
    }
    if let Some(release) = web {
      let layout = Layout::new(root, Role::Content);
      fs::create_dir_all(layout.info())?;
      fs::write(
        layout.web_info(),
        serde_json::to_vec(&info(
          Role::Content,
          "web",
          release,
        ))?,
      )?;
      let dist = layout.frontend();
      fs::create_dir_all(dist.join("assets"))?;
      fs::write(dist.join("index.html"), "html")?;
      fs::write(dist.join("assets/app.js"), "js")?;
      fs::write(dist.join("assets/app.wasm"), "wasm")?;
    }
    Ok(())
  }

  fn reject(root: &Path) -> Result<()> {
    let stage = tempfile::tempdir()?;
    assert!(import(root, stage.path(), None).is_err());
    Ok(())
  }

  #[cfg(target_os = "linux")]
  #[test]
  fn v3_checks_viewer_pair_and_metadata_even_after_rehashing()
  -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path();
    let roles = &BOTH[..1];
    artifacts(path, roles, None, Mode::Development, "prepare")?;
    let [binary, info, manifest, _] = LogsPaths::managed(path);
    fs::write(&binary, b"viewer")?;
    let metadata = LogsBuildInfo::generate(
      &binary,
      BuildInfo::NATIVE_TARGET,
    )?;
    fs::write(&info, &metadata)?;
    assert!(
      write_v2(path, roles, None, Mode::Development).is_err()
    );
    let digest =
      write_v3(path, roles, None, Mode::Development)?;
    let stage = tempfile::tempdir()?;
    let contents = import(path, stage.path(), Some(&digest))?;
    assert_eq!(contents.version, 3);
    assert_eq!(contents.logs, Some(LogsBuildInfo::read(path)?));
    let index = path.join(INDEX);
    let bytes = fs::read(&index)?;
    let original: serde_json::Value =
      serde_json::from_slice(&bytes)?;
    assert_eq!(original["logs"], true);
    assert_eq!(original["files"].as_object().unwrap().len(), 4);
    for (field, value) in [
      ("version", serde_json::json!(2)),
      ("logs", serde_json::json!(false)),
      ("logs", serde_json::json!(null)),
      ("web", serde_json::json!(false)),
    ] {
      let mut changed = original.clone();
      changed[field] = value;
      fs::write(&index, serde_json::to_vec(&changed)?)?;
      reject(path)?;
    }
    let mut changed = original.clone();
    changed.as_object_mut().unwrap().remove("logs");
    fs::write(&index, serde_json::to_vec(&changed)?)?;
    reject(path)?;
    for name in [LogsPaths::EXECUTABLE, LogsPaths::BUILD_INFO] {
      let mut changed = original.clone();
      changed["files"].as_object_mut().unwrap().remove(name);
      fs::write(&index, serde_json::to_vec(&changed)?)?;
      reject(path)?;
      fs::remove_file(path.join(name))?;
      reject(path)?;
      fs::copy(stage.path().join(name), path.join(name))?;
    }
    fs::write(&index, &bytes)?;
    fs::write(&manifest, b"unlisted")?;
    reject(path)?;
    fs::remove_file(manifest)?;
    for (field, value) in [
      ("schema_version", serde_json::json!(2)),
      ("component", serde_json::json!("authority")),
      ("version", serde_json::json!("0.3.1")),
      ("target", serde_json::json!("other-platform")),
      ("log_schema_version", serde_json::json!(2)),
      ("release", serde_json::json!(false)),
      ("sha256", serde_json::json!("0".repeat(64))),
      ("unknown", serde_json::json!("private")),
    ] {
      let mut viewer: serde_json::Value =
        serde_json::from_slice(&metadata)?;
      viewer[field] = value;
      let bytes = serde_json::to_vec(&viewer)?;
      fs::write(&info, &bytes)?;
      let mut changed = original.clone();
      changed["files"][LogsPaths::BUILD_INFO] =
        format!("{:x}", Sha256::digest(&bytes)).into();
      fs::write(&index, serde_json::to_vec(&changed)?)?;
      reject(path)?;
    }
    fs::write(&info, &metadata)?;
    fs::write(&index, &bytes)?;
    fs::write(&binary, b"changed")?;
    let mut changed = original;
    changed["files"][LogsPaths::EXECUTABLE] =
      format!("{:x}", Sha256::digest(b"changed")).into();
    fs::write(&index, serde_json::to_vec(&changed)?)?;
    reject(path)?;
    Ok(())
  }

  #[test]
  fn v2_round_trip_preserves_independent_profiles() -> Result<()>
  {
    for (servers, web, mode, command) in [
      (&BOTH[..], Some(true), Mode::Deployment, "update"),
      (&BOTH[..1], None, Mode::Deployment, "prepare"),
      (&BOTH[1..], Some(false), Mode::Development, "prepare"),
      (&BOTH[..], None, Mode::Development, "dev-build"),
      (&[][..], Some(true), Mode::Development, "dev-build"),
    ] {
      let root = tempfile::tempdir()?;
      let stage = tempfile::tempdir()?;
      artifacts(root.path(), servers, web, mode, command)?;
      let digest = write_v2(root.path(), servers, web, mode)?;
      let bytes = fs::read(root.path().join(INDEX))?;
      assert_eq!(
        digest,
        format!("{:x}", Sha256::digest(bytes))
      );
      assert!(
        import(root.path(), stage.path(), Some("wrong"))
          .is_err()
      );
      let contents =
        import(root.path(), stage.path(), Some(&digest))?;
      assert_eq!(contents.version, 2);
      assert_eq!(contents.mode, mode);
      assert_eq!(contents.servers, servers);
      assert_eq!(contents.web, web);
      assert_eq!(contents.digest, digest);
      assert!(!stage.path().join(INDEX).exists());
      for &(role, _) in servers {
        let layout = Layout::new(stage.path(), role);
        assert!(layout.executable().is_file());
        assert!(layout.build_info().is_file());
      }
      if web.is_some() {
        let layout = Layout::new(stage.path(), Role::Content);
        assert!(layout.web_info().is_file());
        staging::check_dist(&layout.frontend())?;
      }
      assert!(import(root.path(), stage.path(), None).is_err());
    }
    Ok(())
  }

  #[cfg(target_os = "linux")]
  #[test]
  fn system_indexes_preserve_v1_shape_and_recover_profiles()
  -> Result<()> {
    for version in [1, 2] {
      let root = tempfile::tempdir()?;
      let stage = tempfile::tempdir()?;
      artifacts(
        root.path(),
        &BOTH,
        Some(false),
        Mode::System,
        "prepare",
      )?;
      let digest = if version == 1 {
        let digest = write(root.path(), &Role::ALL)?;
        let index: serde_json::Value = serde_json::from_slice(
          &fs::read(root.path().join(INDEX))?,
        )?;
        assert_eq!(
          index["roles"],
          serde_json::json!(Role::ALL)
        );
        assert_eq!(
          index["files"].as_object().unwrap().len(),
          8
        );
        assert_eq!(index.as_object().unwrap().len(), 3);
        digest
      } else {
        write_v2(root.path(), &BOTH, Some(false), Mode::System)?
      };
      let contents =
        import(root.path(), stage.path(), Some(&digest))?;
      assert_eq!(contents.version, version);
      assert_eq!(contents.mode, Mode::System);
      assert_eq!(contents.servers, BOTH);
      assert_eq!(contents.web, Some(false));
      assert_eq!(contents.digest, digest);
    }
    Ok(())
  }

  #[test]
  fn reject_invalid_selections_and_index_fields() -> Result<()>
  {
    let root = tempfile::tempdir()?;
    let path = root.path();
    artifacts(
      path,
      &BOTH,
      Some(false),
      Mode::Deployment,
      "prepare",
    )?;
    for (servers, web, mode) in [
      (vec![], None, Mode::Development),
      (vec![BOTH[0], BOTH[0]], None, Mode::Deployment),
      (vec![BOTH[1], BOTH[0]], Some(false), Mode::Deployment),
      (vec![BOTH[0]], Some(false), Mode::Development),
      (vec![BOTH[1]], None, Mode::Deployment),
      (vec![], Some(false), Mode::System),
    ] {
      assert!(write_v2(path, &servers, web, mode).is_err());
    }
    write_v2(path, &BOTH, Some(false), Mode::Deployment)?;
    let index = path.join(INDEX);
    let bytes = fs::read_to_string(&index)?;
    let original: serde_json::Value =
      serde_json::from_str(&bytes)?;
    for (field, value) in [
      ("version", serde_json::json!(3)),
      ("roles", serde_json::json!(Role::ALL)),
      ("files", serde_json::json!({"../outside": "wrong"})),
      ("web", serde_json::json!(true)),
      ("mode", serde_json::json!("development")),
      (
        "servers",
        serde_json::json!([
          ["authority", false],
          ["content", false]
        ]),
      ),
    ] {
      let mut changed = original.clone();
      changed[field] = value;
      fs::write(&index, serde_json::to_vec(&changed)?)?;
      reject(path)?;
    }
    let mut duplicate = bytes;
    let (name, hash) = original["files"]
      .as_object()
      .unwrap()
      .iter()
      .next()
      .unwrap();
    let pos = duplicate.rfind('}').unwrap();
    let pos = duplicate[..pos].rfind('}').unwrap();
    duplicate.insert_str(pos, &format!(",\"{name}\":{hash}"));
    fs::write(&index, duplicate)?;
    reject(path)?;
    let mut missing = original;
    missing.as_object_mut().unwrap().remove("web");
    assert!(serde_json::from_value::<Index>(missing).is_err());
    Ok(())
  }

  #[test]
  fn reject_missing_extra_and_changed_files() -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path();
    let layout = Layout::new(path, Role::Content);
    artifacts(
      path,
      &BOTH,
      Some(false),
      Mode::Deployment,
      "deploy",
    )?;
    let extra = layout.frontend().join("extra");
    fs::write(&extra, "extra")?;
    write_v2(path, &BOTH, Some(false), Mode::Deployment)?;
    fs::write(&extra, "changed")?;
    reject(path)?;
    fs::remove_file(&extra)?;
    reject(path)?;
    fs::write(&extra, "extra")?;
    let unexpected = layout.info().join("other.json");
    fs::write(&unexpected, "unexpected")?;
    reject(path)?;
    fs::remove_file(&unexpected)?;
    fs::remove_file(layout.build_info())?;
    reject(path)?;
    fs::write(
      layout.build_info(),
      fs::read(layout.executable())?,
    )?;
    fs::write(
      layout.frontend().join("unlisted.js"),
      "unlisted",
    )?;
    reject(path)?;
    fs::remove_file(path.join(INDEX))?;
    fs::remove_file(layout.frontend().join("assets/app.wasm"))?;
    assert!(
      write_v2(path, &BOTH, Some(false), Mode::Deployment)
        .is_err()
    );
    Ok(())
  }

  #[test]
  fn reject_invalid_web_metadata_and_missing_embedded_info()
  -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path();
    let layout = Layout::new(path, Role::Content);
    artifacts(
      path,
      &BOTH[1..],
      Some(false),
      Mode::Deployment,
      "prepare",
    )?;
    let mut info =
      BuildInfo::read(&layout.web_info(), Role::Content)?;
    info.environment.os = "other".into();
    fs::write(layout.web_info(), serde_json::to_vec(&info)?)?;
    assert!(
      write_v2(path, &BOTH[1..], Some(false), Mode::Deployment)
        .is_err()
    );
    info.environment.os = std::env::consts::OS.into();
    fs::write(layout.web_info(), serde_json::to_vec(&info)?)?;
    fs::write(layout.executable(), "not the server")?;
    assert!(
      write_v2(path, &BOTH[1..], Some(false), Mode::Deployment)
        .is_err()
    );
    Ok(())
  }

  #[test]
  fn reject_invalid_metadata_even_with_matching_hashes()
  -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path();
    let layout = Layout::new(path, Role::Content);
    artifacts(
      path,
      &BOTH,
      Some(false),
      Mode::Deployment,
      "prepare",
    )?;
    write_v2(path, &BOTH, Some(false), Mode::Deployment)?;
    let original =
      BuildInfo::read(&layout.build_info(), Role::Content)?;
    let mut index: serde_json::Value =
      serde_json::from_slice(&fs::read(path.join(INDEX))?)?;
    for change in [
      |info: &mut BuildInfo| {
        info.environment.os = "other".into()
      },
      |info: &mut BuildInfo| {
        info.environment.arch = "other".into()
      },
      |info: &mut BuildInfo| {
        info.environment.target = "other".into()
      },
      |info: &mut BuildInfo| {
        info.build.destination = "/".into()
      },
      |info: &mut BuildInfo| {
        info.build.target = "content".into()
      },
      |info: &mut BuildInfo| {
        info.build.command = "dev-build".into()
      },
      |info: &mut BuildInfo| info.build.release = true,
      |info: &mut BuildInfo| info.git.dirty = true,
    ] {
      let mut info = original.clone();
      change(&mut info);
      let bytes = serde_json::to_vec(&info)?;
      for file in [layout.build_info(), layout.executable()] {
        fs::write(&file, &bytes)?;
        let name = file
          .strip_prefix(path)?
          .to_str()
          .unwrap()
          .replace(std::path::MAIN_SEPARATOR, "/");
        index["files"][name] =
          format!("{:x}", Sha256::digest(&bytes)).into();
      }
      fs::write(path.join(INDEX), serde_json::to_vec(&index)?)?;
      reject(path)?;
    }
    Ok(())
  }

  #[test]
  fn partial_builds_require_dev_build() -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path();
    artifacts(path, &BOTH, None, Mode::Development, "prepare")?;
    assert!(
      write_v2(path, &BOTH, None, Mode::Development).is_err()
    );
    Ok(())
  }

  #[test]
  fn reject_unmanaged_or_ambiguous_inputs() {
    let all = Selection {
      roles: Role::ALL.to_vec(),
      web: true,
      logs: false,
      mode: Mode::System,
    };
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
      "usr/share/sousarc/frontend/asset:stream",
      "usr/share/sousarc/frontend/a\0b",
    ] {
      assert!(!allowed(name, &all));
    }
    assert!(allowed(
      "usr/share/sousarc/frontend/assets/a.js",
      &all
    ));
    assert!(!allowed(
      "usr/share/sousarc/frontend/assets/a.js",
      &Selection {
        roles: vec![Role::Authority],
        web: false,
        logs: false,
        mode: Mode::Deployment
      }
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

  #[cfg(unix)]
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

  #[test]
  fn reject_links_in_payload_and_index() -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path();
    let layout = Layout::new(path, Role::Authority);
    artifacts(
      path,
      &BOTH[..1],
      None,
      Mode::Deployment,
      "prepare",
    )?;
    write_v2(path, &BOTH[..1], None, Mode::Deployment)?;
    let outside = tempfile::tempdir()?;
    let link = outside.path().join("link");
    for file in [path.join(INDEX), layout.executable()] {
      fs::hard_link(&file, &link)?;
      reject(path)?;
      fs::remove_file(&link)?;
    }
    #[cfg(unix)]
    {
      fs::rename(layout.bin(), &link)?;
      std::os::unix::fs::symlink(&link, layout.bin())?;
      reject(path)?;
      fs::remove_file(layout.bin())?;
      fs::rename(&link, layout.bin())?;
      fs::rename(layout.executable(), &link)?;
      std::os::unix::fs::symlink(&link, layout.executable())?;
      reject(path)?;
    }
    Ok(())
  }
}
