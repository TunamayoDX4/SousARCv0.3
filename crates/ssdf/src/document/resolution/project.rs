use super::super::{Cell, KeyWalk, Row, WalkKeys};
use super::*;
use std::mem;

// The author keeps ownership of all durable keys. Each copy gets a
// different set of display keys, also when a formula returns rich text.
#[derive(Clone, Copy)]
pub(super) struct Site {
  key: NodeKey,
  section: NodeKey,
}

struct CopyOf {
  source: Option<(Uuid, NodeKey)>,
  destination: Destination,
}

// Display keys have no meaning in the stored document. A generated
// inline image belongs to the real cell or the outer import for search,
// but its image URL must still be authorized against its original key.
#[derive(Clone, Copy)]
enum Destination {
  Cell(NodeKey),
  Insertion(Site),
}

#[derive(Default)]
pub(super) struct Projection {
  root_keys: HashSet<NodeKey>,
  generated: HashMap<NodeKey, CopyOf>,
  hidden: HashSet<NodeKey>,
  counter: u64,
}

impl Projection {
  pub(super) fn origin(
    &self,
    root: Uuid,
    handle: &str,
  ) -> Option<(Uuid, String)> {
    let key = NodeKey::try_from(handle.to_owned()).ok()?;
    if self.root_keys.contains(&key) {
      return Some((root, handle.to_owned()));
    }
    let (doc, old) = self.generated.get(&key)?.source?;
    Some((doc, old.into()))
  }

  pub(super) fn search(
    &self,
    mut node: SearchText,
  ) -> Option<SearchText> {
    let key = NodeKey::try_from(node.key.clone()).ok()?;
    if self.hidden.contains(&key) {
      return None;
    }
    if let Some(copy) = self.generated.get(&key) {
      match copy.destination {
        Destination::Cell(cell) => node.key = cell.into(),
        Destination::Insertion(site) => {
          node.key = site.key.into();
          node.anchor = site.section.into();
          node.field = "body";
          node.is_reference = true;
        }
      }
    }
    Some(node)
  }

  fn assign(
    &mut self,
    node: &mut impl WalkKeys,
    owner: Option<Uuid>,
    destination: Destination,
    hide: impl Fn(NodeKey) -> bool,
  ) -> Result<()> {
    node.walk_keys(&mut KeyWalk::new(&mut |key, _, _| {
      let old = *key;
      let generated = loop {
        self.counter += 1;
        let next = NodeKey(self.counter.to_be_bytes());
        if !self.root_keys.contains(&next) {
          break next;
        }
      };
      self.generated.insert(
        generated,
        CopyOf {
          source: owner.zip(old),
          destination,
        },
      );
      if hide(old.unwrap_or(generated)) {
        self.hidden.insert(generated);
      }
      *key = Some(generated);
      Ok(())
    }))
  }
}

// Only prune the display copy. A formula outside a closed frame can
// still read its owner's original tables.
fn omit_contents(block: &mut Block) {
  match block {
    Block::Collapse { children, .. } => children.clear(),
    Block::Section { children, .. }
    | Block::Box { children, .. }
    | Block::Quote { children, .. } => {
      children.iter_mut().for_each(omit_contents)
    }
    Block::List { children, .. } => {
      for ListItem::ListItem { children, .. } in children {
        children.iter_mut().for_each(omit_contents);
      }
    }
    _ => {}
  }
}

pub(super) struct Render<'a> {
  session: &'a Resolver,
  projection: Projection,
  origins: Vec<Origin>,
  diagnostics: Vec<Diagnostic>,
  // The slices point into the immutable snapshots held by the session.
  // Identity is a range, so two different parts of one document can
  // reference each other as long as the path does not re-enter a range.
  active: Vec<&'a [Block]>,
  indexes: HashMap<Uuid, Result<Contents, Issue>>,
  remaining: Budget,
  uses_root: bool,
  visits: usize,
}

impl<'a> Render<'a> {
  pub(super) fn purpose(&self) -> Purpose {
    self.session.discovery.purpose
  }

  pub(super) fn new(session: &'a Resolver) -> Self {
    Self {
      session,
      projection: Projection::default(),
      origins: Vec::new(),
      diagnostics: Vec::new(),
      active: Vec::new(),
      indexes: HashMap::new(),
      remaining: Budget(MAX_BYTES),
      uses_root: false,
      visits: 0,
    }
  }

