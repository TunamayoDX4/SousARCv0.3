mod placement;
mod ranges;
mod write;

use super::*;
use placement::Placement;
use sousarc_ssdf::Document;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Options {
  workshop_key: Uuid,
  target_key: Option<Uuid>,
  #[serde(default)]
  reflect_workshop_tags: bool,
  #[serde(default)]
  decisions: Vec<Decision>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
  source: Uuid,
  target: Option<Uuid>,
  action: Action,
  title: Option<String>,
  #[serde(default)]
  choices: BTreeMap<String, String>,
}

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Action {
  Keep,
  Copy,
  Replace,
  Merge,
  #[serde(skip_deserializing)]
  Add,
  #[serde(skip_deserializing)]
  Conflict,
}

#[derive(Serialize)]
pub(super) struct Preview {
  plan_id: Option<Uuid>,
  items: Vec<PreviewItem>,
  warnings: Vec<String>,
  images: usize,
}

#[derive(Serialize)]
struct PreviewItem {
  added_tags: Vec<Uuid>,
  source: Uuid,
  entry: Entry,
  action: Action,
  candidates: Vec<Entry>,
  can_merge: bool,
  conflicts: Vec<Conflict>,
  current: Option<Content>,
  incoming: Option<Content>,
  result: Option<Content>,
}

