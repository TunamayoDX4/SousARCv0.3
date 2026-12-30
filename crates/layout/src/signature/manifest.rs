use super::files;
use crate::{Layout, Role};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, io, path::Path};

const VERSION: u32 = 1;

#[derive(Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Artifact {
  path: String,
  sha256: String,
}

#[derive(Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Manifest {
  schema_version: u32,
  role: Role,
  files: Vec<Artifact>,
}

impl Manifest {
  pub fn decode(bytes: &[u8], role: Role) -> Result<Self> {
    let manifest: Self = serde_json::from_slice(bytes)
      .context("マニフェストの形式が正しくありません。")?;
    ensure!(
      manifest.schema_version == VERSION
        && manifest.role == role,
      "マニフェストの版またはサーバー種別が一致しません。"
    );
    Ok(manifest)
  }

  pub fn collect(
    layout: &Layout,
    complete: bool,
  ) -> Result<Self> {
    let mut manifest = Self {
      schema_version: VERSION,
      role: layout.role(),
      files: Vec::new(),
    };
    let binary = files::is_file(&layout.executable())?;
    let info = files::is_file(&layout.build_info())?;
    ensure!(
      binary == info,
      "サーバーの実行ファイルとビルド情報が揃っていません。"
    );
    if binary {
      manifest.add(layout, &layout.executable())?;
      manifest.add(layout, &layout.build_info())?;
    }

    if layout.role() == Role::Content {
      let frontend = files::is_dir(&layout.frontend())?;
      let web_info = files::is_file(&layout.web_info())?;
      ensure!(
        frontend == web_info,
        "Web の成果物とビルド情報が揃っていません。"
      );
      ensure!(
        binary || frontend,
        "Content の成果物がありません。"
      );
      ensure!(
        !complete || (binary && frontend),
        "Content のサーバーと Web の成果物が必要です。"
      );
      if frontend {
        check_frontend(&layout.frontend())?;
        manifest.add_tree(layout, &layout.frontend())?;
        manifest.add(layout, &layout.web_info())?;
      }
    } else {
      ensure!(binary, "Authority の成果物がありません。");
    }

    manifest.files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(manifest)
  }

  fn add_tree(
    &mut self,
    layout: &Layout,
    dir: &Path,
  ) -> Result<()> {
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
      ensure!(files::is_dir(&dir)?, "成果物がありません。");
      for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
          pending.push(path);
        } else {
          self.add(layout, &path)?;
        }
      }
    }
    Ok(())
  }

  fn add(
    &mut self,
    layout: &Layout,
    path: &Path,
  ) -> Result<()> {
    self.files.push(Artifact::collect(layout.root(), path)?);
    Ok(())
  }
}

impl Artifact {
  pub(super) fn collect(
    root: &Path,
    path: &Path,
  ) -> Result<Self> {
    let relative = path.strip_prefix(root)?;
    let mut logical = String::new();
    for component in relative.components() {
      let part = component.as_os_str().to_str().context(
        "成果物のファイル名が UTF-8 ではありません。",
      )?;
      ensure!(
        !part.contains('\\'),
        "成果物のファイル名が正しくありません。"
      );
      logical.push('/');
      logical.push_str(part);
    }

    let mut file = files::open(path)?;
    let mut hasher = Sha256::new();
    io::copy(&mut file, &mut hasher)?;
    Ok(Self {
      path: logical,
      sha256: format!("{:x}", hasher.finalize()),
    })
  }
}

fn check_frontend(frontend: &Path) -> Result<()> {
  files::require_file(&frontend.join("index.html"))?;
  let assets = frontend.join("assets");
  ensure!(
    files::is_dir(&assets)?,
    "Web の assets ディレクトリがありません。"
  );
  let mut js = false;
  let mut wasm = false;
  for entry in fs::read_dir(&assets)? {
    let path = entry?.path();
    if path.symlink_metadata()?.is_dir() {
      continue;
    }
    files::require_file(&path)?;
    match path.extension().and_then(|ext| ext.to_str()) {
      Some("js") => js = true,
      Some("wasm") => wasm = true,
      _ => {}
    }
  }
  ensure!(
    js && wasm,
    "Web の JavaScript または WASM がありません。"
  );
  Ok(())
}
