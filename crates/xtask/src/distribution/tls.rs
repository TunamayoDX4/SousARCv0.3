//! Each TLS issuance is opt-in and never rotates existing identities.
use super::{
  Destination, Entry, Policy, installed, scratch, transaction,
};
use crate::{
  certs,
  config::{self, Certificates},
  display,
  settings::{Decision, Revision, Source},
};
use anyhow::{Context, Result, ensure};
use clap::Args;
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

#[derive(Args, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct TlsOptions {
  /// Internal mTLS for a two-service deployment (default: existing).
  #[arg(long, value_enum, conflicts_with = "debug")]
  pub internal_tls: Option<Certificates>,
  /// Browser HTTPS for Content (default: existing). Generation uses a private CA.
  #[arg(long, value_enum, conflicts_with = "debug")]
  pub public_https: Option<Certificates>,
  /// DNS name for Content-only HTTPS generation. Paired deployments use auth.public_origin.
  #[arg(
    long,
    requires = "public_https",
    conflicts_with = "debug"
  )]
  pub public_host: Option<String>,
}

impl TlsOptions {
  pub(super) fn check_target(
    &self,
    roles: &[Role],
  ) -> Result<()> {
    let paired = roles.len() == Role::ALL.len();
    ensure!(
      paired
        || self.internal_tls != Some(Certificates::Generate),
      "相互 TLS の自動生成には Authority と Content の同時展開が必要です。個別に展開する場合は両方の展開後に keys mtls を実行してください。"
    );
    ensure!(
      roles.contains(&Role::Content)
        || self.public_https.is_none(),
      "公開 HTTPS の指定には Content の展開が必要です。"
    );
    ensure!(
      self.public_host.is_none()
        || (!paired
          && self.public_https == Some(Certificates::Generate)),
      "--public-host は Content 単独の --public-https generate で指定します。両サーバーの同時展開では auth.public_origin を使用します。"
    );
    Ok(())
  }

  pub(super) fn prompt(
    &self,
    revisions: &[Revision],
  ) -> Result<Decision<Self>> {
    let paired = revisions.len() == Role::ALL.len();
    let internal = if paired && self.internal_tls.is_none() {
      Some(
        inspect(revisions, Role::Content)?
          .authority_url
          .context("content.authority_url がありません。")?
          .as_str()
          .trim_end_matches('/')
          .to_owned(),
      )
    } else {
      None
    };
    let public = if paired && self.public_https.is_none() {
      Some(
        inspect(revisions, Role::Authority)?
          .public_origin
          .context("auth.public_origin がありません。")?
          .as_str()
          .trim_end_matches('/')
          .to_owned(),
      )
    } else {
      None
    };
    crate::menu::choose_tls(
      self,
      paired,
      internal.as_deref(),
      public.as_deref(),
    )
  }

  pub(super) fn plan(
    &self,
    root: &Path,
    revisions: &[Revision],
  ) -> Result<Vec<Issuance>> {
    let mut suites = Vec::new();
    if self.internal_tls == Some(Certificates::Generate) {
      suites.push(Issuance::new(
        root,
        revisions,
        Purpose::Internal,
        None,
      )?);
    }
    if self.public_https == Some(Certificates::Generate) {
      suites.push(Issuance::new(
        root,
        revisions,
        Purpose::Https,
        self.public_host.as_deref(),
      )?);
    }
    Ok(suites)
  }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Purpose {
  Internal,
  Https,
}

impl Purpose {
  fn label(self) -> &'static str {
    match self {
      Self::Internal => "相互 TLS",
      Self::Https => "公開 HTTPS",
    }
  }
}

pub(super) struct Issuance {
  purpose: Purpose,
  host: String,
  paths: Vec<PathBuf>,
  other: Vec<PathBuf>,
}

