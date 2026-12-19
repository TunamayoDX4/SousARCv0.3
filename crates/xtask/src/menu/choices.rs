//! Rows pair a label with its meaning. Only drawing and cursor movement
//! need to know where that value appears in the list.
use super::pages::{Field, Job, Page};
use crate::{
  commands::Scope,
  compile::{BuildArgs, Resource},
};
use ratatui::crossterm::event::KeyCode;
use sousarc_layout::Role;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Link {
  Open(Page),
  Exit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Profile {
  Release,
  Debug,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Location {
  Root,
  Flat,
}

struct List<T> {
  rows: Vec<(T, &'static str)>,
  initial: T,
  cursor: T,
}

impl<T: Copy + Eq> List<T> {
  fn new(
    initial: T,
    rows: impl Into<Vec<(T, &'static str)>>,
  ) -> Self {
    let rows = rows.into();
    debug_assert!(rows.iter().any(|&(v, _)| v == initial));
    debug_assert!(rows.iter().all(|&(value, _)| {
      rows.iter().filter(|&&(v, _)| v == value).count() == 1
    }));
    Self {
      rows,
      initial,
      cursor: initial,
    }
  }

  fn contains(&self, value: T) -> bool {
    self.rows.iter().any(|&(v, _)| v == value)
  }

  fn selected(&self) -> T {
    if self.contains(self.cursor) {
      self.cursor
    } else {
      self.initial
    }
  }

  fn index(&self) -> usize {
    let selected = self.selected();
    self
      .rows
      .iter()
      .position(|&(v, _)| v == selected)
      .expect("menu must include its default choice")
  }

  fn move_cursor(&mut self, key: KeyCode) {
    let last = self.rows.len() - 1;
    let next = match key {
      KeyCode::Up => self.index().saturating_sub(1),
      KeyCode::Down => (self.index() + 1).min(last),
      KeyCode::Home => 0,
      KeyCode::End => last,
      _ => return,
    };
    self.cursor = self.rows[next].0;
  }

  fn labels(&self) -> (Vec<&'static str>, usize) {
    (
      self.rows.iter().map(|&(_, label)| label).collect(),
      self.index(),
    )
  }
}

pub(super) struct Choices {
  links: HashMap<Page, List<Link>>,
  profiles: HashMap<Job, List<Profile>>,
  roles: HashMap<Job, List<Option<Role>>>,
  location: List<Location>,
  scope: List<Scope>,
  resources: List<Resource>,
  checked: Vec<Resource>,
}

impl Default for Choices {
  fn default() -> Self {
    use Field::Path;
    use Job::*;
    use Link::{Exit, Open};
    use Page::{
      Delivery, Help, Home, Input, Manage, Resources, Roles,
      Settings, StartupChecks, Verify,
    };
    use Profile::{Debug, Release};
    let link = |page: Page| (Open(page), page.title());
    let links = HashMap::from([
      (
        Home,
        List::new(
          Open(Delivery),
          [
            link(Delivery),
            link(Manage),
            link(Verify),
            link(Help),
            (Exit, "終了"),
          ],
        ),
      ),
      (
        Delivery,
        List::new(
          Open(Resources),
          [
            link(Resources),
            link(Input(Path(Deploy))),
            link(Input(Path(Update))),
          ],
        ),
      ),
      (Manage, List::new(Open(Settings), [link(Settings)])),
      (
        Settings,
        List::new(
          Open(Roles(Create)),
          [
            (Open(Roles(Create)), "作成"),
            (Open(Input(Path(Edit))), "編集"),
          ],
        ),
      ),
      (
        Verify,
        List::new(
          Open(StartupChecks),
          [
            link(StartupChecks),
            link(Input(Path(Ssdf))),
            link(Page::Scope),
          ],
        ),
      ),
      (
        StartupChecks,
        List::new(
          Open(Input(Path(Config))),
          [
            link(Input(Path(Config))),
            link(Input(Path(Startup))),
          ],
        ),
      ),
    ]);
    let profiles = HashMap::from([
      (
        Compile,
        List::new(
          Release,
          [
            (Release, "Release  最適化あり"),
            (Debug, "Debug    デバッグ用"),
          ],
        ),
      ),
      (
        Deploy,
        List::new(
          Release,
          [
            (Release, "Release  実展開（TLS は運用者が用意）"),
            (Debug, "Debug    開発用（開発用 TLS を生成）"),
          ],
        ),
      ),
    ]);
    let roles = [Deploy, Create, Edit, Config, Systemd]
      .into_iter()
      .map(|job| {
        let rows = match job {
          Edit | Config => [
            (
              None,
              "自動判定（ディレクトリ内の設定をまとめて開く）",
            ),
            (Some(Role::Authority), "Authority"),
            (Some(Role::Content), "Content"),
          ],
          _ => [
            (None, "両方"),
            (Some(Role::Authority), "Authority のみ"),
            (Some(Role::Content), "Content のみ"),
          ],
        };
        (job, List::new(None, rows))
      })
      .collect();
    let build = BuildArgs::default();
    Self {
      links,
      profiles,
      roles,
      location: List::new(
        Location::Root,
        [
          (
            Location::Root,
            "配備ルートの etc/sousarc/<役割>/ に作成",
          ),
          (Location::Flat, "指定ディレクトリ直下に作成"),
        ],
      ),
      scope: List::new(
        Scope::Preview,
        [
          (Scope::Preview, "開発プレビュー（systemd --user）"),
          (Scope::System, "実展開（systemd システム）"),
        ],
      ),
      resources: List::new(
        Resource::Authority,
        Resource::INDIVIDUAL.map(|r| (r, r.label())),
      ),
      checked: Resource::INDIVIDUAL
        .into_iter()
        .filter(|&r| build.selected(r))
        .collect(),
    }
  }
}

impl Choices {
  pub(super) fn link(&self, page: Page) -> Link {
    self.links[&page].selected()
  }

  pub(super) fn profile(&self, job: Job) -> Profile {
    self.profiles[&job].selected()
  }

  pub(super) fn role(&self, job: Job) -> Option<Role> {
    self.roles[&job].selected()
  }

  pub(super) fn location(&self) -> Location {
    self.location.selected()
  }

  pub(super) fn scope(&self) -> Scope {
    self.scope.selected()
  }

  pub(super) fn resources(&self) -> Vec<Resource> {
    Resource::INDIVIDUAL
      .into_iter()
      .filter(|r| {
        self.resources.contains(*r) && self.checked.contains(r)
      })
      .collect()
  }

  pub(super) fn toggle_resource(&mut self) {
    let resource = self.resources.selected();
    if self.checked.contains(&resource) {
      self.checked.retain(|&r| r != resource);
    } else {
      self.checked.push(resource);
    }
  }

  pub(super) fn move_cursor(
    &mut self,
    page: Page,
    key: KeyCode,
  ) {
    match page {
      Page::Profile(job) => {
        self.profiles.get_mut(&job).unwrap().move_cursor(key)
      }
      Page::Roles(job) => {
        self.roles.get_mut(&job).unwrap().move_cursor(key)
      }
      Page::Location => self.location.move_cursor(key),
      Page::Scope => self.scope.move_cursor(key),
      Page::Resources => self.resources.move_cursor(key),
      _ => self.links.get_mut(&page).unwrap().move_cursor(key),
    }
  }

  pub(super) fn labels(
    &self,
    page: Page,
  ) -> (Vec<&'static str>, usize) {
    match page {
      Page::Profile(job) => self.profiles[&job].labels(),
      Page::Roles(job) => self.roles[&job].labels(),
      Page::Location => self.location.labels(),
      Page::Scope => self.scope.labels(),
      _ => self.links[&page].labels(),
    }
  }

  pub(super) fn resource_labels(&self) -> (Vec<String>, usize) {
    let labels = self
      .resources
      .rows
      .iter()
      .map(|(r, label)| {
        let mark =
          if self.checked.contains(r) { "x" } else { " " };
        format!("[{mark}] {label}")
      })
      .collect();
    (labels, self.resources.index())
  }
}

#[cfg(test)]
impl Choices {
  pub(super) fn reverse_rows(&mut self) {
    for links in self.links.values_mut() {
      links.rows.reverse();
    }
    for profiles in self.profiles.values_mut() {
      profiles.rows.reverse();
    }
    for roles in self.roles.values_mut() {
      roles.rows.reverse();
    }
    self.location.rows.reverse();
    self.scope.rows.reverse();
    self.resources.rows.reverse();
  }
}

#[test]
fn removed_choice_returns_to_the_explicit_default() {
  let mut choices = Choices::default();
  choices.move_cursor(Page::Home, KeyCode::End);
  assert_eq!(choices.link(Page::Home), Link::Exit);
  choices.reverse_rows();
  choices
    .links
    .get_mut(&Page::Home)
    .unwrap()
    .rows
    .retain(|(choice, _)| *choice != Link::Exit);
  assert_eq!(
    choices.link(Page::Home),
    Link::Open(Page::Delivery)
  );
  let (labels, cursor) = choices.labels(Page::Home);
  assert_eq!(labels[cursor], Page::Delivery.title());
}
