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
use std::{collections::BTreeMap, path::Path};

pub(super) fn validate(files: &[Revision]) -> Result<()> {
  let mut configs = BTreeMap::new();
  for file in files {
    let src = &file.source;
    let parsed =
      sousarc_config::validate(src.role, &src.path, &file.text)
        .map_err(|error| {
          crate::display::config_error(error, &src.path)
        })?;
    configs.insert(src.role, parsed);
  }
  if let (Some(a), Some(c)) = (
    configs.get(&Role::Authority),
    configs.get(&Role::Content),
  ) {
    super::validate_public_url(a, c)?;
    ensure!(
      a.limits == c.limits,
      crate::diagnostic::Cause::LimitsMismatch
    );
  }
  Ok(())
}

fn prepare(
  sources: Vec<Source>,
  from_template: bool,
  interactive: bool,
  title: &str,
  approved: &mut Option<Vec<Revision>>,
) -> Result<Decision> {
  let files = if let Some(files) = approved {
    ensure!(
      files.len() == sources.len()
        && files
          .iter()
          .all(|file| sources.contains(&file.source)),
      "確認後に設定が変更されました。戻って再読み込みしてください。"
    );
    files.clone()
  } else if interactive {
    ensure!(
      tui::available(),
      "設定の編集には対話端末が必要です。標準入力と標準出力を端末に接続してください。"
    );
    let mut draft =
      Draft::from_sources(sources, from_template)?;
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
          Some(text) if !from_template => text.clone(),
          _ => toml::to_string_pretty(match source.role {
            Role::Authority => &authority,
            Role::Content => &content,
          })?,
        };
        Ok(Revision { source, text })
      })
      .collect::<Result<Vec<_>>>()?
  };
  validate(&files)
    .context(crate::diagnostic::Cause::InteractiveRequired)?;
  if interactive && approved.is_none() {
    *approved = Some(files.clone());
  }
  Ok(Decision::Accept(files))
}

