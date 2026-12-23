//! Request-local SSDF expansion. The host supplies authorized snapshots in
//! batches. This module never reads a store, follows URLs or writes a document.
use super::{
  Block, Document, Inline, ListItem, NodeKey, SearchText,
  external::{Focus, Fragment},
  reference::{Mode, Reference, Target},
  target::locate_target,
};
use crate::{
  FormulaResults,
  external::{self, Annotated, AnnotatedOptions},
};
use anyhow::{Result, ensure};
use serde::Serialize;
use serde_json::Value;
#[cfg(any(target_arch = "wasm32", test))]
use std::collections::BTreeMap;
use std::{
  collections::{BTreeSet, HashMap, HashSet, VecDeque},
  io,
  sync::{Arc, OnceLock},
};
use uuid::Uuid;

mod inline;
#[cfg(any(target_arch = "wasm32", test))]
mod placement;
mod project;
mod snippet;
#[cfg(test)]
mod tests;

pub const MAX_DOCUMENTS: usize = 32;
pub const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_DEPTH: usize = 16;
const MAX_NESTING: usize = 48;
const MAX_VISITS: usize = 4096;

/// Select the output before discovering dependencies. An unused branch
/// must not consume the caller's read budget or contribute diagnostics.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
  #[default]
  Full,
  Search,
  Annotated {
    expand_collapses: bool,
  },
}

impl Purpose {
  fn omit_collapses(self) -> bool {
    matches!(
      self,
      Self::Annotated {
        expand_collapses: false
      }
    )
  }

  fn skip(self, spec: &Reference, excerpt: bool) -> bool {
    match spec {
      Reference::Index { .. } => {
        excerpt || self == Self::Search
      }
      Reference::Snippet(_) => excerpt,
      _ => false,
    }
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Issue {
  Unavailable,
  MissingExport,
  MissingTarget,
  Cycle,
  Limit,
  Empty,
  Formula,
  Incompatible,
  Reselect,
}

impl Issue {
  fn placeholder(self, body_function: bool) -> &'static str {
    if self == Self::Formula && body_function {
      "本文関数を計算できません"
    } else {
      self.message()
    }
  }

  pub fn message(self) -> &'static str {
    match self {
      Self::Unavailable => "参照先を利用できません",
      Self::MissingExport => "輸出が見つかりません",
      Self::MissingTarget => "参照範囲が見つかりません",
      Self::Cycle => "参照が循環しています",
      Self::Limit => "参照の展開上限を超えました",
      Self::Empty => "表示する内容がありません",
      Self::Formula => "セルを計算できません",
      Self::Incompatible => "参照の種類が挿入先と一致しません",
      Self::Reselect => "範囲を再選択してください",
    }
  }
}

/// None for the body means the document is visible but has no saved body.
/// Use `provide(key, None)` for every other unavailable source.
#[derive(Clone)]
pub struct Source {
  pub title: String,
  pub body: Option<Arc<Document>>,
}

struct Snapshot {
  title: String,
  body: Option<Arc<Document>>,
  values: OnceLock<FormulaResults>,
  inputs: OnceLock<bool>,
}

impl From<Source> for Snapshot {
  fn from(source: Source) -> Self {
    Self {
      title: source.title,
      body: source.body,
      values: OnceLock::new(),
      inputs: OnceLock::new(),
    }
  }
}

impl Snapshot {
  fn document(&self) -> Result<&Document, Issue> {
    self.body.as_deref().ok_or(Issue::Empty)
  }

  fn has_inputs(&self) -> bool {
    *self.inputs.get_or_init(|| {
      self.body.as_deref().is_some_and(|doc| {
        doc.schema_version() >= 13
          && contains_inputs(&doc.0.root)
      })
    })
  }

  fn formulas(&self) -> &FormulaResults {
    self.values.get_or_init(|| {
      self
        .body
        .as_ref()
        .expect("nonempty source")
        .evaluate_functions()
    })
  }
}

