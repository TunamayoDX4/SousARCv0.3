//! Prepare immutable writes at preview time. Apply can only publish this exact plan.
use super::*;

pub(super) struct Changes<'a> {
  owner: Uuid,
  service: &'a Service,
  catalog: &'a Catalog,
  tags: BTreeMap<Uuid, Entry>,
  book: Option<Uuid>,
  images: BTreeSet<Uuid>,
  used: BTreeSet<Uuid>,
  next: usize,
  orders: BTreeMap<Group, Vec<Uuid>>,
  events: Vec<DocumentEvent>,
  pub batch: Batch,
}

impl<'a> Changes<'a> {
  pub fn new(
    owner: &Owner,
    service: &'a Service,
    catalog: &'a Catalog,
    generations: &Generations,
    rows: &[Placement],
    book: Option<Uuid>,
    assets: &AssetPlan,
  ) -> Result<Self> {
    let tags = rows
      .iter()
      .filter(|r| r.entry.kind == Kind::Tag)
      .map(|r| Ok((key(&r.entry)?, r.entry.clone())))
      .collect::<Result<_>>()?;
    Ok(Self {
      owner: owner.key,
      service,
      catalog,
      tags,
      book,
      images: assets.keys.values().copied().collect(),
      used: BTreeSet::new(),
      next: catalog.next_order(
        rows[0].entry.workshop.as_deref().ok_or(INVALID)?,
      )?,
      orders: BTreeMap::new(),
      events: vec![],
      batch: checked_batch(owner.key, generations),
    })
  }

  fn append(&mut self, entry: &Entry) -> Result<usize> {
    let id = key(entry)?;
    self.batch.checks.push((claim(id), None));
    self
      .batch
      .writes
      .push((claim(id), Some(self.owner.as_bytes().to_vec())));
    let group = Group::of(entry).ok_or(INVALID)?;
    self
      .orders
      .entry(group)
      .or_insert_with(|| {
        self
          .catalog
          .retained()
          .siblings(group)
          .map(|s| s.keys.clone())
          .unwrap_or_default()
      })
      .push(id);
    let order = self.next;
    self.next = self
      .next
      .checked_add(1)
      .context("document order exhausted")?;
    Ok(order)
  }

