use super::*;
use sousarc_model::{TransferMode, TransferTarget};
use sousarc_ssdf::pack_with_limit;
use std::collections::{BTreeMap, HashSet};

pub(super) struct Transfer {
  mode: TransferMode,
  // Traversal order is the saved sibling order, including Book local Tags.
  pub(super) rows: Vec<(Uuid, EntryRow)>,
  keys: BTreeMap<Uuid, Uuid>,
  book: Option<Uuid>,
}

// The WorkShop's top-level IDs and the destination Book's IDs are separate.
#[derive(Default)]
struct Ids {
  workshop: HashSet<String>,
  book: HashSet<String>,
}

impl Ids {
  fn reserve(&mut self, id: &str, workshop: bool, book: bool) {
    if workshop {
      self.workshop.insert(id.into());
    }
    if book {
      self.book.insert(id.into());
    }
  }

  fn free(&self, id: &str, workshop: bool, book: bool) -> bool {
    (!workshop || !self.workshop.contains(id))
      && (!book || !self.book.contains(id))
  }
}

impl Library<'_> {
  // Resolve the clicked row separately from the resulting containment.
  // A Page clicked for a Tag refers to its Book, while a Page pasted there
  // becomes its child.
  fn destination(
    &self,
    target: &TransferTarget,
    root: &Entry,
    workshop: &str,
  ) -> Result<(Option<Uuid>, Option<Uuid>), ApiError> {
    let catalog = &self.catalog;
    let clicked = target
      .target_key
      .as_deref()
      .map(|key| {
        let key = uuid(key)?;
        let entry =
          &catalog.entry(key).ok_or(ApiError::NOT_FOUND)?.entry;
        if entry.scope != Some(Scope::Global)
          && entry.workshop.as_deref() != Some(workshop)
        {
          return Err(ApiError::NOT_FOUND);
        }
        Ok((key, entry))
      })
      .transpose()?;
    let book = clicked
      .and_then(|(key, e)| catalog.containing_book(key, e));
    let parent = match root.kind {
      Kind::Book if clicked.is_none() => None,
      Kind::Page
        if clicked.is_some_and(|(_, e)| {
          matches!(e.kind, Kind::Book | Kind::Page)
        }) =>
      {
        clicked.map(|(key, _)| key)
      }
      Kind::Tag => {
        let scope = if book.is_some() {
          Scope::Book
        } else {
          Scope::Workshop
        };
        if root.scope != Some(Scope::Global)
          && root.scope != Some(scope)
        {
          return Err(INVALID);
        }
        book
      }
      _ => return Err(INVALID),
    };
    Ok((parent, book))
  }

  pub(super) fn plan_transfer(
    &self,
    target: &TransferTarget,
  ) -> Result<Transfer, ApiError> {
    let catalog = &self.catalog;
    let source = uuid(&target.source_key)?;
    let cut = target.mode == TransferMode::Cut;
    let root = if cut {
      editable(catalog, source)?
    } else {
      catalog.entry(source).ok_or(ApiError::NOT_FOUND)?
    };
    let workshop = &self.workshop(&target.workshop_key)?.key;
    let (parent, book) =
      self.destination(target, &root.entry, workshop)?;
    let subtree = catalog.subtree(source, cut);
    let keys: BTreeMap<_, _> = subtree
      .iter()
      .map(|&key| (key, if cut { key } else { Uuid::now_v7() }))
      .collect();
    if parent.is_some_and(|key| keys.contains_key(&key)) {
      return Err(INVALID);
    }

    let book = if root.entry.kind == Kind::Book {
      Some(keys[&source])
    } else {
      book
    };
    let mut taken = Ids::default();
    let mut incoming = Ids::default();
    for (key, row) in catalog.retained_rows() {
      let e = &row.entry;
      let Some(id) = &e.id else {
        continue;
      };
      if keys.contains_key(&key) {
        let top = key == source && parent.is_none();
        incoming.reserve(id, top, e.kind == Kind::Book || !top);
        if cut {
          continue;
        }
      }
      taken.reserve(
        id,
        e.workshop.as_ref() == Some(workshop)
          && e.parent.is_none(),
        book.is_some()
          && catalog.containing_book(key, e) == book,
      );
    }
    let mut rows = Vec::with_capacity(subtree.len());
    let order = catalog.next_order(workshop)?;
    for (offset, old) in subtree.into_iter().enumerate() {
      let mut row = catalog
        .retained_entry(old)
        .context("transfer source missing")?
        .clone();
      if !cut && let Some(source) = &mut row.overview_markdown {
        *source =
          sousarc_ssdf::remap_overview_links(source, &keys);
      }
      let e = &mut row.entry;
      e.key = keys[&old].to_string();
      e.workshop = Some(workshop.clone());
      e.parent = if old == source {
        parent
      } else {
        let old_parent = e
          .parent
          .as_deref()
          .and_then(parse_key)
          .context("missing subtree parent")?;
        Some(keys[&old_parent])
      }
      .map(|parent| parent.to_string());
      if e.kind == Kind::Tag {
        e.scope = Some(if e.parent.is_some() {
          Scope::Book
        } else {
          Scope::Workshop
        });
      }
      if let Some(id) = &mut e.id {
        // A Book's own ID occupies both its WorkShop slot and an ID
        // within that Book (also reserved by the legacy Page writer).
        let root_slot = e.parent.is_none();
        let book_slot = e.kind == Kind::Book || !root_slot;
        if !taken.free(id, root_slot, book_slot) {
          if cut {
            return Err(CONFLICT);
          }
          // Leave unchanged IDs in the rest of the incoming tree available.
          *id = serial_id(id, |candidate| {
            taken.free(candidate, root_slot, book_slot)
              && incoming.free(candidate, root_slot, book_slot)
          })?;
        }
        taken.reserve(id, root_slot, book_slot);
      }
      row.order = order
        .checked_add(offset)
        .context("document order exhausted")?;
      rows.push((old, row));
    }
    Ok(Transfer {
      mode: target.mode,
      rows,
      keys,
      book,
    })
  }

  pub(super) async fn transfer(
    &self,
    plan: Transfer,
    batch: &mut Batch,
  ) -> Result<LibraryResult, ApiError> {
    let copy = plan.mode == TransferMode::Copy;
    let root = &plan.rows[0].1.entry;
    let root_key = plan.rows[0].0;
    let mut orders = BTreeMap::<Group, Vec<Uuid>>::new();
    for (old, row) in &plan.rows {
      let key = plan.keys[old];
      let previous = self
        .catalog
        .retained_entry(*old)
        .context("missing transfer row")?;
      let old_group = Group::of(&previous.entry);
      let group = Group::of(&row.entry)
        .context("missing destination group")?;
      // On a cut within a WorkShop, descendant positions and rows already
      // refer to the correct parent. Only the subtree root changes group/order.
      if !copy && *old != root_key && old_group == Some(group) {
        continue;
      }
      if !copy
        && let Some(from) = old_group
        && from != group
      {
        if *old == root_key {
          let previous_siblings = self
            .catalog
            .retained()
            .siblings(from)
            .context("missing source group")?;
          orders.insert(from, previous_siblings.without(key));
        } else {
          // The parent is also moving across WorkShops, with all of its children.
          orders.entry(from).or_default();
        }
      }
      let siblings = orders.entry(group).or_insert_with(|| {
        self
          .catalog
          .retained()
          .siblings(group)
          .map(|s| s.keys.clone())
          .unwrap_or_default()
      });
      if !copy && *old == root_key {
        siblings.retain(|&other| other != key);
      }
      siblings.push(key);
      let version = if copy {
        self.copy_row(&plan, *old, previous, row, batch).await?
      } else {
        self.move_row(key, previous, row, batch).await?
      };
      let working = WorkingEntry {
        row: row.clone(),
        version,
      };
      batch.writes.push((
        self.ns.working_entry(key),
        Some(encode(&working)?),
      ));
    }
    for (group, keys) in orders {
      OrderRecord::replace(batch, self.ns, group, keys)?;
    }
    if copy {
      self.copy_assignments(&plan, batch).await?;
    }
    Ok(LibraryResult {
      entry: Some(root.clone()),
      count: plan.rows.len(),
      ..Default::default()
    })
  }

  async fn copy_row(
    &self,
    plan: &Transfer,
    source: Uuid,
    previous: &EntryRow,
    row: &EntryRow,
    batch: &mut Batch,
  ) -> Result<WorkingVersion> {
    let key = plan.keys[&source];
    self.claim(batch, key);
    let mut body = self
      .body(source, previous)
      .await?
      .map(Document::into_current);
    if let Some(mut doc) = body {
      let mut ranges = doc.copied_ranges(&plan.keys);
      for old in ranges.sources() {
        let new = plan.keys[&old];
        let other = if old == source {
          None
        } else {
          let row = self
            .catalog
            .retained_entry(old)
            .context("missing transfer source")?;
          let Some(target) = self.body(old, row).await? else {
            continue;
          };
          Some(target)
        };
        (doc, ranges) =
          crate::observe::spawn_blocking(move || {
            ranges.verify(
              old,
              new,
              other.as_ref().unwrap_or(&doc),
            );
            (doc, ranges)
          })
          .await
          .context("join copied range verification")?;
      }
      doc.remap_with_ranges(
        &plan.keys,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &ranges,
      )?;
      body = Some(doc);
    }
    let limit = self.editor.max_bytes;
    let ns = self.ns;
    let row = row.clone();
    // Compression and full-text indexing can both take time on a large SSDF.
    let (version, writes) =
      crate::observe::spawn_blocking(move || -> Result<_> {
        let mut writes = index::replacement(
          ns,
          key,
          None,
          None,
          &row,
          body.as_ref(),
        )?;
        if let Some(doc) = &body {
          writes.push((
            ns.working_body(key),
            Some(pack_with_limit(doc, limit)?),
          ));
        }
        Ok((
          WorkingVersion {
            revision: 1,
            has_working_body: body.is_some(),
          },
          writes,
        ))
      })
      .await
      .context("join copied document indexing")??;
    batch.writes.extend(writes);
    Ok(version)
  }

  async fn move_row(
    &self,
    key: Uuid,
    previous: &EntryRow,
    row: &EntryRow,
    batch: &mut Batch,
  ) -> Result<WorkingVersion> {
    // Snapshot effective metadata into B and remove a superseded
    // legacy parent override. Both the original row and body stay intact.
    if row.entry.kind == Kind::Page {
      batch.writes.push((self.ns.page_parent(key), None));
    }
    if previous.entry.workshop != row.entry.workshop
      && self.catalog.entry(key).is_some()
    {
      let body = self.body(key, previous).await?;
      batch.writes.extend(index::replacement(
        self.ns,
        key,
        Some(previous),
        body.as_ref(),
        row,
        body.as_ref(),
      )?);
    }
    Ok(self.catalog.version(key))
  }

  async fn copy_assignments(
    &self,
    plan: &Transfer,
    batch: &mut Batch,
  ) -> Result<()> {
    if plan.rows[0].1.entry.kind == Kind::Tag {
      return Ok(());
    }
    let rows: BTreeMap<_, _> = plan
      .rows
      .iter()
      .map(|(key, row)| (*key, &row.entry))
      .collect();
    for (old_tag, row) in self
      .catalog
      .visible()
      .filter(|(_, row)| row.entry.kind == Kind::Tag)
    {
      let new_tag =
        plan.keys.get(&old_tag).copied().unwrap_or(old_tag);
      let tag =
        rows.get(&old_tag).copied().unwrap_or(&row.entry);
      let prefix = self.ns.assignments(old_tag);
      for (path, _) in self.editor.store.scan(&prefix).await? {
        let Some(target) =
          path.strip_prefix(&prefix).and_then(parse_key)
        else {
          continue;
        };
        let Some(new_target) = rows.get(&target) else {
          continue;
        };
        let old = self
          .catalog
          .entry(target)
          .context("invalid copy source")?;
        if self.catalog.can_assign(&row.entry, &old.entry)
          && Catalog::can_assign_in_book(
            tag, new_target, plan.book,
          )
        {
          batch.writes.push((
            self.ns.assignment(new_tag, plan.keys[&target]),
            Some(Vec::new()),
          ));
        }
      }
    }
    Ok(())
  }
}

pub(in crate::mutations) fn serial_id(
  id: &str,
  free: impl Fn(&str) -> bool,
) -> Result<String> {
  for serial in 2..=usize::MAX {
    let suffix = format!("-{serial}");
    let stem: String = id
      .chars()
      .scan(0, |len, c| {
        *len += c.len_utf8();
        (*len + suffix.len() <= 32).then_some(c)
      })
      .collect();
    let next = format!("{stem}{suffix}");
    if free(&next) {
      return Ok(next);
    }
  }
  anyhow::bail!("document ID suffix exhausted")
}
