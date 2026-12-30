//! SousARC の配備に使う共通のパスとビルド情報。
#![forbid(unsafe_code)]

mod fs;
mod info;
mod logs;
mod paths;
mod runtime;
pub mod signature;

pub use fs::{absolute_root, check_path};
pub use info::{
  Build, BuildInfo, Environment, GitInfo, Mode, SCHEMA_VERSION,
};
pub use logs::{LOG_SCHEMA_VERSION, LogsBuildInfo, LogsPaths};
pub use paths::{Layout, Paths};
use serde::{Deserialize, Serialize};

pub const DEFAULT_ROOT: &str = ".sousarc/dev";

#[derive(Clone, Debug, clap::Args)]
pub struct ServerArgs {
  /// SousARC の配置ルート
  #[arg(
    long = "sousarc-root-dir",
    env = "SOUSARC_ROOT_DIR",
    default_value = "/",
    global = true,
    value_name = "PATH"
  )]
  pub root_dir: std::path::PathBuf,
  /// 埋め込まれたビルド情報を表示して終了
  #[arg(long, global = true)]
  pub build_info: bool,
}

#[derive(
  Clone,
  Copy,
  Debug,
  Eq,
  Hash,
  Ord,
  PartialOrd,
  clap::ValueEnum,
  PartialEq,
  Serialize,
  Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Role {
  Authority,
  Content,
}

impl Role {
  pub const ALL: [Self; 2] = [Self::Authority, Self::Content];

  pub fn name(self) -> &'static str {
    match self {
      Self::Authority => "authority",
      Self::Content => "content",
    }
  }

  pub fn package(self) -> &'static str {
    match self {
      Self::Authority => "sousarc-authority",
      Self::Content => "sousarc-content",
    }
  }

  pub fn binary(self) -> &'static str {
    match self {
      Self::Authority => "sousarc-authority-server",
      Self::Content => "sousarc-content-server",
    }
  }

  pub fn executable(self) -> String {
    format!("{}{}", self.binary(), std::env::consts::EXE_SUFFIX)
  }

  pub fn product_key(self) -> &'static str {
    match self {
      Self::Authority => "as_product",
      Self::Content => "cs_product",
    }
  }

  pub fn build_info_env(self) -> &'static str {
    match self {
      Self::Authority => "SOUSARC_BUILD_INFO_AUTHORITY",
      Self::Content => "SOUSARC_BUILD_INFO_CONTENT",
    }
  }
}
