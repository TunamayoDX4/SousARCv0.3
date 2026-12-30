//! Read-only diagnostics for the installed services and their settings.
mod startup;
#[cfg(target_os = "linux")]
pub use startup::preview_preflight;
mod systemd;

use crate::display::{config_error, path_error};
use crate::{
  commands::Check, diagnostic::Cause, distribution, settings,
};
use anyhow::{Context, Result, ensure};
use sousarc_config::Inspection;
use sousarc_layout::{BuildInfo, Role};
use std::io::Write;
use std::{collections::BTreeMap, path::Path};

pub(crate) fn run(check: &Check) -> Result<()> {
  inspect(check)?.finish()
}

pub(crate) fn inspect(check: &Check) -> Result<Report> {
  match check {
    Check::Config { path, role } => config(path, *role)
      .map_err(|e| path_error(path, e, "設定を開けません。")),
    Check::Startup { dest } => {
      startup::run(dest).map_err(|e| {
        path_error(dest, e, "配備先を検証できません。")
      })
    }
    Check::Ssdf { dest } => ssdf(dest).map_err(|e| {
      path_error(dest, e, "配備先を検証できません。")
    }),
    Check::Systemd(options) => systemd::run(options),
  }
}

#[derive(Default)]
pub struct Report {
  findings: Vec<Finding>,
  failures: usize,
  /// Keep the preflight diagnostic short when preview invokes the same checks.
  pub(crate) problems_only: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
  Pass,
  Failure,
  Unchecked,
  Warning,
}

struct Finding {
  outcome: Outcome,
  detail: String,
}

impl std::fmt::Display for Finding {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    let label = match self.outcome {
      Outcome::Pass => "正常",
      Outcome::Failure => "失敗",
      Outcome::Unchecked => "未確認",
      Outcome::Warning => "警告",
    };
    write!(f, "{label}  {}", self.detail)
  }
}

impl std::fmt::Display for Report {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    write!(f, "検証失敗 {} 項目", self.failures)?;
    for finding in &self.findings {
      // The preview report already has one outer startup stage. Indent
      // nested check details so they belong to that single diagnostic.
      for line in finding.to_string().lines() {
        write!(f, "\n　{line}")?;
      }
    }
    Ok(())
  }
}

impl std::fmt::Debug for Report {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    std::fmt::Display::fmt(self, f)
  }
}

impl Report {
  #[cfg(test)]
  pub(crate) fn example() -> Self {
    let mut report = Self::default();
    report.pass("署名");
    report.fail("authority.listen");
    report
  }

  pub fn write_warnings(&self) -> Result<()> {
    let mut output = std::io::stderr().lock();
    for finding in &self.findings {
      if finding.outcome == Outcome::Warning {
        writeln!(output, "{finding}")?;
      }
    }
    Ok(())
  }

  pub fn failures(&self) -> usize {
    self.failures
  }

  pub fn lines(&self) -> Vec<String> {
    self.findings.iter().map(ToString::to_string).collect()
  }

  fn record(
    &mut self,
    outcome: Outcome,
    detail: impl AsRef<str>,
  ) {
    if self.problems_only
      && matches!(outcome, Outcome::Pass | Outcome::Unchecked)
    {
      return;
    }
    self.failures += usize::from(outcome == Outcome::Failure);
    self.findings.push(Finding {
      outcome,
      detail: detail.as_ref().to_owned(),
    });
  }

  fn pass(&mut self, message: impl AsRef<str>) {
    self.record(Outcome::Pass, message);
  }

  fn fail(&mut self, message: impl AsRef<str>) {
    self.record(Outcome::Failure, message);
  }

  fn unchecked(&mut self, message: impl AsRef<str>) {
    self.record(Outcome::Unchecked, message);
  }

