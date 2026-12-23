//! Resolve a value in its original document. This is also the input path for
//! ordinary cells read by a formula. No host I/O is performed by the evaluator.
use super::super::{
  Cell,
  formula::{self, Evaluation},
  grid_target, range_target, target,
};
use super::*;

pub(super) struct Content {
  pub nodes: Vec<Inline>,
  pub document: Uuid,
  pub anchor: String,
  pub range_parent: Option<String>,
}

// A partial reading must spend its formula budget only on selected roots
// and their dependencies. Whole-document reads without linked inputs can
// share a lazy evaluation of the complete source.
pub(super) struct Batch<'a> {
  pub(super) source: &'a Snapshot,
  pub(super) linked: Option<FormulaResults>,
}

impl Batch<'_> {
  pub fn results(&self) -> &FormulaResults {
    self
      .linked
      .as_ref()
      .unwrap_or_else(|| self.source.formulas())
  }
}

pub(super) enum Failure {
  Reference(Issue),
  Formula {
    causes: Arc<[Cause]>,
    body_function: bool,
  },
}

impl From<Issue> for Failure {
  fn from(issue: Issue) -> Self {
    Self::Reference(issue)
  }
}

pub(super) struct Values<'a> {
  session: &'a Resolver,
  // Track authored keys for cycles. Depth counts each traversed reference
  // once, including ordinary block references that do not have a path entry.
  path: Vec<(Uuid, NodeKey)>,
  pub visits: usize,
  pub depth: usize,
  pub uses_root: bool,
  copies: Budget,
  pub block_copies: Budget,
  pub images: HashMap<NodeKey, (Uuid, NodeKey)>,
  serial: u64,
  reserved: Option<HashSet<NodeKey>>,
  pub remaining_events: usize,
}

pub(super) struct Inputs<'a, 'b> {
  pub(super) values: &'b mut Values<'a>,
  pub(super) owner: Uuid,
  pub(super) excerpt: Option<snippet::Bounds>,
}

impl Inputs<'_, '_> {
  fn failure(
    &self,
    error: Failure,
    binding: Option<NodeKey>,
  ) -> formula::Failure {
    match error {
      // A direct external selection that could not be read ends at the
      // authorized formula that configured it, even through result().
      Failure::Reference(issue) => match binding {
        Some(key) => {
          formula::ErrorKind::Input(Arc::new([Cause::formula(
            self.owner,
            key,
            issue,
            issue.message(),
          )]))
        }
        None => formula::ErrorKind::Reference(issue),
      },
      Failure::Formula { causes, .. } => {
        // A back edge through this table has no unique failing expression.
        // Keep each reader of the cyclic cell as a separate repair site.
        if let [cause] = causes.as_ref()
          && cause.issue == Issue::Cycle
          && cause
            .formula
            .is_some_and(|(doc, _)| doc == self.owner)
        {
          formula::ErrorKind::Reference(Issue::Cycle)
        } else {
          formula::ErrorKind::Input(causes)
        }
      }
    }
    .into()
  }
}

impl formula::Input for Inputs<'_, '_> {
  fn expand(
    &mut self,
    _: NodeKey,
    nodes: &[Inline],
  ) -> formula::Check<Vec<Inline>> {
    self
      .values
      .expand(self.owner, nodes)
      .map_err(|e| self.failure(e, None))
  }

  fn selected(
    &mut self,
    key: NodeKey,
    spec: &Reference,
    blocks: bool,
  ) -> formula::Check<formula::Content> {
    let binding = (destination(self.owner, spec) != self.owner)
      .then_some(key);
    if !blocks {
      return self
        .values
        .reference(self.owner, key, spec)
        .map(|content| formula::Content::Inline(content.nodes))
        .map_err(|e| self.failure(e, binding));
    }
    // A block may contain other functions (including a path back to this one).
    // Keep the same visit, dependency and copy budgets across those boundaries.
    if self.values.path.contains(&(self.owner, key)) {
      return Err(self.failure(Issue::Cycle.into(), binding));
    }
    if self.values.depth >= MAX_DEPTH {
      return Err(self.failure(Issue::Limit.into(), binding));
    }
    self.values.path.push((self.owner, key));
    let result = project::Render::selected(
      self.values.session,
      self.values,
      self.owner,
      key,
      spec,
      self.excerpt,
    );
    self.values.path.pop();
    result
      .map(formula::Content::Blocks)
      .map_err(|e| self.failure(e, binding))
  }
}

