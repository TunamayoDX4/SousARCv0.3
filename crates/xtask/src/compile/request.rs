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
      matches!(
        resource,
        Resource::Authority
          | Resource::Content
          | Resource::Wasm
      )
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

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn default_multiple_and_all_resources() {
    let default = BuildArgs::default();
    assert!(default.selected(Resource::Authority));
    assert!(default.selected(Resource::Content));
    assert!(default.selected(Resource::Wasm));
    assert!(!default.selected(Resource::Tests));
    assert_eq!(
      default.output(Path::new("workspace")),
      Path::new("workspace/target/xtask/artifacts/release")
    );

    let multiple = BuildArgs {
      resources: vec![Resource::Content, Resource::Tests],
      debug: true,
      ..Default::default()
    };
    assert!(multiple.selected(Resource::Content));
    assert!(multiple.selected(Resource::Tests));
    assert!(!multiple.selected(Resource::Authority));
    assert!(!multiple.selected(Resource::Wasm));
    assert_eq!(
      multiple.output(Path::new("workspace")),
      Path::new("workspace/target/xtask/artifacts/debug")
    );

    let all = BuildArgs {
      resources: vec![Resource::All],
      ..Default::default()
    };
    assert!(
      Resource::INDIVIDUAL
        .into_iter()
        .all(|resource| all.selected(resource))
    );
  }
}
