//! A stale proof can match again when a copy returns to an earlier UUID,
//! or when the recipient retains an earlier version of a bundled source.
use super::*;
use sousarc_ssdf::reference::Reference;

// Consumer UUID in the archive -> insertion key -> stale spec after redirection.
pub(super) type Expired =
  BTreeMap<Uuid, BTreeMap<String, Reference>>;

pub(super) fn expired(
  sources: &BTreeMap<Uuid, &Document>,
  tree: &placement::Tree,
) -> Result<Expired> {
  let mut reused = BTreeSet::new();
  for row in &tree.rows {
    let dest = key(&row.entry)?;
    if row.selected == Some(dest)
      || row.entry.scope == Some(Scope::Global)
    {
      reused.insert(dest);
    }
  }
  let mut expired = Expired::new();
  if reused.is_empty() {
    return Ok(expired);
  }
  for (&id, doc) in sources {
    doc.visit_references(|_, key, spec| {
      if let Reference::Retrieve {
        document,
        basis: Some(basis),
        target,
      } = spec
        && let Some(old) = parse_key(document)
        && let Some(&dest) = tree.keys.get(&old)
        && reused.contains(&dest)
        && sources
          .get(&old)
          .and_then(|doc| doc.range_basis(old, target))
          .as_ref()
          != Some(basis)
      {
        expired.entry(id).or_default().insert(
          key,
          Reference::Retrieve {
            document: dest.to_string(),
            basis: Some(basis.clone()),
            target: target.clone(),
          },
        );
      }
    });
  }
  Ok(expired)
}

pub(super) fn prevent_revival(
  items: &mut [PreviewItem],
  expired: Expired,
) -> Result<()> {
  let mut invalidate =
    BTreeMap::<Uuid, BTreeSet<String>>::new();
  let results: BTreeMap<_, _> = items
    .iter()
    .map(|item| (item.entry.key.as_str(), item))
    .collect();
  for item in items.iter() {
    let Some(stale) = expired.get(&item.source) else {
      continue;
    };
    let Some(doc) =
      item.result.as_ref().and_then(|c| c.body.as_ref())
    else {
      continue;
    };
    if item.action == Action::Keep {
      continue;
    }
    // Only a surviving incoming spec is eligible. Neither a different
    // local selection nor an out-of-bundle reference can be changed.
    doc.visit_references(|_, key, spec| {
      if stale.get(&key) == Some(spec)
        && let Reference::Retrieve {
          document,
          basis: Some(basis),
          target,
        } = spec
        && let Some(source) = results.get(document.as_str())
        && let Some(dest) = parse_key(document)
        // A reused global tag has no preview body. Do not fetch it or
        // let an unverified selection bind to that local definition.
        && (source.entry.scope == Some(Scope::Global)
          || source
            .result
            .as_ref()
            .and_then(|c| c.body.as_ref())
            .and_then(|doc| doc.range_basis(dest, target))
            .as_ref()
            == Some(basis))
      {
        invalidate.entry(item.source).or_default().insert(key);
      }
    });
  }
  for item in items {
    if let Some(keys) = invalidate.get(&item.source)
      && let Some(doc) =
        item.result.as_mut().and_then(|c| c.body.as_mut())
    {
      doc.invalidate_range_bases(keys)?;
    }
  }
  Ok(())
}
