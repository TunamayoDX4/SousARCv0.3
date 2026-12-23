use super::super::{Cell, KeyWalk, WalkKeys, formula};
use super::*;
use std::mem;

mod excerpt;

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
// inline image belongs to the cell, function region or outer import for search,
// but its image URL must still be authorized against its original key.
#[derive(Clone, Copy)]
enum Destination {
  Formula(NodeKey, Option<NodeKey>),
  Insertion(Site),
}

#[derive(Default)]
pub(super) struct Projection {
  root_keys: HashSet<NodeKey>,
  generated: HashMap<NodeKey, CopyOf>,
  hidden: HashSet<NodeKey>,
  pub(super) inline_groups: HashMap<NodeKey, NodeKey>,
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
        Destination::Formula(key, section) => {
          node.key = key.into();
          // Selected headings are displayed inside the formula, not editable
          // navigation destinations in the importing document.
          if let Some(anchor) = section {
            node.anchor = anchor.into();
            node.field = "body";
          }
        }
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

  fn group(&mut self, nodes: &[Inline]) {
    use super::super::external::inline_key;
    if let Some(first) = nodes.first() {
      let first = inline_key(first);
      for node in nodes {
        self.inline_groups.insert(inline_key(node), first);
      }
    }
  }

  // A display key can coincide with an unrelated authored key in a
  // copied source. Always read formulas and detect cycles by origin.
  fn authored(&self, key: NodeKey) -> NodeKey {
    self.generated.get(&key).map_or(key, |copy| {
      copy.source.expect("copied source node").1
    })
  }

  // Keys increase across the whole request. Discard the projection of
  // a rejected branch without touching keys reserved by the author.
  fn discard_after(&mut self, start: u64) {
    for n in start + 1..=self.counter {
      let key = NodeKey(n.to_be_bytes());
      if self.generated.remove(&key).is_some() {
        self.hidden.remove(&key);
        self.inline_groups.remove(&key);
      }
    }
  }

  fn assign(
    &mut self,
    node: &mut impl WalkKeys,
    owner: Option<Uuid>,
    destination: Destination,
    hide: bool,
  ) -> Result<()> {
    self.assign_output(node, owner, destination, hide, None)
  }

  fn assign_output(
    &mut self,
    node: &mut impl WalkKeys,
    owner: Option<Uuid>,
    destination: Destination,
    hide: bool,
    blocks: Option<&formula::Blocks>,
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
      if hide
        || blocks
          .zip(old)
          .is_some_and(|(b, k)| b.hidden.contains(&k))
      {
        self.hidden.insert(generated);
      }
      *key = Some(generated);
      Ok(())
    }))
  }
}

struct Context<'a> {
  owner: Uuid,
  site: Option<Site>,
  excerpt: Option<snippet::Bounds>,
  batch: inline::Batch<'a>,
}

// Only prune the display copy. A formula outside a closed frame can
// still read its owner's original tables. Collect roots before rekeying.
fn collect(
  block: &mut Block,
  omit_collapses: bool,
  wanted: &mut HashSet<NodeKey>,
) {
  match block {
    Block::Collapse { children, .. } if omit_collapses => {
      children.clear()
    }
    Block::Section { children, .. }
    | Block::Collapse { children, .. }
    | Block::Box { children, .. }
    | Block::Quote { children, .. } => {
      for child in children {
        collect(child, omit_collapses, wanted);
      }
    }
    Block::List { children, .. } => {
      for ListItem::ListItem { children, .. } in children {
        for child in children {
          collect(child, omit_collapses, wanted);
        }
      }
    }
    Block::Table { body, .. } => {
      for cell in body.cells() {
        if let Cell::Function { key: Some(key), .. } = cell {
          wanted.insert(*key);
        }
      }
    }
    Block::Paragraph { children, .. } => {
      for node in children {
        if let Inline::Function(region) = node {
          wanted.extend(region.outputs[0].key);
        }
      }
    }
    Block::Function(region) => {
      wanted.extend(
        region.outputs.iter().filter_map(|output| output.key),
      );
    }
    _ => {}
  }
}