pub(super) async fn preview(
  owner: Owner,
  State(state): State<Arc<Service>>,
  Path(id): Path<Uuid>,
  Json(args): Json<Options>,
) -> Result<Json<Preview>> {
  let handle = state.sessions.upload(owner.key, id)?;
  let mut slot = handle.lock().await;
  if slot.closed {
    return Err(MISSING);
  }
  slot.plan = None;
  let _job = state.jobs.try_acquire().map_err(|_| BUSY)?;
  let archive = upload::read(&state, slot.file.clone()).await?;
  let generations =
    Generations::load(&state.store, owner.key).await?;
  let catalog = Catalog::load(&state.store, owner.key).await?;
  let tree = placement::place(
    &state,
    owner.key,
    &catalog,
    &archive.entries,
    args,
  )
  .await?;
  let assets = state
    .images
    .plan_assets(owner.key, &archive.images)
    .await?;
  let image_bytes = archive
    .images
    .iter()
    .map(|a| a.bytes.len())
    .sum::<usize>();
  drop(archive.images);
  let (entries, tree, assets, expired) = blocking(move || {
    let mut entries = archive.entries;
    let expired =
      remap_bodies(&mut entries, &tree, &assets.keys)?;
    Ok((entries, tree, assets, expired))
  })
  .await?;
  let mut warnings = tree.warnings;
  warnings.extend(assets.warnings.iter().cloned());
  let mut writes = write::Changes::new(
    &owner,
    &state,
    &catalog,
    &generations,
    &tree.rows,
    tree.book,
    &assets,
  )?;
  let targets =
    tree.keys.values().copied().collect::<BTreeSet<_>>();
  let mut items = Vec::with_capacity(tree.rows.len());
  let mut pending = Vec::new();
  let mut missing = BTreeSet::new();
  let mut resolved = true;
  for (input, placement) in entries.into_iter().zip(tree.rows) {
    if placement.entry.scope == Some(Scope::Global) {
      items.push(PreviewItem {
        added_tags: vec![],
        source: key(&input.entry)?,
        entry: placement.entry,
        action: Action::Keep,
        candidates: vec![],
        can_merge: false,
        conflicts: vec![],
        current: None,
        incoming: None,
        result: None,
      });
      continue;
    }
    let source = key(&input.entry)?;
    let incoming = Content {
      title: input.entry.title,
      short_summary: input.short_summary,
      overview_markdown: input.overview_markdown.map(|s| {
        sousarc_ssdf::remap_overview_links(&s, &tree.keys)
      }),
      body: input.body,
    };
    missing.extend(link_keys(&incoming).into_iter().filter(
      |id| {
        !targets.contains(id) && catalog.entry(*id).is_none()
      },
    ));
    let current = if let Some(id) = placement.selected {
      let row = catalog.entry(id).ok_or(MISSING)?;
      Some(state.content(owner.key, &catalog, id, row).await?)
    } else {
      None
    };
    let mut comparable = current.clone();
    if let Some(content) = &mut comparable {
      let mut readers = download::reader_links(
        content,
        &owner,
        &catalog,
        &state.public_base,
      );
      readers.retain(|_, id| targets.contains(id));
      download::canonicalize(content, &readers)?;
    }
    let history = if let Some(selected) = placement.selected {
      History::load(
        &state.store,
        owner.key,
        selected,
        &mut writes.batch,
      )
      .await?
    } else {
      History::empty(input.lineage)
    };
    let ids = input.bases;
    let lineage = input.lineage;
    let keep = placement
      .decision
      .as_ref()
      .is_some_and(|d| d.action == Action::Keep);
    let (mut item, mut ready, history, ids) =
      blocking(move || {
        let (item, ready) = compare(
          source, placement, comparable, incoming, &history,
          lineage, &ids,
        )?;
        let history = if item.action == Action::Copy {
          History::empty(lineage)
        } else {
          history
        };
        Ok((item, ready, history, ids))
      })
      .await?;
    if !keep {
      let id = key(&item.entry)?;
      let existing = catalog.entry(id).is_some();
      let tags = input
        .tags
        .into_iter()
        .map(|tag| tree.keys.get(&tag).copied().ok_or(INVALID))
        .collect::<Result<BTreeSet<_>>>()?;
      for tag in tags {
        let path =
          Namespace::Owner(owner.key).assignment(tag, id);
        if !existing || state.store.get(&path).await?.is_none()
        {
          item.added_tags.push(tag);
        }
      }
      // A document with identical text can still acquire a new assignment.
      // Never label such a change as keeping the existing document.
      if item.action == Action::Keep
        && !item.added_tags.is_empty()
      {
        item.action = if item.can_merge {
          Action::Merge
        } else {
          ready = false;
          Action::Conflict
        };
      }
    }
    resolved &= ready;
    if resolved && item.action != Action::Keep {
      if pending.is_empty() && !expired.contains_key(&source) {
        writes
          .record(&item, current, history, lineage, ids)
          .await?;
      } else {
        pending.push((
          items.len(),
          current,
          history,
          lineage,
          ids,
        ));
      }
    }
    items.push(item);
  }
  // A source later in the archive may be kept or merged. Finalize bases
  // before building immutable writes, in the original sibling order.
  if !expired.is_empty() {
    items = blocking(move || {
      ranges::prevent_revival(&mut items, expired)?;
      Ok(items)
    })
    .await?;
  }
  if resolved {
    for (i, current, history, lineage, ids) in pending {
      writes
        .record(&items[i], current, history, lineage, ids)
        .await?;
    }
  }
  if !missing.is_empty() {
    warnings.push(format!(
      "収録範囲外のリンク先 {} 件は追加先にありません。",
      missing.len()
    ));
  }
  if Generations::load(&state.store, owner.key).await?
    != generations
  {
    return Err(STALE);
  }
  let images =
    assets.keys.values().collect::<BTreeSet<_>>().len();
  if resolved {
    let entry = items[0].entry.clone();
    slot.plan = Some(writes.finish(
      entry,
      generations,
      assets,
      image_bytes,
    )?);
  }
  if resolved {
    observe::success(Operation::DocumentPreview, Stage::Ready);
  } else {
    observe::resource(
      Operation::DocumentPreview,
      Stage::Incomplete,
      Level::Info,
      Outcome::Denied,
      Some(Code::ResourceConflict),
    );
  }
  Ok(Json(Preview {
    plan_id: slot.plan.as_ref().map(|p| p.id),
    items,
    warnings,
    images,
  }))
}

// Check every selection against the unmodified bundle first. Sources can
// precede or follow their consumers, and self references are allowed.
fn remap_bodies(
  entries: &mut [Item],
  tree: &placement::Tree,
  images: &BTreeMap<Uuid, Uuid>,
) -> Result<ranges::Expired> {
  let docs = &tree.keys;
  let mut sources = BTreeMap::new();
  for item in entries.iter() {
    if let Some(doc) = &item.body {
      sources.insert(key(&item.entry)?, doc);
    }
  }
  let expired = ranges::expired(&sources, tree)?;
  let mut plans = BTreeMap::new();
  for (&id, doc) in &sources {
    let mut plan = doc.copied_ranges(docs);
    for old in plan.sources() {
      if let Some(source) = sources.get(&old) {
        plan.verify(old, docs[&old], source);
      }
    }
    plans.insert(id, plan);
  }
  for item in entries {
    if let Some(doc) = &mut item.body {
      doc.remap_with_ranges(
        docs,
        images,
        &BTreeMap::new(),
        &plans[&key(&item.entry)?],
      )?;
    }
  }
  Ok(expired)
}

