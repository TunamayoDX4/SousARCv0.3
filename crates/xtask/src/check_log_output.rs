//! K10 の CLI からリポジトリルートを渡す。原因は固定文言に限定する。

use std::{fmt, path::Path};

#[path = "check_log_output/guard.rs"]
mod guard;

/// A typed report never includes the source line or parser errors.
pub struct Report(Vec<guard::Violation>);

impl fmt::Display for Report {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    for finding in &self.0 {
      writeln!(f, "{finding}")?;
    }
    Ok(())
  }
}

impl fmt::Debug for Report {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(self, f)
  }
}

impl std::error::Error for Report {}

pub fn check(root: &Path) -> anyhow::Result<()> {
  let violations = guard::scan(root);
  if violations.is_empty() {
    return Ok(());
  }
  Err(Report(violations).into())
}
