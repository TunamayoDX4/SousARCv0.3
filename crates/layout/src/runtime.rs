use crate::{
  BuildInfo, Layout, Mode, Role, ServerArgs, absolute_root,
  check_path, signature,
};
#[cfg(unix)]
use anyhow::Context;
use anyhow::{Result, ensure};
use sousarc_startup::StartupError;
use std::{
  env, fs,
  path::{Component, Path, PathBuf},
};

impl ServerArgs {
  /// Call once, before spawning threads or opening the application's DB.
  /// None means the requested diagnostic was printed successfully.
  pub fn initialize(
    &self,
    role: Role,
    embedded: Option<&str>,
  ) -> Result<Option<Layout>, StartupError> {
    let diagnostic = |cause: &str| {
      StartupError::new(
        "配備情報の確認",
        cause,
        "対象の --sousarc-root-dir を確認し、cargo xtask verify --dest DIR で配備を検査してください。",
      ).with_target(self.root_dir.display())
    };
    let embedded = embedded.ok_or_else(|| {
      StartupError::new(
        "ビルド情報の確認",
        "この実行ファイルにビルド情報がありません。",
        "cargo xtask build または deploy で配置した実行ファイルを使用してください。",
      )
    })?;
    if self.build_info {
      print!("{embedded}");
      return Ok(None);
    }
    #[cfg(unix)]
    {
      use nix::sys::stat::{Mode as Mask, umask};
      umask(Mask::S_IRWXG | Mask::S_IRWXO);
    }
    let root = absolute_root(&self.root_dir)
      .map_err(|_| diagnostic("ルートディレクトリが不正です。リンクと .. は使用できません。"))?;
    let layout = Layout::new(&root, role);
    let file = layout.build_info();
    check_path(&file).map_err(|_| {
      diagnostic("ビルド情報のパスを確認できません。")
    })?;
    let bytes = fs::read(&file).map_err(|_| {
      diagnostic("ビルド情報を読み取れません。")
        .with_target(file.display())
    })?;
    if embedded.as_bytes() != bytes {
      return Err(
        diagnostic(
          "実行ファイルと配置されたビルド情報が一致しません。",
        )
        .with_target(file.display()),
      );
    }
    let info =
      BuildInfo::decode(&bytes, role).map_err(|_| {
        diagnostic(
          "ビルド情報の形式、役割、または配置パスが不正です。",
        )
      })?;
    let layout = info
      .layout(&root, role)
      .map_err(|_| diagnostic("配置パスが不正です。"))?;
    check_identity(&layout, info.build.mode).map_err(|_| diagnostic("実行ファイルの配置、サービスの起動ユーザーまたは権限が不正です。"))?;
    signature::verify(&root, role, true).map_err(|_| diagnostic("公開鍵・成果物の署名検証に失敗しました。配備漏れやファイルの変更を確認してください。"))?;
    layout.check_runtime_paths().map_err(|_| {
      diagnostic(
        "設定または実行時データの配置に問題があります。",
      )
    })?;
    Ok(Some(layout))
  }
}

fn check_identity(layout: &Layout, mode: Mode) -> Result<()> {
  let executable = layout.executable();
  check_path(&executable)?;
  ensure!(
    env::current_exe()?.canonicalize()?
      == executable.canonicalize()?,
    "different executable"
  );
  #[cfg(unix)]
  {
    use nix::unistd::{User, geteuid};
    use std::os::unix::fs::MetadataExt;
    if layout.root() == Path::new("/") {
      ensure!(mode == Mode::System, "unexpected mode");
      let user = User::from_name(layout.role().package())?
        .context("service account missing")?;
      ensure!(
        !user.uid.is_root() && user.uid == geteuid(),
        "wrong service account"
      );
      // The installed trust anchor must not be replaceable by the service user.
      let trust = layout.keys().join("public/signature.pem");
      check_path(&trust)?;
      for part in trust.ancestors() {
        let meta = part.symlink_metadata()?;
        ensure!(
          meta.uid() == 0 && meta.mode() & 0o022 == 0,
          "unsafe trust path"
        );
      }
    }
    #[cfg(target_os = "linux")]
    {
      // current_exe() is a path. Re-check the actual running inode as well.
      let running = fs::metadata("/proc/self/exe")?;
      let installed = fs::metadata(&executable)?;
      ensure!(
        (running.dev(), running.ino())
          == (installed.dev(), installed.ino()),
        "executable replaced"
      );
    }
  }
  #[cfg(not(unix))]
  let _ = mode;
  Ok(())
}

impl Layout {
  fn check_runtime_paths(&self) -> Result<()> {
    check_path(&self.config())?;
    for dir in [
      self.data(),
      self.db(),
      self.connect_keys(),
      self.cache(),
      self.log(),
    ] {
      check_path(&dir)?;
      ensure!(dir.is_dir(), "missing runtime directory");
    }
    if self.role() == Role::Authority {
      check_path(&self.images())?;
      ensure!(
        self.images().is_dir(),
        "missing image directory"
      );
    }
    Ok(())
  }

  /// Only directories below the deployed dictionary collection are eligible.
  pub fn dictionary(
    &self,
    name: &Path,
  ) -> Result<PathBuf, StartupError> {
    let failure = || {
      StartupError::new(
        "検索辞書の配置",
        "辞書の指定が不正です。",
        "usr/share/sousarc/dictionaries 配下のディレクトリ名を指定してください。",
      )
      .with_config(&self.config())
      .with_setting(format!("{}.search_dictionary", self.role().name()))
    };
    if name.as_os_str().is_empty()
      || !name
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
    {
      return Err(failure());
    }
    let dir = self.dictionaries().join(name);
    check_path(&dir).map_err(|_| failure())?;
    Ok(dir)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use clap::Parser;

  #[derive(Parser)]
  struct TestArgs {
    #[command(flatten)]
    args: ServerArgs,
  }

  #[test]
  fn cli_overrides_environment_without_process_global_mutation()
  {
    use clap::{CommandFactory, FromArgMatches};
    let mut cmd = TestArgs::command()
      .mut_arg("root_dir", |arg| arg.env("CARGO_PKG_NAME"));
    let cli = cmd
      .try_get_matches_from_mut([
        "app",
        "--sousarc-root-dir=/custom",
      ])
      .unwrap();
    assert_eq!(
      TestArgs::from_arg_matches(&cli).unwrap().args.root_dir,
      Path::new("/custom")
    );
    let fallback =
      cmd.try_get_matches_from_mut(["app"]).unwrap();
    assert_eq!(
      TestArgs::from_arg_matches(&fallback)
        .unwrap()
        .args
        .root_dir,
      Path::new(env!("CARGO_PKG_NAME"))
    );
  }

  #[test]
  fn dictionary_cannot_escape_the_root() {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path(), Role::Authority);
    assert!(layout.dictionary(Path::new("../etc")).is_err());
    assert!(layout.dictionary(Path::new("/etc")).is_err());
    assert_eq!(
      layout.dictionary(Path::new("ipadic")).unwrap(),
      layout.dictionaries().join("ipadic")
    );
  }
}
