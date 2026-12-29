use super::{bundle, transaction};
use crate::permissions::Policy;
use anyhow::{Context, Result, bail, ensure};
use sousarc_layout::{
  BuildInfo, Layout, Mode, Role, check_path, signature,
};
use std::{
  collections::BTreeMap,
  path::{Path, PathBuf},
};

/// Retain the separately signed Web record. A development root can have
/// different native and Web profiles after partial builds.
#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct Installed {
  pub roles: BTreeMap<Role, BuildInfo>,
  pub web: Option<BuildInfo>,
}

pub(super) fn present(path: &Path) -> Result<bool> {
  check_path(path)?;
  Ok(path.try_exists()?)
}

pub(super) fn managed(role: Role) -> Vec<PathBuf> {
  let layout = Layout::new("", role);
  let mut items =
    vec![layout.executable(), layout.build_info()];
  if role == Role::Content {
    items.push(layout.frontend());
    items.push(layout.web_info());
  }
  items.push(layout.manifest());
  items.push(layout.manifest_signature());
  items
}

fn discover(root: &Path, role: Role) -> Result<bool> {
  let layout = Layout::new(root, role);
  if present(&layout.manifest())? {
    return Ok(true);
  }
  for file in managed(role)
    .into_iter()
    .chain([Layout::new("", role).product_keys()])
  {
    let path = root.join(file);
    ensure!(
      !present(&path)?,
      "署名済み一覧がない既存の成果物を保護しました {}",
      path.display()
    );
  }
  Ok(false)
}

fn metadata(
  root: &Path,
  role: Role,
  complete: bool,
) -> Result<(BuildInfo, Option<BuildInfo>)> {
  let layout = Layout::new(root, role);
  signature::verify(root, role, complete).with_context(
    || {
      format!(
        "{} の署名または成果物を検証できません。",
        role.name()
      )
    },
  )?;
  let server = if present(&layout.build_info())? {
    let info = BuildInfo::read(&layout.build_info(), role)?;
    ensure!(
      info.build.target != "web",
      "Web の情報をサーバーには使えません。"
    );
    bundle::check_embedded(&layout)?;
    Some(info)
  } else {
    None
  };
  let web =
    if role == Role::Content && present(&layout.web_info())? {
      let info = BuildInfo::read(&layout.web_info(), role)?;
      ensure!(
        info.build.target == "web",
        "Web のビルド情報が不正です。"
      );
      Some(info)
    } else {
      None
    };
  if let (Some(a), Some(b)) = (&server, &web) {
    ensure!(
      a.build.mode == b.build.mode,
      "サーバーと Web の配置種別が異なります。"
    );
  }
  if role == Role::Content
    && (server.is_none() || web.is_none())
  {
    ensure!(
      !complete
        && server.as_ref().or(web.as_ref()).is_some_and(
          |info| info.build.mode == Mode::Development
        ),
      "Content のサーバーまたはフロントエンドがありません。"
    );
  }
  let info = server
    .or_else(|| web.clone())
    .context("ビルド情報がありません。")?;
  ensure!(
    (info.build.mode == Mode::System)
      == (root.parent().is_none()),
    "システム用の配備先を確認してください。"
  );
  Ok((info, web))
}

fn require_dir(
  path: &Path,
  root: &Path,
  policy: &Policy,
) -> Result<()> {
  ensure!(
    present(path)? && path.is_dir(),
    "ディレクトリがありません {}",
    path.display()
  );
  policy.check(root, path)
}

pub(super) fn check_role(
  root: &Path,
  role: Role,
  policy: &Policy,
  complete: bool,
) -> Result<(BuildInfo, Option<BuildInfo>)> {
  let layout = Layout::new(root, role);
  layout.check_system_trust_path()?;
  let info = metadata(root, role, complete)?;
  for path in [
    layout.config_dir(),
    layout.tls(),
    layout.data(),
    layout.db(),
    layout.connect_keys(),
    layout.connect_keys().join("public"),
    layout.connect_keys().join("private"),
    layout.log(),
    layout.cache(),
    layout.share(),
    layout.info(),
    layout.dictionaries(),
    layout.keys(),
    layout.product_keys(),
    layout.keys().join("private"),
    layout.keys().join("public"),
    layout.product_keys().join("private"),
    layout.product_keys().join("public"),
  ] {
    require_dir(&path, root, policy)?;
  }
  if role == Role::Authority {
    require_dir(&layout.images(), root, policy)?;
  } else {
    require_dir(&layout.assets(), root, policy)?;
    for sub in ["images", "fonts", "sounds"] {
      require_dir(&layout.assets().join(sub), root, policy)?;
    }
  }
  for file in [
    layout.config(),
    layout.keys().join("private/signature-priv.pem"),
    layout.keys().join("public/signature.pem"),
    layout
      .product_keys()
      .join("private")
      .join(format!("{}-priv.pem", role.product_key())),
    layout
      .product_keys()
      .join("public")
      .join(format!("{}.pem", role.product_key())),
    layout
      .product_keys()
      .join("public")
      .join(format!("{}.pem.sig", role.product_key())),
  ] {
    ensure!(
      present(&file)? && file.is_file(),
      "ファイルがありません {}",
      file.display()
    );
    policy.check(root, &file)?;
  }
  for item in managed(role) {
    let path = root.join(item);
    if present(&path)? {
      transaction::walk(&path, &|file| {
        policy.check(root, file)
      })?;
    }
  }
  Ok(info)
}

pub(super) fn installed(
  root: &Path,
  complete: bool,
) -> Result<Installed> {
  let mut roles = Vec::new();
  for role in Role::ALL {
    if discover(root, role)? {
      roles.push(role);
    }
  }
  if roles.is_empty() {
    let keys = Layout::new(root, Role::Authority).keys();
    ensure!(
      !present(&keys)?,
      "ビルド情報のない署名鍵が残っています。配置を確認してください。"
    );
    return Ok(Installed::default());
  }
  let policy = Policy::new(root.parent().is_none(), &roles)?;
  let mut found = Installed::default();
  for role in roles {
    let (info, web) =
      check_role(root, role, &policy, complete)?;
    if role == Role::Content {
      found.web = web;
    }
    if found
      .roles
      .values()
      .any(|other| other.build.mode != info.build.mode)
    {
      bail!("同じルートに異なる種別の配置があります。");
    }
    found.roles.insert(role, info);
  }
  Ok(found)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn dedicated_roots_still_require_signatures() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().canonicalize()?;
    let policy = Policy::new(false, &Role::ALL)?;
    for role in Role::ALL {
      let error =
        check_role(&root, role, &policy, true).unwrap_err();
      assert!(error.to_string().contains("署名"), "{error:#}");
    }
    Ok(())
  }
}
