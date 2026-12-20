//! Rows pair a label with its meaning. Only drawing and cursor movement
//! need to know where that value appears in the list.
use super::pages::{Field, Job, Page};
use crate::tui::Selection;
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

pub(super) struct Choices {
  links: HashMap<Page, Selection<Link>>,
  profiles: HashMap<Job, Selection<Profile>>,
  roles: HashMap<Job, Selection<Option<Role>>>,
  location: Selection<Location>,
  scope: Selection<Scope>,
  resources: Selection<Resource>,
  checked: Vec<Resource>,
}

impl Default for Choices {
  fn default() -> Self {
    use Field::Path;
    use Job::*;
    use Link::{Exit, Open};
    use Page::{
      Delivery, Help, Home, Input, Keys, Manage, Resources,
      Roles, Settings, StartupChecks, Verify,
    };
    use Profile::{Debug, Release};
    let link = |page: Page| (Open(page), page.title());
    let links = HashMap::from([
      (
        Home,
        Selection::new(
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
        Selection::new(
          Open(Resources),
          [
            link(Resources),
            link(Input(Path(Deploy))),
            link(Input(Path(Update))),
          ],
        ),
      ),
      (
        Manage,
        Selection::new(
          Open(Settings),
          [link(Settings), link(Keys)],
        ),
      ),
      (
        Keys,
        Selection::new(
          Open(Input(Path(Ed25519))),
          [
            link(Input(Path(Ed25519))),
            link(Input(Path(Mtls))),
            link(Input(Path(DevCerts))),
          ],
        ),
      ),
      (
        Settings,
        Selection::new(
          Open(Roles(Create)),
          [
            (Open(Roles(Create)), "作成"),
            (Open(Input(Path(Edit))), "編集"),
          ],
        ),
      ),
      (
        Verify,
        Selection::new(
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
        Selection::new(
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
        Selection::new(
          Release,
          [
            (Release, "Release  最適化あり"),
            (Debug, "Debug    デバッグ用"),
          ],
        ),
      ),
      (
        Deploy,
        Selection::new(
          Release,
          [
            (
              Release,
              "Release  実展開（公開 HTTPS は持ち込み）",
            ),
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
        (job, Selection::new(None, rows))
      })
      .collect();
    let build = BuildArgs::default();
    Self {
      links,
      profiles,
      roles,
      location: Selection::new(
        Location::Root,
        [
          (
            Location::Root,
            "配備ルートの etc/sousarc/<役割>/ に作成",
          ),
          (Location::Flat, "指定ディレクトリ直下に作成"),
        ],
      ),
      scope: Selection::new(
        Scope::Preview,
        [
          (Scope::Preview, "開発プレビュー（systemd --user）"),
          (Scope::System, "実展開（systemd システム）"),
        ],
      ),
      resources: Selection::new(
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
      .rows()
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
      links.rows_mut().reverse();
    }
    for profiles in self.profiles.values_mut() {
      profiles.rows_mut().reverse();
    }
    for roles in self.roles.values_mut() {
      roles.rows_mut().reverse();
    }
    self.location.rows_mut().reverse();
    self.scope.rows_mut().reverse();
    self.resources.rows_mut().reverse();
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
    .rows_mut()
    .retain(|(choice, _)| *choice != Link::Exit);
  assert_eq!(
    choices.link(Page::Home),
    Link::Open(Page::Delivery)
  );
  let (labels, cursor) = choices.labels(Page::Home);
  assert_eq!(labels[cursor], Page::Delivery.title());
}
