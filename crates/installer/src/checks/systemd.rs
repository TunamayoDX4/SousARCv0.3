use super::Report;
use crate::commands::Systemd;
use anyhow::Result;

#[cfg(not(target_os = "linux"))]
pub(super) fn run(_: &Systemd) -> Result<Report> {
  anyhow::bail!(
    "systemd の照会は Linux に対応しています。この OS では未確認です。"
  );
}

#[cfg(target_os = "linux")]
mod linux {
  use super::*;
  use crate::commands::Scope;
  use anyhow::{Context, bail, ensure};
  use sousarc_layout::Role;
  use sousarc_startup::io_cause;
  use std::ffi::OsStr;

  pub(in super::super) fn run(
    options: &Systemd,
  ) -> Result<Report> {
    let mut report = Report::default();
    inspect(&mut report, options, OsStr::new("systemctl"));
    Ok(report)
  }

  fn unit_name(options: &Systemd, role: Role) -> &str {
    let (custom, preview, system) = match role {
      Role::Authority => (
        &options.authority_unit,
        "sousarc-v3-preview-authority.service",
        "sousarc-authority.service",
      ),
      Role::Content => (
        &options.content_unit,
        "sousarc-v3-preview-content.service",
        "sousarc-content.service",
      ),
    };
    custom.as_deref().unwrap_or(match options.scope {
      Scope::Preview => preview,
      Scope::System => system,
    })
  }

  // Accept explicit unit names (including instance and systemd-escaped
  // names). Reject globs, control characters and ambiguous argument forms.
  fn valid_unit(name: &str) -> bool {
    !name.is_empty()
      && name.len() <= 255
      && !name.starts_with('-')
      && name.bytes().all(|b| {
        b.is_ascii_alphanumeric() || b"-_.:@\\".contains(&b)
      })
  }

  fn inspect(
    report: &mut Report,
    options: &Systemd,
    program: &OsStr,
  ) {
    let scope_name = match options.scope {
      Scope::Preview => "ユーザーユニット（preview）",
      Scope::System => "システムユニット（system）",
    };
    for role in Role::ALL {
      if options.role.is_some_and(|selected| selected != role) {
        continue;
      }
      let name = unit_name(options, role);
      if !valid_unit(name) {
        report.fail(format!(
          "{} {scope_name} ユニット名が不正です。",
          role.name()
        ));
        continue;
      }
      let label = format!("{} {scope_name}", role.name());
      match query(program, options.scope, name) {
        Ok(State::Active) => {
          report.pass(format!("{label} 稼働中（active）"))
        }
        Ok(State::Inactive) => {
          report.fail(format!("{label} 停止中（inactive）"))
        }
        Ok(State::Failed) => {
          report.fail(format!("{label} 異常終了（failed）"))
        }
        Ok(State::Missing) => {
          report.fail(format!("{label} 未導入（not-found）"))
        }
        Ok(State::LoadError(state)) => report.fail(format!(
          "{label} 読込不可（LoadState={state}）"
        )),
        Ok(State::Transition(state)) => report.fail(format!(
          "{label} 状態遷移中または不明（ActiveState={state}）"
        )),
        Err(_) => {
          report.fail(format!("{label} 照会失敗。ユーザーセッションと systemctl の応答を確認してください。"))
        }
      }
    }
    report
      .unchecked("サービスの応答・起動構成・実際の処理状態");
  }

