use super::{PREFLIGHT, Preview, classified};
use crate::display::{config_error, path as safe_path};
use anyhow::Result;
use sousarc_config::{AuthorityFile, ContentFile, Storage};
use sousarc_layout::{
  BuildInfo, Layout, Mode, Role, check_path, signature,
};
use sousarc_startup::{StartupError, io_cause};
use std::{
  fs::File,
  net::{IpAddr, Ipv4Addr, Ipv6Addr},
  path::{Path, PathBuf},
};

pub(super) struct Settings {
  pub(super) postgres: bool,
  // With a dynamic port the actual endpoint is unknown until bind.
  pub(super) https_base: Option<String>,
}

pub(super) fn check_managed_file(
  path: &Path,
) -> Result<(), String> {
  check_path(path).map_err(|_| {
    "管理パスにリンクまたは不正な経路があります。".to_owned()
  })?;
  check_file(path)
}

fn check_file(path: &Path) -> Result<(), String> {
  let metadata =
    path.metadata().map_err(|error| io_cause(&error))?;
  if metadata.is_file() {
    File::open(path)
      .map(|_| ())
      .map_err(|error| io_cause(&error))
  } else {
    Err("通常のファイルが必要です。".to_owned())
  }
}

impl Preview {
  fn layouts(&self) -> [Layout; 2] {
    Role::ALL.map(|role| Layout::new(&self.root, role))
  }

  pub(super) fn binaries(&self) -> [PathBuf; 2] {
    self.layouts().map(|layout| layout.executable())
  }

  pub(super) fn root_arg(&self) -> String {
    // This is an actual argv entry, also matched against the running unit.
    format!("--sousarc-root-dir={}", self.root.display())
  }

  pub(super) fn ca(&self) -> PathBuf {
    self.layouts()[1].tls().join("public-ca.pem")
  }

  fn database_env(&self) -> PathBuf {
    self.layouts()[0].config_dir().join("database.env")
  }

  pub(super) fn database_env_glob(&self) -> String {
    // EnvironmentFile supports globs. Quote their metacharacters so a
    // deployment path always refers to exactly one file.
    let mut escaped = String::new();
    for ch in self.database_env().to_string_lossy().chars() {
      if matches!(ch, '\\' | '*' | '?' | '[' | ']') {
        escaped.push('\\');
      }
      escaped.push(ch);
    }
    escaped
  }

  pub(super) fn check_paths(&self) -> Result<Settings> {
    for path in self.binaries() {
      check_managed_file(&path).map_err(|cause| {
        StartupError::new(
          PREFLIGHT,
          cause,
          "対象の開発用ルートで cargo xtask dev-build を実行してサーバーを配備してください。",
        )
        .with_target(safe_path(&path))
      })?;
    }
    let [authority, content] = self.layouts();
    for layout in [&authority, &content] {
      let file = layout.config();
      check_managed_file(&file).map_err(|cause| {
        StartupError::new(
          PREFLIGHT,
          cause,
          "配備ルートの etc/sousarc に各サーバーの設定を用意してください。",
        )
        .with_config(Path::new(&safe_path(&file)))
      })?;
    }
    let authority_file = authority.config();
    let (authority_config, inspected) =
      AuthorityFile::read_with_inspection(&authority).map_err(
        |e| {
          let error = config_error(e, &authority_file);
          if safe_path(&authority_file)
            == crate::display::HIDDEN
          {
            error.with_target(crate::display::HIDDEN)
          } else {
            error
          }
        },
      )?;
    let postgres = matches!(
      authority_config.storage,
      Storage::Postgresql { .. }
    );
    if postgres {
      let file = self.database_env();
      check_managed_file(&file).map_err(|cause| {
        StartupError::new(
          PREFLIGHT,
          cause,
          "起動ユーザーが読み取れる database.env を用意し、PostgreSQL 接続用の環境変数を設定してください。",
        )
        .with_target(safe_path(&file))
      })?;
    }

    let content_file = content.config();
    let (_, config) =
      ContentFile::read_with_inspection(&content_file)
        .map_err(|e| config_error(e, &content_file))?;
    for (file, fields) in [
      (&authority_file, &inspected.tls),
      (&content_file, &config.tls),
    ] {
      for (setting, path) in fields {
        check_file(path).map_err(|cause| {
          StartupError::new(
            PREFLIGHT,
            cause,
            "設定ファイルに対応する TLS ファイルを配置し、起動ユーザーの読み取り権限を確認してください。",
          )
          .with_config(Path::new(&safe_path(file)))
          .with_setting(*setting)
          .with_target(safe_path(path))
        })?;
      }
    }

    let mut listen = config.listen;
    // Probe the local listener even behind a proxy. Only the public
    // path is shared with the external URL.
    let mount = config
      .public_url
      .as_ref()
      .map(|url| url.path().to_owned())
      .unwrap_or_default();
    let failure = |cause| {
      StartupError::new(
      PREFLIGHT,
      cause,
      "cargo xtask check startup --dest DIR で問題のある項目を確認し、修正してください。",
    ).with_target(safe_path(&self.root))
    };
    let report = sousarc_installer::checks::preview_preflight(
      &self.root, inspected, config,
    )
    .map_err(|error| {
      failure(classified(&error, "起動構成を確認できません。"))
    })?;
    if report.failures > 0 {
      let details =
        report.lines.join("\n").replace('\n', "\n　");
      return Err(failure(format!("設定・TLS・辞書・保存先の確認で {} 件の問題を検出しました。", report.failures))
        .with_note(details).into());
    }
    for warning in report.lines {
      eprintln!("{warning}");
    }
    if listen.ip().is_unspecified() {
      listen.set_ip(if listen.is_ipv4() {
        IpAddr::V4(Ipv4Addr::LOCALHOST)
      } else {
        IpAddr::V6(Ipv6Addr::LOCALHOST)
      });
    }
    Ok(Settings {
      postgres,
      https_base: (listen.port() != 0)
        .then(|| format!("https://{listen}{mount}")),
    })
  }