  #[cfg(test)]
  pub(super) fn with_budget(mut self, bytes: usize) -> Self {
    self.remaining = Budget(bytes);
    self
  }

  fn root(&self) -> &'a Snapshot {
    self.session.sources[&self.session.root]
      .as_ref()
      .expect("root is present")
  }

  pub(super) fn document(mut self) -> Result<Resolved> {
    let root = self.session.root;
    let mut display =
      self.root().document().expect("root has a body").clone();
    display.0.metadata = None;
    display.0.root.walk_keys(&mut KeyWalk::new(
      &mut |key, _, _| {
        self
          .projection
          .root_keys
          .insert(key.expect("validated key"));
        Ok(())
      },
    ))?;
    self.prepare(&mut display.0.root, root, None)?;
    self.expand(
      &mut display.0.root,
      root,
      None,
      None,
      false,
      0,
    )?;
    Ok(Resolved {
      root,
      display,
      projection: self.projection,
      sources: self.origins,
      diagnostics: self.diagnostics,
    })
  }

  #[cfg(any(target_arch = "wasm32", test))]
  pub(super) fn previews(
    mut self,
  ) -> Result<BTreeMap<String, Display>> {
    let mut views = BTreeMap::new();
    for node in &self.session.previews {
      let site = Site {
        key: node.key,
        section: node.key,
      };
      self.uses_root = false;
      let mut view = self.reference(
        self.session.root,
        &node.spec,
        site,
        false,
        0,
      )?;
      view.uses_root = self.uses_root.then_some(true);
      views.insert(node.key.into(), view);
    }
    Ok(views)
  }

  // Compute a copied table against its complete, original document. Never
  // look up a table by a name in the already expanded destination.
  fn prepare(
    &mut self,
    block: &mut Block,
    owner: Uuid,
    site: Option<Site>,
  ) -> Result<()> {
    if self.purpose().omit_collapses() {
      omit_contents(block);
    }
    let source = self.session.sources[&owner]
      .as_ref()
      .expect("visible source");
    let mut failed = HashSet::new();
    block.visit_tables(&mut |_, body| {
      for Row::TableRow { cols, .. } in &mut body.rows {
        for cell in cols {
          let Cell::Function {
            key: Some(key),
            rowspan,
            colspan,
            ..
          } = cell
          else {
            continue;
          };
          let key = *key;
          let mut children =
            match source.formulas().displayed(key) {
              Some(children)
                if site.is_none()
                  || self.remaining.charge(&children) =>
              {
                children
              }
              value => {
                let issue = if value.is_some() {
                  Issue::Limit
                } else {
                  Issue::Formula
                };
                self.record(
                  site.map_or(key, |site| site.key),
                  issue,
                );
                failed.insert(key);
                vec![text(issue.message())]
              }
            };
          if site.is_none() {
            for child in &mut children {
              self.projection.assign(
                child,
                Some(owner),
                Destination::Cell(key),
                |_| false,
              )?;
            }
          }
          *cell = Cell::Inline {
            key: Some(key),
            rowspan: *rowspan,
            colspan: *colspan,
            children,
          };
        }
      }
      Ok(())
    })?;
    if let Some(site) = site {
      self.projection.assign(
        block,
        Some(owner),
        Destination::Insertion(site),
        |key| failed.contains(&key),
      )?;
    } else {
      self.projection.hidden.extend(failed);
    }
    Ok(())
  }

  fn expand(
    &mut self,
    block: &mut Block,
    owner: Uuid,
    site: Option<Site>,
    section: Option<NodeKey>,
    excerpt: bool,
    nesting: usize,
  ) -> Result<()> {
    match block {
      Block::Section {
        children, anchor, ..
      } => {
        self.children(
          children, owner, site, *anchor, excerpt, nesting,
        )?;
      }
      Block::Quote { children, .. }
      | Block::Box { children, .. }
      | Block::Collapse { children, .. } => {
        self.children(
          children, owner, site, section, excerpt, nesting,
        )?;
      }
      Block::List { children, .. } => {
        for ListItem::ListItem { children, .. } in children {
          self.children(
            children,
            owner,
            site,
            section,
            excerpt,
            nesting + 1,
          )?;
        }
      }
      Block::Table { header, .. } if site.is_some() => {
        // Local table identifiers are not part of the imported prose.
        // Formula lookup has already run against the original snapshot.
        header.metadata.id = None;
      }
      _ => {}
    }
    Ok(())
  }

  fn children(
    &mut self,
    blocks: &mut Vec<Block>,
    owner: Uuid,
    site: Option<Site>,
    section: Option<NodeKey>,
    excerpt: bool,
    nesting: usize,
  ) -> Result<()> {
    for mut block in mem::take(blocks) {
      if let Block::Reference { key, spec } = &block {
        if self.purpose().skip(spec, excerpt) {
          continue;
        }
        let site = site.unwrap_or_else(|| Site {
          key: key.expect("validated reference"),
          section: section.expect("root is a section"),
        });
        blocks.extend(
          self
            .reference(owner, spec, site, excerpt, nesting + 1)?
            .blocks,
        );
      } else {
        self.expand(
          &mut block,
          owner,
          site,
          section,
          excerpt,
          nesting + 1,
        )?;
        blocks.push(block);
      }
    }
    Ok(())
  }

  fn record(&mut self, key: NodeKey, issue: Issue) {
    let diagnostic = Diagnostic {
      node_handle: key.into(),
      issue,
    };
    if self.diagnostics.last() != Some(&diagnostic) {
      self.diagnostics.push(diagnostic);
    }
  }

  fn failure(
    &mut self,
    site: Site,
    issue: Issue,
  ) -> Result<Display> {
    self.record(site.key, issue);
    let mut placeholder =
      paragraph(vec![text(issue.message())]);
    self.projection.assign(
      &mut placeholder,
      None,
      Destination::Insertion(site),
      |_| true,
    )?;
    Ok(Display {
      blocks: vec![placeholder],
      uses_root: None,
      issue: Some(issue),
      document: None,
      title: None,
      anchor: None,
      headings: None,
    })
  }

  fn reference(
    &mut self,
    owner: Uuid,
    spec: &Reference,
    site: Site,
    excerpt: bool,
    nesting: usize,
  ) -> Result<Display> {
    self.visits += 1;
    if self.visits > MAX_VISITS
      || self.active.len() >= MAX_DEPTH
      || nesting > 48
    {
      return self.failure(site, Issue::Limit);
    }
    let document = destination(owner, spec);
    self.uses_root |= document == self.session.root;
    let Some(read) = self.session.sources.get(&document) else {
      return self.failure(site, Issue::Limit);
    };
    let source = match read {
      Ok(snapshot) => snapshot,
      Err(issue) => return self.failure(site, *issue),
    };
    let selection = match select(source, spec) {
      Ok(range) => range,
      Err(issue) => return self.failure(site, issue),
    };
    let is_index = matches!(spec, Reference::Index { .. });
    if !is_index
      && !selection.heading_only
      && self
        .active
        .iter()
        .any(|&active| std::ptr::eq(active, selection.blocks))
    {
      return self.failure(site, Issue::Cycle);
    }
    let mut display = Display {
      uses_root: None,
      document: Some(document),
      title: Some(source.title.clone()),
      anchor: selection.anchor.clone(),
      blocks: Vec::new(),
      issue: None,
      headings: None,
    };
    if !self.remaining.charge(&source.title) {
      return self.failure(site, Issue::Limit);
    }
    self.origins.push(Origin {
      node_handle: site.key.into(),
      document,
      title: source.title.clone(),
      anchor: selection.anchor.clone(),
    });
    self.active.push(selection.blocks);
    let result = match spec {
      Reference::Index { .. } => {
        self.index(document, source, site, &mut display)?
      }
      Reference::Snippet(opts) => self.snippet(
        document, source, site, &selection, opts, nesting,
      )?,
      _ if selection.heading_only => {
        let Block::Section {
          anchor, heading, ..
        } = &selection.blocks[0]
        else {
          unreachable!()
        };
        self.copy(
          std::slice::from_ref(&Block::Section {
            anchor: *anchor,
            heading: heading.clone(),
            children: Vec::new(),
          }),
          document,
          site,
          excerpt,
          nesting,
        )?
      }
      _ => self.copy(
        selection.blocks,
        document,
        site,
        excerpt,
        nesting,
      )?,
    };
    self.active.pop();
    match result {
      Ok(blocks) if !blocks.is_empty() => {
        display.blocks = blocks;
        Ok(display)
      }
      Ok(_) => self.failure(site, Issue::Empty),
      Err(issue) => self.failure(site, issue),
    }
  }

  pub(super) fn copy(
    &mut self,
    selection: &[Block],
    owner: Uuid,
    site: Site,
    excerpt: bool,
    nesting: usize,
  ) -> Result<Result<Vec<Block>, Issue>> {
    if !self.remaining.charge(selection) {
      return Ok(Err(Issue::Limit));
    }
    let mut blocks = selection.to_vec();
    for block in &mut blocks {
      self.prepare(block, owner, Some(site))?;
    }
    self.children(
      &mut blocks,
      owner,
      Some(site),
      None,
      excerpt,
      nesting,
    )?;
    Ok(Ok(blocks))
  }

  pub(super) fn hidden(&self, key: Option<NodeKey>) -> bool {
    key.is_some_and(|key| self.projection.hidden.contains(&key))
  }

  pub(super) fn generated(
    &mut self,
    block: &mut Block,
    site: Site,
    hide: bool,
  ) -> Result<()> {
    self.projection.assign(
      block,
      None,
      Destination::Insertion(site),
      |_| hide,
    )
  }

  fn index(
    &mut self,
    document: Uuid,
    source: &Snapshot,
    site: Site,
    _display: &mut Display,
  ) -> Result<Result<Vec<Block>, Issue>> {
    // A document can include the same long outline many times. Discover
    // the headings and measure their projection once per request. Cache a
    // failed size check too, since the remaining budget only decreases.
    let cached =
      self.indexes.entry(document).or_insert_with(|| {
        Contents::read(document, source, self.remaining.0)
      });
    let index = match cached {
      Ok(index) => index,
      Err(issue) => return Ok(Err(*issue)),
    };
    if index
      .bytes
      .is_some_and(|bytes| bytes > self.remaining.0)
    {
      return Ok(Err(Issue::Limit));
    }
    let mut list = outline_list(&index.headings, &mut 0, 1);
    if let Some(bytes) = index.bytes {
      self.remaining.0 -= bytes;
    } else {
      let before = self.remaining.0;
      if !self.remaining.charge(&list) {
        *cached = Err(Issue::Limit);
        return Ok(Err(Issue::Limit));
      }
      index.bytes = Some(before - self.remaining.0);
    }
    #[cfg(any(target_arch = "wasm32", test))]
    if !self.session.previews.is_empty()
      && self.active.len() == 1
    {
      _display.headings = Some(
        index
          .headings
          .iter()
          .map(|heading| Outline {
            anchor: heading.node_handle.clone(),
            level: heading.level,
            depth: heading.depth,
            title: heading.title.clone(),
          })
          .collect(),
      );
    }
    self.generated(&mut list, site, true)?;
    Ok(Ok(vec![list]))
  }
}