  #[derive(Debug, PartialEq, Eq)]
  enum State {
    Active,
    Inactive,
    Failed,
    Missing,
    LoadError(&'static str),
    Transition(&'static str),
  }

  fn query(
    program: &OsStr,
    scope: Scope,
    name: &str,
  ) -> Result<State> {
    let mut command = crate::child::systemd(
      program.to_str().context("systemctl")?,
    );
    let (status, stdout) = crate::child::capture(
      command
        .arg(match scope {
          Scope::Preview => "--user",
          Scope::System => "--system",
        })
        .args([
          "show",
          "--all",
          "-p",
          "LoadState",
          "-p",
          "ActiveState",
          "--",
          name,
        ]),
      8192,
    )
    .map_err(|error| {
      anyhow::anyhow!(
        "systemctl を実行できません。{}",
        io_cause(&error)
      )
    })?;
    // A nonexistent unit may still provide valid properties with a nonzero
    // status. Other failures (e.g. cannot connect to the bus) need a distinct
    // diagnosis. Never print raw systemctl stdout/stderr or arbitrary values.
    let properties = std::str::from_utf8(&stdout).ok();
    let state = properties.map(parse).transpose();
    if !status.success() {
      if matches!(&state, Ok(Some(State::Missing))) {
        return Ok(State::Missing);
      }
      bail!("systemctl の照会が失敗しました（{}）。", status);
    }
    state?.context("systemctl の応答が UTF-8 ではありません。")
  }

  fn parse(properties: &str) -> Result<State> {
    let property = |name| -> Result<&str> {
      let mut values = properties
        .lines()
        .filter_map(|line| line.split_once('='))
        .filter_map(|(key, value)| {
          (key == name).then_some(value)
        });
      let value = values.next().with_context(|| {
        format!("応答に {name} がありません。")
      })?;
      ensure!(
        values.next().is_none(),
        "応答に {name} が複数あります。"
      );
      ensure!(!value.is_empty(), "応答の {name} が空です。");
      Ok(value)
    };
    match property("LoadState")? {
      "not-found" => Ok(State::Missing),
      "loaded" => match property("ActiveState")? {
        "active" => Ok(State::Active),
        "inactive" => Ok(State::Inactive),
        "failed" => Ok(State::Failed),
        "activating" => Ok(State::Transition("activating")),
        "deactivating" => Ok(State::Transition("deactivating")),
        "reloading" => Ok(State::Transition("reloading")),
        "refreshing" => Ok(State::Transition("refreshing")),
        "maintenance" => Ok(State::Transition("maintenance")),
        _ => Ok(State::Transition("不明")),
      },
      "masked" => Ok(State::LoadError("masked")),
      "error" => Ok(State::LoadError("error")),
      "bad-setting" => Ok(State::LoadError("bad-setting")),
      "stub" => Ok(State::LoadError("stub")),
      "merged" => Ok(State::LoadError("merged")),
      _ => Ok(State::LoadError("不明")),
    }
  }

  #[cfg(test)]
  mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

    #[test]
    fn distinguishes_statuses_and_rejects_ambiguous_output() {
      for (active, state) in [
        ("active", State::Active),
        ("inactive", State::Inactive),
        ("failed", State::Failed),
        ("activating", State::Transition("activating")),
        ("private-value", State::Transition("不明")),
      ] {
        assert_eq!(
          parse(&format!(
            "ActiveState={active}\nLoadState=loaded\n"
          ))
          .unwrap(),
          state
        );
      }
      assert_eq!(
        parse("LoadState=not-found\nActiveState=inactive\n")
          .unwrap(),
        State::Missing
      );
      assert_eq!(
        parse("LoadState=masked\nActiveState=inactive\n")
          .unwrap(),
        State::LoadError("masked")
      );
      assert!(parse("ActiveState=active").is_err());
      assert!(
        parse("LoadState=loaded\nLoadState=not-found").is_err()
      );
      assert!(parse("LoadState=loaded\nActiveState=active\nActiveState=failed").is_err());
      assert!(!valid_unit("--user"));
      assert!(!valid_unit("*.service"));
      assert!(!valid_unit("foo\nbar.service"));
      assert!(valid_unit("custom@instance.service"));
    }

    #[test]
    fn fake_systemctl_observes_only_show_and_selected_units()
    -> Result<()> {
      let dir = tempfile::tempdir()?;
      let script = dir.path().join("systemctl");
      fs::write(
        &script,
        r#"#!/bin/sh
scope=$1
shift
[ "$1 $2 $3 $4 $5 $6 $7" = 'show --all -p LoadState -p ActiveState --' ] || exit 8
shift 7
[ "$#" = 1 ] || exit 8
case "$scope:$1" in
  --user:sousarc-v3-preview-authority.service|--system:custom.service)
    printf 'LoadState=loaded\nActiveState=active\n';;
  --user:sousarc-v3-preview-content.service)
    printf 'LoadState=loaded\nActiveState=failed\n';;
  --system:sousarc-content.service)
    printf 'LoadState=not-found\nActiveState=inactive\n'; exit 1;;
  *) printf 'private-value\n' >&2; exit 2;;
esac
"#,
      )?;
      fs::set_permissions(
        &script,
        fs::Permissions::from_mode(0o700),
      )?;
      let mut options = Systemd {
        scope: Scope::Preview,
        role: None,
        authority_unit: None,
        content_unit: None,
      };
      let mut report = Report::default();
      inspect(&mut report, &options, script.as_os_str());
      assert_eq!(report.failures, 1);
      assert!(
        report
          .lines()
          .iter()
          .any(|line| line.contains("稼働中"))
      );
      assert!(
        report
          .lines()
          .iter()
          .any(|line| line.contains("異常終了"))
      );
      options.scope = Scope::System;
      options.authority_unit = Some("custom.service".into());
      options.role = Some(Role::Authority);
      let mut report = Report::default();
      inspect(&mut report, &options, script.as_os_str());
      assert_eq!(report.failures, 0);
      assert_eq!(report.lines().len(), 2);
      options.role = None;
      let mut report = Report::default();
      inspect(&mut report, &options, script.as_os_str());
      assert_eq!(report.failures, 1);
      assert!(
        report
          .lines()
          .iter()
          .any(|line| line.contains("未導入"))
      );
      options.authority_unit = Some("other.service".into());
      let mut report = Report::default();
      inspect(&mut report, &options, script.as_os_str());
      assert_eq!(report.failures, 2);
      assert!(
        report
          .lines()
          .iter()
          .any(|line| line.contains("照会失敗"))
      );
      assert!(
        !report.lines().join("\n").contains("private-value")
      );
      Ok(())
    }
  }
}

#[cfg(target_os = "linux")]
pub(super) use linux::run;