pub(super) struct Render<'a> {
  session: &'a Resolver,
  projection: Projection,
  values: inline::Values<'a>,
  events: Vec<Event>,
  overflow: bool,
  origins: Vec<Origin>,
  // The slices point into the immutable snapshots held by the session.
  // Identity is a range, so two different parts of one document can
  // reference each other as long as the path does not re-enter a range.
  active: Vec<&'a [Block]>,
  max_nesting: usize,
  indexes: HashMap<Uuid, Result<Contents, Issue>>,
  remaining: Budget,
  preview: bool,
  uses_root: bool,
}

impl<'a> Render<'a> {
  pub(super) fn purpose(&self) -> Purpose {
    self.session.discovery.purpose
  }

  pub(super) fn new(session: &'a Resolver) -> Self {
    Self {
      session,
      projection: Projection::default(),
      values: inline::Values::new(session),
      events: Vec::new(),
      overflow: false,
      origins: Vec::new(),
      active: Vec::new(),
      max_nesting: 0,
      indexes: HashMap::new(),
      remaining: Budget(MAX_BYTES),
      preview: false,
      uses_root: false,
    }
  }

  // A selected block is a value, not a new source of local tables or
  // functions. Expand it in its own projection and rekey it at each use.
  pub(super) fn selected(
    session: &'a Resolver,
    values: &mut inline::Values<'a>,
    owner: Uuid,
    key: NodeKey,
    spec: &Reference,
    excerpt: Option<snippet::Bounds>,
  ) -> Result<Box<formula::Blocks>, inline::Failure> {
    let mut render = Self::new(session);
    mem::swap(&mut render.values, values);
    let site = Site { key, section: key };
    let depth = render.values.depth;
    let result =
      render.reference(owner, spec, site, excerpt, 1);
    mem::swap(&mut render.values, values);
    values.depth = depth;
    values.uses_root |= render.uses_root;
    let mut display = result.map_err(|_| Issue::Limit)?;
    if !render.events.is_empty() {
      // A failure of the selection itself belongs to the binding formula.
      // Nested errors already describe their own formulas or references.
      if let Some(issue) = display.issue
        && render.events.len() == 1
      {
        return Err(issue.into());
      }
      let causes =
        render.events.into_iter().map(|e| e.cause).collect();
      return Err(inline::Failure::Formula {
        causes,
        body_function: true,
      });
    }

    // Preserve the image's real owner even after the temporary projection
    // is discarded. Generated keys are local to this projection only.
    for block in &mut display.blocks {
      let mut images = HashSet::new();
      block.reserve_image_handles(&mut images);
      if images.is_empty() {
        continue;
      }
      block
        .walk_keys(&mut KeyWalk::new(&mut |handle, _, _| {
          if let Some(k) = *handle
            && images.contains(&k)
            && let Some((doc, original)) = render
              .projection
              .generated
              .get(&k)
              .and_then(|c| c.source)
          {
            *handle = Some(values.image_marker(doc, original));
          }
          Ok(())
        }))
        .map_err(|_| Issue::Limit)?;
    }
    Ok(Box::new(formula::Blocks {
      nodes: display.blocks,
      nesting: render.max_nesting,
      hidden: render.projection.hidden,
    }))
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
    let original =
      self.root().document().expect("root has a body");
    let (block, focus) = match self.session.fragment.as_deref()
    {
      Some(fragment) => (&fragment.root, fragment.focus),
      None => (&original.0.root, Focus::Document),
    };
    let mut display = Document(super::super::Body {
      schema_version: original.schema_version(),
      root: block.clone(),
      metadata: None,
    });
    // The enclosing section supplies a search anchor, not a heading hit.
    if !matches!(focus, Focus::Document | Focus::Section)
      && let Block::Section {
        anchor: Some(anchor),
        ..
      } = block
    {
      self.projection.hidden.insert(*anchor);
    }
    display.0.root.walk_keys(&mut KeyWalk::new(
      &mut |key, _, _| {
        self
          .projection
          .root_keys
          .insert(key.expect("validated key"));
        Ok(())
      },
    ))?;
    let context = self.prepare(
      focus.inputs(&mut display.0.root),
      root,
      None,
    )?;
    self.expand(&mut display.0.root, &context, None, 0)?;
    for copy in self.projection.generated.values_mut() {
      if let Some((_, key)) = copy.source
        && let Some(original) = self.values.images.get(&key)
      {
        copy.source = Some(*original);
      }
    }
    let mut diagnostics = Vec::new();
    let mut formula_failures = Vec::new();
    for Event { site, cause } in &self.events {
      let diagnostic = Diagnostic {
        node_handle: (*site).into(),
        issue: cause.issue,
      };
      if let Some((document, cell)) = cause.formula {
        formula_failures.push(FormulaFailure {
          node_handle: diagnostic.node_handle.clone(),
          document,
          cell: cell.into(),
          issue: cause.issue,
          message: cause.message,
        });
      }
      if diagnostics.last() != Some(&diagnostic) {
        diagnostics.push(diagnostic);
      }
    }
    Ok(Resolved {
      events: self.events,
      formula_failures,
      root,
      display,
      focus,
      projection: self.projection,
      sources: self.origins,
      diagnostics,
    })
  }

