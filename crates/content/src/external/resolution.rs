//! Request-local display only. The authority checks the caller and the grant
//! on every version probe, including cache hits and the final verification.
use super::*;
use sousarc_ssdf::resolution::{Resolved, Resolver, Source};

#[derive(Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Resolution {
  #[default]
  Source,
  Resolved,
}

pub(super) fn requested(projection: &Projection) -> bool {
  matches!(projection, Projection::Export(q) if q.resolution == Resolution::Resolved)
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
  fn track(&mut self, key: Uuid, snapshot: &Snapshot) {
    self.0.push(Stamp {
      key,
      version: snapshot.version.version.clone(),
      revision: snapshot.version.revision.clone(),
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
  ) -> Result<Option<Resolved>> {
    self.track(root, &snapshot);
    if snapshot.body.is_none() {
      return Ok(None);
    }
    let mut resolver = blocking(move || {
      Ok(Resolver::new(
        root,
        snapshot.metadata.entry.title.clone(),
        Arc::new(snapshot.body.clone().expect("saved root")),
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
        let snapshot = match call.snapshot(key).await {
          Ok(snapshot) => {
            self.track(key, &snapshot);
            Some(snapshot)
          }
          Err(e) if e.inaccessible() => None,
          Err(e) => return Err(e),
        };
        resolver = blocking(move || {
          let source = snapshot.map(|s| Source {
            title: s.metadata.entry.title.clone(),
            body: s.body.clone().map(Arc::new),
          });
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
