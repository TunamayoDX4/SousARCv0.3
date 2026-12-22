//! The work budget and all authorized snapshots live for one stable read.
mod links;
use super::{
  Catalog, Category, DocumentState, Formula, HealthIssue, Item,
  Location, Page,
};
use anyhow::{Context, Result};
use links::Links;
use sha2::{Digest, Sha256};
use sousarc_ssdf::{
  Document,
  reference::Reference,
  resolution::{
    self, Issue, Purpose, Resolved, Resolver, Source,
  },
};
use std::{
  collections::{HashMap, HashSet},
  sync::Arc,
};
use tokio::task::spawn_blocking;
use uuid::Uuid;

// Count shared inputs again for each root that evaluates them. In addition,
// Resolver enforces its own depth, dependency, output and visit limits.
pub(super) const MAX_VISITS: usize = 2048;
const MAX_BYTES: usize = 32 * 1024 * 1024;

pub(super) struct Scan<'a> {
  state: &'a DocumentState,
  owner: Uuid,
  catalog: &'a Catalog,
  visits: usize,
  // One visit per target in this root, regardless of link order.
  visited: HashSet<Uuid>,
  bytes: usize,
  version: &'a mut Sha256,
}

enum Input {
  Visible(Source),
  Unavailable,
  Malformed(Vec<(String, String)>),
  Limited,
}

impl<'a> Scan<'a> {
  pub(super) fn new(
    state: &'a DocumentState,
    owner: Uuid,
    catalog: &'a Catalog,
    version: &'a mut Sha256,
  ) -> Self {
    Self {
      state,
      owner,
      catalog,
      visits: MAX_VISITS,
      visited: HashSet::new(),
      bytes: MAX_BYTES,
      version,
    }
  }

  fn visit(&mut self, key: Uuid) -> bool {
    if self.visited.contains(&key) {
      return true;
    }
    if self.visits == 0 || self.bytes == 0 {
      return false;
    }
    self.visits -= 1;
    self.visited.insert(key);
    true
  }

  async fn input(
    &mut self,
    key: Uuid,
    body_limit: usize,
  ) -> Result<Input> {
    if !self.visit(key) || self.bytes == 0 {
      return Ok(Input::Limited);
    }
    // Book membership restricts roots only. Each structural or late
    // dependency must itself be visible before even reading a body.
    let Some(row) = self.catalog.entry(key) else {
      return Ok(Input::Unavailable);
    };
    let Some(left) =
      self.bytes.checked_sub(row.entry.title.len())
    else {
      return Ok(Input::Limited);
    };
    self.bytes = left;
    let path =
      self.catalog.body_key(row.namespace(self.owner), key);
    let stored = match self.state.store.get(&path).await {
      Ok(bytes) => bytes,
      Err(_) => {
        // A transient failure can change the page without a catalog write.
        self.version.update(self.visits.to_le_bytes());
        self.version.update(key.as_bytes());
        return Ok(Input::Unavailable);
      }
    };
    let body = if let Some(bytes) = stored {
      let Some(left) = self.bytes.checked_sub(bytes.len())
      else {
        self.bytes = 0;
        return Ok(Input::Limited);
      };
      let limit =
        self.state.max_bytes.min(body_limit).min(left);
      let decoded =
        spawn_blocking(move || -> Result<InputBody> {
          let mut malformed = Vec::new();
          let (result, expanded) =
            Document::unpack_for_inspection_sized(
              &bytes,
              limit,
              |anchor, key| malformed.push((anchor, key)),
            );
          match result {
            Ok(doc) => {
              let size = sousarc_ssdf::encode(&doc)?.len();
              Ok(InputBody::Decoded(
                Arc::new(doc),
                size.max(expanded),
              ))
            }
            Err(e)
              if e.to_string()
                == "SSDF expanded byte limit exceeded" =>
            {
              Ok(InputBody::Limited)
            }
            Err(_) => {
              Ok(InputBody::Unreadable(malformed, expanded))
            }
          }
        })
        .await
        .context("join health decode")??;
      match decoded {
        InputBody::Decoded(body, size) if size <= limit => {
          self.bytes = left - size;
          Some(body)
        }
        InputBody::Unreadable(sites, expanded) => {
          self.bytes = left - expanded;
          return Ok(if sites.is_empty() {
            Input::Unavailable
          } else {
            Input::Malformed(sites)
          });
        }
        _ => {
          self.bytes = left - limit;
          return Ok(Input::Limited);
        }
      }
    } else {
      None
    };
    Ok(Input::Visible(Source {
      title: row.entry.title.clone(),
      body,
    }))
  }