fn has_inline(block: &Block) -> bool {
  let dynamic = |node: &Inline| {
    matches!(
      node,
      Inline::Reference { .. } | Inline::Function(_)
    )
  };
  match block {
    Block::Paragraph { children, .. } => {
      children.iter().any(dynamic)
    }
    Block::Table { body, .. } => body.inlines().any(dynamic),
    _ => false,
  }
}

fn contains_inputs(block: &Block) -> bool {
  match block {
    Block::Table { body, .. } => has_inline(block) || body.cells().any(|cell| {
      matches!(cell, super::Cell::Function { formula, .. } if formula.input.is_some())
    }),
    Block::Function(region) => region.outputs.iter().any(|o| o.formula.input.is_some()),
    Block::Paragraph { children, .. } => children.iter().any(|node| {
      matches!(node, Inline::Function(region) if region.outputs[0].formula.input.is_some())
    }),
    Block::Section { children, .. }
    | Block::Collapse { children, .. }
    | Block::Box { children, .. }
    | Block::Quote { children, .. } => {
      children.iter().any(contains_inputs)
    }
    Block::List { children, .. } => children.iter().any(
      |ListItem::ListItem { children, .. }| {
        children.iter().any(contains_inputs)
      },
    ),
    _ => false,
  }
}

type Sources = HashMap<Uuid, Result<Snapshot, Issue>>;

/// The root owns the insertion. Readable origins can be nested.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Origin {
  pub node_handle: String,
  pub document: Uuid,
  pub title: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub anchor: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Diagnostic {
  pub node_handle: String,
  pub issue: Issue,
}

/// Location of a failed expression in an authorized snapshot. The public
/// document and search formats continue to expose only the insertion issue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormulaFailure {
  pub node_handle: String,
  pub document: Uuid,
  /// Authored function cell key or individual body output key.
  pub cell: String,
  pub issue: Issue,
  pub message: &'static str,
}

// Internal causes only name expressions in readable snapshots. A broken
// ordinary reference never carries the ID of its unavailable destination.
#[derive(Debug, Clone, Copy)]
pub(super) struct Cause {
  pub issue: Issue,
  pub message: &'static str,
  formula: Option<(Uuid, NodeKey)>,
}

impl Cause {
  fn reference(issue: Issue) -> Self {
    Self {
      issue,
      message: issue.message(),
      formula: None,
    }
  }

  pub(super) fn formula(
    document: Uuid,
    key: NodeKey,
    issue: Issue,
    message: &'static str,
  ) -> Self {
    Self {
      issue,
      message,
      formula: Some((document, key)),
    }
  }
}

#[derive(Clone, Copy)]
struct Event {
  site: NodeKey,
  cause: Cause,
}

/// One detected failure, before adjacent public diagnostics are compressed.
/// Only formula failures have a candidate editing destination.
pub struct FailureEvent {
  pub node_handle: String,
  pub issue: Issue,
  pub message: &'static str,
  pub formula: Option<(Uuid, String)>,
}

/// Display only. The generated body cannot be passed to a write or cached as SSDF.
pub struct Resolved {
  root: Uuid,
  display: Document,
  focus: Focus,
  projection: project::Projection,
  pub sources: Vec<Origin>,
  pub diagnostics: Vec<Diagnostic>,
  pub formula_failures: Vec<FormulaFailure>,
  events: Vec<Event>,
}

impl Resolved {
  pub fn markdown(&self, metadata: &Value) -> Result<String> {
    self.render(metadata, "markdown")
  }

  /// Render a display projection as Markdown, standalone HTML or plain text.
  /// Metadata belongs only to whole-document exports.
  pub fn render(
    &self,
    metadata: &Value,
    format: &str,
  ) -> Result<String> {
    super::external::resolved(
      metadata,
      &self.display,
      self.focus,
      format,
    )
  }

