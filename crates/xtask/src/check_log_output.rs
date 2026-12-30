//! K10 の CLI からリポジトリルートを渡す。原因は固定文言に限定する。

use std::path::Path;

#[path = "check_log_output/guard.rs"]
mod guard;

pub fn check(root: &Path) -> anyhow::Result<()> {
  let violations = guard::scan(root);
  if violations.is_empty() {
    return Ok(());
  }
  let report = violations
    .iter()
    .map(ToString::to_string)
    .collect::<Vec<_>>()
    .join("\n");
  Err(anyhow::Error::msg(report))
}
