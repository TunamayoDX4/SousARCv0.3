//! One decision for a complete publication, including partial sets.
//! Only the CLI can preselect a decision. TUI decisions never survive a retry.
use crate::{
  RollbackFailed,
  diagnostic::{Cause, Progress},
  display, parent, staging,
  tui::{self, Selection, View, scroll::Scroll},
};
use anyhow::{Context, Result, ensure};
use ratatui::{
  Frame,
  crossterm::event::{Event, KeyCode, KeyEventKind},
  layout::{Constraint, Layout},
  style::Color,
};
use std::{
  cell::Cell,
  collections::BTreeMap,
  fs,
  path::{Path, PathBuf},
  time::{SystemTime, UNIX_EPOCH},
};

#[derive(
  Clone, Copy, Eq, PartialEq, Debug, clap::ValueEnum,
)]
pub enum Choice {
  Cancel,
  Backup,
  Overwrite,
}

thread_local! {
  static CLI: Cell<Option<Choice>> = const {Cell::new(None)};
}

/// Restore the command option on return or unwind. Keep the guard on
/// the calling thread, like the synchronous CLI and its terminal.
#[must_use]
pub struct CommandChoice(
  Option<Choice>,
  std::marker::PhantomData<*const ()>,
);
impl Drop for CommandChoice {
  fn drop(&mut self) {
    CLI.set(self.0);
  }
}
pub fn select(choice: Choice) -> CommandChoice {
  CommandChoice(
    CLI.replace(Some(choice)),
    std::marker::PhantomData,
  )
}

#[derive(Debug)]
pub struct Cancelled;
impl std::fmt::Display for Cancelled {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.write_str("キャンセルしました。")
  }
}
impl std::error::Error for Cancelled {}

struct Confirm {
  text: String,
  scroll: Scroll,
  selection: Selection<Choice>,
}
impl Confirm {
  fn new(items: &[String]) -> Self {
    Self {
      text: format!(
        "退避すると、元の名前で専用フォルダに保存します。\n置き換える対象（{} 件）\n{}",
        items.len(),
        items.join("\n")
      ),
      scroll: Scroll::default(),
      selection: Selection::new(
        Choice::Cancel,
        [
          (Choice::Cancel, "キャンセル"),
          (Choice::Backup, "退避（元のファイルを残して置換）"),
          (Choice::Overwrite, "上書き（前のものは削除）"),
        ],
      ),
    }
  }
}
impl View for Confirm {
  type Output = Choice;
  fn draw(&self, frame: &mut Frame<'_>) {
    let (body, footer) = tui::draw_page(
      frame,
      "SousARC v0.3",
      "既存ファイルを置き換えますか？",
      "選択は今回の操作全体に適用します。",
      None,
    );
    let [list, choices] = Layout::vertical([
      Constraint::Min(1),
      Constraint::Length(3),
    ])
    .areas(body);
    self.scroll.draw(frame, list, &self.text, Color::Reset);
    self.selection.draw(frame, choices);
    tui::draw_controls(
      frame,
      footer,
      "↑↓ 選択   Enter 決定   Esc キャンセル   PgUp/PgDn 一覧",
    );
  }
  fn event(&mut self, event: Event) -> Option<Choice> {
    let Event::Key(key) = event else { return None };
    if key.kind == KeyEventKind::Release {
      return None;
    }
    match key.code {
      KeyCode::Esc => return Some(Choice::Cancel),
      KeyCode::Char('c' | 'C') if tui::control(key) => {
        return Some(Choice::Cancel);
      }
      KeyCode::Enter if key.kind == KeyEventKind::Press => {
        return Some(self.selection.selected());
      }
      KeyCode::Up | KeyCode::Down => {
        self.selection.move_cursor(key.code)
      }
      other => self.scroll.key(other),
    }
    None
  }
}

#[derive(PartialEq)]
struct Stamp {
  directory: bool,
  size: u64,
  modified: SystemTime,
  #[cfg(unix)]
  identity: (u64, u64, i64, i64),
  children: BTreeMap<std::ffi::OsString, Stamp>,
}

