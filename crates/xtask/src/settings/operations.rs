//! One validation path for both standalone edits and staged deployments.
use super::{
  Decision, Revision, Source, draft::Draft, editor::Editor,
  files,
};
use crate::{
  commands::ConfigAction,
  config, distribution,
  tui::{self, Flow},
};
use anyhow::{Context, Result, ensure};
use sousarc_layout::{Layout, Role};
use std::path::Path;

fn validate(files: &[Revision]) -> Result<()> {
  let mut limits = None;
  for file in files {
    let src = &file.source;
    let parsed = sousarc_config::validate(
      src.role, &src.path, &file.text,
    )?;
    ensure!(
      limits.is_none_or(|previous| previous == parsed.limits),
      "文書サイズ、関係探索、画像サイズの上限を両サーバーで一致させてください。"
    );
    limits = Some(parsed.limits);
  }
  Ok(())
}

fn prepare(
  sources: Vec<Source>,
  interactive: bool,
  title: &str,
) -> Result<Decision> {
  let files = if interactive {
    ensure!(
      tui::available(),
      "設定の編集には対話端末が必要です。標準入力と標準出力を端末に接続してください。"
    );
    let mut draft = Draft::new(sources)?;
    match tui::run(&mut Editor::new(
      &mut draft, title, validate,
    ))? {
      Decision::Accept(files) => files,
      other => return Ok(other),
    }
  } else {
    // Never run a repair, even a default insertion, without a review.
    let (authority, content) = config::tables()?;
    sources
      .into_iter()
      .map(|source| {
        let text = match &source.original {
          Some(text) => text.clone(),
          None => toml::to_string_pretty(match source.role {
            Role::Authority => &authority,
            Role::Content => &content,
          })?,
        };
        Ok(Revision { source, text })
      })
      .collect::<Result<Vec<_>>>()?
  };
  validate(&files).context(
    "設定を適用できません。config edit または --interactive で設定を確認してください。"
  )?;
  Ok(Decision::Accept(files))
}

pub(crate) fn deployment(
  root: &Path,
  roles: &[Role],
  interactive: bool,
  title: &str,
) -> Result<Decision> {
  let sources = roles
    .iter()
    .map(|&role| Source::at_root(root, role))
    .collect::<Result<Vec<_>>>()?;
  prepare(sources, interactive, title)
}

// A standard file may have been selected by its full path instead of the
// deployment root. In both cases serialize its save with the installer.
fn deployment_root(source: &Source) -> Option<&Path> {
  let relative = Layout::new("", source.role).config();
  source
    .path
    .ends_with(&relative)
    .then(|| {
      source
        .path
        .ancestors()
        .nth(relative.components().count())
    })
    .flatten()
}

pub(crate) fn manage(action: &ConfigAction) -> Result<Flow> {
  let decision = match action {
    ConfigAction::Create {
      target,
      dest,
      dir,
      defaults,
      interactive,
    } => {
      let base = dest
        .as_deref()
        .or(dir.as_deref())
        .context("作成先を指定してください。")?;
      prepare(
        files::create(base, dir.is_some(), target.roles())?,
        *interactive || (!defaults && tui::available()),
        "設定の新規作成",
      )?
    }
    ConfigAction::Edit { path, role } => prepare(
      files::existing(path, *role)?,
      true,
      "設定の編集",
    )?,
  };
  let files = match decision {
    Decision::Back => return Ok(Flow::Back),
    Decision::Cancel => return Ok(Flow::Cancel),
    Decision::Accept(files) => files,
  };
  if let Some(root) =
    files.first().and_then(|f| deployment_root(&f.source))
  {
    distribution::with_settings_lock(root, || {
      files::save(&files)
    })?;
  } else {
    files::save(&files)?;
  }
  for file in &files {
    let status = if file.changed() {
      "保存しました"
    } else {
      "変更なし"
    };
    println!("設定  {status}  {}", file.source.path.display());
  }
  Ok(Flow::Done)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{distribution::Target, settings::Form};
  use std::fs;

  #[test]
  fn new_editor_and_unattended_defaults_pass_real_validation()
  -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("new");
    for target in
      [Target::Authority, Target::Content, Target::All]
    {
      let sources =
        files::create(&root, false, target.roles())?;
      let review = Draft::new(sources)?.review()?;
      validate(&review.files)?;
      let Decision::Accept(files) =
        deployment(&root, target.roles(), false, "")?
      else {
        unreachable!()
      };
      assert_eq!(files.len(), target.roles().len());
      for file in files {
        assert_eq!(
          deployment_root(&file.source),
          Some(root.as_path())
        );
        assert!(file.source.original.is_none());
      }
    }
    assert!(!root.exists());
    Ok(())
  }

  #[test]
  fn strict_unknowns_need_approval_and_permitted_extensions_survive()
  -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let path = Layout::new(root, Role::Authority).config();
    fs::create_dir_all(path.parent().unwrap())?;
    let (authority, _) = config::tables()?;
    let text = toml::to_string_pretty(&authority)?
      .replace(
        "[authority]",
        "[authority]\nextra = true # retain",
      )
      .replace(
        "[auth.api_verifier]",
        "[auth.api_verifier]\nextra = 'sensitive'",
      );
    fs::write(&path, &text)?;
    let Err(error) =
      deployment(root, &[Role::Authority], false, "")
    else {
      panic!("invalid unattended change");
    };
    assert!(!format!("{error:#}").contains("sensitive"));
    let form = Draft::new(files::existing(&path, None)?)?;
    assert!(!form.warnings().is_empty());
    let review = form.review()?;
    assert_eq!(review.deletions.len(), 1);
    assert!(
      review.deletions[0].contains("auth.api_verifier.extra")
    );
    assert!(!review.files[0].text.contains("sensitive"));
    assert!(
      review.files[0].text.contains("extra = true # retain")
    );
    validate(&review.files)?;
    assert_eq!(fs::read_to_string(&path)?, text);
    files::save(&review.files)?;
    let Decision::Accept(files) =
      deployment(root, &[Role::Authority], false, "")?
    else {
      unreachable!()
    };
    assert!(!files[0].changed());
    Ok(())
  }

  #[test]
  fn create_locks_existing_root_and_never_overwrites()
  -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let action = ConfigAction::Create {
      target: Target::All,
      dest: Some(root.to_path_buf()),
      dir: None,
      defaults: true,
      interactive: false,
    };
    distribution::with_settings_lock(root, || {
      assert!(manage(&action).is_err());
      assert!(!root.join("etc").exists());
      Ok(())
    })?;
    assert_eq!(manage(&action)?, Flow::Done);
    assert!(manage(&action).is_err());
    assert_eq!(files::existing(root, None)?.len(), 2);
    Ok(())
  }
}
