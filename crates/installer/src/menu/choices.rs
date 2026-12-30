//! Rows pair a label with its meaning. Only drawing and cursor movement
//! need to know where that value appears in the list.
use super::pages::{Field, Job, Page};
use crate::tui::Selection;
use crate::{
  commands::Scope,
  distribution::Target,
  request::{BuildArgs, Resource},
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
pub(super) enum Source {
  Local,
  Bundle,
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
  sources: HashMap<Job, Selection<Source>>,
  targets: HashMap<Job, Selection<Option<Target>>>,
  system: Selection<bool>,
  location: Selection<Location>,
  scope: Selection<Scope>,
  resources: Selection<Resource>,
  checked: Vec<Resource>,
}

impl Choices {
  pub(super) fn new(standalone: bool) -> Self {
    use Field::Path;
    use Job::*;
    use Link::{Exit, Open};
    use Page::{
      Delivery, Help, Home, Input, Keys, Manage, Resources,
      Roles, Settings, StartupChecks, Verify,
    };
    use Profile::{Debug, Release};
    let link =
      |page: Page| (Open(page), page.title(standalone));
    let mut delivery = vec![];
    if !standalone {
      delivery
        .extend([link(Resources), link(Page::InstallerMode)]);
    }
    delivery.extend([
      link(if standalone {
        Input(Path(Deploy))
      } else {
        Page::Source(Deploy)
      }),
      link(Input(Path(Update))),
    ]);
    let mut verify = vec![
      link(StartupChecks),
      link(Input(Path(Ssdf))),
      link(Page::Scope),
    ];
    if standalone {
      verify.push(link(Input(Path(Signatures))));
    }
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
      (Delivery, Selection::new(delivery[0].0, delivery)),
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
      (Verify, Selection::new(Open(StartupChecks), verify)),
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
    let sources = [Deploy, Update]
      .into_iter()
      .map(|job| {
        (
          job,
          Selection::new(
            Source::Local,
            [
              (Source::Local, "ローカルでビルド"),
              (Source::Bundle, "準備物を使う"),
            ],
          ),
        )
      })
      .collect();
    let profile = || {
      Selection::new(
        Release,
        [
          (Release, "Release  最適化あり"),
          (Debug, "Debug    デバッグ用"),
        ],
      )
    };
    let profiles = HashMap::from([
      (Compile, profile()),
      (Installer, profile()),
      (
        Deploy,
        Selection::new(
          Release,
          [
            (
              Release,
              "Release  実展開（証明書は設定確認後に選択）",
            ),
            (Debug, "Debug    開発用（開発用 TLS を生成）"),
          ],
        ),
      ),
    ]);
    let roles = [
      Installer, Deploy, Create, Edit, Config, Systemd,
    ]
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
    let targets = [Deploy, Update]
      .into_iter()
      .map(|job| {
        (
          job,
          Selection::new(
            None,
            [
              (None, "自動判定"),
              (Some(Target::All), "両方"),
              (Some(Target::Authority), "Authority のみ"),
              (Some(Target::Content), "Content のみ"),
            ],
          ),
        )
      })
      .collect();
    Self {
      links,
      profiles,
      roles,
      sources,
      targets,
      system: Selection::new(
        false,
        [
          (false, "通常  任意の配備ルート"),
          (true, "システム  Linux の / 用（Release）"),
        ],
      ),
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
        Resource::INDIVIDUAL
          .into_iter()
          .filter(|r| {
            *r != Resource::Logs || cfg!(target_os = "linux")
          })
          .map(|r| (r, r.label()))
          .collect::<Vec<_>>(),
      ),
      checked: Resource::INDIVIDUAL
        .into_iter()
        .filter(|&r| build.selected(r))
        .collect(),
    }
  }

  pub(super) fn system(&self) -> bool {
    self.system.selected()
  }

  pub(super) fn target(&self, job: Job) -> Option<Target> {
    self.targets[&job].selected()
  }

  pub(super) fn source(&self, job: Job) -> Source {
    self.sources[&job].selected()
  }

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
      Page::Targets(job) => {
        self.targets.get_mut(&job).unwrap().move_cursor(key)
      }
      Page::Source(job) => {
        self.sources.get_mut(&job).unwrap().move_cursor(key)
      }
      Page::InstallerMode => self.system.move_cursor(key),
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
      Page::Targets(job) => self.targets[&job].labels(),
      Page::Source(job) => self.sources[&job].labels(),
      Page::InstallerMode => self.system.labels(),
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
    for targets in self.targets.values_mut() {
      targets.rows_mut().reverse();
    }
    for sources in self.sources.values_mut() {
      sources.rows_mut().reverse();
    }
    self.system.rows_mut().reverse();
    self.location.rows_mut().reverse();
    self.scope.rows_mut().reverse();
    self.resources.rows_mut().reverse();
  }
}

#[test]
fn removed_choice_returns_to_the_explicit_default() {
  let mut choices = Choices::new(false);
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
  assert_eq!(labels[cursor], Page::Delivery.title(false));
}