  pub fn annotated(
    &self,
    options: AnnotatedOptions,
  ) -> Result<Annotated> {
    super::external::resolved_annotated(
      &self.display,
      self.focus,
      options,
    )
  }

  /// Resolve an image insertion in annotated output to its real source.
  /// The caller must authorize a link against that document and revision.
  pub fn image_origin(
    &self,
    node_handle: &str,
  ) -> Option<(Uuid, String)> {
    self.projection.origin(self.root, node_handle)
  }

  pub fn searchable_nodes(&self) -> Vec<SearchText> {
    super::node_search::with_groups(
      &self.display,
      &self.projection.inline_groups,
    )
    .into_iter()
    .filter_map(|node| self.projection.search(node))
    .collect()
  }

  pub fn failures(
    &self,
  ) -> impl Iterator<Item = FailureEvent> + '_ {
    self.events.iter().map(|event| FailureEvent {
      node_handle: event.site.into(),
      issue: event.cause.issue,
      message: event.cause.message,
      formula: event
        .cause
        .formula
        .map(|(doc, key)| (doc, key.into())),
    })
  }

  pub fn limited(&self) -> bool {
    self
      .events
      .iter()
      .any(|e| e.cause.issue == Issue::Limit)
  }
}

/// A preview can refer to an insertion that is not in the draft yet.
#[cfg(any(target_arch = "wasm32", test))]
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Preview {
  #[serde(rename = "type")]
  kind: String,
  key: NodeKey,
  #[serde(rename = "ref")]
  spec: Reference,
}

struct Request {
  document: Uuid,
  // Only block insertions can lead to structural dependencies.
  // Inline targets are followed by Values when their contents are read.
  block: Option<Reference>,
  depth: usize,
  // Remaining lines at the start of an excerpt leaf.
  lines: Option<usize>,
}

#[derive(Default)]
struct Discovery {
  purpose: Purpose,
  queue: VecDeque<Request>,
  seen: HashSet<(Uuid, NodeKey, bool)>,
}

impl Discovery {
  fn schedule(
    &mut self,
    owner: Uuid,
    key: NodeKey,
    spec: &Reference,
    inline: bool,
    depth: usize,
    lines: Option<usize>,
  ) {
    if depth > MAX_DEPTH
      || self.seen.len() >= MAX_VISITS
      || self.purpose.skip(spec, lines.is_some())
      || !self.seen.insert((owner, key, lines.is_some()))
    {
      return;
    }
    self.queue.push_back(Request {
      document: destination(owner, spec),
      block: (!inline).then(|| spec.clone()),
      depth,
      lines,
    });
  }

  fn scan(
    &mut self,
    owner: Uuid,
    block: &Block,
    depth: usize,
    lines: Option<usize>,
  ) {
    match block {
      Block::Collapse { .. }
        if self.purpose.omit_collapses() => {}
      Block::Reference {
        key: Some(key),
        spec,
      } => {
        self.schedule(owner, *key, spec, false, depth, lines);
      }
      Block::Paragraph { children, .. } => {
        for node in children {
          self.scan_inline(owner, node, depth, lines);
        }
      }
      Block::Table { header, body } => {
        let window = snippet::Window::new(header, lines);
        for cell in window.cells(body) {
          if let super::Cell::Inline { children, .. } = cell {
            for node in children {
              self.scan_inline(owner, node, depth, lines);
            }
          }
        }
      }
      Block::Section { children, .. }
      | Block::Quote { children, .. }
      | Block::Collapse { children, .. }
      | Block::Box { children, .. } => {
        for child in children {
          self.scan(owner, child, depth, lines);
        }
      }
      Block::List { children, .. } => {
        for ListItem::ListItem { children, .. } in children {
          for child in children {
            self.scan(owner, child, depth, lines);
          }
        }
      }
      _ => {}
    }
  }

  fn scan_inline(
    &mut self,
    owner: Uuid,
    node: &Inline,
    depth: usize,
    lines: Option<usize>,
  ) {
    if let Inline::Reference {
      key: Some(key),
      spec,
    } = node
    {
      self.schedule(owner, *key, spec, true, depth, lines);
    }
  }

