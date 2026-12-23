use super::{
  Arc, AuthorityAccess, Catalog, DocumentState, ReadError,
  Slot, Uuid, permits,
};
use crate::external::unpack_sized;
use sousarc_model::external::batch::MAX_BYTES;
use sousarc_ssdf::resolution::{Resolved, Resolver, Source};
use sousarc_store::deadline_expired;

pub(super) struct Inputs<'a> {
  state: &'a DocumentState,
  access: &'a AuthorityAccess,
  catalog: &'a Catalog,
  slot: &'a Arc<Slot>,
  visits: usize,
  bytes: usize,
}

impl<'a> Inputs<'a> {
  pub(super) fn new(
    state: &'a DocumentState,
    access: &'a AuthorityAccess,
    catalog: &'a Catalog,
    slot: &'a Arc<Slot>,
  ) -> Self {
    Self {
      state,
      access,
      catalog,
      slot,
      visits: 2048,
      bytes: MAX_BYTES,
    }
  }

  fn charge(&mut self, bytes: usize) -> Result<(), ReadError> {
    self.bytes = self
      .bytes
      .checked_sub(bytes)
      .ok_or(ReadError::TOO_LARGE)?;
    Ok(())
  }

  // As in reference health, charge shared inputs for each consumer,
  // including the stored frame and its decoded body.
  pub(super) async fn read(
    &mut self,
    key: Uuid,
  ) -> Result<Option<Source>, ReadError> {
    self.visits =
      self.visits.checked_sub(1).ok_or(ReadError::TOO_LARGE)?;
    if deadline_expired(Some(self.access.grant.expires_at)) {
      return Err(ReadError::UNAUTHORIZED);
    }
    if !permits(self.catalog, &self.access.grant, key) {
      return Ok(None);
    }
    let row =
      self.catalog.entry(key).ok_or(ReadError::NOT_FOUND)?;
    self.charge(row.entry.title.len())?;
    let path = self
      .catalog
      .body_key(row.namespace(self.access.owner), key);
    let body =
      if let Some(bytes) = self.state.store.get(&path).await? {
        self.charge(bytes.len())?;
        let limit = self.state.max_bytes.min(self.bytes);
        let (doc, size) = self
          .slot
          .run(move || unpack_sized(&bytes, limit))
          .await?;
        self.charge(size)?;
        Some(Arc::new(doc))
      } else {
        None
      };
    Ok(Some(Source {
      title: row.entry.title.clone(),
      body,
    }))
  }

  pub(super) async fn resolve(
    &mut self,
    key: Uuid,
    source: &Source,
  ) -> Result<Option<Resolved>, ReadError> {
    let Some(body) = source.body.clone() else {
      return Ok(None);
    };
    let title = source.title.clone();
    let (mut resolver, mut needed) = self
      .slot
      .run(move || {
        let mut resolver = Resolver::new(key, title, body);
        let needed = resolver.needed();
        Ok((resolver, needed))
      })
      .await?;
    while !needed.is_empty() {
      let mut inputs = Vec::with_capacity(needed.len());
      for key in needed {
        inputs.push((key, self.read(key).await?));
      }
      (resolver, needed) = self
        .slot
        .run(move || {
          for (key, input) in inputs {
            resolver.provide(key, input)?;
          }
          let needed = resolver.needed();
          Ok((resolver, needed))
        })
        .await?;
    }
    self
      .slot
      .run(move || Ok(Some(resolver.finish()?)))
      .await
  }
}
