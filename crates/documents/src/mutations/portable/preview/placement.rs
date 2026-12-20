//! Decide the entire tree first. Links and tag assignments can point forward.
use super::*;
use crate::mutations::library::serial_id;

pub(super) struct Placement {
  pub entry: Entry,
  pub candidates: Vec<Entry>,
  pub selected: Option<Uuid>,
  pub decision: Option<Decision>,
}

pub(super) struct Tree {
  pub rows: Vec<Placement>,
  pub keys: BTreeMap<Uuid, Uuid>,
  pub book: Option<Uuid>,
  pub warnings: Vec<String>,
}

#[derive(Default)]
struct Matches {
  lineage: BTreeMap<(Group, Uuid), Vec<Uuid>>,
  titles: BTreeMap<(Group, String), Vec<Uuid>>,
  ids: BTreeMap<(Group, String), Vec<Uuid>>,
  global: BTreeMap<String, Vec<Uuid>>,
}

impl Matches {
  async fn load(
    state: &Service,
    owner: Uuid,
    catalog: &Catalog,
    ws: Uuid,
  ) -> Result<Self> {
    let mut index = Self::default();
    // Keep the lookup separate from the potentially large block digests.
    let prefix = format!("documents/lineage/{owner}/");
    let mut origins = BTreeMap::new();
    for (path, raw) in state.store.scan(&prefix).await? {
      if let Some(doc) =
        path.strip_prefix(&prefix).and_then(parse_key)
      {
        origins.insert(
          doc,
          Uuid::from_slice(&raw)
            .context("stored document lineage")?,
        );
      }
    }
    for (id, row) in catalog.visible() {
      let e = &row.entry;
      if e.scope == Some(Scope::Global) {
        if let Some(name) = &e.id {
          index
            .global
            .entry(name.clone())
            .or_default()
            .push(id);
        }
        continue;
      }
      let Some(group) =
        Group::of(e).filter(|g| g.workshop == ws)
      else {
        continue;
      };
      let origin = origins.get(&id).copied().unwrap_or(id);
      index
        .lineage
        .entry((group, origin))
        .or_default()
        .push(id);
      index
        .titles
        .entry((group, e.title.clone()))
        .or_default()
        .push(id);
      if let Some(name) = &e.id {
        index
          .ids
          .entry((group, name.clone()))
          .or_default()
          .push(id);
      }
    }
    Ok(index)
  }

  fn global(
    &self,
    catalog: &Catalog,
    entry: &Entry,
  ) -> Option<Entry> {
    if let Some(row) = catalog
      .entry(key(entry).ok()?)
      .filter(|r| r.entry.scope == Some(Scope::Global))
    {
      return Some(row.entry.clone());
    }
    let [id] = self.global.get(entry.id.as_ref()?)?.as_slice()
    else {
      return None;
    };
    catalog.entry(*id).map(|r| r.entry.clone())
  }

  fn find(
    &self,
    catalog: &Catalog,
    entry: &Entry,
    lineage: Uuid,
  ) -> Result<Vec<Uuid>> {
    let group = Group::of(entry).ok_or(INVALID)?;
    let original = key(entry)?;
    if catalog
      .entry(original)
      .and_then(|r| Group::of(&r.entry))
      == Some(group)
    {
      return Ok(vec![original]);
    }
    if let Some(ids) = self.lineage.get(&(group, lineage)) {
      return Ok(ids.clone());
    }
    let mut matches = BTreeSet::<Uuid>::new();
    if let Some(ids) =
      self.titles.get(&(group, entry.title.clone()))
    {
      matches.extend(ids);
    }
    if let Some(ids) = entry
      .id
      .as_ref()
      .and_then(|id| self.ids.get(&(group, id.clone())))
    {
      matches.extend(ids);
    }
    Ok(matches.into_iter().collect())
  }
}

#[derive(Default)]
struct Names {
  workshop: BTreeSet<String>,
  book: BTreeSet<String>,
}

impl Names {
  fn reserve(
    &mut self,
    entry: &mut Entry,
    warnings: &mut Vec<String>,
  ) -> Result<()> {
    let Some(id) = &mut entry.id else {
      return Ok(());
    };
    let workshop = entry.parent.is_none();
    let book = entry.scope != Some(Scope::Workshop);
    let free = |name: &str| {
      (!workshop || !self.workshop.contains(name))
        && (!book || !self.book.contains(name))
    };
    if !free(id) {
      let next = serial_id(id, free)?;
      warnings.push(format!(
        "文書 ID「{id}」を「{next}」に変更します。"
      ));
      *id = next;
    }
    if workshop {
      self.workshop.insert(id.clone());
    }
    if book {
      self.book.insert(id.clone());
    }
    Ok(())
  }
}

