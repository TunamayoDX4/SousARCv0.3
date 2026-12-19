//! Shared, side-effect-free validation of SousARC service configuration.
#![forbid(unsafe_code)]

use std::{net::SocketAddr, path::PathBuf};

/// The three limits represented in both service files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
  pub max_document_bytes: usize,
  pub max_relation_hops: u32,
  pub max_upload_bytes: usize,
}

/// Inputs to the installer's read-only checks. TLS paths are relative
/// to the configuration file unless specified as absolute paths.
#[derive(Debug)]
pub struct Inspection {
  pub limits: Limits,
  pub listen: SocketAddr,
  pub authority_url: Option<url::Url>,
  pub public_origin: Option<url::Url>,
  pub search_dictionary: Option<PathBuf>,
  /// Fully qualified setting names and paths in the TOML.
  pub tls: Vec<(&'static str, PathBuf)>,
  /// Names only. Never carry credentials in diagnostics.
  pub environment: Vec<String>,
  /// Additional filesystem storages, excluding the implicit local one.
  pub image_directories: Vec<String>,
}
