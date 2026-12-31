use clap::{Args, ValueEnum};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Resource {
  Authority,
  Content,
  Wasm,
  Tests,
  Logs,
  All,
}

impl Resource {
  pub(crate) const INDIVIDUAL: [Self; 5] = [
    Self::Authority,
    Self::Content,
    Self::Wasm,
    Self::Tests,
    Self::Logs,
  ];

  pub fn label(self) -> &'static str {
    match self {
      Self::Authority => "Authority",
      Self::Content => "Content",
      Self::Wasm => "WebUI WASM",
      Self::Tests => "Rust テスト・補助プログラム",
      Self::Logs => "ログ閲覧ツール（Linux）",
      Self::All => "すべて",
    }
  }
}

#[derive(Args, Clone, Debug, Default)]
pub struct BuildArgs {
  /// Defaults to both servers, WASM and the Linux log viewer on Linux.
  /// Use logs for just the viewer, or all to include Rust tests and helpers.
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
  pub fn selected(&self, resource: Resource) -> bool {
    if self.resources.is_empty() {
      matches!(
        resource,
        Resource::Authority
          | Resource::Content
          | Resource::Wasm
      ) || (resource == Resource::Logs
        && cfg!(target_os = "linux"))
    } else {
      (self.resources.contains(&Resource::All)
        && (resource != Resource::Logs
          || cfg!(target_os = "linux")))
        || self.resources.contains(&resource)
    }
  }

  pub fn output(&self, workspace: &Path) -> PathBuf {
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
    assert!(
      default.selected(Resource::Logs)
        == cfg!(target_os = "linux")
    );
    assert!(
      default.output(Path::new("workspace"))
        == Path::new(
          "workspace/target/xtask/artifacts/release"
        )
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
    assert!(!multiple.selected(Resource::Logs));
    assert!(
      multiple.output(Path::new("workspace"))
        == Path::new("workspace/target/xtask/artifacts/debug")
    );

    let all = BuildArgs {
      resources: vec![Resource::All],
      ..Default::default()
    };
    assert!(
      Resource::INDIVIDUAL
        .into_iter()
        .filter(
          |r| *r != Resource::Logs || cfg!(target_os = "linux")
        )
        .all(|resource| all.selected(resource))
    );
    assert!(
      all.selected(Resource::Logs) == cfg!(target_os = "linux")
    );
  }
}
