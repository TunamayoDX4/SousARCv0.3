mod order;
use anyhow::{Context, Result, ensure};
use order::Projection;
pub(crate) use order::{Group, OrderRecord, Siblings};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sousarc_model::{
  DocumentCrumb, Entry, Kind, Scope, User, Workshop,
};
use sousarc_store::{Batch, SharedStore};
use std::collections::{BTreeMap, HashSet};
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

  pub(crate) fn order(self, group: Group) -> String {
    format!("{}order/{}", self.prefix("catalog"), group.path())
  }

  pub(crate) fn page_parent(self, key: Uuid) -> String {
    format!("{}parent/{key}", self.prefix("catalog"))
  }

  pub(crate) fn deletion(self, key: Uuid) -> String {
    format!("{}deleted/{key}", self.prefix("catalog"))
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

  pub(crate) fn assignment_prefix(self) -> String {
    self.prefix("assignment")
  }

  pub(crate) fn assignments(self, tag: Uuid) -> String {
    format!("{}{tag}/", self.assignment_prefix())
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

pub(crate) fn advance(
  batch: &mut Batch,
  namespace: Namespace,
) -> Uuid {
  let revision = Uuid::now_v7();
  batch.writes.push((
    namespace.revision(),
    Some(revision.as_bytes().to_vec()),
  ));
  revision
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(from = "StoredEntryRow")]
pub(crate) struct EntryRow {
  pub(crate) entry: Entry,
  pub(crate) order: usize,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub(crate) short_summary: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub(crate) overview_markdown: Option<String>,
}

// Both baseline rows and seed fixtures may still carry a plain-text summary.
#[derive(Deserialize)]
struct StoredEntryRow {
  entry: Entry,
  order: usize,
  #[serde(flatten)]
  descriptions: StoredDescriptions,
}

#[derive(Deserialize)]
pub(crate) struct StoredDescriptions {
  summary: Option<String>,
  short_summary: Option<String>,
  overview_markdown: Option<String>,
}

impl From<StoredEntryRow> for EntryRow {
  fn from(stored: StoredEntryRow) -> Self {
    stored.descriptions.into_row(stored.entry, stored.order)
  }
}

impl StoredDescriptions {
  pub(crate) fn into_row(
    self,
    entry: Entry,
    order: usize,
  ) -> EntryRow {
    let overview = self.overview_markdown.or_else(|| {
      self
        .summary
        .as_deref()
        .map(sousarc_ssdf::legacy_overview)
    });
    EntryRow {
      entry,
      order,
      short_summary: self
        .short_summary
        .filter(|s| !s.is_empty()),
      overview_markdown: overview.filter(|s| !s.is_empty()),
    }
  }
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
  pub(crate) projection: Projection,
  retained: Option<Projection>,
  pub(crate) marks: HashSet<Uuid>,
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
    let mut orders = BTreeMap::new();
    let mut parents = Vec::new();
    let mut marks = HashSet::new();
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
      } else if let Some(key) =
        relative.strip_prefix("deleted/")
      {
        marks.insert(Uuid::parse_str(key)?);
      } else if let Some(path) = relative.strip_prefix("order/")
      {
        let record: OrderRecord = decode(data)?;
        ensure!(
          path == record.group.path(),
          "order group mismatch"
        );
        orders.insert(record.group, record);
      } else if let Some(key) = relative.strip_prefix("parent/")
      {
        parents
          .push((Uuid::parse_str(key)?, decode::<Uuid>(data)?));
      }
    }
    let mut working = BTreeMap::new();
    for (key, change) in changes {
      working.insert(key, change.version);
      entries.insert(key, change.row);
    }
    // 親の移動は本文・タイトルの版と独立しており、旧作業版よりも優先する。
    for (key, parent) in parents {
      if let Some(row) = entries.get_mut(&key)
        && row.entry.kind == Kind::Page
      {
        row.entry.parent = Some(parent.to_string());
      }
    }
    let mut projection =
      Projection::build(&workshops, &entries, &global, orders);
    let retained =
      (!marks.is_empty()).then(|| projection.clone());
    if retained.is_some() {
      projection.hide_marked(&entries, &marks);
    }
    Ok(Self {
      retained,
      marks,
      projection,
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

  pub(crate) fn visible_body_key(
    &self,
    owner: Uuid,
    key: Uuid,
  ) -> Option<String> {
    let row = self.entry(key)?;
    Some(self.body_key(row.namespace(owner), key))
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
    id: &str,
  ) -> bool {
    self.projection.book(parent).is_some_and(|book| {
      self.book_ids(book).any(|existing| existing == id)
    })
  }

  pub(crate) fn book_ids(
    &self,
    book: Uuid,
  ) -> impl Iterator<Item = &str> {
    self.retained_rows().filter_map(move |(key, row)| {
      (self.containing_book(key, &row.entry) == Some(book))
        .then_some(row.entry.id.as_deref())
        .flatten()
    })
  }

  pub(crate) fn containing_book(
    &self,
    key: Uuid,
    entry: &Entry,
  ) -> Option<Uuid> {
    if entry.scope == Some(Scope::Book) {
      entry.parent.as_deref().and_then(parse_key)
    } else {
      self.retained().book(key)
    }
  }

  pub(crate) fn retained_rows(
    &self,
  ) -> impl Iterator<Item = (Uuid, &EntryRow)> {
    self
      .retained()
      .ordered
      .iter()
      .map(|&key| (key, self.row(key)))
  }

  // Only structurally reachable records belong to the retained tree.
  // Maintenance, collision checks and restoration also need inactive rows.
  pub(crate) fn retained(&self) -> &Projection {
    self.retained.as_ref().unwrap_or(&self.projection)
  }

  pub(crate) fn retained_entry(
    &self,
    key: Uuid,
  ) -> Option<&EntryRow> {
    self.retained().rank(key)?;
    Some(self.row(key))
  }

  pub(crate) fn workshop_ids(
    &self,
    workshop: &str,
  ) -> impl Iterator<Item = &str> {
    self.retained().ordered.iter().filter_map(move |&key| {
      let row = &self.row(key).entry;
      (row.parent.is_none()
        && row.workshop.as_deref() == Some(workshop))
      .then_some(row.id.as_deref())
      .flatten()
    })
  }

  pub(crate) fn subtree(
    &self,
    root: Uuid,
    include_marked: bool,
  ) -> Vec<Uuid> {
    let view = self.retained();
    let mut ordered = Vec::new();
    let mut pending = vec![root];
    while let Some(key) = pending.pop() {
      if key != root
        && !include_marked
        && self.marks.contains(&key)
      {
        continue;
      }
      ordered.push(key);
      let entry = &self.row(key).entry;
      if let Some(ws) =
        entry.workshop.as_deref().and_then(parse_key)
      {
        if entry.kind == Kind::Book {
          pending.extend(
            view.children(ws, key, Kind::Tag).iter().rev(),
          );
        }
        if matches!(entry.kind, Kind::Book | Kind::Page) {
          pending.extend(
            view.children(ws, key, Kind::Page).iter().rev(),
          );
        }
      }
    }
    ordered
  }

  pub(crate) fn entry(&self, key: Uuid) -> Option<&EntryRow> {
    self.ranked_entry(key).map(|(_, row)| row)
  }

  pub(crate) fn ranked_entry(
    &self,
    key: Uuid,
  ) -> Option<(usize, &EntryRow)> {
    Some((self.projection.rank(key)?, self.row(key)))
  }

  fn row(&self, key: Uuid) -> &EntryRow {
    self
      .entries
      .get(&key)
      .unwrap_or_else(|| &self.global[&key])
  }

  pub(crate) fn global_tags(&self) -> &[Uuid] {
    let ordered = &self.projection.ordered;
    let start = ordered
      .partition_point(|key| self.entries.contains_key(key));
    &ordered[start..]
  }

  pub(crate) fn visible(
    &self,
  ) -> impl Iterator<Item = (Uuid, &EntryRow)> {
    self
      .projection
      .ordered
      .iter()
      .map(|&key| (key, self.row(key)))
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
    let mut matches = self.visible().filter(|(_, row)| {
      let entry = &row.entry;
      (entry.scope == Some(Scope::Global))
        == (root == "@global")
        && entry_segment(entry) == tail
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
      .visible()
      .filter(|(_, row)| row.entry.kind == Kind::Tag)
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

  pub(crate) fn can_assign(
    &self,
    tag: &Entry,
    target: &Entry,
  ) -> bool {
    Self::can_assign_in_book(
      tag,
      target,
      parse_key(&target.key)
        .and_then(|key| self.projection.book(key)),
    )
  }

  pub(crate) fn can_assign_in_book(
    tag: &Entry,
    target: &Entry,
    book: Option<Uuid>,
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
          && book.is_some_and(|book| {
            tag.parent.as_deref().and_then(parse_key)
              == Some(book)
          })
      }
      None => false,
    }
  }
}

pub(crate) fn entry_segment(entry: &Entry) -> String {
  entry
    .id
    .as_deref()
    .filter(|id| !id.is_empty())
    .map_or_else(|| format!("@{}", entry.key), str::to_owned)
}

pub(crate) fn parse_key(text: &str) -> Option<Uuid> {
  Uuid::parse_str(text).ok()
}