impl Issuance {
  fn new(
    root: &Path,
    revisions: &[Revision],
    purpose: Purpose,
    public_host: Option<&str>,
  ) -> Result<Self> {
    let content = inspect(revisions, Role::Content)?;
    let authority = revisions
      .iter()
      .any(|r| r.source.role == Role::Authority)
      .then(|| inspect(revisions, Role::Authority))
      .transpose()?;
    let host = match purpose {
      Purpose::Internal => {
        let url = content
          .authority_url
          .context("content.authority_url がありません。")?;
        ensure!(
          url.port_or_known_default() != Some(0),
          "content.authority_url の接続先ポートに 0 は指定できません。"
        );
        url
          .host_str()
          .context("Authority のホスト名がありません。")?
          .trim_start_matches('[')
          .trim_end_matches(']')
          .to_owned()
      }
      Purpose::Https => {
        let host = match &authority {
          Some(settings) => {
            let origin = settings
              .public_origin.as_ref()
              .context("auth.public_origin がありません。")?;
            ensure!(
              origin.port_or_known_default() != Some(0),
              "auth.public_origin のポートに 0 は指定できません。"
            );
            origin.host_str()
              .context("公開オリジンのホスト名がありません。")?
          }
          None => public_host.context("Content 単独の自動生成には --public-host で公開オリジンのホスト名を指定してください。")?,
        };
        certs::validate_public_host(host)?;
        host.to_owned()
      }
    };
    let https = purpose == Purpose::Https;
    let configured = content
      .tls
      .iter()
      .chain(authority.iter().flat_map(|a| &a.tls));
    let other = configured
      .clone()
      .filter(|(key, _)| {
        matches!(*key, "content.cert" | "content.key") != https
      })
      .map(|(_, path)| path.clone())
      .collect::<Vec<_>>();
    let mut paths = Vec::new();
    for field in config::TLS_FIELDS {
      if field.is_https() != https {
        continue;
      }
      let spec = field.spec();
      let name = format!("{}.{}", spec.role.name(), spec.key);
      let relative = Layout::new("", spec.role)
        .config_dir()
        .join(spec.default);
      let dest = root.join(&relative);
      ensure!(
        configured
          .clone()
          .any(|(key, path)| *key == name && path == &dest),
        "{name} を既定の {} に戻すか、{} の証明書と鍵を別途用意してください。",
        spec.default,
        purpose.label()
      );
      paths.push(relative);
    }
    if https {
      paths.push(
        Layout::new("", Role::Content)
          .tls()
          .join("public-ca.pem"),
      );
    }
    ensure!(
      !paths
        .iter()
        .any(|path| other.contains(&root.join(path))),
      "公開 HTTPS と内部 TLS の保存先が重複しています。別のパスを指定してください。"
    );
    let issuance = Self {
      purpose,
      host,
      paths,
      other,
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
      "{} のファイルはすべて配置済みです。上書きしません。",
      self.purpose.label()
    );
    ensure!(
      missing.len() == self.paths.len(),
      "{} のファイルが一部だけ存在します。元の組から不足分を復元してください。\n{}",
      self.purpose.label(),
      missing.join("\n")
    );
    Ok(())
  }

  pub fn stage(&self, root: &Path, stage: &Path) -> Result<()> {
    // The build and interactive confirmation can take time.
    self.check_empty(root)?;
    match self.purpose {
      Purpose::Internal => {
        certs::stage_internal(stage, &self.host)?
      }
      Purpose::Https => certs::stage_https(stage, &self.host)?,
    }
    for relative in &self.paths {
      ensure!(
        config::regular_file_exists(&stage.join(relative))?,
        "{} の生成が完了していません。",
        self.purpose.label()
      );
    }
    Ok(())
  }

  pub fn check_published(&self, root: &Path) -> Result<()> {
    certs::check_separation(
      self.paths.iter().map(|path| root.join(path)),
      &self.other,
    )
  }

  pub(super) fn report(&self) {
    match self.purpose {
      Purpose::Internal => {
        println!("相互 TLS 用の 6 ファイルを配置しました。")
      }
      Purpose::Https => println!(
        "公開 HTTPS 用の 3 ファイルを配置しました。利用端末で etc/sousarc/content/tls/public-ca.pem を信頼する設定が必要です。"
      ),
    }
  }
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
  let issuance =
    Issuance::new(root, &revisions, Purpose::Internal, None)?;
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
  issuance.report();
  Ok(())
}
