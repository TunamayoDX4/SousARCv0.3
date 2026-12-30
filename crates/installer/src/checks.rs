//! Read-only diagnostics for the installed services and their settings.
//!
//! The installer calls `inspect` for the menu and `run` for the CLI.
//! On Linux, preview uses `preview_preflight(root, authority, content)`
//! with the validated inspections. If `report.failures() == 0`, call
//! `report.write_warnings()?`. Otherwise attach the report to the
//! startup failure. The menu uses `report.lines()` in inspection order.
//!
//! Add findings in `detail` using only fixed labels and closed types.
//! Keep input values and upstream errors in the checks that use them.
mod detail;
mod startup;
#[cfg(target_os = "linux")]
pub use startup::preview_preflight;
mod systemd;

use crate::display::{config_error, path_error};
use crate::{
  commands::Check, diagnostic::Cause, distribution, settings,
};
use anyhow::{Result, ensure};
use detail::{
  Component, Detail, EnvironmentKey, EnvironmentStatus, Label,
  Problem,
};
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

/// Ordered findings shared by the installer menu, CLI and Linux preview.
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
  detail: Detail,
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
    report.pass(Detail::ExampleSignature);
    report.fail(Detail::ExampleListener);
    report
  }

  /// Write only warning findings, including their repair guidance.
  pub fn write_warnings(&self) -> Result<()> {
    #[expect(
      clippy::disallowed_methods,
      reason = "Preview writes only typed check warnings to stderr"
    )]
    let output = std::io::stderr().lock();
    self.write_warnings_to(output)
  }

  fn write_warnings_to(
    &self,
    mut output: impl Write,
  ) -> Result<()> {
    for finding in &self.findings {
      if finding.outcome == Outcome::Warning {
        writeln!(output, "{finding}")?;
      }
    }
    Ok(())
  }

  /// Count failed checks. Warnings and unchecked items are separate.
  pub fn failures(&self) -> usize {
    self.failures
  }

  /// Render one entry per finding, including any nested diagnostic lines.
  pub fn lines(&self) -> Vec<String> {
    self.findings.iter().map(ToString::to_string).collect()
  }

  fn record(&mut self, outcome: Outcome, detail: Detail) {
    if self.problems_only
      && matches!(outcome, Outcome::Pass | Outcome::Unchecked)
    {
      return;
    }
    self.failures += usize::from(outcome == Outcome::Failure);
    self.findings.push(Finding { outcome, detail });
  }

  fn pass(&mut self, detail: Detail) {
    self.record(Outcome::Pass, detail);
  }

  fn fail(&mut self, detail: Detail) {
    self.record(Outcome::Failure, detail);
  }

  fn unchecked(&mut self, detail: Detail) {
    self.record(Outcome::Unchecked, detail);
  }

  fn warn(&mut self, detail: Detail) {
    self.record(Outcome::Warning, detail);
  }

  fn check<T>(
    &mut self,
    label: Label,
    result: Result<T, Problem>,
  ) -> Option<T> {
    match result {
      Ok(value) => {
        self.pass(Detail::Checked(label, None));
        Some(value)
      }
      Err(problem) => {
        self.fail(Detail::Checked(label, Some(problem)));
        None
      }
    }
  }

  fn finish(self) -> Result<()> {
    #[expect(
      clippy::disallowed_methods,
      reason = "The check CLI writes typed findings to stdout"
    )]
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
  report.check(
    Label::Config(source.role),
    source
      .original
      .as_deref()
      .ok_or(Problem::Unavailable)
      .and_then(|text| {
        sousarc_config::validate(
          source.role,
          &source.path,
          text,
        )
        .map_err(|error| {
          Problem::Startup(config_error(error, &source.path))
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
  for (name, settings) in &config.environment {
    let keys: Vec<_> = settings
      .iter()
      .copied()
      .map(EnvironmentKey::from_name)
      .collect();
    if !crate::display::visible_env(name) {
      report.warn(Detail::Environment(
        role,
        keys.clone(),
        EnvironmentStatus::CheckName,
      ));
    }
    if !check_process {
      continue;
    }
    if std::env::var_os(name).is_some() {
      report.pass(Detail::Environment(
        role,
        keys,
        EnvironmentStatus::Present,
      ));
    } else {
      report.unchecked(Detail::Environment(
        role,
        keys,
        EnvironmentStatus::Unset,
      ));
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
  report.unchecked(Detail::ConfigRuntime);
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
      report.unchecked(Detail::PublicUrlGuidance(role));
    }
    return;
  };
  match settings::validate_public_url(a, c) {
    Ok(()) if c.public_url.is_none() => {
      report.pass(Detail::PublicRoot)
    }
    Ok(()) => report.pass(Detail::PublicUrlMatch),
    Err(error) => {
      report.fail(match error.downcast_ref::<Cause>() {
        Some(Cause::PublicPath) => Detail::PublicPathMismatch,
        _ => Detail::PublicOriginMismatch,
      })
    }
  }
}

fn schema_version(
  report: &mut Report,
  component: Component,
  info: &BuildInfo,
) {
  let expected = sousarc_ssdf::SCHEMA_VERSION;
  match info.ssdf_schema_version {
    Some(version) if version == expected => {
      report.pass(Detail::SchemaMatch(component))
    }
    Some(_) => report.fail(Detail::SchemaMismatch(component)),
    None => report.fail(Detail::SchemaUnknown(component)),
  }
}

fn ssdf(dest: &Path) -> Result<Report> {
  distribution::verified(dest, |_, found| {
    let mut report = Report::default();
    report.pass(Detail::Artifacts);
    report.pass(Detail::ToolSchema);
    for role in Role::ALL {
      match found.roles.get(&role) {
        Some(info) => schema_version(
          &mut report,
          Component::Service(role),
          info,
        ),
        None => report.unchecked(Detail::NotInstalled(
          Component::Service(role),
        )),
      }
      if role == Role::Content {
        if let Some(web) = &found.web {
          schema_version(&mut report, Component::Web, web);
        } else {
          report
            .unchecked(Detail::NotInstalled(Component::Web));
        }
      }
    }
    report.unchecked(Detail::StoredSchema);
    Ok(report)
  })
}

#[cfg(test)]
mod tests;
