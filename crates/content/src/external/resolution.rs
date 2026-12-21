//! Request-local display only. The authority checks the caller and the grant
//! on every version probe, including cache hits and the final verification.
use super::*;
use sousarc_ssdf::resolution::{Purpose, Resolved, Resolver};

#[derive(Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Resolution {
  #[default]
  Source,
  Resolved,
}

pub(super) fn purpose(
  projection: &Projection,
) -> Option<Purpose> {
  let Projection::Export(q) = projection else {
    return None;
  };
  (q.resolution == Resolution::Resolved).then(|| {
    if q.format.as_deref() == Some("annotated") {
      Purpose::Annotated {
        expand_collapses: q
          .expand_collapses
          .unwrap_or_default(),
      }
    } else {
      Purpose::Full
    }
  })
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

  pub(super) fn is_empty(&self) -> bool {
    self.0.is_empty()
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
  ) -> Result<Option<Resolved>> {
    self.track(root, &snapshot.version);
    if snapshot.body.is_none() {
      return Ok(None);
    }
    let mut resolver = blocking(move || {
      Ok(Resolver::for_output(
        root,
        snapshot.metadata.entry.title.clone(),
        Arc::new(snapshot.body.clone().expect("saved root")),
        purpose,
      ))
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
          resolver.finish().map(Some).map_err(Failure::internal)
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
