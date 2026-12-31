use crate::Role;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Unix-style absolute paths *inside* a SousARC tree, including on Windows.
/// Only this module turns them into host paths, after a schema check.
#[derive(
  Clone, Debug, Eq, PartialEq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct Paths {
  pub bin: String,
  pub executable: String,
  pub share: String,
  pub info: String,
  pub build_info: String,
  pub manifest: String,
  pub manifest_signature: String,
  pub keys: String,
  pub product_keys: String,
  pub dictionaries: String,
  pub config_dir: String,
  pub config: String,
  pub tls: String,
  pub data: String,
  pub db: String,
  pub connect_keys: String,
  pub log: String,
  pub cache: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub images: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub assets: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub frontend: Option<String>,
}

const SHARE: &str = "/usr/share/sousarc";

impl Paths {
  // Derived paths keep the signed build-info format compatible with
  // existing deployments.
  pub fn log_state(&self) -> String {
    format!("{}/log-state", self.data)
  }

  pub fn log_keys(&self) -> Option<String> {
    self
      .images
      .as_ref()
      .map(|_| format!("{}/log-keys", self.data))
  }

  pub fn for_role(role: Role) -> Self {
    let name = role.name();
    let data = format!("/var/lib/sousarc/{name}");
    let etc = format!("/etc/sousarc/{name}");
    let info = format!("{SHARE}/info");
    let manifest = format!("{info}/manifest-{name}.json");
    Self {
      bin: "/usr/bin".into(),
      executable: format!("/usr/bin/{}", role.executable()),
      share: SHARE.into(),
      build_info: format!("{info}/build-info-{name}.json"),
      manifest_signature: format!("{manifest}.sig"),
      manifest,
      info,
      keys: format!("{SHARE}/keys"),
      product_keys: format!("{SHARE}/keys/{name}"),
      dictionaries: format!("{SHARE}/dictionaries"),
      config: format!("{etc}/{name}-server.toml"),
      tls: format!("{etc}/tls"),
      config_dir: etc,
      db: format!("{data}/db"),
      connect_keys: format!("{data}/connect-keys"),
      images: (role == Role::Authority)
        .then(|| format!("{data}/images")),
      data,
      log: format!("/var/log/sousarc/{name}"),
      cache: format!("/var/cache/sousarc/{name}"),
      assets: (role == Role::Content)
        .then(|| format!("{SHARE}/assets")),
      frontend: (role == Role::Content)
        .then(|| format!("{SHARE}/frontend")),
    }
  }
}

#[derive(Clone)]
pub struct Layout {
  pub(crate) paths: Paths,
  pub(crate) role: Role,
  pub(crate) root: PathBuf,
}

impl std::fmt::Debug for Layout {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("Layout")
      .field("role", &self.role)
      .finish_non_exhaustive()
  }
}

macro_rules! getters {
  ($($name:ident),+ $(,)?) => {$(
    pub fn $name(&self) -> PathBuf {
      self.resolve(&self.paths.$name)
    }
  )+}
}

impl Layout {
  pub fn new(root: impl Into<PathBuf>, role: Role) -> Self {
    Self {
      root: root.into(),
      role,
      paths: Paths::for_role(role),
    }
  }

  pub fn role(&self) -> Role {
    self.role
  }

  pub fn root(&self) -> &Path {
    &self.root
  }

  pub fn log_state(&self) -> PathBuf {
    self.resolve(&self.paths.log_state())
  }

  /// Parent-first for upgrading an existing deployment. These paths are
  /// derived, keeping older signed build-info and manifests readable.
  pub fn logging_directories(
    &self,
  ) -> impl Iterator<Item = PathBuf> {
    [self.log_state(), self.log_maintenance()]
      .into_iter()
      .chain(self.log_keys())
      .chain(self.log_admin())
      .chain(self.log_admin().map(|dir| dir.join("used")))
  }

  pub fn log_maintenance(&self) -> PathBuf {
    self.log_state().join("maintenance")
  }

  pub fn log_keys(&self) -> Option<PathBuf> {
    self.paths.log_keys().map(|path| self.resolve(&path))
  }

  /// Service-private requests and consumed approval IDs. The independent
  /// administrator's grant belongs under etc, outside this subtree.
  pub fn log_admin(&self) -> Option<PathBuf> {
    (self.role() == Role::Authority)
      .then(|| self.data().join("log-admin"))
  }

  pub fn paths(&self) -> &Paths {
    &self.paths
  }

  fn resolve(&self, logical: &str) -> PathBuf {
    self.root.join(
      logical
        .strip_prefix('/')
        .expect("validated logical absolute path"),
    )
  }

  getters!(
    bin,
    executable,
    share,
    info,
    build_info,
    manifest,
    manifest_signature,
    keys,
    product_keys,
    dictionaries,
    config_dir,
    config,
    tls,
    data,
    db,
    connect_keys,
    log,
    cache
  );

  pub fn images(&self) -> PathBuf {
    self.resolve(
      self.paths.images.as_ref().expect("Authority layout"),
    )
  }

  pub fn frontend(&self) -> PathBuf {
    self.resolve(
      self.paths.frontend.as_ref().expect("Content layout"),
    )
  }

  pub fn assets(&self) -> PathBuf {
    self.resolve(
      self.paths.assets.as_ref().expect("Content layout"),
    )
  }

  /// Build provenance for the independently rebuildable Web component.
  pub fn web_info(&self) -> PathBuf {
    self.info().join("build-info-web.json")
  }
}
