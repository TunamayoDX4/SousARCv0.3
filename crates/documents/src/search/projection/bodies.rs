//! A fresh cache and work budget for each stable_read attempt.
use super::{
  MAX_BODY_BYTES, MAX_DOCUMENTS, Options, search_bytes,
};
use crate::observe::spawn_blocking;
use crate::{
  api::DocumentState,
  catalog::{Catalog, EntryRow},
  search::GrantScope,
};
use anyhow::{Context, Result};
use sousarc_search::Resolution;
use sousarc_ssdf::{
  Document, SearchText,
  resolution::{Purpose, Resolver, Source},
};
use std::{collections::HashMap, sync::Arc};
use uuid::Uuid;

pub(super) struct Bodies<'a> {
  state: &'a DocumentState,
  owner: Uuid,
  catalog: &'a Catalog,
  grant: Option<GrantScope>,
  resolution: Resolution,
  remaining: usize,
  visits: usize,
  cache: HashMap<Uuid, (Source, usize)>,
}

pub(super) struct Body {
  original: Option<Arc<Document>>,
  resolver: Option<Resolver>,
}

impl Body {
  pub(super) fn original(&self) -> Option<&Document> {
    self.original.as_deref()
  }

  pub(super) fn nodes(self) -> Result<Option<Vec<SearchText>>> {
    if let Some(resolver) = self.resolver {
      let resolved = resolver.finish()?;
      // A missing fragment could turn a negative condition into a hit.
      if resolved.limited() {
        return Ok(None);
      }
      return Ok(Some(resolved.searchable_nodes()));
    }
    Ok(Some(
      self
        .original()
        .map(sousarc_ssdf::searchable_nodes)
        .unwrap_or_default(),
    ))
  }
}

impl<'a> Bodies<'a> {
  pub(super) fn new(
    state: &'a DocumentState,
    owner: Uuid,
    catalog: &'a Catalog,
    options: &Options,
  ) -> Self {
    Self {
      state,
      owner,
      catalog,
      grant: options.grant,
      resolution: options.resolution,
      remaining: search_bytes(state),
      visits: MAX_DOCUMENTS,
      cache: HashMap::new(),
    }
  }

  fn charge(&mut self, bytes: usize) -> bool {
    let Some(left) = self.remaining.checked_sub(bytes) else {
      return false;
    };
    self.remaining = left;
    true
  }

  // Rows have already passed catalog visibility and grant checks. None
  // always means budget exhaustion, distinct from an unsaved document.
  async fn read(
    &mut self,
    key: Uuid,
    row: &EntryRow,
  ) -> Result<Option<Source>> {
    if !self.charge(row.entry.title.len()) {
      return Ok(None);
    }
    if let Some((source, size)) = self.cache.get(&key).cloned()
    {
      // Resolver still scans and evaluates shared input for each root.
      return Ok(self.charge(size).then_some(source));
    }
    let path =
      self.catalog.body_key(row.namespace(self.owner), key);
    let mut source = Source {
      title: row.entry.title.clone(),
      body: None,
    };
    let mut size = 0;
    if let Some(bytes) = self.state.store.get(&path).await? {
      if !self.charge(bytes.len()) {
        return Ok(None);
      }
      let limit = self.remaining.min(MAX_BODY_BYTES);
      let decoded = spawn_blocking(move || {
        let doc = match sousarc_ssdf::unpack(&bytes, limit) {
          Ok(doc) => doc,
          Err(error)
            if error.to_string()
              == "SSDF expanded byte limit exceeded" =>
          {
            return Ok(None);
          }
          Err(error) => return Err(error),
        };
        let size = sousarc_ssdf::encode(&doc)?.len();
        Ok(Some((Arc::new(doc), size)))
      })
      .await
      .context("join search decode task")??;
      let Some((body, decoded_bytes)) = decoded else {
        return Ok(None);
      };
      if !self.charge(decoded_bytes) {
        return Ok(None);
      }
      source.body = Some(body);
      size = decoded_bytes;
    }
    if self.resolution == Resolution::Resolved {
      self.cache.insert(key, (source.clone(), size));
    }
    Ok(Some(source))
  }

  pub(super) async fn prepare(
    &mut self,
    key: Uuid,
    row: &EntryRow,
  ) -> Result<Option<Body>> {
    if self.visits == 0 {
      return Ok(None);
    }
    self.visits -= 1;
    for text in [
      &row.entry.id,
      &row.short_summary,
      &row.overview_markdown,
    ]
    .into_iter()
    .flatten()
    {
      if !self.charge(text.len()) {
        return Ok(None);
      }
    }
    let Some(source) = self.read(key, row).await? else {
      return Ok(None);
    };
    let mut body = Body {
      original: source.body,
      resolver: None,
    };
    let Some(root) = body
      .original
      .clone()
      .filter(|_| self.resolution == Resolution::Resolved)
    else {
      return Ok(Some(body));
    };
    let (mut resolver, mut needed) =
      spawn_blocking(move || {
        let mut resolver = Resolver::for_output(
          key,
          source.title,
          root,
          Purpose::Search,
        );
        let needed = resolver.needed();
        (resolver, needed)
      })
      .await
      .context("start search resolution")?;
    while !needed.is_empty() {
      let Some(left) = self.visits.checked_sub(needed.len())
      else {
        return Ok(None);
      };
      self.visits = left;
      let mut batch = Vec::with_capacity(needed.len());
      for key in needed {
        // The requested Book, workshop and browsing subtree restrict hits
        // only. A credential's grant restricts every hop, before any read.
        let permitted = self.catalog.entry(key).filter(|row| {
          self.grant.is_none_or(|grant| {
            grant.permits(self.catalog, key, &row.entry)
          })
        });
        let source = if let Some(row) = permitted {
          let Some(source) = self.read(key, row).await? else {
            return Ok(None);
          };
          Some(source)
        } else {
          None
        };
        batch.push((key, source));
      }
      (resolver, needed) = spawn_blocking(move || {
        for (key, source) in batch {
          resolver.provide(key, source)?;
        }
        let needed = resolver.needed();
        Ok::<_, anyhow::Error>((resolver, needed))
      })
      .await
      .context("supply search references")??;
    }
    body.resolver = Some(resolver);
    Ok(Some(body))
  }
}
