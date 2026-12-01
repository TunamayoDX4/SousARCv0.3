use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sousarc_model::{
  DocumentCrumb, Entry, Kind, Scope, User, Workshop,
};
use sousarc_store::{Batch, SharedStore};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Namespace {
  Owner(Uuid),
  // 共有 Tag の定義。付与先は文書の所有者ごとに保存する。
  Global,
}

impl Namespace {
  fn segment(self) -> String {
    match self {
      Self::Owner(owner) => owner.to_string(),
      Self::Global => "global".into(),
    }
  }

  fn prefix(self, table: &str) -> String {
    format!("documents/{table}/{}/", self.segment())
  }

  fn workshops(self) -> String {
    format!("{}workshop/", self.prefix("catalog"))
  }

  fn entries(self) -> String {
    format!("{}entry/", self.prefix("catalog"))
  }

  pub(crate) fn workshop(self, key: Uuid) -> String {
    format!("{}{key}", self.workshops())
  }

  pub(crate) fn entry(self, key: Uuid) -> String {
    format!("{}{key}", self.entries())
  }

  pub(crate) fn body(self, key: Uuid) -> String {
    format!("{}{key}", self.prefix("body"))
  }

  pub(crate) fn working_entry(self, key: Uuid) -> String {
    format!("{}working/{key}", self.prefix("catalog"))
  }

  pub(crate) fn working_body(self, key: Uuid) -> String {
    format!("{}{key}", self.prefix("working-body"))
  }

  pub(crate) fn receipt(self, request: &str) -> String {
    format!("{}{request}", self.prefix("receipt"))
  }

  pub(crate) fn index(self) -> String {
    self.prefix("index")
  }

  pub(crate) fn assignments(self, tag: Uuid) -> String {
    format!("{}{tag}/", self.prefix("assignment"))
  }

  pub(crate) fn assignment(
    self,
    tag: Uuid,
    target: Uuid,
  ) -> String {
    format!("{}{target}", self.assignments(tag))
  }

  pub(crate) fn seed_marker(self) -> String {
    format!("{}sprites", self.prefix("seed"))
  }

  pub(crate) fn revision(self) -> String {
    format!("documents/revision/{}", self.segment())
  }
}

pub(crate) fn owner_key(user: &User) -> Result<Uuid> {
  Uuid::parse_str(&user.key).context("invalid user UUID")
}

pub(crate) fn claim(key: Uuid) -> String {
  format!("documents/key/{key}")
}

pub(crate) fn encode(
  value: &impl Serialize,
) -> Result<Vec<u8>> {
  rmp_serde::to_vec_named(value)
    .context("encode document record")
}

pub(crate) fn decode<T: DeserializeOwned>(
  bytes: &[u8],
) -> Result<T> {
  rmp_serde::from_slice(bytes).context("decode document record")
}

