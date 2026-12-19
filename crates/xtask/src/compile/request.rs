use clap::{Args, ValueEnum};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum Resource {
  Authority,
  Content,
  Wasm,
  Tests,
  All,
}

impl Resource {
  pub(crate) const INDIVIDUAL: [Self; 4] =
    [Self::Authority, Self::Content, Self::Wasm, Self::Tests];

  pub(crate) fn label(self) -> &'static str {
    match self {
      Self::Authority => "Authority",
      Self::Content => "Content",
      Self::Wasm => "WebUI WASM",
      Self::Tests => "Rust テスト・補助プログラム",
      Self::All => "すべて",
    }
  }
}

#[derive(Args, Clone, Debug, Default)]
pub(crate) struct BuildArgs {
  /// Resources to compile. By default builds both servers and WASM.
  /// Use all to include Rust tests and test helpers as well.
  #[arg(value_enum)]
  pub resources: Vec<Resource>,
  /// Directory for binaries and WASM packages.
  #[arg(long, value_name = "DIR")]
  pub out: Option<PathBuf>,
  /// Compile the debug profile.
  #[arg(long, conflicts_with = "release")]
  pub debug: bool,
  /// Compile the release profile (default).
  #[arg(long)]
  pub release: bool,
}

impl BuildArgs {
  pub(crate) fn selected(&self, resource: Resource) -> bool {
    if self.resources.is_empty() {
      resource != Resource::Tests
    } else {
      self.resources.contains(&Resource::All)
        || self.resources.contains(&resource)
    }
  }

  pub(crate) fn output(&self, workspace: &Path) -> PathBuf {
    self.out.clone().unwrap_or_else(|| {
      workspace
        .join("target/xtask/artifacts")
        .join(if self.debug { "debug" } else { "release" })
    })
  }
}