  pub async fn record(
    &mut self,
    item: &PreviewItem,
    current: Option<Content>,
    mut history: History,
    lineage: Uuid,
    ids: Vec<Uuid>,
  ) -> Result<()> {
    if item.action == Action::Keep {
      return Ok(());
    }
    let entry = &item.entry;
    let id = key(entry)?;
    let namespace = Namespace::Owner(self.owner);
    let new = matches!(item.action, Action::Add | Action::Copy);
    let result = item.result.as_ref().ok_or(INVALID)?;
    let previous = self.catalog.entry(id).cloned();
    // item.current has the same reader-link normalization as the result.
    // The original, unnormalized current is only for removing old index rows.
    let comparable = item.current.as_ref();
    let write_body = new
      || comparable.is_none_or(|old| !same_body(old, result));
    let changed = write_body
      || comparable
        .is_none_or(|old| !same_metadata(old, result))
      || !item.added_tags.is_empty();
    for &tag in &item.added_tags {
      let target = self.tags.get(&tag).ok_or(INVALID)?;
      if !Catalog::can_assign_in_book(target, entry, self.book)
      {
        return Err(INVALID);
      }
      self
        .batch
        .writes
        .push((namespace.assignment(tag, id), Some(vec![])));
    }
    if history.lineage == lineage {
      // Only a digest computed locally may be a comparison base. Never
      // substitute the incoming content for an already issued base.
      let issued = ids[0];
      if !history.snapshots.iter().any(|(id, _)| *id == issued)
      {
        let content =
          item.incoming.as_ref().unwrap_or(result).clone();
        history.remember(
          issued,
          blocking(move || Ok(merge::baseline(&content)?))
            .await?,
        );
      }
      history.received = ids;
      history.save(&mut self.batch, self.owner, id)?;
      if new {
        self.batch.writes.push((
          format!("documents/lineage/{}/{id}", self.owner),
          Some(lineage.as_bytes().to_vec()),
        ));
      }
    }
    if !changed {
      return Ok(());
    }
    let order = if new {
      self.append(entry)?
    } else {
      previous.as_ref().ok_or(INVALID)?.order
    };
    let mut row = EntryRow {
      entry: entry.clone(),
      order,
      short_summary: None,
      overview_markdown: None,
    };
    row.update_descriptions(
      result.short_summary.as_deref(),
      result.overview_markdown.as_deref(),
    )?;
    let previous_version = self.catalog.version(id);
    let revision = previous_version
      .revision
      .checked_add(1)
      .context("document version exhausted")?;
    let limit = self.service.max_bytes;
    if let Some(body) = &result.body {
      self.used.extend(
        body
          .image_keys()
          .into_iter()
          .filter(|k| self.images.contains(k)),
      );
    }
    let body = if write_body {
      result.body.clone().map(|doc| doc.into_current())
    } else {
      None
    };
    let (working, packed, index_writes) = blocking(move || {
      let old =
        current.filter(|_| write_body).and_then(|c| c.body);
      let writes = index::replacement(
        namespace,
        id,
        previous.as_ref(),
        old.as_ref(),
        &row,
        body.as_ref(),
      )?;
      let packed = body
        .as_ref()
        .map(|doc| {
          pack_with_limit(doc, limit).map_err(|_| LARGE)
        })
        .transpose()?;
      // An explicit removal must hide a baseline body as well.
      let version = WorkingVersion {
        revision,
        has_working_body: write_body
          || previous_version.has_working_body,
      };
      Ok((
        encode(&WorkingEntry { row, version })?,
        packed,
        writes,
      ))
    })
    .await?;
    self.batch.writes.extend(index_writes);
    self
      .batch
      .writes
      .push((namespace.working_entry(id), Some(working)));
    if write_body {
      self
        .batch
        .writes
        .push((namespace.working_body(id), packed));
    }
    self.events.push(DocumentEvent {
      event_id: Uuid::now_v7().to_string(),
      request_id: String::new(),
      owner: self.owner.to_string(),
      workshop: entry.workshop.clone().ok_or(INVALID)?,
      document: entry.key.clone(),
      parent: entry.parent.clone(),
      kind: entry.kind,
      revision,
      event_type: if new && entry.kind == Kind::Page {
        EventType::PageCreated
      } else {
        EventType::DocumentUpdated
      },
    });
    Ok(())
  }

  pub fn finish(
    mut self,
    entry: Entry,
    generations: Generations,
    assets: AssetPlan,
    image_bytes: usize,
  ) -> Result<apply::Plan> {
    for (group, keys) in self.orders {
      OrderRecord::replace(
        &mut self.batch,
        Namespace::Owner(self.owner),
        group,
        keys,
      )?;
    }
    // Count retained binary data in MiB across all sessions, including CAS
    // snapshots. A small upload should never monopolize the whole pool.
    let size =
      self.batch.writes.iter().chain(&self.batch.checks).fold(
        image_bytes,
        |size, (k, v)| {
          size
            .saturating_add(k.len())
            .saturating_add(v.as_ref().map_or(0, Vec::len))
        },
      );
    let units = u32::try_from(size.div_ceil(1024 * 1024))
      .map_err(|_| LARGE)?;
    let memory = self
      .service
      .pending
      .clone()
      .try_acquire_many_owned(units)
      .map_err(|_| BUSY)?;
    Ok(apply::Plan {
      id: Uuid::now_v7(),
      generations,
      batch: self.batch,
      assets,
      used: self.used,
      entry,
      events: self.events,
      _memory: memory,
    })
  }
}
