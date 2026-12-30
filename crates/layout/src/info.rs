use crate::{Layout, Paths, Role};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::Path;
use time::{
  OffsetDateTime, format_description::well_known::Rfc3339,
};

pub const SCHEMA_VERSION: u32 = 2;

#[derive(
  Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
  Development,
  Deployment,
  System,
}

#[derive(
  Clone, Debug, Eq, PartialEq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct GitInfo {
  pub commit: String,
  pub branch: Option<String>,
  pub dirty: bool,
}

#[derive(
  Clone, Debug, Eq, PartialEq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct Environment {
  pub os: String,
  pub arch: String,
  pub rustc: String,
  pub cargo: String,
  pub target: String,
}

#[derive(
  Clone, Debug, Eq, PartialEq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct Build {
  pub command: String,
  pub mode: Mode,
  pub target: String,
  pub release: bool,
  /// Informational only. Never use a build host path to find deployed data.
  pub destination: String,
}

#[derive(
  Clone, Debug, Eq, PartialEq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct BuildInfo {
  pub schema_version: u32,
  /// Version 1 predates SSDF metadata. Its original signed bytes must
  /// remain valid when inspected or upgraded by a newer installer.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub ssdf_schema_version: Option<u8>,
  /// Absent in legacy v1/v2 records and in Web-only metadata.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub log_schema_version: Option<u8>,
  pub component: Role,
  pub version: String,
  pub git: GitInfo,
  pub environment: Environment,
  pub built_at: String,
  pub build: Build,
  pub paths: Paths,
}

pub(crate) struct PublicBuildInfo<'a>(&'a [u8]);

impl<'a> PublicBuildInfo<'a> {
  pub(crate) fn checked(
    embedded: &'a str,
    role: Role,
  ) -> Result<Self> {
    BuildInfo::check_public(embedded.as_bytes(), role)?;
    Ok(Self(embedded.as_bytes()))
  }

  pub(crate) fn bytes(&self) -> &[u8] {
    self.0
  }
}

impl BuildInfo {
  pub const NATIVE_TARGET: &'static str =
    include_str!(concat!(env!("OUT_DIR"), "/target"));

  /// Only newly generated, native, canonical metadata may be sent
  /// to stdout. Older signed files still use `decode` when upgrading.
  pub fn check_public(bytes: &[u8], role: Role) -> Result<()> {
    ensure!(
      bytes.len() <= 64 * 1024,
      "ビルド情報が大きすぎます。"
    );
    let info = Self::decode(bytes, role)?;
    let env = &info.environment;
    let system = info.build.mode == Mode::System;
    ensure!(
      info.schema_version == SCHEMA_VERSION
        && info.log_schema_version
          == (info.build.target != "web")
            .then_some(crate::LOG_SCHEMA_VERSION)
        && info.version == env!("CARGO_PKG_VERSION")
        && info.git.branch.is_none()
        && env.os == std::env::consts::OS
        && env.arch == std::env::consts::ARCH
        && env.target == Self::NATIVE_TARGET
        && tool_version(&env.rustc, "rustc ")
        && tool_version(&env.cargo, "cargo ")
        && info.build.destination
          == if system { "/" } else { "." }
        && info.built_at.ends_with('Z')
        && OffsetDateTime::parse(&info.built_at, &Rfc3339)
          .ok()
          .and_then(|date| date.format(&Rfc3339).ok())
          .as_ref()
          == Some(&info.built_at)
        && serde_json::to_vec(&info)? == bytes,
      "公開できないビルド情報です。"
    );
    Ok(())
  }