  fn follow(&mut self, edge: &Request, source: &Snapshot) {
    if edge.depth >= MAX_DEPTH {
      return;
    }
    let Some(spec) = &edge.block else {
      return;
    };
    let Ok(selection) = select(source, spec) else {
      return;
    };
    match spec {
      Reference::Index { .. } => {}
      Reference::Snippet(opts) => {
        snippet::dependencies(
          selection.selected(),
          opts,
          &source.title,
          self.purpose,
          |block, lines| {
            self.scan(
              edge.document,
              block,
              edge.depth + 1,
              Some(lines),
            );
          },
        );
      }
      _ if !selection.heading_only => {
        for block in selection.selected() {
          self.scan(
            edge.document,
            block,
            edge.depth + 1,
            edge.lines,
          );
        }
      }
      _ => {}
    }
  }
}

fn destination(owner: Uuid, spec: &Reference) -> Uuid {
  spec
    .document()
    .map(|s| Uuid::parse_str(s).expect("validated reference"))
    .unwrap_or(owner)
}

struct Selection<'a> {
  blocks: &'a [Block],
  subset: Option<Box<Block>>,
  anchor: Option<String>,
  heading_only: bool,
}

impl Selection<'_> {
  fn selected(&self) -> &[Block] {
    self
      .subset
      .as_deref()
      .map(std::slice::from_ref)
      .unwrap_or(self.blocks)
  }
}

fn output_block(
  region: &super::FunctionRegion,
  output: &super::body_function::FunctionOutput,
) -> Block {
  Block::Function(super::FunctionRegion {
    key: region.key,
    name: None,
    outputs: vec![output.clone()],
  })
}

fn select<'a>(
  source: &'a Snapshot,
  spec: &Reference,
) -> Result<Selection<'a>, Issue> {
  let doc = source.document().map_err(|_| match spec {
    Reference::Import { .. } => Issue::MissingExport,
    Reference::Retrieve { .. } => Issue::MissingTarget,
    _ => Issue::Empty,
  })?;
  let target = match spec {
    Reference::Import { export_id, .. } => Some(
      doc
        .export_target(export_id)
        .ok_or(Issue::MissingExport)?,
    ),
    Reference::Retrieve { target, .. } => Some(target),
    Reference::Snippet(opts) => opts.target.as_ref(),
    Reference::Index { .. } => None,
  };
  let root = &doc.0.root;
  let mut subset = None;
  let (blocks, anchor) = match target {
    Some(t @ Target::Result { .. }) => {
      let selected = super::target::result(root, t)
        .ok_or(Issue::MissingTarget)?;
      if selected.output.kind
        != super::body_function::OutputKind::Blocks
      {
        return Err(Issue::Incompatible);
      }
      subset = Some(Box::new(output_block(
        selected.region,
        selected.output,
      )));
      (selected.block, Some(selected.anchor.into()))
    }
    Some(t) if t.inline() => return Err(Issue::Incompatible),
    Some(
      t @ (Target::Row { table, .. }
      | Target::Rect { table, .. }),
    ) => {
      let blocks = super::target::table(root, table)
        .ok_or(Issue::MissingTarget)?;
      subset = Some(Box::new(
        super::grid_target::select(&blocks[0], t)
          .ok_or(Issue::Reselect)?,
      ));
      (blocks, Some(table.clone()))
    }
    Some(target) => {
      let (blocks, anchor) = locate_target(root, target)
        .ok_or(Issue::MissingTarget)?;
      (blocks, Some(anchor.into()))
    }
    None => (std::slice::from_ref(root), None),
  };
  // A sections snippet with a heading target still visits that section's
  // body. Only a headings snippet is non-recursive, with or without a target.
  let heading_only = match spec {
    Reference::Snippet(opts) => {
      opts.mode == Some(Mode::Headings)
    }
    _ => matches!(target, Some(Target::Heading { .. })),
  };
  Ok(Selection {
    blocks,
    subset,
    anchor,
    heading_only,
  })
}

