//! Build a self-contained installer and publish the completed archive once.
use crate::{build::stage_in, compile};
use anyhow::{Context, Result, ensure};
use flate2::{Compression, write::GzEncoder};
use sha2::{Digest, Sha256};
use sousarc_installer::InstallerArgs;
use sousarc_layout::{
  Layout, LogsPaths, Mode, Role, absolute_root,
};
use std::{
  fs::{self, File},
  io::{self, Seek, Write},
  path::{Path, PathBuf},
};
use tar::{Builder, EntryType, Header};
use tempfile::NamedTempFile;

const INSTALLER: &str = "sousarc-installer";

pub(crate) fn create(
  workspace: &Path,
  args: &InstallerArgs,
) -> Result<()> {
  ensure!(
    !args.system || cfg!(target_os = "linux"),
    "システム用のインストーラは Linux に対応しています。"
  );
  ensure!(
    !(args.debug && args.system),
    "--debug と --system は同時に指定できません。"
  );
  let workspace = absolute_root(workspace)?;
  let out = absolute_root(&args.out)?;
  compile::check_location(&workspace, &out)?;
  let review = sousarc_installer::conflict::Plan::files(
    std::slice::from_ref(&out),
  )?;
  let parent = out
    .parent()
    .context("出力先の親ディレクトリがありません。")?;
  fs::create_dir_all(parent)?;
  let stage = stage_in(parent)?;
  let root = stage.path().join(INSTALLER);
  let payload = root.join("payload");
  fs::create_dir_all(&payload)?;

  let roles = args.target.roles();
  let release = !args.debug;
  let servers: Vec<_> =
    roles.iter().map(|&role| (role, release)).collect();
  let plan = compile::Plan {
    command: "prepare",
    target: args.target.label(),
    mode: if args.system {
      Mode::System
    } else if args.debug {
      Mode::Development
    } else {
      Mode::Deployment
    },
    roles: &servers,
    web: roles.contains(&Role::Content).then_some(release),
  };
  let index = crate::delivery::compile_payload(
    &workspace, &payload, &plan,
  )?;
  let executable = root.join(format!(
    "{INSTALLER}{}",
    std::env::consts::EXE_SUFFIX
  ));
  compile::build_installer(&workspace, &executable)?;
  let mut executables = vec![executable];
  executables.extend(
    roles
      .iter()
      .map(|&role| Layout::new(&payload, role).executable()),
  );
  if plan.includes_logs() {
    executables.push(payload.join(LogsPaths::EXECUTABLE));
  }

  let mut archive = NamedTempFile::new_in(stage.path())?;
  pack(archive.as_file_mut(), &root, &executables)?;
  let digest = publish(archive, &workspace, &out, review)?;
  sousarc_installer::diagnostic::Progress::Archive {
    archive: sousarc_installer::diagnostic::Fingerprint::new(
      &digest,
    )?,
    index: sousarc_installer::diagnostic::Fingerprint::new(
      &index,
    )?,
  }
  .send()?;
  Ok(())
}

fn publish(
  mut archive: NamedTempFile,
  workspace: &Path,
  out: &Path,
  review: sousarc_installer::conflict::Plan,
) -> Result<String> {
  let file = archive.as_file_mut();
  file.sync_all()?;
  file.rewind()?;
  let mut hash = Sha256::new();
  io::copy(file, &mut hash)?;
  // The build may have taken a long time. Recheck the path and let
  // the filesystem decide the race for the final file name.
  sousarc_layout::check_path(out)?;
  compile::check_location(workspace, out)?;
  review.replace(|| {
    archive.persist_noclobber(out).with_context(|| {
      format!("インストーラを公開できません {}", out.display())
    })?;
    Ok(())
  })?;
  Ok(format!("{:x}", hash.finalize()))
}

fn pack(
  output: impl Write,
  root: &Path,
  executables: &[PathBuf],
) -> Result<()> {
  let encoder = GzEncoder::new(output, Compression::default());
  let mut tar = Builder::new(encoder);
  append(&mut tar, root, Path::new(INSTALLER), executables)?;
  tar.into_inner()?.finish()?;
  Ok(())
}