fn snapshot(path: &Path) -> Result<Option<Stamp>> {
  sousarc_layout::check_path(path)?;
  let meta = match path.symlink_metadata() {
    Ok(meta) => meta,
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
      return Ok(None);
    }
    Err(e) => return Err(e.into()),
  };
  ensure!(
    meta.is_file() || meta.is_dir(),
    Cause::InvalidPermissions
  );
  #[cfg(unix)]
  let identity = {
    use std::os::unix::fs::MetadataExt;
    ensure!(
      meta.is_dir() || meta.nlink() == 1,
      Cause::InvalidPermissions
    );
    (meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec())
  };
  let mut children = BTreeMap::new();
  if meta.is_dir() {
    for child in fs::read_dir(path)? {
      let child = child?;
      children.insert(
        child.file_name(),
        snapshot(&child.path())?
          .context(Cause::OutputChanged)?,
      );
    }
  }
  Ok(Some(Stamp {
    directory: meta.is_dir(),
    size: meta.len(),
    modified: meta.modified()?,
    #[cfg(unix)]
    identity,
    children,
  }))
}

/// Capture the exact destinations being reviewed, including missing ones.
/// Never use a previous approval for files that appeared later.
pub struct Plan {
  before: BTreeMap<PathBuf, Option<Stamp>>,
  backup: Option<u128>,
  directories: Vec<PathBuf>,
}

impl Plan {
  pub fn files(paths: &[PathBuf]) -> Result<Self> {
    Self::inspect(paths.iter().cloned(), true)
  }

  pub fn review(
    paths: impl IntoIterator<Item = PathBuf>,
  ) -> Result<Self> {
    Self::inspect(paths, false)
  }

  fn inspect(
    paths: impl IntoIterator<Item = PathBuf>,
    files_only: bool,
  ) -> Result<Self> {
    let mut before = BTreeMap::new();
    let mut items = Vec::new();
    for path in paths {
      if files_only {
        crate::config::regular_file_exists(&path)?;
      }
      let state = snapshot(&path)?;
      if let Some(previous) = &state {
        ensure!(
          !files_only || !previous.directory,
          Cause::InvalidPermissions
        );
        let suffix = if previous.directory {
          " （ディレクトリ全体）"
        } else {
          ""
        };
        items.push(format!(
          "{}{}",
          display::path(&path),
          suffix
        ));
      }
      ensure!(
        before.insert(path, state).is_none(),
        Cause::Duplicate
      );
    }
    let mut backup = None;
    if !items.is_empty() {
      let choice = match CLI.get() {
        Some(choice) => choice,
        None if !cfg!(test) && tui::available() => {
          tui::run(&mut Confirm::new(&items))?
        }
        None => anyhow::bail!(Cause::Conflict),
      };
      match choice {
        Choice::Cancel => {
          Progress::Cancelled.send()?;
          return Err(Cancelled.into());
        }
        Choice::Backup => {
          backup = Some(
            SystemTime::now()
              .duration_since(UNIX_EPOCH)?
              .as_nanos(),
          )
        }
        Choice::Overwrite => {}
      }
    }
    Ok(Self {
      before,
      backup,
      directories: Vec::new(),
    })
  }

  pub fn check(&self, path: &Path) -> Result<bool> {
    let old =
      self.before.get(path).context(Cause::OutputChanged)?;
    ensure!(&snapshot(path)? == old, Cause::OutputChanged);
    Ok(old.is_some())
  }

  /// Each destination filesystem keeps its own originals under the same ID.
  pub fn previous(
    &mut self,
    path: &Path,
    temporary: PathBuf,
  ) -> Result<PathBuf> {
    let Some(id) = self.backup else {
      return Ok(temporary);
    };
    let dir =
      parent(path).join(format!(".sousarc-backup.{id}"));
    if !self.directories.contains(&dir) {
      staging::create_private_dir(&dir)?;
      self.directories.push(dir.clone());
      crate::certs::restrict_stage(&dir)?;
    }
    sousarc_layout::check_path(&dir)?;
    let previous =
      dir.join(path.file_name().context(Cause::InvalidOutput)?);
    crate::check_absent(&previous)?;
    Ok(previous)
  }