/// Use one resolver per root, request and access scope. Always recheck the
/// collected source versions and permissions before returning the result.
pub struct Resolver {
  root: Uuid,
  fragment: Option<Box<Fragment>>,
  sources: Sources,
  bytes: Budget,
  discovery: Discovery,
  pending: BTreeSet<Uuid>,
  late: std::cell::RefCell<BTreeSet<Uuid>>,
  ready: Option<Result<Resolved>>,
  #[cfg(any(target_arch = "wasm32", test))]
  preview_ready: Option<Result<BTreeMap<String, Display>>>,
  #[cfg(any(target_arch = "wasm32", test))]
  calculation: Option<Option<(NodeKey, String)>>,
  #[cfg(any(target_arch = "wasm32", test))]
  calculated: Option<Result<super::formula::Evaluation>>,
  #[cfg(any(target_arch = "wasm32", test))]
  previews: Vec<Preview>,
  #[cfg(any(target_arch = "wasm32", test))]
  placements: placement::Placements,
}

impl Resolver {
  pub fn new(
    key: Uuid,
    title: String,
    body: Arc<Document>,
  ) -> Self {
    Self::for_output(key, title, body, Purpose::Full)
  }

  pub fn for_output(
    key: Uuid,
    title: String,
    body: Arc<Document>,
    purpose: Purpose,
  ) -> Self {
    let mut discovery = Discovery {
      purpose,
      ..Discovery::default()
    };
    discovery.scan(key, &body.0.root, 1, None);
    Self::start(key, title, body, discovery)
  }

  /// Select in the original manuscript, before resolving any insertion.
  /// Keep the complete snapshot for table coordinates, results and local
  /// references even when their definitions lie outside the display copy.
  pub fn for_selection(
    key: Uuid,
    title: String,
    body: Arc<Document>,
    purpose: Purpose,
    selection: external::Selection<'_>,
  ) -> Result<Option<Self>> {
    if matches!(selection, external::Selection::Document) {
      return Ok(Some(Self::for_output(
        key, title, body, purpose,
      )));
    }
    let Some(mut fragment) = Fragment::select(&body, selection)
    else {
      return Ok(None);
    };
    let mut discovery = Discovery {
      purpose,
      ..Discovery::default()
    };
    for block in fragment.focus.inputs(&mut fragment.root) {
      discovery.scan(key, block, 1, None);
    }
    let mut session = Self::start(key, title, body, discovery);
    session.fragment = Some(Box::new(fragment));
    Ok(Some(session))
  }

  fn start(
    key: Uuid,
    title: String,
    body: Arc<Document>,
    discovery: Discovery,
  ) -> Self {
    let source = Source {
      title,
      body: Some(body),
    };
    Self {
      root: key,
      fragment: None,
      sources: HashMap::from([(key, Ok(source.into()))]),
      discovery,
      bytes: Budget(MAX_BYTES),
      pending: BTreeSet::new(),
      late: Default::default(),
      ready: None,
      #[cfg(any(target_arch = "wasm32", test))]
      preview_ready: None,
      #[cfg(any(target_arch = "wasm32", test))]
      calculation: None,
      #[cfg(any(target_arch = "wasm32", test))]
      calculated: None,
      #[cfg(any(target_arch = "wasm32", test))]
      previews: Vec::new(),
      #[cfg(any(target_arch = "wasm32", test))]
      placements: placement::Placements::default(),
    }
  }