impl<'a> Values<'a> {
  pub fn new(session: &'a Resolver) -> Self {
    Self {
      session,
      path: Vec::new(),
      visits: 0,
      depth: 0,
      uses_root: false,
      copies: Budget(MAX_BYTES * 2),
      block_copies: Budget(MAX_BYTES * 2),
      images: HashMap::new(),
      serial: u64::MAX,
      reserved: None,
      remaining_events: MAX_BYTES
        / std::mem::size_of::<Event>(),
    }
  }

  fn source(&self, id: Uuid) -> Result<&'a Snapshot, Issue> {
    match self.session.sources.get(&id) {
      Some(Ok(source)) => Ok(source),
      Some(Err(issue)) => Err(*issue),
      None => {
        self.session.request_inline(id);
        Err(Issue::Limit)
      }
    }
  }

  pub(super) fn override_for(
    &self,
    _id: Uuid,
  ) -> Option<(NodeKey, &'a str)> {
    #[cfg(any(target_arch = "wasm32", test))]
    if _id == self.session.root
      && let Some(Some((key, text))) = &self.session.calculation
    {
      return Some((*key, text.as_str()));
    }
    None
  }

  pub fn evaluate(
    &mut self,
    id: Uuid,
    preview: Option<(NodeKey, &str)>,
    wanted: Option<&HashSet<NodeKey>>,
  ) -> Result<Evaluation, Issue> {
    let doc = self.source(id)?.document()?;
    Ok(doc.0.evaluate_with(
      preview.or_else(|| self.override_for(id)),
      wanted,
      &mut Inputs {
        values: self,
        owner: id,
        excerpt: None,
      },
    ))
  }

  pub fn batch(
    &mut self,
    id: Uuid,
    wanted: &HashSet<NodeKey>,
  ) -> Result<Batch<'a>, Issue> {
    let source = self.source(id)?;
    let linked = if !wanted.is_empty()
      && (self.session.fragment.is_some()
        || source.has_inputs()
        || self.override_for(id).is_some())
    {
      Some(self.evaluate(id, None, Some(wanted))?.results)
    } else {
      None
    };
    Ok(Batch { source, linked })
  }

  fn formula(
    &mut self,
    id: Uuid,
    key: NodeKey,
    results: &FormulaResults,
    body_function: bool,
  ) -> Result<Vec<Inline>, Failure> {
    let mut nodes =
      formula_value(results, key).map_err(|issue| {
        Failure::Formula {
          causes: results.causes(id, key, false, issue),
          body_function,
        }
      })?;
    if !self.copies.charge(&nodes) {
      return Err(Issue::Limit.into());
    }
    // Both local and already marked remote images can occur in a result.
    self.annotate(id, &mut nodes);
    Ok(nodes)
  }

  // An image that travels through .inner() must still resolve to its
  // original document and node. The transient ids never enter SSDF.
  fn annotate(&mut self, id: Uuid, nodes: &mut [Inline]) {
    for node in nodes {
      if let Inline::Image(image) = node
        && let Some(key) = image.key
        && !self.images.contains_key(&key)
      {
        image.key = Some(self.image_marker(id, key));
      }
    }
  }

  pub(super) fn image_marker(
    &mut self,
    id: Uuid,
    key: NodeKey,
  ) -> NodeKey {
    if self.images.contains_key(&key) {
      return key;
    }
    let reserved = self.reserved.get_or_insert_with(|| {
      let mut handles = HashSet::new();
      for source in self
        .session
        .sources
        .values()
        .filter_map(|s| s.as_ref().ok())
      {
        if let Ok(doc) = source.document() {
          doc.reserve_image_handles(&mut handles);
        }
      }
      handles
    });
    let marker = loop {
      let marker = NodeKey(self.serial.to_be_bytes());
      self.serial -= 1;
      if !reserved.contains(&marker) {
        break marker;
      }
    };
    self.images.insert(marker, (id, key));
    marker
  }

  fn expand(
    &mut self,
    id: Uuid,
    nodes: &[Inline],
  ) -> Result<Vec<Inline>, Failure> {
    if !self.copies.charge(nodes) {
      return Err(Issue::Limit.into());
    }
    // Only a selected paragraph range can contain body functions.
    // Evaluate its outputs together, without reading unselected siblings.
    let wanted = nodes
      .iter()
      .filter_map(|node| match node {
        Inline::Function(region) => region.outputs[0].key,
        _ => None,
      })
      .collect();
    let batch = self.batch(id, &wanted)?;
    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
      if let Inline::Reference {
        key: Some(key),
        spec,
      } = node
      {
        let result = self.reference(id, *key, spec)?;
        out.extend(result.nodes);
      } else if let Inline::Function(region) = node {
        let key =
          region.outputs[0].key.expect("validated output");
        out.extend(self.formula(
          id,
          key,
          batch.results(),
          true,
        )?);
      } else {
        let mut node = node.clone();
        self.annotate(id, std::slice::from_mut(&mut node));
        out.push(node);
      }
    }
    Ok(out)
  }

  pub fn reference(
    &mut self,
    owner: Uuid,
    key: NodeKey,
    spec: &Reference,
  ) -> Result<Content, Failure> {
    if self.path.contains(&(owner, key)) {
      return Err(Issue::Cycle.into());
    }
    self.visits += 1;
    if self.visits > MAX_VISITS || self.depth >= MAX_DEPTH {
      return Err(Issue::Limit.into());
    }
    self.path.push((owner, key));
    self.depth += 1;
    let result = self.resolve(owner, spec);
    self.depth -= 1;
    self.path.pop();
    result
  }

  fn resolve(
    &mut self,
    owner: Uuid,
    spec: &Reference,
  ) -> Result<Content, Failure> {
    let document = destination(owner, spec);
    self.uses_root |= document == self.session.root;
    let doc =
      self.source(document)?.document().map_err(|_| {
        if matches!(spec, Reference::Import { .. }) {
          Issue::MissingExport
        } else {
          Issue::MissingTarget
        }
      })?;
    let (target, basis) = match spec {
      Reference::Import { export_id, .. } => (
        doc
          .export_target(export_id)
          .ok_or(Issue::MissingExport)?,
        None,
      ),
      Reference::Retrieve { target, basis, .. } => {
        (target, basis.as_ref())
      }
      _ => return Err(Issue::Incompatible.into()),
    };
    let (nodes, anchor) = match target {
      Target::Result { .. } => {
        let selected = target::result(&doc.0.root, target)
          .ok_or(Issue::MissingTarget)?;
        if selected.output.kind
          == super::super::body_function::OutputKind::Blocks
        {
          return Err(Issue::Incompatible.into());
        }
        let key =
          selected.output.key.expect("validated output");
        let batch =
          self.batch(document, &HashSet::from([key]))?;
        (
          self.formula(document, key, batch.results(), true)?,
          selected.anchor.into(),
        )
      }
      Target::Range { .. } => {
        if let Some(expected) = basis
          && doc.range_basis(document, target).as_ref()
            != Some(expected)
        {
          return Err(Issue::Reselect.into());
        }
        let (nodes, anchor) =
          range_target::select(&doc.0.root, target)
            .ok_or(Issue::Reselect)?;
        (self.expand(document, &nodes)?, anchor.into())
      }
      Target::Cell { table, .. } => {
        let blocks = target::table(&doc.0.root, table)
          .ok_or(Issue::MissingTarget)?;
        let cell = grid_target::cell(&blocks[0], target)
          .ok_or(Issue::MissingTarget)?;
        let nodes = match cell {
          Cell::Inline { children, key, .. }
            if !self
              .override_for(document)
              .is_some_and(|(k, _)| Some(k) == *key) =>
          {
            self.expand(document, children)?
          }
          Cell::Function { key: Some(key), .. }
          | Cell::Inline { key: Some(key), .. } => {
            let batch =
              self.batch(document, &HashSet::from([*key]))?;
            self.formula(
              document,
              *key,
              batch.results(),
              false,
            )?
          }
          _ => return Err(Issue::MissingTarget.into()),
        };
        (nodes, table.clone())
      }
      _ => return Err(Issue::Incompatible.into()),
    };
    Ok(Content {
      nodes,
      document,
      anchor,
      // The legacy reader can omit keys other than sections and tables.
      range_parent: match target {
        Target::Range { parent, .. }
          if doc.schema_version() >= 11 =>
        {
          Some(parent.clone())
        }
        _ => None,
      },
    })
  }
}

pub(super) fn formula_value(
  values: &FormulaResults,
  key: NodeKey,
) -> Result<Vec<Inline>, Issue> {
  values
    .displayed(key)
    .ok_or_else(|| values.error_issue(key))
}