  fn warn(&mut self, message: impl AsRef<str>) {
    self.record(Outcome::Warning, message);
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
        let detail = if let Some(diagnostic) =
          error.downcast_ref::<sousarc_startup::StartupError>()
        {
          diagnostic.to_string()
        } else if let Some(io) =
          error.downcast_ref::<std::io::Error>()
        {
          sousarc_startup::io_cause(io)
        } else {
          "対象の配置・設定と読取権限を確認してください。"
            .to_owned()
        };
        self.fail(format!("{label}\n{detail}"));
        None
      }
    }
  }

  fn finish(self) -> Result<()> {
    let mut out = std::io::stdout().lock();
    for finding in self.findings {
      writeln!(out, "{finding}")?;
    }
    ensure!(self.failures == 0, Cause::Checks(self.failures));
    Ok(())
  }
}

fn validate_source(
  report: &mut Report,
  source: &settings::Source,
) -> Option<Inspection> {
  let label = format!(
    "{} の設定ファイル（構文・型・意味）",
    source.role.name()
  );
  report.check(
    &label,
    source
      .original
      .as_deref()
      .context("設定ファイルがありません。")
      .and_then(|text| {
        sousarc_config::validate(
          source.role,
          &source.path,
          text,
        )
        .map_err(|error| {
          config_error(error, &source.path).into()
        })
      }),
  )
}

fn environment(
  report: &mut Report,
  role: Role,
  config: &Inspection,
  check_process: bool,
) {
  let role = role.name();
  for (name, settings) in &config.environment {
    let keys =
      settings.iter().copied().collect::<Vec<_>>().join("、");
    let label = format!("{role} {keys} 環境変数");
    if !crate::display::visible_env(name) {
      report.warn(format!(
        "{role} {keys} 環境変数名を確認してください。"
      ));
    }
    if !check_process {
      continue;
    }
    if std::env::var_os(name).is_some() {
      report.pass(format!("{label}（現在のプロセスに存在）"));
    } else {
      report.unchecked(format!("{label}（現在のプロセスに未設定。サービス起動時の環境を確認してください。）"));
    }
  }
}

fn config(path: &Path, role: Option<Role>) -> Result<Report> {
  let mut report = Report::default();
  let mut configs = BTreeMap::new();
  for source in settings::existing(path, role)? {
    if let Some(config) = validate_source(&mut report, &source)
    {
      environment(&mut report, source.role, &config, false);
      configs.insert(source.role, config);
    }
  }
  check_public_url(&mut report, &configs);
  report.unchecked(
    "サービスの稼働状態、起動時のファイル・通信・DB・実行環境",
  );
  Ok(report)
}

fn check_public_url(
  report: &mut Report,
  configs: &BTreeMap<Role, Inspection>,
) {
  let (Some(a), Some(c)) = (
    configs.get(&Role::Authority),
    configs.get(&Role::Content),
  ) else {
    if let Some(&role) = configs.keys().next() {
      report.unchecked(settings::public_url_guidance(role));
    }
    return;
  };
  match settings::validate_public_url(a, c) {
    Ok(()) if c.public_url.is_none() => report.pass(
      "両サービスの配置パスは直下（content.public_url 省略）",
    ),
    Ok(()) => report.pass(
      "content.public_url の公開オリジンと配置パスが両サービスで一致",
    ),
    Err(error) => {
      let reason = error.downcast_ref::<Cause>().unwrap_or(&Cause::PublicOrigin);
      report.fail(reason.to_string());
    }
  }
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
    Some(_) => report.fail(format!(
      "{component} SSDF スキーマ版（検証ツールと不一致）"
    )),
    None => report.fail(format!(
      "{component} SSDF スキーマ版 不明（ビルド情報 v1、比較不可）"
    )),
  }
}

fn ssdf(dest: &Path) -> Result<Report> {
  distribution::verified(dest, |_, found| {
    let mut report = Report::default();
    report.pass(
      "配備済み成果物の署名・ハッシュ・ビルド情報・権限・鍵",
    );
    report.pass(format!(
      "検証ツール SSDF スキーマ版 {}",
      sousarc_ssdf::SCHEMA_VERSION
    ));
    for role in Role::ALL {
      match found.roles.get(&role) {
        Some(info) => {
          schema_version(&mut report, role.binary(), info)
        }
        None => report.unchecked(format!(
          "{}（このルートには未配備）",
          role.binary()
        )),
      }
      if role == Role::Content {
        if let Some(web) = &found.web {
          schema_version(&mut report, "web", web);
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
