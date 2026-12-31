use crate::info::PublicBuildInfo;
use crate::{
  BuildInfo, Layout, Mode, Role, ServerArgs, absolute_root,
  check_path, signature,
};
#[cfg(unix)]
use anyhow::Context;
use anyhow::{Result, ensure};
use sousarc_startup::StartupError;
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::{
  env, fs,
  io::{self, Write},
  path::{Component, Path, PathBuf},
};

#[expect(
  clippy::disallowed_methods,
  reason = "Emit the validated embedded build manifest verbatim"
)]
fn publish(info: PublicBuildInfo<'_>) -> io::Result<()> {
  let mut output = io::stdout().lock();
  output.write_all(info.bytes())?;
  output.flush()
}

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
      )
    };
    let embedded = embedded.ok_or_else(|| {
      StartupError::new(
        "ビルド情報の確認",
        "この実行ファイルにビルド情報がありません。",
        "cargo xtask dev-build または deploy で配置した実行ファイルを使用してください。",
      )
    })?;
    if self.build_info {
      let info = PublicBuildInfo::checked(embedded, role)
        .map_err(|_| diagnostic("ビルド情報の形式、役割、または配置パスが不正です。"))?;
      publish(info).map_err(|_| {
        StartupError::new(
          "ビルド情報の確認",
          "ビルド情報を出力できません。",
          "標準出力の接続先を確認してください。",
        )
      })?;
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
    let bytes = BuildInfo::read_bytes(&file).map_err(|_| {
      diagnostic("ビルド情報を読み取れません。")
    })?;
    if embedded.as_bytes() != bytes {
      return Err(diagnostic(
        "実行ファイルと配置されたビルド情報が一致しません。",
      ));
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
    if layout.root() == Path::new("/") {
      ensure!(mode == Mode::System, "unexpected mode");
      let user = User::from_name(layout.role().package())?
        .context("service account missing")?;
      ensure!(
        !user.uid.is_root() && user.uid == geteuid(),
        "wrong service account"
      );
    }
    layout.check_system_trust_path()?;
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

#[cfg(unix)]
fn check_trust_path(
  trust: &Path,
  metadata: impl Fn(&Path) -> std::io::Result<(u32, u32)>,
) -> Result<()> {
  check_path(trust)?;
  for part in trust.ancestors() {
    let (uid, mode) = metadata(part).with_context(|| {
      format!(
        "共通公開鍵のパスを検査できません {}",
        part.display()
      )
    })?;
    ensure!(
      uid == 0 && mode & 0o022 == 0,
      "共通公開鍵のパスの所有者または権限が不正です {}",
      part.display()
    );
  }
  Ok(())
}

impl Layout {
  /// On Unix, the service user must not be able to replace
  /// the system trust anchor or any of its ancestors.
  pub fn check_system_trust_path(&self) -> Result<()> {
    #[cfg(unix)]
    if self.root() == Path::new("/") {
      let trust = self.keys().join("public/signature.pem");
      check_trust_path(&trust, |part| {
        let meta = part.symlink_metadata()?;
        Ok((meta.uid(), meta.mode()))
      })?;
    }
    Ok(())
  }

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
    // Older layouts may lack these directories. The writer and key
    // store check ownership and open their own files under the lock.
    for dir in self.logging_directories() {
      check_path(&dir)?;
      match fs::symlink_metadata(dir) {
        Ok(meta) => {
          ensure!(meta.is_dir(), "invalid log directory")
        }
        Err(error)
          if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
      }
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
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  #[cfg(unix)]
  #[test]
  fn trust_path_checks_the_key_and_every_ancestor() -> Result<()>
  {
    let dir = tempfile::tempdir()?;
    let layout =
      Layout::new(dir.path().canonicalize()?, Role::Authority);
    let trust = layout.keys().join("public/signature.pem");
    let safe = |part: &Path| {
      if part == trust {
        (0, 0o644)
      } else {
        (0, 0o750)
      }
    };
    check_trust_path(&trust, |part| Ok(safe(part)))?;
    for bad in trust.ancestors() {
      for invalid in [(4242, 0o755), (0, 0o775), (0, 0o757)] {
        let result = check_trust_path(&trust, |part| {
          Ok(if part == bad { invalid } else { safe(part) })
        });
        assert!(result.is_err());
      }
    }
    Ok(())
  }

  #[cfg(unix)]
  #[test]
  fn trust_path_rejects_missing_metadata_and_links()
  -> Result<()> {
    let dir = tempfile::tempdir()?;
    let link = dir.path().canonicalize()?.join("public");
    let trust = link.join("signature.pem");
    assert!(
      check_trust_path(&trust, |_| {
        Err(std::io::ErrorKind::NotFound.into())
      })
      .is_err()
    );
    std::os::unix::fs::symlink("missing", &link)?;
    assert!(
      check_trust_path(&trust, |_| Ok((0, 0o755))).is_err()
    );
    Ok(())
  }

  #[test]
  fn dedicated_roots_skip_system_trust_permissions()
  -> Result<()> {
    let dir = tempfile::tempdir()?;
    for role in Role::ALL {
      Layout::new(dir.path(), role)
        .check_system_trust_path()?;
    }
    Ok(())
  }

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
  fn logging_directories_are_role_scoped_and_optional_for_old_trees()
  -> Result<()> {
    let dir = tempfile::tempdir()?;
    for role in Role::ALL {
      let layout = Layout::new(dir.path(), role);
      assert_eq!(
        layout.log_state(),
        layout.data().join("log-state")
      );
      assert_eq!(
        layout.log_maintenance(),
        layout.log_state().join("maintenance")
      );
      assert_eq!(
        layout.log_keys(),
        (role == Role::Authority)
          .then(|| layout.data().join("log-keys"))
      );
      assert_eq!(
        layout.log_admin(),
        (role == Role::Authority)
          .then(|| layout.data().join("log-admin"))
      );
      let paths = serde_json::to_string(layout.paths())?;
      assert!(
        !paths.contains("log-state")
          && !paths.contains("log-keys")
          && !paths.contains("log-admin")
      );
      for folder in [
        layout.db(),
        layout.connect_keys(),
        layout.cache(),
        layout.log(),
      ] {
        fs::create_dir_all(folder)?;
      }
      if role == Role::Authority {
        fs::create_dir_all(layout.images())?;
      }
      layout.check_runtime_paths()?;
      fs::create_dir_all(layout.log_state())?;
      fs::write(layout.log_maintenance(), b"invalid")?;
      assert!(layout.check_runtime_paths().is_err());
      fs::remove_file(layout.log_maintenance())?;
      #[cfg(unix)]
      {
        let link = layout
          .log_keys()
          .unwrap_or_else(|| layout.log_maintenance());
        std::os::unix::fs::symlink(dir.path(), &link)?;
        assert!(layout.check_runtime_paths().is_err());
      }
    }
    Ok(())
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