  pub fn validate(&self, role: Role) -> Result<()> {
    ensure!(
      matches!(
        (self.schema_version, self.ssdf_schema_version),
        (1, None) | (SCHEMA_VERSION, Some(1..))
      ) && self.log_schema_version.is_none_or(|version| {
        self.schema_version == SCHEMA_VERSION
          && self.build.target != "web"
          && version != 0
      }),
      "未対応のビルド情報の形式です。"
    );
    ensure!(
      self.component == role,
      "ビルド情報のサーバー種別が一致しません。"
    );
    ensure!(
      self.paths == Paths::for_role(role),
      "ビルド情報の配置パスが正しくありません。"
    );
    ensure!(
      matches!(self.git.commit.len(), 40 | 64)
        && self
          .git
          .commit
          .bytes()
          .all(|b| b.is_ascii_hexdigit()),
      "Git コミット情報を確認できません。"
    );
    let env = &self.environment;
    ensure!(
      [
        &self.version,
        &self.built_at,
        &self.build.destination,
        &env.os,
        &env.arch,
        &env.target,
        &env.rustc,
        &env.cargo
      ]
      .iter()
      .all(|v| !v.trim().is_empty()),
      "ビルド情報に空の必須値があります。"
    );
    ensure!(
      matches!(
        self.build.command.as_str(),
        "build"
          | "dev-build"
          | "deploy"
          | "update"
          | "prepare"
          | "preview"
      ) && (self.build.target == role.name()
        || matches!(
          self.build.target.as_str(),
          "all" | "servers"
        )
        || (role == Role::Content
          && self.build.target == "web")),
      "ビルドのコマンドまたは対象が不正です。"
    );
    Ok(())
  }

  pub fn read_bytes(path: &Path) -> Result<Vec<u8>> {
    crate::signature::files::read_limited(path, 64 * 1024)
      .context("ビルド情報を読めません。")
  }

  pub fn read(path: &Path, role: Role) -> Result<Self> {
    Self::decode(&Self::read_bytes(path)?, role)
  }

  pub fn decode(bytes: &[u8], role: Role) -> Result<Self> {
    let info: Self =
      serde_json::from_slice(bytes).map_err(|_| {
        anyhow::anyhow!(
          "ビルド情報の JSON 形式が正しくありません。"
        )
      })?;
    info.validate(role)?;
    Ok(info)
  }

  pub fn layout(
    &self,
    root: &Path,
    role: Role,
  ) -> Result<Layout> {
    self.validate(role)?;
    Ok(Layout {
      paths: self.paths.clone(),
      root: root.to_owned(),
      role,
    })
  }
}

fn tool_version(value: &str, prefix: &str) -> bool {
  let Some(v) = value.strip_prefix(prefix) else {
    return false;
  };
  let number = |s: &str| {
    s.parse::<u32>().is_ok_and(|n| n.to_string() == s)
  };
  let release = match v.split_once('-') {
    Some((release, channel))
      if matches!(channel, "nightly" | "beta" | "dev")
        || channel
          .strip_prefix("beta.")
          .is_some_and(number) =>
    {
      release
    }
    Some(_) => return false,
    None => v,
  };
  let mut fields = release.split('.');
  (0..3).all(|_| fields.next().is_some_and(number))
    && fields.next().is_none()
}

#[cfg(test)]
mod tests {
  use super::*;
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;
  use std::fs;

