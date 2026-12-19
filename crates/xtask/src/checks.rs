//! Read-only diagnostics for the installed services and their settings.
mod startup;
mod systemd;

use crate::{commands::Check, distribution, settings};
use anyhow::{Context, Result, ensure};
use sousarc_config::Inspection;
use sousarc_layout::{BuildInfo, Layout, Role};
use std::path::Path;

pub(crate) fn run(check: &Check) -> Result<()> {
  inspect(check)?.finish()
}

pub(crate) fn inspect(check: &Check) -> Result<Report> {
  match check {
    Check::Config { path, role } => config(path, *role),
    Check::Startup { dest } => startup::run(dest),
    Check::Ssdf { dest } => ssdf(dest),
    Check::Systemd(options) => systemd::run(options),
  }
}

#[derive(Default)]
pub(crate) struct Report {
  pub(crate) lines: Vec<String>,
  pub(crate) failures: usize,
}

impl Report {
  fn pass(&mut self, message: impl AsRef<str>) {
    self.lines.push(format!("正常  {}", message.as_ref()));
  }

  fn fail(&mut self, message: impl AsRef<str>) {
    self.failures += 1;
    self.lines.push(format!("失敗  {}", message.as_ref()));
  }

  fn unchecked(&mut self, message: impl AsRef<str>) {
    self.lines.push(format!("未確認  {}", message.as_ref()));
  }

  fn check<T>(
    &mut self,
    label: &str,
    result: Result<T>,
  ) -> Option<T> {
    match result {
      Ok(value) => {
        self.pass(label);
        Some(value)
      }
      Err(error) => {
        self.fail(format!("{label}\n{error:#}"));
        None
      }
    }
  }

  fn finish(self) -> Result<()> {
    for line in self.lines {
      println!("{line}");
    }
    ensure!(
      self.failures == 0,
      "検証に失敗しました（{} 項目）。",
      self.failures
    );
    Ok(())
  }
}

// Configuration paths and environment-variable names are operator input.
// Keep control characters out of terminal output without hiding the name.
fn safe_text(value: &str) -> String {
  let mut safe = String::new();
  for ch in value.chars() {
    if ch.is_control() {
      safe.extend(ch.escape_debug());
    } else {
      safe.push(ch);
    }
  }
  safe
}

fn safe_path(path: &Path) -> String {
  safe_text(&path.to_string_lossy())
}

fn validate_source(
  report: &mut Report,
  source: &settings::Source,
) -> Option<Inspection> {
  let label = format!(
    "{} の設定ファイル（構文・型・意味） {}",
    source.role.name(),
    safe_path(&source.path)
  );
  report.check(
    &label,
    source
      .original
      .as_deref()
      .context("設定ファイルがありません。")
      .and_then(|text| {
        Ok(sousarc_config::validate(
          source.role,
          &source.path,
          text,
        )?)
      }),
  )
}

fn config(path: &Path, role: Option<Role>) -> Result<Report> {
  let mut report = Report::default();
  for source in settings::existing(path, role)? {
    validate_source(&mut report, &source);
  }
  report.unchecked(
    "サービスの稼働状態、起動時のファイル・通信・DB・実行環境",
  );
  Ok(report)
}

fn schema_version(
  report: &mut Report,
  component: &str,
  info: &BuildInfo,
) {
  let expected = sousarc_ssdf::SCHEMA_VERSION;
  match info.ssdf_schema_version {
    Some(version) if version == expected => report.pass(format!(
      "{component} SSDF スキーマ版 {version}（一致）"
    )),
    Some(version) => report.fail(format!(
      "{component} SSDF スキーマ版 {version}（xtask の {expected} と不一致）"
    )),
    None => report.fail(format!(
      "{component} SSDF スキーマ版 不明（ビルド情報 v1、比較不可）"
    )),
  }
}

fn ssdf(dest: &Path) -> Result<Report> {
  distribution::verified(dest, |root, found| {
    let mut report = Report::default();
    report.pass(
      "配備済み成果物の署名・ハッシュ・ビルド情報・権限・鍵",
    );
    report.lines.push(format!(
      "xtask SSDF スキーマ版 {}",
      sousarc_ssdf::SCHEMA_VERSION
    ));
    for role in Role::ALL {
      match found.get(&role) {
        Some(info) => {
          schema_version(&mut report, role.binary(), info)
        }
        None => report.unchecked(format!(
          "{}（このルートには未配備）",
          role.binary()
        )),
      }
      if role == Role::Content {
        if found.contains_key(&role) {
          match BuildInfo::read(
            &Layout::new(root, role).web_info(),
            role,
          ) {
            Ok(info) => {
              schema_version(&mut report, "web", &info)
            }
            Err(error) => report.fail(format!(
              "web のビルド情報を読めません。\n{error:#}"
            )),
          }
        } else {
          report.unchecked("web（このルートには未配備）");
        }
      }
    }
    report.unchecked("既存 DB・保存済み文書のスキーマ版");
    Ok(report)
  })
}

#[cfg(test)]
mod tests;
