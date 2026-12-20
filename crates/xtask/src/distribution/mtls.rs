//! Internal TLS issuance is opt-in and never rotates existing identities.
use super::{
  Destination, Entry, Policy, installed, scratch, transaction,
};
use crate::{
  certs,
  config::{self, TlsField},
  display,
  settings::{Revision, Source},
};
use anyhow::{Context, Result, ensure};
use sousarc_layout::{Layout, Role, absolute_root};
use std::path::{Path, PathBuf};

fn inspect(
  revisions: &[Revision],
  role: Role,
) -> Result<sousarc_config::Inspection> {
  let revision = revisions
    .iter()
    .find(|r| r.source.role == role)
    .context("両方のサーバーの設定が必要です。")?;
  let path = &revision.source.path;
  sousarc_config::validate(role, path, &revision.text)
    .map_err(|error| display::config_error(error, path).into())
}

pub(super) fn origin(revisions: &[Revision]) -> Result<String> {
  let url = inspect(revisions, Role::Content)?
    .authority_url
    .context("content.authority_url がありません。")?;
  Ok(url.to_string())
}

pub(super) struct Issuance {
  host: String,
  paths: Vec<PathBuf>,
  public: Vec<PathBuf>,
}

impl Issuance {
  pub fn new(
    root: &Path,
    revisions: &[Revision],
  ) -> Result<Self> {
    let authority = inspect(revisions, Role::Authority)?;
    let content = inspect(revisions, Role::Content)?;
    let url = content
      .authority_url
      .context("content.authority_url がありません。")?;
    ensure!(
      url.port_or_known_default() != Some(0),
      "content.authority_url の接続先ポートに 0 は指定できません。"
    );
    let host = url
      .host_str()
      .context("Authority のホスト名がありません。")?;
    let host = host
      .trim_start_matches('[')
      .trim_end_matches(']')
      .to_owned();
    let public = content
      .tls
      .iter()
      .filter(|(key, _)| {
        matches!(*key, "content.cert" | "content.key")
      })
      .map(|(_, path)| path.clone())
      .collect::<Vec<_>>();
    let mut paths = Vec::new();
    for field in config::TLS_FIELDS {
      if matches!(field, TlsField::WebCert | TlsField::WebKey) {
        continue;
      }
      let spec = field.spec();
      let name = format!("{}.{}", spec.role.name(), spec.key);
      let relative = Layout::new("", spec.role)
        .config_dir()
        .join(spec.default);
      let dest = root.join(&relative);
      ensure!(
        authority
          .tls
          .iter()
          .chain(&content.tls)
          .any(|(key, path)| *key == name && path == &dest),
        "{name} を既定の {} に戻すか、内部 TLS の証明書と鍵を別途用意してください。",
        spec.default
      );
      ensure!(
        !public.contains(&dest),
        "公開 HTTPS 用のパスと {name} が重複しています。別のパスを指定してください。"
      );
      paths.push(relative);
    }
    let issuance = Self {
      host,
      paths,
      public,
    };
    issuance.check_empty(root)?;
    Ok(issuance)
  }

  fn check_empty(&self, root: &Path) -> Result<()> {
    let mut missing = Vec::new();
    for relative in &self.paths {
      if !config::regular_file_exists(&root.join(relative))? {
        missing.push(display::path(relative));
      }
    }
    ensure!(
      !missing.is_empty(),
      "相互 TLS のファイルはすべて配置済みです。上書きしません。"
    );
    ensure!(
      missing.len() == self.paths.len(),
      "相互 TLS のファイルが一部だけ存在します。元の組から不足分を復元してください。\n{}",
      missing.join("\n")
    );
    Ok(())
  }

  pub fn stage(&self, root: &Path, stage: &Path) -> Result<()> {
    // The build and interactive confirmation can take time.
    self.check_empty(root)?;
    certs::stage_internal(stage, &self.host)?;
    for relative in &self.paths {
      ensure!(
        config::regular_file_exists(&stage.join(relative))?,
        "内部 TLS の生成が完了していません。"
      );
    }
    Ok(())
  }

  // Only after publication can an external HTTPS path (including a
  // previously dangling link) resolve to one of the new identities.
  // HTTPS material itself need not be installed or readable yet.
  pub fn check_published(&self, root: &Path) -> Result<()> {
    let public = self
      .public
      .iter()
      .filter_map(|path| path.canonicalize().ok())
      .collect::<Vec<_>>();
    for relative in &self.paths {
      ensure!(
        !public.contains(&root.join(relative).canonicalize()?),
        "公開 HTTPS と内部 TLS の保存先が重複しています。別のパスを指定してください。"
      );
    }
    Ok(())
  }
}

pub(super) fn report() {
  println!(
    "相互 TLS 用の 6 ファイルを配置しました。公開 HTTPS の証明書と秘密鍵は別途用意してください。"
  );
}

/// The existing deployment is locked throughout. The unchanged TOML
/// snapshots are rechecked by publish before and after the six additions.
pub(crate) fn issue_internal(dest: &Path) -> Result<()> {
  let root = absolute_root(dest)?;
  let system = root.parent().is_none();
  #[cfg(target_os = "linux")]
  ensure!(
    !system || nix::unistd::geteuid().is_root(),
    "/ への配置には root 権限が必要です。"
  );
  let dest = Destination::open(root, false)?;
  let root = &dest.root;
  let before = installed(root, true)?;
  ensure!(
    before.roles.len() == Role::ALL.len(),
    "同じルートに Authority と Content を展開してください。"
  );
  let revisions = Role::ALL
    .into_iter()
    .map(|role| {
      let source = Source::at_root(root, role)?;
      let text = source
        .original
        .clone()
        .context("配備先の設定ファイルがありません。")?;
      Ok(Revision { source, text })
    })
    .collect::<Result<Vec<_>>>()?;
  let issuance = Issuance::new(root, &revisions)?;
  let stage = scratch(system)?;
  issuance.stage(root, stage.path())?;
  let policy = Policy::new(system, &Role::ALL)?;
  let entries = issuance
    .paths
    .iter()
    .cloned()
    .map(|relative| Entry {
      relative,
      replace: false,
    })
    .collect::<Vec<_>>();
  transaction::publish(
    root,
    stage.path(),
    &entries,
    &policy,
    &revisions,
    || {
      issuance.check_published(root)?;
      ensure!(
        installed(root, true)? == before,
        "生成中に配備先が変更されました。"
      );
      for entry in &entries {
        policy.check(root, &root.join(&entry.relative))?;
      }
      Ok(())
    },
  )?;
  report();
  Ok(())
}