pub(crate) fn advance(batch: &mut Batch, namespace: Namespace) {
  batch.writes.push((
    namespace.revision(),
    Some(Uuid::now_v7().as_bytes().to_vec()),
  ));
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct EntryRow {
  pub(crate) entry: Entry,
  pub(crate) order: usize,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub(crate) summary: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct WorkingEntry {
  pub(crate) row: EntryRow,
  pub(crate) version: WorkingVersion,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub(crate) struct WorkingVersion {
  pub(crate) revision: u64,
  // タイトルだけ更新した場合は、以前から有効な本文を引き続き使う。
  pub(crate) has_working_body: bool,
}

impl EntryRow {
  pub(crate) fn sort_key(
    &self,
  ) -> (bool, Option<&str>, usize, &str) {
    (
      self.entry.workshop.is_none(),
      self.entry.workshop.as_deref(),
      self.order,
      &self.entry.key,
    )
  }

  pub(crate) fn namespace(&self, owner: Uuid) -> Namespace {
    match self.entry.scope {
      Some(Scope::Global) => Namespace::Global,
      _ => Namespace::Owner(owner),
    }
  }
}

fn read_row<T: DeserializeOwned>(
  key: &str,
  data: &[u8],
  key_of: impl FnOnce(&T) -> &str,
) -> Result<(Uuid, T)> {
  let row = decode(data)?;
  let uuid =
    Uuid::parse_str(key).context("invalid catalog UUID")?;
  ensure!(
    key_of(&row) == key && uuid.to_string() == key,
    "catalog key mismatch"
  );
  Ok((uuid, row))
}

async fn read_rows<T: DeserializeOwned>(
  store: &SharedStore,
  prefix: &str,
  key_of: impl Fn(&T) -> &str,
) -> Result<BTreeMap<Uuid, T>> {
  store
    .scan(prefix)
    .await?
    .into_iter()
    .map(|(key, data)| {
      read_row(&key[prefix.len()..], &data, &key_of)
    })
    .collect()
}

pub(crate) async fn workshops(
  store: &SharedStore,
  owner: Uuid,
) -> Result<BTreeMap<Uuid, Workshop>> {
  read_rows(
    store,
    &Namespace::Owner(owner).workshops(),
    |row: &Workshop| &row.key,
  )
  .await
}

pub(crate) struct Catalog {
  pub(crate) workshops: BTreeMap<Uuid, Workshop>,
  entries: BTreeMap<Uuid, EntryRow>,
  global: BTreeMap<Uuid, EntryRow>,
  working: BTreeMap<Uuid, WorkingVersion>,
}

impl Catalog {
  pub(crate) async fn load(
    store: &SharedStore,
    owner: Uuid,
  ) -> Result<Self> {
    let local = Namespace::Owner(owner).prefix("catalog");
    let shared = Namespace::Global.entries();
    let (local_rows, global) = tokio::try_join!(
      store.scan(&local),
      read_rows(store, &shared, |row: &EntryRow| &row
        .entry
        .key)
    )?;

    let mut workshops = BTreeMap::new();
    let mut entries = BTreeMap::new();
    let mut changes = BTreeMap::new();
    for (key, data) in &local_rows {
      let relative = &key[local.len()..];
      if let Some(key) = relative.strip_prefix("workshop/") {
        let (key, row) =
          read_row(key, data, |row: &Workshop| &row.key)?;
        workshops.insert(key, row);
      } else if let Some(key) = relative.strip_prefix("entry/")
      {
        let (key, row) =
          read_row(key, data, |row: &EntryRow| &row.entry.key)?;
        entries.insert(key, row);
      } else if let Some(key) =
        relative.strip_prefix("working/")
      {
        let (key, working) =
          read_row(key, data, |working: &WorkingEntry| {
            &working.row.entry.key
          })?;
        changes.insert(key, working);
      }
    }
    let mut working = BTreeMap::new();
    for (key, change) in changes {
      working.insert(key, change.version);
      entries.insert(key, change.row);
    }
    Ok(Self {
      workshops,
      entries,
      global,
      working,
    })
  }

  pub(crate) fn version(&self, key: Uuid) -> WorkingVersion {
    self.working.get(&key).copied().unwrap_or_default()
  }

  pub(crate) fn body_key(
    &self,
    namespace: Namespace,
    key: Uuid,
  ) -> String {
    if self.version(key).has_working_body {
      namespace.working_body(key)
    } else {
      namespace.body(key)
    }
  }

  pub(crate) fn next_order(
    &self,
    workshop: &str,
  ) -> Result<usize> {
    match self
      .entries
      .values()
      .filter(|row| {
        row.entry.workshop.as_deref() == Some(workshop)
      })
      .map(|row| row.order)
      .max()
    {
      Some(order) => {
        order.checked_add(1).context("document order exhausted")
      }
      None => Ok(0),
    }
  }

  pub(crate) fn has_book_id(
    &self,
    parent: Uuid,
    workshop: &str,
    id: &str,
  ) -> bool {
    let book = self.book_of(parent, workshop);
    self.entries.iter().any(|(&key, row)| {
      let entry = &row.entry;
      entry.id.as_deref() == Some(id)
        && entry.workshop.as_deref() == Some(workshop)
        && match (entry.kind, entry.scope) {
          (Kind::Book | Kind::Page, None) => {
            self.book_of(key, workshop) == book
          }
          (Kind::Tag, Some(Scope::Book)) => {
            entry.parent.as_deref().and_then(parse_key) == book
          }
          _ => false,
        }
    })
  }

  pub(crate) fn entry(&self, key: Uuid) -> Option<&EntryRow> {
    match self.entries.get(&key) {
      Some(row) => {
        self.visible_local(key, &row.entry).then_some(row)
      }
      None => self.global.get(&key).filter(|row| {
        let entry = &row.entry;
        entry.kind == Kind::Tag
          && entry.scope == Some(Scope::Global)
          && entry.workshop.is_none()
          && entry.parent.is_none()
      }),
    }
  }

  pub(crate) fn visible(
    &self,
  ) -> impl Iterator<Item = (Uuid, &EntryRow)> {
    self.rows().filter_map(|(key, _)| {
      self.entry(key).map(|row| (key, row))
    })
  }

  fn rows(&self) -> impl Iterator<Item = (Uuid, &EntryRow)> {
    self
      .entries
      .iter()
      .chain(
        self
          .global
          .iter()
          .filter(|(key, _)| !self.entries.contains_key(key)),
      )
      .map(|(&key, row)| (key, row))
  }

  // 呼び出し元で可視性を確認済みの文書から、同じ階層の親をたどる。
  pub(crate) fn breadcrumbs(
    &self,
    user_id: &str,
    entry: &Entry,
  ) -> Vec<DocumentCrumb> {
    let mut crumbs = vec![DocumentCrumb {
      segment: entry_segment(entry),
      entry: None,
    }];
    if entry.scope == Some(Scope::Global) {
      crumbs.insert(
        0,
        DocumentCrumb {
          segment: "@global".into(),
          entry: None,
        },
      );
      return crumbs;
    }

    let mut parent =
      entry.parent.as_deref().and_then(parse_key);
    while let Some(row) =
      parent.and_then(|key| self.entries.get(&key))
    {
      crumbs.push(DocumentCrumb {
        segment: entry_segment(&row.entry),
        entry: Some(row.entry.clone()),
      });
      parent = row.entry.parent.as_deref().and_then(parse_key);
    }
    if let Some(workshop) = entry
      .workshop
      .as_deref()
      .and_then(parse_key)
      .and_then(|key| self.workshops.get(&key))
    {
      crumbs.push(DocumentCrumb {
        segment: workshop.id.clone(),
        entry: None,
      });
    }
    crumbs.push(DocumentCrumb {
      segment: user_id.into(),
      entry: None,
    });
    crumbs.reverse();
    crumbs
  }

  pub(crate) fn at_address(
    &self,
    user_id: &str,
    path: &str,
  ) -> Option<(Uuid, &EntryRow)> {
    let (root, _) = path.split_once('/')?;
    if root != user_id && root != "@global" {
      return None;
    }
    let tail = path.rsplit('/').next()?;
    if tail.is_empty() {
      return None;
    }
    let mut matches = self.rows().filter(|(key, row)| {
      let entry = &row.entry;
      (entry.scope == Some(Scope::Global))
        == (root == "@global")
        && entry_segment(entry) == tail
        && self.entry(*key).is_some()
        && self
          .breadcrumbs(user_id, entry)
          .iter()
          .map(|crumb| crumb.segment.as_str())
          .eq(path.split('/'))
    });
    let found = matches.next()?;
    // 重複アドレスで偶然先に見つかった文書を開かない。
    matches.next().is_none().then_some(found)
  }

  pub(crate) async fn assigned_tags(
    &self,
    store: &SharedStore,
    owner: Uuid,
    key: Uuid,
    target: &Entry,
  ) -> Result<Vec<Entry>> {
    if !matches!(target.kind, Kind::Book | Kind::Page) {
      return Ok(Vec::new());
    }
    let namespace = Namespace::Owner(owner);
    let mut tags = Vec::new();
    for (tag_key, row) in self
      .rows()
      .filter(|(_, row)| row.entry.kind == Kind::Tag)
      .filter_map(|(key, _)| {
        self.entry(key).map(|row| (key, row))
      })
    {
      if self.can_assign(&row.entry, target)
        && store
          .get(&namespace.assignment(tag_key, key))
          .await?
          .is_some()
      {
        tags.push(row);
      }
    }
    tags.sort_by_key(|row| row.sort_key());
    Ok(tags.into_iter().map(|row| row.entry.clone()).collect())
  }

  fn visible_local(&self, key: Uuid, entry: &Entry) -> bool {
    let Some(workshop) = entry.workshop.as_deref() else {
      return false;
    };
    if !parse_key(workshop)
      .is_some_and(|key| self.workshops.contains_key(&key))
    {
      return false;
    }
    match (entry.kind, entry.scope) {
      (Kind::Book | Kind::Page, None) => {
        self.book_of(key, workshop).is_some()
      }
      (Kind::Tag, Some(Scope::Workshop)) => {
        entry.parent.is_none()
      }
      (Kind::Tag, Some(Scope::Book)) => {
        entry.parent.as_deref().and_then(parse_key).is_some_and(
          |parent| {
            self.book_of(parent, workshop) == Some(parent)
          },
        )
      }
      _ => false,
    }
  }

  fn book_of(
    &self,
    mut key: Uuid,
    workshop: &str,
  ) -> Option<Uuid> {
    // 親をたどる範囲は同じ WorkShop 内とし、Book で終わることを確認する。
    for _ in 0..self.entries.len() {
      let entry = &self.entries.get(&key)?.entry;
      if entry.workshop.as_deref() != Some(workshop)
        || entry.scope.is_some()
      {
        return None;
      }
      match (entry.kind, entry.parent.as_deref()) {
        (Kind::Book, None) => return Some(key),
        (Kind::Page, Some(parent)) => key = parse_key(parent)?,
        _ => return None,
      }
    }
    None
  }

  pub(crate) fn can_assign(
    &self,
    tag: &Entry,
    target: &Entry,
  ) -> bool {
    let Some(workshop) = target.workshop.as_deref() else {
      return false;
    };
    if !matches!(target.kind, Kind::Book | Kind::Page) {
      return false;
    }
    match tag.scope {
      Some(Scope::Global) => true,
      Some(Scope::Workshop) => {
        tag.workshop.as_deref() == Some(workshop)
      }
      Some(Scope::Book) => {
        tag.workshop.as_deref() == Some(workshop)
          && parse_key(&target.key)
            .and_then(|key| self.book_of(key, workshop))
            .is_some_and(|book| {
              tag.parent.as_deref().and_then(parse_key)
                == Some(book)
            })
      }
      None => false,
    }
  }
}

fn entry_segment(entry: &Entry) -> String {
  entry
    .id
    .as_deref()
    .filter(|id| !id.is_empty())
    .map_or_else(|| format!("@{}", entry.key), str::to_owned)
}

pub(crate) fn parse_key(text: &str) -> Option<Uuid> {
  Uuid::parse_str(text).ok()
}
