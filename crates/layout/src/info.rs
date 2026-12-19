use crate::{Layout, Paths, Role};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const SCHEMA_VERSION: u32 = 1;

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
  pub component: Role,
  pub version: String,
  pub git: GitInfo,
  pub environment: Environment,
  pub built_at: String,
  pub build: Build,
  pub paths: Paths,
}

impl BuildInfo {
  pub fn validate(&self, role: Role) -> Result<()> {
    ensure!(
      self.schema_version == SCHEMA_VERSION,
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
        "build" | "deploy" | "update" | "prepare" | "preview"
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
      .with_context(|| {
        format!("ビルド情報を読めません {}", path.display())
      })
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

#[cfg(test)]
mod tests {
  use super::*;
  use std::fs;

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
