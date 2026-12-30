//! xtask と safety が同じ検査を使う。依存エラーやソース本文は返さない。

#[path = "inspect.rs"]
mod inspect;

use proc_macro2::Span;
use std::{
  collections::BTreeSet,
  fmt, fs,
  path::{Component, Path, PathBuf},
  process::Command,
};

pub struct Violation {
  path: PathBuf,
  line: usize,
  column: usize,
  reason: &'static str,
}

impl fmt::Display for Violation {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let path = self.path.to_string_lossy();
    let path = path.escape_debug();
    write!(
      f,
      "{path}:{}:{}: {}",
      self.line, self.column, self.reason
    )
  }
}

fn failure(path: &Path, reason: &'static str) -> Violation {
  Violation {
    path: path.into(),
    line: 1,
    column: 1,
    reason,
  }
}

fn at(
  path: &Path,
  span: Span,
  reason: &'static str,
) -> Violation {
  let pos = span.start();
  Violation {
    path: path.into(),
    line: pos.line,
    column: pos.column + 1,
    reason,
  }
}

/// Git で削除・欠損も検知する。生成物や未追跡のソースは実ディレクトリから拾う。
fn tracked(root: &Path) -> Option<BTreeSet<PathBuf>> {
  let output = Command::new("git")
    .current_dir(root)
    .args(["ls-files", "--cached", "-z", "--", "*.rs"])
    .output()
    .ok()?;
  if !output.status.success() {
    return None;
  }
  let mut files = BTreeSet::new();
  for item in output
    .stdout
    .split(|byte| *byte == 0)
    .filter(|item| !item.is_empty())
  {
    let path = PathBuf::from(std::str::from_utf8(item).ok()?);
    if !path
      .components()
      .all(|part| matches!(part, Component::Normal(_)))
    {
      return None;
    }
    files.insert(path);
  }
  Some(files)
}

fn ignored_dir(name: &std::ffi::OsStr) -> bool {
  matches!(
    name.to_str(),
    Some(".git" | "target" | "node_modules" | "graphify-out")
  )
}

fn discover(
  root: &Path,
  dir: &Path,
  files: &mut BTreeSet<PathBuf>,
) -> std::io::Result<()> {
  for entry in fs::read_dir(root.join(dir))? {
    let entry = entry?;
    let path = dir.join(entry.file_name());
    let kind = entry.file_type()?;
    if kind.is_dir() {
      // Cargo の中間生成物と外部依存はソースとして扱わない。include! は別途拒否する。
      if !ignored_dir(&entry.file_name()) {
        discover(root, &path, files)?;
      }
    } else if path.extension().is_some_and(|ext| ext == "rs") {
      files.insert(path);
    }
  }
  Ok(())
}

pub fn scan(root: &Path) -> Vec<Violation> {
  let mut violations = Vec::new();
  let mut files = tracked(root).unwrap_or_else(|| {
    violations
      .push(failure(Path::new("."), "source-inventory"));
    BTreeSet::new()
  });
  if discover(root, Path::new(""), &mut files).is_err()
    || files.is_empty()
  {
    violations
      .push(failure(Path::new("."), "source-discovery"));
  }
  for path in files {
    let full = root.join(&path);
    if !fs::symlink_metadata(&full)
      .is_ok_and(|meta| meta.is_file())
    {
      violations.push(failure(&path, "source-read"));
      continue;
    }
    let Ok(source) = fs::read_to_string(full) else {
      violations.push(failure(&path, "source-read"));
      continue;
    };
    match syn::parse_file(&source) {
      Ok(file) => {
        inspect::check(root, &path, &file, &mut violations)
      }
      Err(error) => {
        violations.push(at(&path, error.span(), "source-parse"))
      }
    }
  }
  violations
}