fn append(
  tar: &mut Builder<impl Write>,
  path: &Path,
  name: &Path,
  executables: &[PathBuf],
) -> Result<()> {
  let metadata = path.symlink_metadata()?;
  let mut header = Header::new_gnu();
  header.set_uid(0);
  header.set_gid(0);
  header.set_mtime(0);
  if metadata.is_dir() {
    header.set_entry_type(EntryType::Directory);
    header.set_size(0);
    header.set_mode(0o755);
    tar.append_data(&mut header, name, io::empty())?;
    for item in fs::read_dir(path)? {
      let item = item?;
      let segment = item.file_name();
      ensure!(
        segment
          .to_str()
          .is_some_and(|s| !s.contains(['\\', ':'])),
        "不正なアーカイブパスです {}",
        item.path().display()
      );
      append(
        tar,
        &item.path(),
        &name.join(segment),
        executables,
      )?;
    }
  } else {
    ensure!(
      metadata.is_file(),
      "通常ファイルではありません {}",
      path.display()
    );
    let mut file = File::open(path)?;
    let size = metadata.len();
    header.set_entry_type(EntryType::Regular);
    header.set_size(size);
    header.set_mode(
      if executables.iter().any(|exe| exe == path) {
        0o755
      } else {
        0o644
      },
    );
    tar.append_data(&mut header, name, &mut file)?;
    ensure!(
      file.stream_position()? == size,
      "梱包中にファイルのサイズが変わりました {}",
      path.display()
    );
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use flate2::read::GzDecoder;
  use sousarc_installer::distribution::Target;
  use sousarc_layout::BuildInfo;
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;
  use std::{collections::BTreeMap, io::Read};

  #[test]
  fn debug_payload_with_release_installer() -> Result<()> {
    let workspace = compile::tests::fixture();
    let root = workspace.path();
    let package = root.join("crates/installer");
    fs::create_dir_all(package.join("src"))?;
    fs::write(
      package.join("Cargo.toml"),
      r#"[package]
name = "sousarc-installer"
version = "0.0.0"
edition = "2024"
"#,
    )?;
    fs::write(
      package.join("src/main.rs"),
      r#"#[cfg(debug_assertions)]
compile_error!("installer must be built in release mode");
fn main() {}
"#,
    )?;
    crate::run(
      crate::cargo()
        .current_dir(root)
        .arg("generate-lockfile"),
      "Generate fixture lockfile",
    )?;
    let args = InstallerArgs {
      target: Target::Authority,
      out: root.join("dist/installer.tar.gz"),
      debug: true,
      system: false,
    };
    create(root, &args)?;
    let bytes = fs::read(&args.out)?;
    assert!(create(root, &args).is_err());
    assert_eq!(fs::read(&args.out)?, bytes);
    assert_eq!(fs::read_dir(root.join("dist"))?.count(), 1);
    {
      use sousarc_installer::conflict::{Choice, select};
      let _choice = select(Choice::Backup);
      create(root, &args)?;
      let backup = fs::read_dir(root.join("dist"))?
        .flatten()
        .find(|e| e.path().is_dir())
        .unwrap();
      assert!(
        fs::read(backup.path().join("installer.tar.gz"))?
          == bytes
      );
    }

    let mut tar = tar::Archive::new(GzDecoder::new(&bytes[..]));
    let mut files = BTreeMap::new();
    for entry in tar.entries()? {
      let mut entry = entry?;
      let path = entry.path()?.into_owned();
      assert!(path.starts_with(INSTALLER));
      let header = entry.header();
      let mode = header.mode()?;
      if header.entry_type().is_dir() {
        assert_eq!(mode, 0o755);
        continue;
      }
      assert!(header.entry_type().is_file());
      let mut data = Vec::new();
      entry.read_to_end(&mut data)?;
      assert!(files.insert(path, (mode, data)).is_none());
    }
    let root = Path::new(INSTALLER);
    let exe = root.join(format!(
      "{INSTALLER}{}",
      std::env::consts::EXE_SUFFIX
    ));
    let payload = root.join("payload");
    let layout = Layout::new(&payload, Role::Authority);
    assert_eq!(
      files.len(),
      if cfg!(target_os = "linux") { 6 } else { 4 }
    );
    if cfg!(target_os = "linux") {
      assert_eq!(
        files[&payload.join(LogsPaths::EXECUTABLE)].0,
        0o755
      );
      assert_eq!(
        files[&payload.join(LogsPaths::BUILD_INFO)].0,
        0o644
      );
      let index: serde_json::Value = serde_json::from_slice(
        &files[&payload.join("sousarc-bundle.json")].1,
      )?;
      assert_eq!(index["version"], 3);
      assert_eq!(index["logs"], true);
    }
    assert_eq!(files[&exe].0, 0o755);
    assert_eq!(files[&layout.executable()].0, 0o755);
    assert_eq!(
      files[&payload.join("sousarc-bundle.json")].0,
      0o644
    );
    let (mode, json) = &files[&layout.build_info()];
    assert_eq!(*mode, 0o644);
    let info = BuildInfo::decode(json, Role::Authority)?;
    assert_eq!(info.build.command, "prepare");
    assert_eq!(info.build.mode, Mode::Development);
    assert_eq!(info.build.destination, ".");
    assert!(!info.build.release);
    Ok(())
  }

  #[test]
  fn digest_covers_completed_gzip_file() -> Result<()> {
    let workspace = tempfile::tempdir()?;
    let root = workspace.path();
    let tree = root.join(INSTALLER);
    fs::create_dir(&tree)?;
    fs::write(tree.join("data"), "payload")?;
    let out = root.join("archive.tar.gz");
    let mut archive = NamedTempFile::new_in(root)?;
    pack(archive.as_file_mut(), &tree, &[])?;
    let digest = publish(
      archive,
      root,
      &out,
      sousarc_installer::conflict::Plan::files(
        std::slice::from_ref(&out),
      )?,
    )?;
    assert_eq!(
      digest,
      format!("{:x}", Sha256::digest(fs::read(out)?))
    );
    Ok(())
  }

  #[test]
  fn refuse_protected_output_and_late_collision() -> Result<()>
  {
    let workspace = tempfile::tempdir()?;
    let root = workspace.path();
    let mut args = InstallerArgs {
      target: Target::All,
      out: PathBuf::new(),
      debug: false,
      system: false,
    };
    for dir in [
      ".git",
      "crates",
      "web",
      ".sousarc",
      "target/xtask/build",
    ] {
      args.out = root.join(dir).join("archive.tar.gz");
      assert!(create(root, &args).is_err());
      assert!(!root.join(dir).exists());
    }
    let artifacts = root.join("artifacts");
    fs::create_dir(&artifacts)?;
    fs::write(
      artifacts.join(sousarc_installer::staging::MARKER),
      "",
    )?;
    args.out = artifacts.join("nested/archive.tar.gz");
    assert!(create(root, &args).is_err());
    assert!(!artifacts.join("nested").exists());

    let out = root.join("archive.tar.gz");
    let mut archive = NamedTempFile::new_in(root)?;
    archive.write_all(b"new")?;
    let review = sousarc_installer::conflict::Plan::files(
      std::slice::from_ref(&out),
    )?;
    fs::write(&out, "existing")?;
    assert!(publish(archive, root, &out, review).is_err());
    assert_eq!(fs::read_to_string(out)?, "existing");
    Ok(())
  }

  #[cfg(unix)]
  #[test]
  fn reject_links_in_payload_and_output_path() -> Result<()> {
    use std::os::unix::fs::symlink;
    let workspace = tempfile::tempdir()?;
    let root = workspace.path();
    let payload = root.join("payload");
    fs::create_dir(&payload)?;
    let link = payload.join("link");
    symlink(root, &link)?;
    assert!(pack(Vec::new(), &payload, &[]).is_err());
    let args = InstallerArgs {
      target: Target::All,
      out: link.join("archive.tar.gz"),
      debug: false,
      system: false,
    };
    assert!(create(root, &args).is_err());
    assert!(!root.join("archive.tar.gz").exists());
    Ok(())
  }
}