fn same_metadata(a: &Content, b: &Content) -> bool {
  a.title == b.title
    && a.short_summary == b.short_summary
    && a.overview_markdown == b.overview_markdown
}

// Compare the canonicalized bodies without changing either preview input.
fn same_body(a: &Content, b: &Content) -> bool {
  match (&a.body, &b.body) {
    (Some(left), Some(right)) => left.same_content(right),
    (None, None) => true,
    _ => false,
  }
}

fn compare(
  source: Uuid,
  placement: Placement,
  current: Option<Content>,
  incoming: Content,
  history: &History,
  lineage: Uuid,
  ids: &[Uuid],
) -> Result<(PreviewItem, bool)> {
  let Placement {
    mut entry,
    candidates,
    decision,
    selected,
  } = placement;
  let base = (history.lineage == lineage)
    .then(|| {
      ids.iter().find_map(|id| {
        history
          .snapshots
          .iter()
          .find(|(k, _)| k == id)
          .map(|(_, base)| base)
      })
    })
    .flatten();
  let mut conflicts = vec![];
  let mut resolved = true;
  let requested = decision.as_ref().map(|d| d.action);
  let action = if candidates.is_empty() {
    Action::Add
  } else if requested == Some(Action::Copy) {
    Action::Copy
  } else if selected != Some(key(&entry)?) {
    Action::Conflict
  } else if let Some(action) = requested {
    action
  } else if history.lineage == lineage
    && current.as_ref().is_some_and(|c| {
      same_metadata(c, &incoming) && same_body(c, &incoming)
    })
  {
    Action::Keep
  } else if base.is_some() {
    Action::Merge
  } else {
    Action::Conflict
  };
  let mut result = match action {
    Action::Add | Action::Replace => Some(incoming.clone()),
    Action::Copy => Some(Content {
      title: entry.title.clone(),
      ..incoming.clone()
    }),
    Action::Conflict => {
      resolved = false;
      None
    }
    Action::Keep => current.clone(),
    Action::Merge => {
      let choices =
        decision.map(|d| d.choices).unwrap_or_default();
      let (result, blocks) = merge::resolve(
        base.ok_or(INVALID)?,
        current.as_ref().ok_or(INVALID)?,
        &incoming,
        &choices,
      )
      .map_err(|_| INVALID)?;
      resolved =
        blocks.iter().all(|b| choices.contains_key(&b.key));
      conflicts = blocks;
      Some(result)
    }
  };
  if matches!(action, Action::Replace | Action::Merge)
    && let Some(stored) =
      current.as_ref().and_then(|c| c.body.as_ref())
    && let Some(next) =
      result.as_mut().and_then(|c| c.body.as_mut())
  {
    // A merge with no common body can also select an entire older body.
    if next.schema_version() < stored.schema_version() {
      return Err(INVALID);
    }
    if next.schema_version() >= 11 {
      inherit_metadata(stored, next)?;
    }
  }
  if let Some(content) = &result {
    entry.title.clone_from(&content.title);
  }
  // New rows have no comparison side. Send their content just once.
  let incoming = (action != Action::Add).then_some(incoming);
  Ok((
    PreviewItem {
      added_tags: vec![],
      source,
      entry,
      action,
      candidates,
      can_merge: base.is_some(),
      conflicts,
      current,
      incoming,
      result,
    },
    resolved,
  ))
}

// Document's slice accessors treat [] and omission alike. Check the wire
// fields only for a potential omission, keeping the incoming preview intact.
fn inherit_metadata(
  stored: &Document,
  next: &mut Document,
) -> Result<()> {
  let links = next.explicit_links().is_empty()
    && !stored.explicit_links().is_empty();
  let exports =
    next.exports().is_empty() && !stored.exports().is_empty();
  if !links && !exports {
    return Ok(());
  }
  let value =
    serde_json::to_value(&*next).map_err(|_| INVALID)?;
  let metadata = &value["metadata"];
  if links && metadata.get("links").is_none() {
    next
      .set_explicit_links(stored.explicit_links().to_vec())
      .map_err(|_| INVALID)?;
  }
  if exports && metadata.get("exports").is_none() {
    next
      .set_exports(stored.exports().to_vec())
      .map_err(|_| INVALID)?;
  }
  Ok(())
}