  #[cfg(any(target_arch = "wasm32", test))]
  pub(super) fn previews(
    mut self,
  ) -> Result<BTreeMap<String, Display>> {
    self.preview = true;
    let mut views = BTreeMap::new();
    for node in &self.session.previews {
      let site = Site {
        key: node.key,
        section: node.key,
      };
      self.uses_root = false;
      self.values.uses_root = false;
      let mut view = if node.kind == "inline_reference" {
        self.inline(
          self.session.root,
          node.key,
          &node.spec,
          site,
        )?
      } else {
        self.reference(
          self.session.root,
          &node.spec,
          site,
          None,
          self.session.placements.reference(node.key),
        )?
      };
      view.uses_root = (self.uses_root
        || self.values.uses_root)
        .then_some(true);
      views.insert(node.key.into(), view);
    }
    Ok(views)
  }

  // A selection can span multiple blocks. Evaluate all its roots against
  // the complete source in one run, in the evaluator's manuscript order.
  fn prepare(
    &mut self,
    blocks: &mut [Block],
    owner: Uuid,
    site: Option<Site>,
  ) -> Result<Context<'a>> {
    let source = self.session.sources[&owner]
      .as_ref()
      .expect("visible source");
    let omit = self.purpose().omit_collapses();
    let mut wanted = HashSet::new();
    for block in blocks {
      if omit
        || self.session.fragment.is_some()
        || source.has_inputs()
      {
        collect(block, omit, &mut wanted);
      }
      if let Some(site) = site {
        self.projection.assign(
          block,
          Some(owner),
          Destination::Insertion(site),
          false,
        )?;
      }
    }
    let batch =
      self.values.batch(owner, &wanted).expect("visible body");
    Ok(Context {
      owner,
      site,
      excerpt: None,
      batch,
    })
  }

  // The authored region is searchable. Diagnostics identify a specific
  // output, even when a reference inserts several of them together.
  fn output<T: Serialize + WalkKeys>(
    &mut self,
    context: &Context<'_>,
    display_key: NodeKey,
    region: Option<(NodeKey, Option<NodeKey>)>,
    block_nesting: Option<usize>,
    read: impl FnOnce(
      &FormulaResults,
      NodeKey,
    ) -> Result<Vec<T>, Issue>,
    placeholder: impl FnOnce(Inline) -> T,
  ) -> Result<Vec<T>> {
    let key = self.projection.authored(display_key);
    let results = context.batch.results();
    // Count a cached selection at its actual insertion site. A list
    // assembled from cells has no nested block references.
    let blocks =
      block_nesting.and_then(|_| results.displayed_blocks(key));
    let nesting = match (block_nesting, blocks) {
      (Some(base), Some(b)) if b.nesting > 0 => {
        base + b.nesting
      }
      _ => 0,
    };
    let value = if nesting > MAX_NESTING {
      Err(Issue::Limit)
    } else {
      self.max_nesting = self.max_nesting.max(nesting);
      read(results, key)
    };
    let value = value.and_then(|nodes| {
      if context.site.is_none()
        || self.values.block_copies.charge(&nodes)
      {
        Ok(nodes)
      } else {
        Err(Issue::Limit)
      }
    });
    let failed = value.is_err();
    let mut nodes = value.unwrap_or_else(|issue| {
      let handle = context.site.map_or(key, |s| s.key);
      let causes = results.causes(
        context.owner,
        key,
        context.site.is_none(),
        issue,
      );
      self.record(handle, &causes);
      self.projection.hidden.insert(display_key);
      vec![placeholder(text(
        issue.placeholder(region.is_some()),
      ))]
    });
    let destination = context.site.map_or_else(
      || {
        let (key, section) = region.unwrap_or((key, None));
        Destination::Formula(key, section)
      },
      Destination::Insertion,
    );
    for node in &mut nodes {
      self.projection.assign_output(
        node,
        Some(context.owner),
        destination,
        failed,
        blocks,
      )?;
    }
    Ok(nodes)
  }

  fn expand(
    &mut self,
    block: &mut Block,
    context: &Context<'_>,
    section: Option<NodeKey>,
    nesting: usize,
  ) -> Result<()> {
    match block {
      Block::Section {
        children, anchor, ..
      } => {
        self.children(children, context, *anchor, nesting)?;
      }
      Block::Quote { children, .. }
      | Block::Box { children, .. }
      | Block::Collapse { children, .. } => {
        self.children(children, context, section, nesting)?;
      }
      Block::List { children, .. } => {
        for ListItem::ListItem { children, .. } in children {
          self.children(
            children,
            context,
            section,
            nesting + 1,
          )?;
        }
      }
      Block::Paragraph { children, .. } => {
        self.expand_inline(children, context, section)?
      }
      Block::Table { header, body } => {
        if context.site.is_some() {
          header.metadata.id = None;
        }
        for super::super::Row::TableRow { cols, .. } in
          &mut body.rows
        {
          for cell in cols {
            self.expand_cell(cell, context, section)?;
          }
        }
      }
      _ => {}
    }
    Ok(())
  }

  fn expand_cell(
    &mut self,
    cell: &mut Cell,
    context: &Context<'_>,
    section: Option<NodeKey>,
  ) -> Result<()> {
    match cell {
      Cell::Inline { children, .. } => {
        self.expand_inline(children, context, section)?;
      }
      Cell::Function {
        key: Some(key),
        rowspan,
        colspan,
        ..
      } => {
        *cell = Cell::Inline {
          key: Some(*key),
          rowspan: *rowspan,
          colspan: *colspan,
          children: self.output(
            context,
            *key,
            None,
            None,
            inline::formula_value,
            std::convert::identity,
          )?,
        };
      }
      _ => {}
    }
    Ok(())
  }

  fn expand_inline(
    &mut self,
    nodes: &mut Vec<Inline>,
    context: &Context<'_>,
    section: Option<NodeKey>,
  ) -> Result<()> {
    if !nodes.iter().any(|n| {
      matches!(
        n,
        Inline::Reference { .. } | Inline::Function(_)
      )
    }) {
      return Ok(());
    }
    for node in mem::take(nodes) {
      match node {
        Inline::Reference {
          key: Some(key),
          spec,
        } => {
          let key = self.projection.authored(key);
          let site = context.site.unwrap_or_else(|| Site {
            key,
            section: section.expect("root is a section"),
          });
          nodes.extend(
            self
              .inline(context.owner, key, &spec, site)?
              .inlines
              .unwrap_or_default(),
          );
        }
        Inline::Function(region) => {
          let output = self.output(
            context,
            region.outputs[0].key.expect("validated output"),
            region.key.map(|k| (k, section)),
            None,
            inline::formula_value,
            std::convert::identity,
          )?;
          self.projection.group(&output);
          nodes.extend(output);
        }
        _ => nodes.push(node),
      }
    }
    Ok(())
  }

  fn inline(
    &mut self,
    owner: Uuid,
    key: NodeKey,
    spec: &Reference,
    site: Site,
  ) -> Result<Display> {
    let result = self.values.reference(owner, key, spec);
    let mut view = Display {
      blocks: Vec::new(),
      inlines: None,
      uses_root: None,
      issue: None,
      document: None,
      title: None,
      anchor: None,
      headings: None,
    };
    let before = self.projection.counter;
    let failure = match result {
      Ok(content) => {
        let source = self.session.sources[&content.document]
          .as_ref()
          .expect("authorized");
        let mut remaining = self.remaining;
        if source.title.len() <= remaining.0 {
          let mut nodes = content.nodes;
          for node in &mut nodes {
            self.projection.assign(
              node,
              Some(content.document),
              Destination::Insertion(site),
              false,
            )?;
          }
          let origin = Origin {
            node_handle: site.key.into(),
            document: content.document,
            title: source.title.clone(),
            anchor: Some(content.anchor.clone()),
          };
          view.document = Some(content.document);
          // A browser can reveal the exact source inside a closed frame.
          // Public provenance keeps the section or table anchor above.
          view.anchor = Some(
            content.range_parent.unwrap_or(content.anchor),
          );
          self.projection.group(&nodes);
          view.inlines = Some(nodes);
          if self.preview && self.active.is_empty() {
            view.title = Some(source.title.clone());
          }
          if remaining.charge(&view)
            && (self.preview || remaining.charge(&origin))
          {
            if !self.preview {
              self.origins.push(origin);
            }
            self.remaining = remaining;
            return Ok(view);
          }
        }
        inline::Failure::Reference(Issue::Limit)
      }
      Err(failure) => failure,
    };
    self.projection.discard_after(before);
    let (issue, body_function) = match failure {
      inline::Failure::Reference(issue) => {
        self.record(site.key, &[Cause::reference(issue)]);
        (issue, false)
      }
      inline::Failure::Formula {
        causes,
        body_function,
      } => {
        self.record(site.key, &causes);
        (causes[0].issue, body_function)
      }
    };
    let mut marker = text(issue.placeholder(body_function));
    self.projection.assign(
      &mut marker,
      None,
      Destination::Insertion(site),
      true,
    )?;
    let key = super::super::external::inline_key(&marker);
    self.projection.inline_groups.insert(key, key);
    Ok(Display {
      inlines: Some(vec![marker]),
      document: None,
      title: None,
      anchor: None,
      issue: Some(issue),
      ..view
    })
  }

  fn children(
    &mut self,
    blocks: &mut Vec<Block>,
    context: &Context<'_>,
    section: Option<NodeKey>,
    nesting: usize,
  ) -> Result<()> {
    for mut block in mem::take(blocks) {
      match block {
        Block::Function(region) => {
          for output in region.outputs {
            blocks.extend(self.output(
              context,
              output.key.expect("validated output"),
              region.key.map(|k| (k, section)),
              Some(nesting),
              |results, key| {
                if let Some(blocks) =
                  results.displayed_blocks(key)
                {
                  Ok(blocks.nodes.clone())
                } else {
                  inline::formula_value(results, key)
                    .map(|nodes| vec![paragraph(nodes)])
                }
              },
              |marker| paragraph(vec![marker]),
            )?);
          }
        }
        Block::Reference { key, spec } => {
          if self
            .purpose()
            .skip(&spec, context.excerpt.is_some())
          {
            continue;
          }
          let site = context.site.unwrap_or_else(|| Site {
            key: key.expect("validated reference"),
            section: section.expect("root is a section"),
          });
          blocks.extend(
            self
              .reference(
                context.owner,
                &spec,
                site,
                context.excerpt,
                nesting + 1,
              )?
              .blocks,
          );
        }
        _ => {
          self.expand(
            &mut block,
            context,
            section,
            nesting + 1,
          )?;
          blocks.push(block);
        }
      }
    }
    Ok(())
  }

  // Count copies as well as first detections, including temporary renders.
  // Reserve a final limit event even after the shared allowance is spent.
  fn record(&mut self, site: NodeKey, causes: &[Cause]) {
    if self.overflow {
      return;
    }
    let count = self.values.remaining_events.min(causes.len());
    self.values.remaining_events -= count;
    self.events.extend(
      causes[..count]
        .iter()
        .map(|&cause| Event { site, cause }),
    );
    if count < causes.len() {
      self.overflow = true;
      self.events.push(Event {
        site,
        cause: Cause::reference(Issue::Limit),
      });
    }
  }

  fn failure(
    &mut self,
    site: Site,
    issue: Issue,
  ) -> Result<Display> {
    self.record(site.key, &[Cause::reference(issue)]);
    let mut placeholder =
      paragraph(vec![text(issue.message())]);
    self.projection.assign(
      &mut placeholder,
      None,
      Destination::Insertion(site),
      true,
    )?;
    Ok(Display {
      inlines: None,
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
    excerpt: Option<snippet::Bounds>,
    nesting: usize,
  ) -> Result<Display> {
    self.values.visits += 1;
    if self.values.visits > MAX_VISITS
      || self.values.depth >= MAX_DEPTH
      || nesting > MAX_NESTING
    {
      return self.failure(site, Issue::Limit);
    }
    self.max_nesting = self.max_nesting.max(nesting);
    let document = destination(owner, spec);
    self.uses_root |= document == self.session.root;
    let Some(read) = self.session.sources.get(&document) else {
      // The reference may be inside a block read only by a formula.
      self.session.request_inline(document);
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
    let top_preview = self.preview && self.active.is_empty();
    let before = self.remaining;
    let origin_start = self.origins.len();
    let failure_start = self.events.len();
    let key_start = self.projection.counter;
    if (!self.preview || top_preview)
      && source.title.len() > before.0
    {
      return self.failure(site, Issue::Limit);
    }
    let mut display = Display {
      inlines: None,
      uses_root: self.uses_root.then_some(true),
      document: Some(document),
      title: top_preview.then(|| source.title.clone()),
      anchor: selection.anchor.clone(),
      blocks: Vec::new(),
      issue: None,
      headings: None,
    };
    if !self.preview {
      let origin = Origin {
        node_handle: site.key.into(),
        document,
        title: source.title.clone(),
        anchor: selection.anchor.clone(),
      };
      if !self.remaining.charge(&origin) {
        return self.failure(site, Issue::Limit);
      }
      self.origins.push(origin);
    }
    self.active.push(selection.blocks);
    self.values.depth += 1;
    let result = match spec {
      Reference::Index { .. } => self.index(
        document,
        source,
        site,
        &mut display,
        top_preview,
      )?,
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
        selection.selected(),
        document,
        site,
        excerpt,
        nesting,
      )?,
    };
    self.active.pop();
    self.values.depth -= 1;
    let issue = match result {
      Ok(blocks) if !blocks.is_empty() => {
        display.blocks = blocks;
        display.uses_root = self.uses_root.then_some(true);
        // A failed list leaves a nonempty placeholder. For a single
        // exported result this is a failed preview, just as for an
        // inline import. Larger selections can still show valid siblings.
        if top_preview
          && matches!(
            selection.subset.as_deref(),
            Some(Block::Function(_))
          )
        {
          display.issue = self.events[failure_start..]
            .iter()
            .find(|e| e.cause.formula.is_some())
            .map(|e| e.cause.issue);
        }
        // The parent consumes its children's blocks, never their Display
        // envelopes. Settle the complete insertion against the starting
        // balance, replacing all provisional charges for nested branches.
        // Indexes already paid their cached, keyed cost. Excerpt input
        // only counts against the temporary copy limit.
        if is_index || excerpt.is_some() {
          return Ok(display);
        }
        let mut left = before;
        let fits = if top_preview {
          left.charge(&display)
        } else {
          self.origins[origin_start..]
            .iter()
            .all(|origin| left.charge(origin))
            && left.charge(&display.blocks)
        };
        if fits {
          self.remaining = left;
          return Ok(display);
        }
        Issue::Limit
      }
      Ok(_) => Issue::Empty,
      Err(issue) => issue,
    };
    self.remaining = before;
    self.origins.truncate(origin_start);
    self.projection.discard_after(key_start);
    self.failure(site, issue)
  }

  pub(super) fn copy(
    &mut self,
    selection: &[Block],
    owner: Uuid,
    site: Site,
    excerpt: Option<snippet::Bounds>,
    nesting: usize,
  ) -> Result<Result<Vec<Block>, Issue>> {
    // Do not allocate a whole oversized range just to reject it later.
    // In an excerpt the range can be much larger than its clipped text.
    let limit = if excerpt.is_some() {
      MAX_BYTES
    } else {
      self.remaining.0
    };
    let Some(bytes) =
      Budget(limit.min(self.values.block_copies.0))
        .size(selection)
    else {
      return Ok(Err(Issue::Limit));
    };
    self.values.block_copies.0 -= bytes;
    let mut blocks = selection.to_vec();
    if let Some(bounds) = excerpt {
      self.expand_excerpt(
        &mut blocks,
        owner,
        site,
        bounds,
        nesting,
      )?;
    } else {
      let context =
        self.prepare(&mut blocks, owner, Some(site))?;
      self.children(&mut blocks, &context, None, nesting)?;
    }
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
      hide,
    )
  }

  fn index(
    &mut self,
    document: Uuid,
    source: &Snapshot,
    site: Site,
    display: &mut Display,
    top_preview: bool,
  ) -> Result<Result<Vec<Block>, Issue>> {
    // Share the authored outline across direct previews and nested lists.
    // Their serialized shapes differ, but every generated key has the
    // same encoded width, so each shape needs measuring only once.
    let limit =
      self.remaining.0.min(self.values.block_copies.0);
    // A nested branch's remaining output can be restored if its parent
    // fails. Only cache a rejected outline against a permanent limit.
    let ceiling = if self.active.len() == 1 {
      limit
    } else {
      MAX_BYTES.min(self.values.block_copies.0)
    };
    let cached =
      self.indexes.entry(document).or_insert_with(|| {
        Contents::read(document, source, ceiling)
      });
    let index = match cached {
      Ok(index) => index,
      Err(issue) => return Ok(Err(*issue)),
    };
    let cost = if top_preview {
      &mut index.preview_bytes
    } else {
      &mut index.block_bytes
    };
    if index.headings.len() > limit / 128
      || cost.is_some_and(|bytes| bytes > limit)
    {
      return Ok(Err(Issue::Limit));
    }
    let mut list = outline_list(&index.headings, &mut 0, 1);
    self.projection.assign(
      &mut list,
      None,
      Destination::Insertion(site),
      true,
    )?;
    display.blocks.push(list);
    if top_preview {
      display.headings = Some(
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
    let bytes = *cost.get_or_insert_with(|| {
      let budget = Budget(MAX_BYTES);
      if top_preview {
        budget.size(display)
      } else {
        budget.size(&display.blocks)
      }
      .unwrap_or(usize::MAX)
    });
    if bytes > limit {
      return Ok(Err(Issue::Limit));
    }
    self.values.block_copies.0 -= bytes;
    self.remaining.0 -= bytes;
    Ok(Ok(mem::take(&mut display.blocks)))
  }
}

struct Contents {
  headings: Vec<external::HeadingEntry>,
  block_bytes: Option<usize>,
  preview_bytes: Option<usize>,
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
      block_bytes: None,
      preview_bytes: None,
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