pub(super) async fn place(
  state: &Service,
  owner: Uuid,
  catalog: &Catalog,
  items: &[Item],
  request: Options,
) -> Result<Tree> {
  let ws = request.workshop_key;
  let workshop =
    &catalog.workshops.get(&ws).ok_or(MISSING)?.key;
  let target = request
    .target_key
    .map(|id| {
      catalog
        .entry(id)
        .filter(|row| {
          row.entry.workshop.as_ref() == Some(workshop)
        })
        .map(|r| &r.entry)
        .ok_or(MISSING)
    })
    .transpose()?;
  let root = &items[0].entry;
  match (root.kind, target.map(|e| e.kind)) {
    (Kind::Book, None)
    | (Kind::Page, Some(Kind::Page | Kind::Book))
    | (Kind::Tag, None | Some(Kind::Book)) => {}
    _ => {
      return Err(Error(
        StatusCode::BAD_REQUEST,
        "invalid_target",
      ));
    }
  }
  let mut decisions = BTreeMap::new();
  for d in request.decisions {
    if decisions.insert(d.source, d).is_some() {
      return Err(INVALID);
    }
  }
  let index = Matches::load(state, owner, catalog, ws).await?;
  let mut tree = Tree {
    rows: Vec::with_capacity(items.len()),
    keys: BTreeMap::new(),
    book: target.and_then(|e| {
      catalog.containing_book(request.target_key?, e)
    }),
    warnings: vec![],
  };
  let mut names = Names {
    workshop: catalog
      .workshop_ids(workshop)
      .map(String::from)
      .collect(),
    book: tree
      .book
      .into_iter()
      .flat_map(|book| catalog.book_ids(book))
      .map(String::from)
      .collect(),
  };
  let mut reserved = BTreeSet::new();
  let mut candidate_count = 0;
  for (i, item) in items.iter().enumerate() {
    let source = key(&item.entry)?;
    let mut entry = item.entry.clone();
    let mut decision = decisions.remove(&source);
    if i != 0
      && entry.scope == Some(Scope::Global)
      && let Some(global) = index.global(catalog, &entry)
    {
      tree.keys.insert(source, key(&global)?);
      tree.rows.push(Placement {
        entry: global,
        candidates: vec![],
        selected: None,
        decision: None,
      });
      continue;
    }
    let parent = if i == 0 {
      request.target_key
    } else if entry.kind == Kind::Page {
      let parent = entry
        .parent
        .as_deref()
        .and_then(parse_key)
        .ok_or(INVALID)?;
      Some(*tree.keys.get(&parent).ok_or(INVALID)?)
    } else if entry.scope == Some(Scope::Workshop)
      && request.reflect_workshop_tags
    {
      None
    } else {
      Some(tree.book.ok_or(INVALID)?)
    };
    if entry.kind == Kind::Tag {
      if i != 0
        && parent.is_some()
        && entry.scope != Some(Scope::Book)
      {
        tree.warnings.push(format!(
          "「{}」を Book タグに変換します。",
          entry.title
        ));
      }
      entry.scope = Some(if parent.is_some() {
        Scope::Book
      } else {
        Scope::Workshop
      });
    }
    entry.workshop = Some(workshop.clone());
    entry.parent = parent.map(|p| p.to_string());
    let ids = index.find(catalog, &entry, item.lineage)?;
    candidate_count += ids.len();
    if candidate_count > MAX_ENTRIES * 4 {
      return Err(LARGE);
    }
    let candidates = ids
      .iter()
      .map(|id| {
        catalog
          .entry(*id)
          .map(|r| r.entry.clone())
          .ok_or(MISSING)
      })
      .collect::<Result<Vec<_>>>()?;
    // Copying a parent can invalidate earlier selections for its children.
    if ids.is_empty() {
      decision = None;
    }
    let selected =
      match decision.as_ref().and_then(|d| d.target) {
        Some(id) if ids.contains(&id) => Some(id),
        Some(_) => return Err(INVALID),
        None if ids.len() == 1 => Some(ids[0]),
        None => None,
      };
    let copy = decision
      .as_ref()
      .is_some_and(|d| d.action == Action::Copy);
    if let Some(id) =
      selected.filter(|id| !copy && reserved.insert(*id))
    {
      entry = catalog.entry(id).ok_or(MISSING)?.entry.clone();
      // A Book archive can list shared tags before any of its children.
      // Reserve all retained IDs as soon as the existing Book is chosen.
      if entry.kind == Kind::Book {
        names
          .book
          .extend(catalog.book_ids(id).map(String::from));
      }
    } else {
      // A second incoming row targeting the same key must be copied.
      entry.key = Uuid::now_v7().to_string();
      if copy {
        entry.title = decision
          .as_ref()
          .and_then(|d| d.title.as_deref())
          .map(str::trim)
          .filter(|t| !t.is_empty())
          .map(str::to_owned)
          .unwrap_or_else(|| {
            format!("{}（コピー）", entry.title)
          });
      }
      names.reserve(&mut entry, &mut tree.warnings)?;
    }
    let dest = key(&entry)?;
    tree.keys.insert(source, dest);
    if entry.kind == Kind::Book {
      tree.book = Some(dest);
    }
    tree.rows.push(Placement {
      entry,
      candidates,
      selected,
      decision,
    });
  }
  if !decisions.is_empty() {
    return Err(INVALID);
  }
  Ok(tree)
}