  pub(super) async fn inspect(
    &mut self,
    root: Uuid,
    page: &mut Page,
  ) -> Result<bool> {
    self.visited.clear();
    // The resolver's dependency allowance excludes the authored root.
    let source = match self.input(root, MAX_BYTES).await? {
      Input::Visible(source) => source,
      Input::Malformed(sites) => {
        for (anchor, key) in sites {
          links::report_invalid(
            page,
            self.catalog,
            root,
            anchor,
            key,
          );
        }
        return Ok(false);
      }
      _ => return Ok(false),
    };
    let Some(body) = source.body else {
      return Ok(true);
    };
    let (mut resolver, mut sites, mut needed) =
      spawn_blocking(move || {
        let sites = Sites::new(root, &body);
        let mut resolver = Resolver::for_output(
          root,
          source.title,
          body,
          Purpose::Full,
        );
        let needed = resolver.needed();
        (resolver, sites, needed)
      })
      .await
      .context("start health resolution")?;
    while !needed.is_empty() {
      let mut batch = Vec::with_capacity(needed.len());
      for key in needed {
        batch.push((
          key,
          self.input(key, resolution::MAX_BYTES).await?,
        ));
      }
      (resolver, sites, needed) = spawn_blocking(move || {
        for (key, input) in batch {
          sites.links.remember(key, &input);
          match input {
            Input::Visible(source) => {
              if let Some(body) = &source.body {
                sites.formulas(key, body);
              }
              resolver.provide(key, Some(source))?;
            }
            Input::Unavailable | Input::Malformed(_) => {
              resolver.provide(key, None)?
            }
            Input::Limited => resolver.limit(key)?,
          }
        }
        let needed = resolver.needed();
        Ok::<_, anyhow::Error>((resolver, sites, needed))
      })
      .await
      .context("supply health references")??;
    }
    let resolved = resolver.finish()?;
    let complete =
      sites.report(root, self.catalog, resolved, page);
    let links_complete =
      sites.links.inspect(self, root, page).await?;
    Ok(complete && links_complete)
  }
}

enum InputBody {
  Decoded(Arc<Document>, usize),
  Unreadable(Vec<(String, String)>, usize),
  Limited,
}

#[derive(Default)]
struct Sites {
  links: Links,
  insertions: HashMap<String, (String, &'static str)>,
  cells: HashMap<(Uuid, String), String>,
}

impl Sites {
  fn new(root: Uuid, body: &Document) -> Self {
    let mut sites = Self {
      links: Links::new(root, body),
      ..Self::default()
    };
    body.visit_references(|anchor, key, spec| {
      let kind = match spec {
        Reference::Import { .. } => "import",
        Reference::Retrieve { .. } => "retrieve",
        Reference::Index { .. } => "index",
        Reference::Snippet(_) => "snippet",
      };
      sites.insertions.insert(key, (anchor, kind));
    });
    sites.formulas(root, body);
    // Input selections share the key of their authored formula. Opening
    // that site must select the cell or output rather than a reference atom.
    sites.insertions.retain(|key, _| {
      !sites.cells.contains_key(&(root, key.clone()))
    });
    sites
  }

  fn formulas(&mut self, key: Uuid, body: &Document) {
    body.visit_formulas(|anchor, cell| {
      self.cells.insert((key, cell), anchor);
    });
  }

  fn report(
    &self,
    root: Uuid,
    catalog: &Catalog,
    resolved: Resolved,
    page: &mut Page,
  ) -> bool {
    let mut complete = true;
    let mut emit =
      |key: String,
       issue: Issue,
       message,
       source: Option<(Uuid, String)>| {
        let (anchor, kind) = if let Some((anchor, kind)) =
          self.insertions.get(&key)
        {
          (anchor, *kind)
        } else if let Some(anchor) =
          self.cells.get(&(root, key.clone()))
        {
          (anchor, "formula")
        } else {
          // Never return a generated display key as an editing destination.
          complete = false;
          return;
        };
        let category = match issue {
          Issue::Unavailable | Issue::Limit => {
            complete = false;
            Category::Unchecked
          }
          Issue::Empty => Category::Empty,
          Issue::Formula => Category::Formula,
          _ if source.is_some() => Category::Formula,
          _ => Category::Broken,
        };
        page.push(|| {
          let source = source.and_then(|id| {
            let anchor = self.cells.get(&id)?;
            Some(Formula {
              location: Location::new(
                catalog,
                id.0,
                anchor.clone(),
              ),
              cell: id.1,
            })
          });
          Item {
            location: Location::new(
              catalog,
              root,
              anchor.clone(),
            ),
            key,
            kind,
            category,
            issue: HealthIssue::Reference(issue),
            message,
            source,
          }
        });
      };

    // Prefer the details of each failed cell to its matching generic
    // diagnostic. Repeated projections can report the same cell more than
    // once, but two insertions of one export are distinct repair sites.
    let mut seen = HashSet::new();
    let mut cells = HashSet::new();
    for f in resolved.formula_failures {
      let id = (f.document, f.cell);
      let site = (f.node_handle.clone(), f.issue as u8);
      if cells.insert((site.clone(), id.clone())) {
        seen.insert(site);
        emit(f.node_handle, f.issue, f.message, Some(id));
      }
    }
    for d in resolved.diagnostics {
      if seen.insert((d.node_handle.clone(), d.issue as u8)) {
        emit(d.node_handle, d.issue, d.issue.message(), None);
      }
    }
    complete
  }
}