struct Contents {
  headings: Vec<external::HeadingEntry>,
  bytes: Option<usize>,
}

impl Contents {
  fn read(
    document: Uuid,
    source: &Snapshot,
    limit: usize,
  ) -> Result<Self, Issue> {
    // Even an empty title requires a list item, paragraph, link to a
    // document + anchor and a text node. Bound allocations before building.
    let (headings, count) = external::heading_page(
      document,
      source.document()?,
      1..=6,
      0,
      limit / 128,
    );
    if count == 0 {
      return Err(Issue::Empty);
    }
    if headings.len() != count {
      return Err(Issue::Limit);
    }
    Ok(Self {
      headings,
      bytes: None,
    })
  }
}

fn outline_list(
  headings: &[external::HeadingEntry],
  cursor: &mut usize,
  depth: usize,
) -> Block {
  let mut items = Vec::new();
  while let Some(entry) =
    headings.get(*cursor).filter(|item| item.depth == depth)
  {
    *cursor += 1;
    let mut children = vec![paragraph(vec![link(
      entry.href.clone(),
      &entry.title,
    )])];
    if headings
      .get(*cursor)
      .is_some_and(|next| next.depth > depth)
    {
      children.push(outline_list(headings, cursor, depth + 1));
    }
    items.push(ListItem::ListItem {
      key: None,
      children,
    });
  }
  Block::List {
    key: None,
    ordered: false,
    children: items,
  }
}

pub(super) fn text(value: &str) -> Inline {
  Inline::Text {
    key: None,
    text: value.into(),
  }
}

pub(super) fn paragraph(children: Vec<Inline>) -> Block {
  Block::Paragraph {
    key: None,
    children,
  }
}

pub(super) fn link(href: String, label: &str) -> Inline {
  Inline::Link {
    key: None,
    href,
    children: vec![text(label)],
  }
}