  #[test]
  fn public_build_info_rejects_arbitrary_fields_and_encodings()
  {
    let role = Role::Content;
    let mut info = BuildInfo {
      schema_version: SCHEMA_VERSION,
      ssdf_schema_version: Some(15),
      log_schema_version: Some(crate::LOG_SCHEMA_VERSION),
      component: role,
      version: env!("CARGO_PKG_VERSION").into(),
      git: GitInfo {
        commit: "a".repeat(40),
        branch: None,
        dirty: true,
      },
      environment: Environment {
        arch: std::env::consts::ARCH.into(),
        os: std::env::consts::OS.into(),
        cargo: "cargo 1.90.0".into(),
        rustc: "rustc 1.90.0-nightly".into(),
        target: BuildInfo::NATIVE_TARGET.into(),
      },
      built_at: "2026-03-18T12:54:01.15Z".into(),
      build: Build {
        command: "build".into(),
        mode: Mode::Development,
        target: "servers".into(),
        release: false,
        destination: ".".into(),
      },
      paths: Paths::for_role(role),
    };
    let bytes = serde_json::to_vec(&info).unwrap();
    assert!(BuildInfo::check_public(&bytes, role).is_ok());
    assert!(
      BuildInfo::check_public(&bytes, Role::Authority).is_err()
    );
    let mut extra = bytes;
    extra.push(b'\n');
    assert!(BuildInfo::check_public(&extra, role).is_err());
    let original = info.clone();
    for i in 0..9 {
      info = original.clone();
      let secret = "CANARY".to_owned();
      match i {
        0 => info.git.branch = Some(secret),
        1 => {
          info.environment.cargo = "cargo 1.90.0 CANARY".into()
        }
        2 => {
          info.environment.rustc = "rustc 1.90.0-CANARY".into()
        }
        3 => info.environment.target = secret,
        4 => info.environment.arch = secret,
        5 => info.environment.os = secret,
        6 => info.built_at = secret,
        7 => info.version = secret,
        _ => info.build.destination = secret,
      }
      let bytes = serde_json::to_vec(&info).unwrap();
      // Migration still reads signed, legacy metadata.
      assert!(BuildInfo::decode(&bytes, role).is_ok());
      assert!(BuildInfo::check_public(&bytes, role).is_err());
    }
  }

  #[test]
  fn only_current_builds_advertise_the_document_schema() {
    let mut json = serde_json::json!({
      "schema_version": 1, "component":"authority",
      "version":"0.3.0", "built_at":"2026-01-01T00:00:00Z",
      "git":{"commit":"0".repeat(40),"dirty":false},
      "environment":{"os":"linux","arch":"x86_64","rustc":"test","cargo":"test","target":"host"},
      "build":{"command":"build","mode":"development","target":"all","release":false,"destination":"/tmp/dev"},
      "paths":Paths::for_role(Role::Authority),
    });
    let read = |v: &serde_json::Value| {
      BuildInfo::decode(
        v.to_string().as_bytes(),
        Role::Authority,
      )
    };
    assert_eq!(read(&json).unwrap().ssdf_schema_version, None);
    json["log_schema_version"] = 1.into();
    assert!(read(&json).is_err());
    json
      .as_object_mut()
      .unwrap()
      .remove("log_schema_version");
    json["schema_version"] = SCHEMA_VERSION.into();
    assert!(read(&json).is_err());
    json["ssdf_schema_version"] = 0.into();
    assert!(read(&json).is_err());
    json["ssdf_schema_version"] = 9.into();
    assert_eq!(
      read(&json).unwrap().ssdf_schema_version,
      Some(9)
    );
    assert_eq!(read(&json).unwrap().log_schema_version, None);
    json["log_schema_version"] = 0.into();
    assert!(read(&json).is_err());
    json["log_schema_version"] = 1.into();
    assert_eq!(
      read(&json).unwrap().log_schema_version,
      Some(1)
    );
    for version in [1, SCHEMA_VERSION + 1] {
      json["schema_version"] = version.into();
      assert!(read(&json).is_err());
    }
  }

  #[test]
  fn build_info_requires_a_bounded_regular_file() -> Result<()>
  {
    let root = tempfile::tempdir()?;
    assert!(BuildInfo::read_bytes(root.path()).is_err());
    let path = root.path().join("info.json");
    fs::write(&path, vec![b'x'; 65536])?;
    assert_eq!(BuildInfo::read_bytes(&path)?.len(), 65536);
    fs::write(&path, vec![b'x'; 65537])?;
    assert!(BuildInfo::read_bytes(&path).is_err());
    #[cfg(unix)]
    {
      fs::write(&path, b"{}")?;
      let link = root.path().join("info-link.json");
      std::os::unix::fs::symlink(&path, &link)?;
      assert!(BuildInfo::read_bytes(&link).is_err());
      fs::hard_link(&path, root.path().join("other.json"))?;
      assert!(BuildInfo::read_bytes(&path).is_err());
    }
    Ok(())
  }
}