  pub(super) fn verify_artifacts(&self) -> Result<()> {
    for layout in self.layouts() {
      let file = layout.build_info();
      check_managed_file(&file).map_err(|cause| StartupError::new(
        PREFLIGHT,
        cause,
        "cargo xtask dev-build で開発用の成果物を作成してください。",
      ).with_target(safe_path(&file)))?;
      let info = BuildInfo::read(&file, layout.role())
        .map_err(|error| StartupError::new(
          PREFLIGHT,
          classified(&error, "サーバーのビルド情報を確認できません。"),
          "cargo xtask dev-build で開発用の成果物を作成してください。",
        ).with_target(safe_path(&file)))?;
      if info.build.mode != Mode::Development {
        return Err(StartupError::new(
          PREFLIGHT,
          "開発用の配備が必要です。",
          "SOUSARC_ROOT_DIR に開発用ルートを指定してください。",
        ).with_target(safe_path(&self.root)).into());
      }
      signature::verify(&self.root, layout.role(), true)
        .map_err(|error| {
          StartupError::new(
            PREFLIGHT,
            classified(
              &error,
              "成果物または署名の検査に失敗しました。",
            ),
            "cargo xtask verify --dest DIR で検査し、必要な成果物を cargo xtask dev-build で作成してください。",
          )
          .with_target(safe_path(&layout.manifest()))
        })?;
    }
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::display::HIDDEN;
  use std::fs;

  fn fixture(root: PathBuf) -> Result<Preview> {
    let preview = Preview {
      workspace: root.clone(),
      root,
    };
    let certs = preview.root.join("certs");
    sousarc_installer::generate_dev_certs(&certs)?;
    for layout in preview.layouts() {
      fs::create_dir_all(layout.bin())?;
      fs::write(layout.executable(), "test")?;
      fs::create_dir_all(layout.config_dir())?;
      for entry in fs::read_dir(&certs)? {
        let entry = entry?;
        fs::copy(
          entry.path(),
          layout.config_dir().join(entry.file_name()),
        )?;
      }
    }
    let [authority, content] = preview.layouts();
    fs::write(
      authority.config(),
      r#"
[auth]
public_origin = "https://localhost:8443"
rp_id = "localhost"
[authority]
listen = "127.0.0.1:9443"
cert = "authority.pem"
key = "authority.key"
client_ca = "client-ca.pem"
[storage]
driver = "fjall"
"#,
    )?;
    fs::write(
      content.config(),
      r#"
[content]
authority_url = "https://localhost:9443"
listen = "0.0.0.0:8443"
cert = "web.pem"
key = "web.key"
authority_ca = "authority-ca.pem"
client_cert = "client.pem"
client_key = "client.key"
"#,
    )?;
    Ok(preview)
  }

  #[test]
  fn preflight_masks_only_the_display_of_tls_paths()
  -> Result<()> {
    let dir = tempfile::tempdir()?;
    let preview = fixture(dir.path().to_owned())?;
    let [authority, _] = preview.layouts();
    let original = fs::read_to_string(authority.config())?;
    for name in [
      "-----BEGIN PRIVATE KEY-----private-key",
      "private-control\x1B[31m",
      "https://user:private-token@example.invalid/key",
    ] {
      fs::write(
        authority.config(),
        original.replace(
          "key = \"authority.key\"",
          &format!(
            "key = \"{}\"",
            name.replace('\x1B', "\\u001B")
          ),
        ),
      )?;
      let error =
        preview.check_paths().err().unwrap().to_string();
      assert!(error.contains("authority.key"));
      assert!(error.contains("authority-server.toml"));
      assert!(error.contains(HIDDEN));
      assert!(!error.contains("private-"));
      assert!(!error.contains('\x1B'));

      let key = authority.config_dir().join(name);
      fs::create_dir_all(key.parent().unwrap())?;
      fs::copy(
        authority.config_dir().join("authority.key"),
        &key,
      )?;
      let settings = preview.check_paths()?;
      assert!(!settings.postgres);
      assert_eq!(
        settings.https_base.as_deref(),
        Some("https://127.0.0.1:8443")
      );
    }
    Ok(())
  }

  #[test]
  fn preflight_hides_the_root_in_parser_and_artifact_errors()
  -> Result<()> {
    let dir = tempfile::tempdir()?;
    let preview =
      fixture(dir.path().join("private-root\x1B[31m"))?;
    let [authority, _] = preview.layouts();
    fs::write(authority.config(), "[authority")?;
    for error in [
      preview.check_paths().err().unwrap(),
      preview.verify_artifacts().unwrap_err(),
    ] {
      let message = format!("{error:#}");
      assert!(message.contains(HIDDEN));
      assert!(!message.contains("private-root"));
    }
    Ok(())
  }
}