  pub fn finish(self) -> Result<()> {
    if let Some(id) = self.backup
      && !self.directories.is_empty()
    {
      Progress::Backup(id).send()?;
    }
    Ok(())
  }

  /// Preview has a dedicated workspace backup made before services stop.
  pub fn take_external_backup(&mut self) -> bool {
    self.backup.take().is_some()
  }

  /// For generators with no-clobber publication and their own cleanup of
  /// new files. Never restore over another writer's late arrival.
  pub fn replace(
    mut self,
    publish: impl FnOnce() -> Result<()>,
  ) -> Result<()> {
    let mut saved = Vec::new();
    let paths = self.before.keys().cloned().collect::<Vec<_>>();
    let result = (|| {
      for path in paths {
        if self.check(&path)? {
          let temp = staging::stage_in(parent(&path))?;
          staging::recovery_record(temp.path(), &path)?;
          let previous = self
            .previous(&path, temp.path().join("previous"))?;
          fs::rename(&path, &previous)?;
          saved.push((path, previous, temp));
        }
      }
      publish()
    })();
    if let Err(error) = result {
      let mut failed = false;
      for (path, previous, mut temp) in saved.into_iter().rev()
      {
        if sousarc_layout::check_path(&path)
          .and_then(|_| crate::check_absent(&path))
          .and_then(|_| Ok(fs::rename(previous, path)?))
          .is_err()
        {
          failed = true;
          temp.disable_cleanup(true);
        }
      }
      return Err(if failed {
        error.context(RollbackFailed)
      } else {
        error
      });
    }
    self.finish()
  }
}

impl Drop for Plan {
  fn drop(&mut self) {
    // Remove empty directories after rollback. Never recursively discard
    // a backup, even on failed recovery.
    for dir in &self.directories {
      let _ = fs::remove_dir(dir);
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use ratatui::crossterm::event::{KeyEvent, KeyModifiers};

  #[test]
  fn confirmation_defaults_to_cancel_and_needs_a_fresh_enter() {
    let mut form = Confirm::new(&[
      "authority.pem".into(),
      "client.pem".into(),
    ]);
    let key = |code| {
      Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
    };
    assert!(
      form.event(key(KeyCode::Enter)) == Some(Choice::Cancel)
    );
    for choice in [Choice::Backup, Choice::Overwrite] {
      form.event(key(KeyCode::Down));
      form.event(key(KeyCode::PageDown));
      let mut enter =
        KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
      enter.kind = KeyEventKind::Repeat;
      assert!(form.event(Event::Key(enter)).is_none());
      assert!(form.event(key(KeyCode::Enter)) == Some(choice));
      assert!(
        form.event(key(KeyCode::Esc)) == Some(Choice::Cancel)
      );
    }
  }

  #[test]
  fn reject_changed_outputs_and_roll_back_originals()
  -> Result<()> {
    let dir = tempfile::tempdir()?;
    let paths = ["a", "b"].map(|name| dir.path().join(name));
    for path in &paths {
      fs::File::create_new(path)?.set_len(4)?;
    }
    for choice in [Choice::Backup, Choice::Overwrite] {
      let _choice = select(choice);
      let plan = Plan::files(&paths)?;
      fs::File::options()
        .write(true)
        .open(&paths[1])?
        .set_len(9)?;
      assert!(
        plan.replace(|| panic!("should not publish")).is_err()
      );
      assert!(
        paths[0].metadata()?.len() == 4
          && paths[1].metadata()?.len() == 9
      );
      fs::File::options()
        .write(true)
        .open(&paths[1])?
        .set_len(4)?;
      let result = Plan::files(&paths)?.replace(|| {
        assert!(paths.iter().all(|path| !path.exists()));
        anyhow::bail!("simulated error")
      });
      assert!(result.is_err());
      assert!(
        paths
          .iter()
          .all(|path| path.metadata().unwrap().len() == 4)
      );
      assert!(fs::read_dir(dir.path())?.count() == 2);
    }
    Ok(())
  }
}