  #[cfg(any(target_arch = "wasm32", test))]
  pub(crate) fn preview(
    key: Uuid,
    body: super::Body,
    refs: Vec<Preview>,
  ) -> Result<Self> {
    ensure!(refs.len() <= 512, "too many reference previews");
    let mut discovery = Discovery::default();
    let mut keys = HashSet::new();
    for node in &refs {
      ensure!(
        matches!(
          node.kind.as_str(),
          "block_reference" | "inline_reference"
        ) && keys.insert(node.key),
        "invalid reference preview"
      );
      node.spec.validate()?;
      discovery.schedule(
        key,
        node.key,
        &node.spec,
        node.kind == "inline_reference",
        1,
        None,
      );
    }
    let Block::Section { heading, .. } = &body.root else {
      unreachable!()
    };
    let placements = placement::Placements::new(&body.root);
    let mut session = Self::start(
      key,
      heading.title.clone(),
      Arc::new(Document(body)),
      discovery,
    );
    session.previews = refs;
    session.placements = placements;
    Ok(session)
  }

  #[cfg(any(target_arch = "wasm32", test))]
  pub(crate) fn calculation(
    key: Uuid,
    body: super::Body,
    preview: Option<(String, String)>,
  ) -> Result<Self> {
    let mut session = Self::preview(key, body, vec![])?;
    session.calculation = Some(
      preview
        .map(|(key, text)| {
          NodeKey::try_from(key).map(|key| (key, text))
        })
        .transpose()?,
    );
    Ok(session)
  }

  // A selected formula can read a cell beyond the selected table or range.
  // First discover structural references as before. Then ask for any extra
  // sources needed by actual reads (including conditional expressions).
  fn request_inline(&self, key: Uuid) {
    let mut late = self.late.borrow_mut();
    if self.sources.len() + late.len() <= MAX_DOCUMENTS
      && self.bytes.0 > 0
    {
      late.insert(key);
    }
  }

  fn project(&mut self) {
    #[cfg(any(target_arch = "wasm32", test))]
    if let Some(preview) = &self.calculation {
      if self.calculated.is_none() {
        let value = inline::Values::new(self)
          .evaluate(
            self.root,
            preview.as_ref().map(|(k, s)| (*k, s.as_str())),
            None,
          )
          .map_err(|e| anyhow::anyhow!(e.message()));
        if self.late.borrow().is_empty() {
          self.calculated =
            Some(value.map(|mut evaluation| {
              self.placements.apply(&mut evaluation);
              evaluation
            }));
        }
      }
      return;
    }
    #[cfg(any(target_arch = "wasm32", test))]
    if !self.previews.is_empty() {
      if self.preview_ready.is_none() {
        let value = project::Render::new(self).previews();
        if self.late.borrow().is_empty() {
          self.preview_ready = Some(value);
        }
      }
      return;
    }
    if self.ready.is_none() {
      let value = project::Render::new(self).document();
      if self.late.borrow().is_empty() {
        self.ready = Some(value);
      }
    }
  }

  /// Return the next batch of distinct document IDs. No reads for unrelated
  /// blocks, original headings in an index, or nested snippet directives.
  pub fn needed(&mut self) -> Vec<Uuid> {
    if self.pending.is_empty() {
      let mut waiting = VecDeque::<Request>::new();
      while let Some(edge) = self.discovery.queue.pop_front() {
        // Finish this level before walking deeper cached paths. The first
        // visit to a reference must be its shortest path, since discovery
        // deduplicates visits and has a depth limit.
        if waiting.front().is_some_and(|p| p.depth < edge.depth)
        {
          waiting.push_back(edge);
          waiting.append(&mut self.discovery.queue);
          break;
        }
        let key = edge.document;
        if let Some(source) = self.sources.get(&key) {
          if let Ok(source) = source {
            self.discovery.follow(&edge, source);
          }
        } else if self.pending.contains(&key)
          || self.sources.len() + self.pending.len()
            <= MAX_DOCUMENTS
            && self.bytes.0 > 0
        {
          self.pending.insert(key);
          waiting.push_back(edge);
        }
      }
      self.discovery.queue = waiting;
    }
    if self.pending.is_empty() {
      self.project();
      self.pending = std::mem::take(self.late.get_mut());
    }
    self.pending.iter().copied().collect()
  }

