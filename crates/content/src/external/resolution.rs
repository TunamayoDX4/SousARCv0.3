//! Request-local display only. The authority checks the caller and the grant
//! on every version probe, including cache hits and the final verification.
use super::*;
use sousarc_ssdf::resolution::{Purpose, Resolved, Resolver};

/// A missing mode follows the representation. Explicitly asking to
/// resolve a structural or metadata read is invalid.
pub(crate) fn read_resolution(
  format: &str,
  part: &str,
  requested: Option<Resolution>,
) -> Option<Resolution> {
  if matches!(part, "document" | "node" | "section")
    && matches!(
      format,
      "markdown" | "html" | "text" | "annotated"
    )
  {
    Some(requested.unwrap_or_default())
  } else {
    (requested != Some(Resolution::Resolved))
      .then_some(Resolution::Source)
  }
}

pub(super) fn purpose(
  projection: &Projection,
) -> Result<Option<Purpose>> {
  let (part, requested, expand) = match projection {
    Projection::Export(q) => (
      q.part.as_deref().unwrap_or("document"),
      q.resolution,
      q.expand_collapses,
    ),
    Projection::Section(q) => {
      ("section", q.resolution, q.expand_collapses)
    }
    _ => return Ok(None),
  };
  let format = projection.format()?;
  let mode = read_resolution(format, part, requested)
    .ok_or_else(Failure::invalid)?;
  Ok((mode == Resolution::Resolved).then(|| {
    if format == "annotated" {
      Purpose::Annotated {
        expand_collapses: expand.unwrap_or_default(),
      }
    } else {
      Purpose::Full
    }
  }))
}

pub(super) async fn blocking<T: Send + 'static>(
  work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
  tokio::task::spawn_blocking(work)
    .await
    .map_err(|_| Failure::upstream())?
}

#[derive(Clone)]
struct Stamp {
  key: Uuid,
  version: String,
  revision: String,
}

#[derive(Default, Clone)]
pub(super) struct Versions(Vec<Stamp>);

impl Versions {
  fn track(&mut self, key: Uuid, version: &DocumentVersion) {
    self.0.push(Stamp {
      key,
      version: version.version.clone(),
      revision: version.revision.clone(),
    });
  }

  pub(super) fn revision(&self, key: Uuid) -> Option<&str> {
    self
      .0
      .iter()
      .find(|s| s.key == key)
      .map(|s| s.revision.as_str())
  }

  pub(super) async fn recheck(
    &self,
    call: &Call,
  ) -> Result<()> {
    // Check the root last. Its version also covers changes to the owner
    // and global catalogs during the dependency checks.
    for stamp in self.0.iter().rev() {
      let current = call.version(stamp.key).await?;
      if current.version != stamp.version
        || current.revision != stamp.revision
      {
        return Err(Failure::new(
          StatusCode::CONFLICT,
          "revision_conflict",
        ));
      }
    }
    Ok(())
  }

  pub(super) async fn expand(
    &mut self,
    call: &Call,
    root: Uuid,
    snapshot: Arc<Snapshot>,
    purpose: Purpose,
    projection: Projection,
  ) -> Result<(Projection, Option<Resolved>)> {
    self.track(root, &snapshot.version);
    if snapshot.body.is_none() {
      return Ok((projection, None));
    }
    let (projection, mut resolver) = blocking(move || {
      let resolver = Resolver::for_selection(
        root,
        snapshot.metadata.entry.title.clone(),
        Arc::new(snapshot.body.clone().expect("saved root")),
        purpose,
        annotated::selection(&projection, root)?,
      )
      .map_err(Failure::internal)?
      .ok_or_else(Failure::missing)?;
      Ok((projection, resolver))
    })
    .await?;
    loop {
      let (next, keys) = blocking(move || {
        let keys = resolver.needed();
        Ok((resolver, keys))
      })
      .await?;
      resolver = next;
      if keys.is_empty() {
        return blocking(move || {
          let display =
            resolver.finish().map_err(Failure::internal)?;
          Ok((projection, Some(display)))
        })
        .await;
      }
      // Feed one snapshot at a time. Resolver bounds distinct keys, nesting,
      // input bytes and projected content. Never retain a batch of large bodies.
      for key in keys {
        let remaining = resolver.remaining_bytes();
        if remaining == 0 {
          resolver.limit(key).map_err(Failure::internal)?;
          continue;
        }
        let source = match call.dependency(key, remaining).await
        {
          Ok((version, source)) => {
            self.track(key, &version);
            if source.is_none() {
              resolver.limit(key).map_err(Failure::internal)?;
              continue;
            }
            source
          }
          Err(e) if e.inaccessible() => None,
          Err(e) => return Err(e),
        };
        resolver = blocking(move || {
          resolver
            .provide(key, source)
            .map_err(Failure::internal)?;
          Ok(resolver)
        })
        .await?;
      }
    }
  }
}