pub(crate) fn deployment(
  root: &Path,
  roles: &[Role],
  interactive: bool,
  title: &str,
  approved: &mut Option<Vec<Revision>>,
) -> Result<Decision> {
  let sources = roles
    .iter()
    .map(|&role| Source::at_root(root, role))
    .collect::<Result<Vec<_>>>()?;
  prepare(sources, false, interactive, title, approved)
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

pub(crate) fn manage(
  action: &ConfigAction,
  approved: &mut Option<Vec<Revision>>,
) -> Result<Flow> {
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
        true,
        *interactive || (!defaults && tui::available()),
        "設定の新規作成",
        approved,
      )?
    }
    ConfigAction::Edit { path, role } => prepare(
      files::existing(path, *role).map_err(|e| {
        crate::display::path_error(
          path,
          e,
          "設定を開けません。",
        )
      })?,
      false,
      true,
      "設定の編集",
      approved,
    )?,
  };
  let files = match decision {
    Decision::Back => return Ok(Flow::Back),
    Decision::Cancel => return Ok(Flow::Cancel),
    Decision::Accept(files) => files,
  };
  let create = matches!(action, ConfigAction::Create { .. });
  let save = || files::commit(&files, create, || Ok(()));
  if let Some(root) =
    files.first().and_then(|f| deployment_root(&f.source))
  {
    distribution::with_settings_lock(root, save)?;
  } else {
    save()?;
  }
  super::report_single_service(&files)?;
  for file in &files {
    crate::diagnostic::Progress::Config(
      file.source.role,
      create || file.changed(),
    )
    .send()?;
  }
  Ok(Flow::Done)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{
    distribution::Target,
    settings::{Form, Tab},
  };
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;
  use std::fs;

  #[test]
  fn public_url_mismatches_block_unattended_updates_and_editor_retries()
  -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let a = Layout::new(root, Role::Authority).config();
    let c = Layout::new(root, Role::Content).config();
    fs::create_dir_all(a.parent().unwrap())?;
    fs::create_dir_all(c.parent().unwrap())?;
    let (authority, content) = config::tables()?;
    let authority = toml::to_string_pretty(&authority)?
      .replace("localhost:8443", "localhost")
      .replace(
        "[auth]",
        "[auth]\npublic_path = '/apps/arc' # keep",
      );
    let template = toml::to_string_pretty(&content)?;
    fs::write(&a, &authority)?;
    for (url, expected) in [
      ("", "auth.public_path"),
      ("https://localhost/apps/Arc", "auth.public_path"),
      ("https://localhost:8443/apps/arc", "auth.public_origin"),
      ("https://other.test/apps/arc", "auth.public_origin"),
      (
        "https://user:PRIVATE@localhost/apps/arc",
        "content.public_url",
      ),
    ] {
      let text = if url.is_empty() {
        template.clone()
      } else {
        template.replace(
          "[content]",
          &format!("[content]\npublic_url = {url:?}"),
        )
      };
      fs::write(&c, &text)?;
      let Err(error) =
        deployment(root, &Role::ALL, false, "", &mut None)
      else {
        panic!("accepted mismatched settings");
      };
      let output = format!("{error:#}");
      assert!(
        output.contains(expected)
          && !output.contains("PRIVATE")
      );
      let mut draft = Draft::new(files::existing(root, None)?)?;
      draft.set(
        Tab::Role(Role::Content),
        "content.listen",
        "127.0.0.1:9444",
      )?;
      let review = draft.review()?;
      assert!(!review.files[0].changed());
      assert!(validate(&review.files).is_err());
      let mut approved = Some(review.files);
      assert!(
        deployment(root, &Role::ALL, true, "", &mut approved)
          .is_err()
      );
      assert_eq!(fs::read_to_string(&a)?, authority);
      assert_eq!(fs::read_to_string(&c)?, text);
    }
    let text = template.replace("[content]", "[content]\npublic_url = 'https://LOCALHOST:443/apps/arc/' # keep");
    fs::write(&c, &text)?;
    for roles in [
      &[Role::Content, Role::Authority][..],
      &[Role::Authority],
      &[Role::Content],
    ] {
      let Decision::Accept(files) =
        deployment(root, roles, false, "", &mut None)?
      else {
        unreachable!()
      };
      assert!(files.iter().all(|file| !file.changed()));
    }
    assert_eq!(fs::read_to_string(a)?, authority);
    assert_eq!(fs::read_to_string(c)?, text);
    Ok(())
  }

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
      let Decision::Accept(files) = deployment(
        &root,
        target.roles(),
        false,
        "",
        &mut None,
      )?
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
    let _choice = crate::conflict::select(
      crate::conflict::Choice::Overwrite,
    );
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
    let Err(error) = deployment(
      root,
      &[Role::Authority],
      false,
      "",
      &mut None,
    ) else {
      panic!("invalid unattended change");
    };
    assert!(!format!("{error:#}").contains("sensitive"));
    let form = Draft::new(files::existing(&path, None)?)?;
    assert!(!form.warnings().is_empty());
    let review = form.review()?;
    assert_eq!(review.deletions.len(), 1);
    assert!(
      review.deletions[0]
        .contains("auth.api_verifier / 非表示")
    );
    assert!(!review.files[0].text.contains("sensitive"));
    assert!(
      review.files[0].text.contains("extra = true # retain")
    );
    validate(&review.files)?;
    assert_eq!(fs::read_to_string(&path)?, text);
    files::save(&review.files)?;
    let Decision::Accept(files) = deployment(
      root,
      &[Role::Authority],
      false,
      "",
      &mut None,
    )?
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
      assert!(manage(&action, &mut None).is_err());
      assert!(!root.join("etc").exists());
      Ok(())
    })?;
    assert_eq!(manage(&action, &mut None)?, Flow::Done);
    assert!(manage(&action, &mut None).is_err());
    assert_eq!(files::existing(root, None)?.len(), 2);
    Ok(())
  }
  #[test]
  fn retry_keeps_approved_text_and_checks_the_loaded_snapshot()
  -> Result<()> {
    let _choice = crate::conflict::select(
      crate::conflict::Choice::Overwrite,
    );
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let path = Layout::new(root, Role::Authority).config();
    fs::create_dir_all(path.parent().unwrap())?;
    let original =
      toml::to_string_pretty(&config::tables()?.0)?;
    fs::write(&path, &original)?;
    let source = Source::at_root(root, Role::Authority)?;
    let edited = original.replace("9443", "9444");
    let mut approved = Some(vec![Revision {
      source,
      text: edited.clone(),
    }]);
    let action = ConfigAction::Edit {
      path: path.clone(),
      role: None,
    };

    distribution::with_settings_lock(root, || {
      assert!(manage(&action, &mut approved).is_err());
      assert_eq!(fs::read_to_string(&path)?, original);
      Ok(())
    })?;
    let external = format!("{original}\n# concurrent edit\n");
    fs::write(&path, &external)?;
    assert!(manage(&action, &mut approved).is_err());
    assert_eq!(fs::read_to_string(&path)?, external);
    fs::write(&path, &original)?;
    assert_eq!(manage(&action, &mut approved)?, Flow::Done);
    assert_eq!(fs::read_to_string(&path)?, edited);
    Ok(())
  }
}