  pub fn provide(
    &mut self,
    key: Uuid,
    source: Option<Source>,
  ) -> Result<()> {
    self.answer(key, source.ok_or(Issue::Unavailable))
  }

  /// Remaining decoded dependency budget, excluding the original root.
  pub fn remaining_bytes(&self) -> usize {
    self.bytes.0
  }

  /// The host rejected an oversized dependency before receiving its body.
  pub fn limit(&mut self, key: Uuid) -> Result<()> {
    self.answer(key, Err(Issue::Limit))
  }

  fn answer(
    &mut self,
    key: Uuid,
    source: Result<Source, Issue>,
  ) -> Result<()> {
    ensure!(
      self.pending.remove(&key),
      "unexpected reference source"
    );
    let read = source.and_then(|source| {
      let mut left = Budget(self.bytes.0);
      if !left.charge(&source.title)
        || source
          .body
          .as_deref()
          .is_some_and(|doc| !left.charge(doc))
      {
        return Err(Issue::Limit);
      }
      self.bytes = left;
      Ok(source.into())
    });
    self.sources.insert(key, read);
    Ok(())
  }

  pub fn finish(mut self) -> Result<Resolved> {
    ensure!(
      self.needed().is_empty(),
      "missing reference sources"
    );
    self
      .ready
      .take()
      .unwrap_or_else(|| project::Render::new(&self).document())
  }

  #[cfg(any(target_arch = "wasm32", test))]
  pub(crate) fn step(&mut self) -> Result<PreviewStep> {
    let needed = self.needed();
    let results = if needed.is_empty() {
      self
        .preview_ready
        .take()
        .transpose()?
        .unwrap_or_default()
    } else {
      BTreeMap::new()
    };
    Ok(PreviewStep {
      needed,
      results,
      evaluation: self.calculated.take().transpose()?,
    })
  }
}

#[cfg(any(target_arch = "wasm32", test))]
#[derive(Serialize)]
pub(crate) struct PreviewStep {
  needed: Vec<Uuid>,
  results: BTreeMap<String, Display>,
  #[serde(skip_serializing_if = "Option::is_none")]
  evaluation: Option<super::formula::Evaluation>,
}

#[derive(Serialize)]
struct Display {
  blocks: Vec<Block>,
  #[serde(skip_serializing_if = "Option::is_none")]
  inlines: Option<Vec<Inline>>,
  /// Includes indirect references back into an edited root.
  #[serde(
    rename = "usesRoot",
    skip_serializing_if = "Option::is_none"
  )]
  uses_root: Option<bool>,
  #[serde(skip_serializing_if = "Option::is_none")]
  issue: Option<Issue>,
  #[serde(skip_serializing_if = "Option::is_none")]
  document: Option<Uuid>,
  #[serde(skip_serializing_if = "Option::is_none")]
  title: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  anchor: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  headings: Option<Vec<Outline>>,
}

#[derive(Serialize)]
struct Outline {
  anchor: String,
  title: String,
  level: u8,
  depth: usize,
}

// Count the actual encoded size without allocating a second copy of an
// entire source. A failed charge leaves the budget for smaller siblings.
#[derive(Clone, Copy)]
struct Budget(usize);

impl Budget {
  fn charge(
    &mut self,
    value: &(impl Serialize + ?Sized),
  ) -> bool {
    let Some(bytes) = self.size(value) else {
      return false;
    };
    self.0 -= bytes;
    true
  }

  fn size(
    self,
    value: &(impl Serialize + ?Sized),
  ) -> Option<usize> {
    let mut left = self;
    serde_json::to_writer(&mut left, value).ok()?;
    Some(self.0 - left.0)
  }
}

impl io::Write for Budget {
  fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
    self.0 =
      self.0.checked_sub(bytes.len()).ok_or_else(|| {
        io::Error::other("reference size limit")
      })?;
    Ok(bytes.len())
  }
  fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }
}
