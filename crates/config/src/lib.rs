//! Shared, side-effect-free validation of SousARC service configuration.
#![forbid(unsafe_code)]

use sousarc_log_schema::LoggingSettings;
use std::{
  collections::{BTreeMap, BTreeSet},
  net::SocketAddr,
  path::PathBuf,
};

/// The three limits represented in both service files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
  pub max_document_bytes: usize,
  pub max_relation_hops: u32,
  pub max_upload_bytes: usize,
}

impl Default for Limits {
  fn default() -> Self {
    let documents = server::DocumentLimits::default();
    Self {
      max_document_bytes: documents.max_document_bytes,
      max_relation_hops: documents.max_relation_hops.get(),
      max_upload_bytes: default_max_upload_bytes(),
    }
  }
}

pub const DEFAULT_DB_ENV: &str = "SOUSARC_DATABASE_URL";

/// Inputs to the installer's read-only checks. Relative TLS paths have
/// been resolved against the configuration file's directory.
pub struct Inspection {
  pub logging: LoggingSettings,
  pub limits: Limits,
  pub listen: SocketAddr,
  pub authority_url: Option<url::Url>,
  pub public_origin: Option<url::Url>,
  /// Always present for Authority. Content may serve the origin
  /// root without knowing which public host is in front of it.
  pub public_url: Option<PublicUrl>,
  pub search_dictionary: Option<PathBuf>,
  /// Fully qualified setting names and paths in the TOML.
  pub tls: Vec<(&'static str, PathBuf)>,
  /// Variable name to the fixed settings that use it. Names are untrusted
  /// input, and S3 storage names must never become diagnostic labels.
  pub environment: BTreeMap<String, BTreeSet<&'static str>>,
  /// Additional filesystem storages, excluding the implicit local one.
  pub image_directories: Vec<String>,
}

impl std::fmt::Debug for Inspection {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("Inspection").finish_non_exhaustive()
  }
}

mod auth;
mod images;
mod logging;
mod public_url;
mod server;

pub use auth::{
  AuthConfig, SmtpConfig, VerifierProtocol, normalize_email,
  smtp_failure,
};
pub use images::{
  IMAGE_REQUEST_OVERHEAD, ImageConfig, StorageConfig,
  default_max_upload_bytes, image_request_limit,
};
pub use public_url::{PublicUrl, valid_dns_name};
pub use server::{
  Authority, AuthorityFile, ContentFile, Storage,
  authority_origin, database_failure, image_failure, validate,
};

/// Fully qualified TLS settings. The order does not determine the paths.
pub const TLS_KEYS: [&str; 8] = [
  "authority.cert",
  "authority.key",
  "authority.client_ca",
  "content.cert",
  "content.key",
  "content.authority_ca",
  "content.client_cert",
  "content.client_key",
];

/// Match the operating system environment-variable name requirements.
pub fn valid_env_name(name: &str) -> bool {
  !name.is_empty() && !name.contains(['=', '\0'])
}

pub use sousarc_transport::s3_endpoint;

#[cfg(test)]
mod tests;
