//! Shared cell and body expression language. The serialized document contains
//! the language version, exact source and optional selection. Results live for one snapshot.
use super::{
  Block, Body, Cell, Document, Inline, ListItem, NodeKey,
  TableBody, TableHeader,
  body_function::{
    FunctionOutput, FunctionRegion, OutputKind as Kind,
  },
  plain_text::inline_text,
  reference::Reference as Selection,
  resolution::{Cause, Issue as ReferenceIssue},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
  collections::{BTreeMap, HashMap, HashSet},
  io,
  rc::Rc,
  sync::Arc,
};

mod aggregate;
#[cfg(test)]
mod body_tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod differential_tests;
#[cfg(any(test, feature = "formula-metrics"))]
mod direct;
#[cfg(test)]
mod exported_table_tests;
mod grid;
#[cfg(test)]
mod linked_tests;
mod list;
mod lookup;
mod parser;
use grid::{Bounds, Grid, Search, Slot, Tables, select};
use parser::{
  Area, Axis, Lookup, Op, Placement, Reference, Stat, TableRef,
  decimal, parse,
};

const MAX_DEPTH: usize = 16;
const MAX_STEPS: usize = 100_000;
const MAX_BYTES: usize = 1024 * 1024;
const DEPTH: &str = "セル参照は 16 段までです";
const CYCLE: &str = "セル参照が循環しています";
const SIZE: &str = "計算結果の容量が 1 MiB を超えています";
const FAILED_NUMBER: &str = "数値に変換できません";
const TYPE_CHANGED: &str = "参照先の出力の型が一致しません";
const UNRESOLVED: &str = "文中参照が未解決です";

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub(super) struct Formula {
  language_version: u8,
  pub(super) source: String,
  #[serde(
    default,
    deserialize_with = "super::deserialize_present",
    skip_serializing_if = "Option::is_none"
  )]
  pub(super) input: Option<Box<Selection>>,
}

impl Formula {
  pub(super) fn validate(&self, schema: u8) -> Result<()> {
    self.checked_kind(schema, Placement::Cell).map(|_| ())
  }

  pub(super) fn validate_output(
    &self,
    inline: bool,
    kind: Kind,
    schema: u8,
  ) -> Result<()> {
    ensure!(
      self.checked_kind(schema, Placement::body(inline))?
        == kind,
      "function output kind does not match formula"
    );
    Ok(())
  }

  fn checked_kind(
    &self,
    schema: u8,
    placement: Placement,
  ) -> Result<Kind> {
    ensure!(
      matches!(self.language_version, 1..=4),
      "unsupported formula language version"
    );
    ensure!(
      self.language_version == 1 || schema >= 12,
      "formula language version 2 requires SSDF v12"
    );
    ensure!(
      self.language_version < 3 || schema >= 14,
      "formula language version 3 requires SSDF v14"
    );
    ensure!(
      self.language_version < 4 || schema >= 15,
      "formula language version 4 requires SSDF v15"
    );
    let program =
      parse(&self.source, placement).map_err(|e| {
        anyhow::anyhow!(
          "invalid formula at {}..{}: {}",
          e.start,
          e.end,
          e.message
        )
      })?;
    ensure!(
      program.language_version() <= self.language_version,
      "formula requires language version {}",
      program.language_version()
    );
    program
      .check_input(self.input.as_deref())
      .map_err(|e| anyhow::anyhow!(e.message))?;
    Ok(program.kind)
  }
}

/// Keys identify function cells or individual body outputs. This is display data, never SSDF.
#[derive(Debug, Serialize, Default)]
#[serde(transparent)]
pub struct FormulaResults(BTreeMap<String, Output>);

impl FormulaResults {
  fn error(&self, key: NodeKey) -> Option<&Issue> {
    match self.0.get(&String::from(key))? {
      Output::Error(error) => Some(error),
      _ => None,
    }
  }

  pub(super) fn error_issue(
    &self,
    key: NodeKey,
  ) -> ReferenceIssue {
    self
      .error(key)
      .map_or(ReferenceIssue::Formula, |e| e.failure.issue())
  }

  // Local dependencies keep the editor at the evaluated expression. A
  // reader in a different document needs the original authored position.
  pub(super) fn causes(
    &self,
    owner: uuid::Uuid,
    key: NodeKey,
    local: bool,
    issue: ReferenceIssue,
  ) -> Arc<[Cause]> {
    let Some(error) = self.error(key) else {
      return Arc::new([Cause::formula(
        owner,
        key,
        issue,
        issue.message(),
      )]);
    };
    if let ErrorKind::Input(causes) = error.failure.kind() {
      return causes.clone();
    }
    let original = match error.failure.kind() {
      ErrorKind::Authored(origin) if !local => origin.key,
      _ => key,
    };
    Arc::new([Cause::formula(
      owner,
      original,
      issue,
      error.message,
    )])
  }

  #[cfg(test)]
  pub(super) fn error_message(
    &self,
    key: NodeKey,
  ) -> Option<&'static str> {
    self.error(key).map(|e| e.message)
  }

  pub(super) fn displayed_blocks(
    &self,
    key: NodeKey,
  ) -> Option<&Blocks> {
    match self.0.get(&String::from(key))? {
      Output::Blocks { children } => Some(children),
      _ => None,
    }
  }

  /// Keep rich cell results (including ruby and images) in their
  /// source document. The projection assigns new display keys.
  pub(super) fn displayed(
    &self,
    key: NodeKey,
  ) -> Option<Vec<Inline>> {
    match self.0.get(&String::from(key))? {
      Output::Number { text } | Output::Text { text } => {
        Some(vec![Inline::Text {
          key: None,
          text: text.clone(),
        }])
      }
      Output::Inline { children } => Some(children.clone()),
      Output::Error(_) | Output::Blocks { .. } => None,
    }
  }
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Output {
  Number { text: String },
  Text { text: String },
  Inline { children: Vec<Inline> },
  Blocks { children: Blocks },
  Error(Issue),
}

/// UTF-8 byte offsets into the authored expression, with an exclusive end.
#[derive(Clone, Debug, Serialize)]
struct Issue {
  #[serde(skip)]
  failure: Failure,
  start: usize,
  end: usize,
  message: &'static str,
}

impl Issue {
  fn new(
    start: usize,
    end: usize,
    message: &'static str,
  ) -> Self {
    Self::at(start, end, message.into())
  }

  fn at(start: usize, end: usize, failure: Failure) -> Self {
    Self {
      start,
      end,
      message: failure.message(),
      failure,
    }
  }

  fn authored(mut self: Box<Self>, key: NodeKey) -> Box<Self> {
    if matches!(
      self.failure.kind(),
      ErrorKind::Local(_) | ErrorKind::Reference(_)
    ) {
      self.failure = ErrorKind::Authored(Authored {
        key,
        start: self.start,
        end: self.end,
        message: self.message,
        issue: self.failure.issue(),
      })
      .into();
    }
    self
  }
}

// Only the call site's span is serialized. The dependency's expression
// and the causes supplied by other documents survive cache reuse.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Authored {
  key: NodeKey,
  start: usize,
  end: usize,
  message: &'static str,
  issue: ReferenceIssue,
}

#[derive(Debug)]
pub(super) enum ErrorKind {
  Local(&'static str),
  Depth,
  Cycle,
  Reference(ReferenceIssue),
  Authored(Authored),
  Input(Arc<[Cause]>),
}

// Keep errors pointer-sized on recursive paths (up to sixteen formula
// dependencies per linked document) and share them across cached reads.
#[derive(Clone, Debug)]
pub(super) struct Failure(Arc<ErrorKind>);

impl From<ErrorKind> for Failure {
  fn from(kind: ErrorKind) -> Self {
    Self(Arc::new(kind))
  }
}

impl From<&'static str> for Failure {
  fn from(message: &'static str) -> Self {
    ErrorKind::Local(message).into()
  }
}

impl Failure {
  fn kind(&self) -> &ErrorKind {
    &self.0
  }

  fn message(&self) -> &'static str {
    match self.kind() {
      ErrorKind::Local(message) => message,
      ErrorKind::Depth => DEPTH,
      ErrorKind::Cycle => CYCLE,
      ErrorKind::Reference(issue) => issue.message(),
      ErrorKind::Authored(origin) => origin.message,
      ErrorKind::Input(causes) => causes[0].message,
    }
  }

  fn issue(&self) -> ReferenceIssue {
    match self.kind() {
      ErrorKind::Reference(issue) => *issue,
      ErrorKind::Authored(origin) => origin.issue,
      ErrorKind::Input(causes) => causes[0].issue,
      _ => ReferenceIssue::Formula,
    }
  }
}

pub(super) type Check<T> = std::result::Result<T, Failure>;
// A run can only read the selection already bound to its cell/output.
// The host supplies authorized snapshots to the resolver, never to the parser.
pub(super) trait Input {
  fn expand(
    &mut self,
    key: NodeKey,
    nodes: &[Inline],
  ) -> Check<Vec<Inline>>;
  fn selected(
    &mut self,
    key: NodeKey,
    spec: &Selection,
    blocks: bool,
  ) -> Check<Content> {
    let _ = (key, spec, blocks);
    Err(UNRESOLVED.into())
  }
}

pub(super) enum Content {
  Inline(Vec<Inline>),
  Blocks(Box<Blocks>),
}

// A selected block can be reused via result() at a different insertion
// depth. Keep its relative reference depth and hidden search nodes through
// that copy, without changing the serialized formula result.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub(super) struct Blocks {
  pub nodes: Vec<Block>,
  #[serde(skip)]
  pub nesting: usize,
  #[serde(skip)]
  pub hidden: HashSet<NodeKey>,
}

impl parser::Program {
  fn check_input(
    &self,
    input: Option<&Selection>,
  ) -> Result<(), Issue> {
    let mut used = false;
    for op in &self.instructions {
      if let Op::Selected(kind) = op.op {
        let problem =
          |message| Issue::new(op.start, op.end, message);
        match input {
          Some(Selection::Import { .. }) => {}
          Some(Selection::Retrieve { target, .. }) => {
            if target.inline() == (kind == Kind::Blocks) {
              return Err(problem(
                "入力の範囲と取り出し方が一致しません",
              ));
            }
          }
          _ => {
            return Err(problem(
              "輸入または取寄を入力に指定してください",
            ));
          }
        }
        used = true;
      }
    }
    if !used && input.is_some() {
      return Err(Issue::new(
        0,
        0,
        "selected() を使うか入力を解除してください",
      ));
    }
    Ok(())
  }
}

#[derive(Default)]
struct Sources<'a> {
  tables: Vec<(&'a TableHeader, &'a TableBody)>,
  regions: Vec<(&'a FunctionRegion, Placement)>,
}

impl Block {
  fn formula_sources<'a>(&'a self, output: &mut Sources<'a>) {
    match self {
      Self::Table { header, body } => {
        output.tables.push((header, body))
      }
      Self::Function(region) => {
        output.regions.push((region, Placement::Block))
      }
      Self::Paragraph { children, .. } => {
        for child in children {
          if let Inline::Function(region) = child {
            output.regions.push((region, Placement::Inline));
          }
        }
      }
      Self::Section { children, .. }
      | Self::Quote { children, .. }
      | Self::Collapse { children, .. }
      | Self::Box { children, .. } => {
        for child in children {
          child.formula_sources(output);
        }
      }
      Self::List { children, .. } => {
        for ListItem::ListItem { children, .. } in children {
          for child in children {
            child.formula_sources(output);
          }
        }
      }
      _ => {}
    }
  }
}

impl Document {
  /// Resolve the document's authored formulas without network access or mutation.
  pub fn evaluate_functions(&self) -> FormulaResults {
    self.0.evaluate(None).results
  }

  /// Benchmark the normal path or its reference scan under the same limits.
  #[cfg(any(test, feature = "formula-metrics"))]
  pub fn measure_functions(
    &self,
    direct: bool,
  ) -> (FormulaResults, impl Serialize) {
    let (mut run, targets) = Run::new(&self.0, None);
    if direct {
      run.strategy = Strategy::Direct;
    }
    let values = run.calculate(targets, None);
    run.metrics.steps = run.budget.steps;
    run.metrics.output_bytes = run.budget.bytes;
    (values.results, run.metrics)
  }
}

/// Match the preview with its exact source before the editor commits it.
/// Neither the version hint nor the projection is an authored field.
#[derive(Serialize)]
pub(crate) struct Evaluation {
  pub(super) results: FormulaResults,
  #[cfg(any(target_arch = "wasm32", test))]
  #[serde(
    rename = "placementIssues",
    skip_serializing_if = "BTreeMap::is_empty"
  )]
  placement_issues: BTreeMap<String, ReferenceIssue>,
  #[serde(
    rename = "languageVersion",
    skip_serializing_if = "Option::is_none"
  )]
  language_version: Option<u8>,
}

#[cfg(any(target_arch = "wasm32", test))]
impl Evaluation {
  pub(super) fn reject_placement(&mut self, key: NodeKey) {
    let key = String::from(key);
    self.results.0.remove(&key);
    self.placement_issues.insert(key, ReferenceIssue::Limit);
  }
}

impl Body {
  #[cfg(any(target_arch = "wasm32", test))]
  pub(super) fn has_formulas(&self) -> bool {
    let mut sources = Sources::default();
    self.root.formula_sources(&mut sources);
    !sources.regions.is_empty()
      || sources.tables.iter().any(|(_, body)| {
        body
          .cells()
          .any(|cell| matches!(cell, Cell::Function { .. }))
      })
  }

  #[cfg(any(target_arch = "wasm32", test))]
  pub(crate) fn evaluate_draft(
    &self,
    key: Option<String>,
    source: Option<String>,
  ) -> Result<FormulaResults> {
    match (key, source) {
      (None, None) => Ok(self.evaluate(None).results),
      (Some(key), Some(source)) => {
        Ok(self.preview(key, &source)?.results)
      }
      _ => {
        anyhow::bail!("expected both preview key and source")
      }
    }
  }

  #[cfg(any(target_arch = "wasm32", test))]
  pub(crate) fn preview(
    &self,
    key: String,
    source: &str,
  ) -> Result<Evaluation> {
    let key = NodeKey::try_from(key)?;
    let value = self.evaluate(Some((key, source)));
    ensure!(
      !value.results.0.is_empty(),
      "missing preview cell"
    );
    Ok(value)
  }

  // Restrict only the roots. Dependencies still see every table and
  // coordinate of the original document, including other formula cells.
  pub(super) fn evaluate_with(
    &self,
    preview: Option<(NodeKey, &str)>,
    wanted: Option<&HashSet<NodeKey>>,
    input: &mut dyn Input,
  ) -> Evaluation {
    let (mut run, targets) = Run::new(self, preview);
    run.inputs.resolve = Some(input);
    run.calculate(targets, wanted)
  }

  // A clipped selection discovers its visible roots as it renders. Build
  // the original grids once on first use, sharing the budget and dependency
  // cache across the selection, even when only one cell fits at a time.
  pub(super) fn excerpt_evaluator<'a>(
    &'a self,
    preview: Option<(NodeKey, &'a str)>,
    input: &'a mut dyn Input,
  ) -> impl FnMut(&[NodeKey]) -> FormulaResults + 'a {
    let mut input = Some(input);
    let mut evaluator = None;
    move |keys| {
      if keys.is_empty() {
        return FormulaResults::default();
      }
      let (run, targets) = evaluator.get_or_insert_with(|| {
        let (mut run, targets) = Run::new(self, preview);
        run.inputs.resolve = input.take();
        run.budget.excerpt_sizes = Some(HashMap::new());
        let targets = targets
          .into_iter()
          .map(|t| (t.key(), t))
          .collect::<HashMap<_, _>>();
        (run, targets)
      });
      run.project(keys.iter().map(|k| targets[k]), None)
    }
  }

  fn evaluate(
    &self,
    preview: Option<(NodeKey, &str)>,
  ) -> Evaluation {
    let (mut run, targets) = Run::new(self, preview);
    run.calculate(targets, None)
  }

  #[cfg(test)]
  fn evaluate_linked(
    &self,
    preview: Option<(NodeKey, &str)>,
    wanted: Option<&HashSet<NodeKey>>,
    input: &mut impl FnMut(
      NodeKey,
      &[Inline],
    ) -> Result<Vec<Inline>, &'static str>,
  ) -> Evaluation {
    struct Cells<F>(F);
    impl<
      F: FnMut(
        NodeKey,
        &[Inline],
      ) -> Result<Vec<Inline>, &'static str>,
    > Input for Cells<F>
    {
      fn expand(
        &mut self,
        key: NodeKey,
        nodes: &[Inline],
      ) -> Check<Vec<Inline>> {
        self.0(key, nodes).map_err(Into::into)
      }
    }
    self.evaluate_with(preview, wanted, &mut Cells(input))
  }
}

#[derive(Clone, Copy)]
enum Target<'a> {
  Cell(Slot<'a>),
  Body(&'a FunctionOutput, Placement),
}

impl<'a> From<Slot<'a>> for Target<'a> {
  fn from(slot: Slot<'a>) -> Self {
    Self::Cell(slot)
  }
}

impl Target<'_> {
  fn key(&self) -> NodeKey {
    match self {
      Self::Cell(slot) => slot.key,
      Self::Body(output, _) => {
        output.key.expect("validated output")
      }
    }
  }
}

impl<'a> Run<'a> {
  /// Each run owns all cell identities, projections and indexes for
  /// exactly one unexpanded source document.
  fn new(
    body: &'a Body,
    preview: Option<(NodeKey, &'a str)>,
  ) -> (Self, Vec<Target<'a>>) {
    let mut sources = Sources::default();
    body.root.formula_sources(&mut sources);
    let mut targets = Vec::new();
    let mut tables = HashMap::new();
    let preview_key = preview.map(|(key, _)| key);
    for (header, body) in sources.tables {
      let grid = Grid::new(header, body);
      targets.extend(
        grid
          .slots()
          .filter(|slot| {
            matches!(slot.cell, Cell::Function { .. })
              || Some(slot.key) == preview_key
          })
          .map(Target::Cell),
      );
      tables.insert(
        header.metadata.key.expect("validated table"),
        grid,
      );
    }
    // Registration precedes all reads, including forward references
    // from the cells that run before the first body output.
    let mut outputs = HashMap::new();
    for (region, placement) in sources.regions {
      let region_key = region.key.expect("validated region");
      for output in &region.outputs {
        let target = Target::Body(output, placement);
        // A preview can change type. Check the new static kind before
        // following dependencies, just as we will after committing it.
        // Leave invalid expressions to execute() for source diagnostics.
        let kind = match preview {
          Some((key, source)) if key == target.key() => {
            parse(source, placement).ok().map(|p| p.kind)
          }
          _ => Some(output.kind),
        };
        outputs.insert(
          (region_key, target.key()),
          (output, placement, kind),
        );
        targets.push(target);
      }
    }
    let run = Run {
      outputs,
      tables,
      preview,
      language_version: None,
      inputs: Inputs::default(),
      budget: Budget::default(),
      stack: Vec::new(),
      cyclic: HashSet::new(),
      cache: HashMap::new(),
      lookups: lookup::Indexes::default(),
      aggregates: aggregate::Summaries::default(),
      #[cfg(any(test, feature = "formula-metrics"))]
      metrics: Metrics::default(),
      strategy: Strategy::Indexed,
    };
    (run, targets)
  }

  fn calculate(
    &mut self,
    targets: Vec<Target<'a>>,
    wanted: Option<&HashSet<NodeKey>>,
  ) -> Evaluation {
    // A full preview spends the normal budget up to the preview target.
    // When resolving specific roots the draft override still applies,
    // including when the preview target is only a dependency.
    let preview_key = self
      .preview
      .filter(|_| wanted.is_none())
      .map(|(key, _)| key);
    let targets = targets.into_iter().filter(|target| {
      wanted.is_none_or(|keys| keys.contains(&target.key()))
    });
    Evaluation {
      results: self.project(targets, preview_key),
      #[cfg(any(target_arch = "wasm32", test))]
      placement_issues: BTreeMap::new(),
      language_version: self.language_version,
    }
  }

  fn project(
    &mut self,
    targets: impl IntoIterator<Item = Target<'a>>,
    preview_key: Option<NodeKey>,
  ) -> FormulaResults {
    let mut results = FormulaResults::default();
    for target in targets {
      let key = target.key();
      let result = self.read(target, &mut 0);
      if preview_key.is_some_and(|preview| preview != key) {
        continue;
      }
      // The dependency cache and the older cell API share the original
      // diagnostics. Only an authored body output changes their wording.
      let output = match result {
        Ok(value) => value.output(),
        Err(mut issue) => {
          if matches!(target, Target::Body(..)) {
            issue.message = match issue.failure.kind() {
              ErrorKind::Cycle => "式の参照が循環しています",
              ErrorKind::Depth => "式の参照は 16 段までです",
              _ => issue.message,
            };
          }
          Output::Error(*issue)
        }
      };
      results.0.insert(key.into(), output);
      if preview_key.is_some() {
        break;
      }
    }
    results
  }
}

// Keep authored nodes borrowed and share resolved nodes across reads.
// Only the final, budgeted output copies the rich content.
#[derive(Clone)]
enum Inlines<'a> {
  Source(&'a [Inline]),
  Expanded(Rc<[Inline]>),
}

impl AsRef<[Inline]> for Inlines<'_> {
  fn as_ref(&self) -> &[Inline] {
    match self {
      Self::Source(nodes) => nodes,
      Self::Expanded(nodes) => nodes,
    }
  }
}

#[derive(Default)]
struct Inputs<'a> {
  resolve: Option<&'a mut dyn Input>,
  cache: HashMap<NodeKey, Check<Inlines<'a>>>,
}

impl<'a> Inputs<'a> {
  // Inspect the direct children on first read only. Header names and
  // other reads share both successful expansions and failures.
  fn read(
    &mut self,
    key: NodeKey,
    children: &'a [Inline],
  ) -> Check<Value<'a>> {
    let result = self.cache.entry(key).or_insert_with(|| {
      if children
        .iter()
        .any(|node| matches!(node, Inline::Reference { .. }))
      {
        let input = self.resolve.as_mut().ok_or(UNRESOLVED)?;
        Ok(Inlines::Expanded(
          input.expand(key, children)?.into(),
        ))
      } else {
        Ok(Inlines::Source(children))
      }
    });
    Ok(Value::Inline(key, result.clone()?))
  }
}

#[derive(Clone)]
enum Value<'a> {
  Number(f64),
  Text(Rc<str>),
  Inline(NodeKey, Inlines<'a>),
  PlainInline(Rc<str>),
  Blocks(Rc<Blocks>),
  List { items: Rc<[Self]>, bytes: usize },
}

fn display(value: f64) -> String {
  if value == 0.0 {
    "0".into()
  } else {
    value.to_string()
  }
}

impl Value<'_> {
  fn kind(&self) -> Kind {
    match self {
      Self::Number(_) => Kind::Number,
      Self::Text(_) => Kind::Text,
      Self::Inline(..) | Self::PlainInline(_) => Kind::Inline,
      Self::Blocks(_) | Self::List { .. } => Kind::Blocks,
    }
  }

  fn integer(&self) -> Check<i64> {
    if let Self::Number(n) = self
      && n.fract() == 0.0
      && n.abs() < (1u64 << 53) as f64
    {
      Ok(*n as i64)
    } else {
      Err("座標と差分には整数が必要です".into())
    }
  }

  fn text(&self, budget: &mut Budget) -> Check<Rc<str>> {
    match self {
      Self::Blocks(_) | Self::List { .. } => {
        Err("ブロック列を文字列に変換できません".into())
      }
      Self::Number(n) => Ok(display(*n).into()),
      Self::Text(s) | Self::PlainInline(s) => Ok(s.clone()),
      Self::Inline(key, children) => {
        budget.text(*key, children.as_ref())
      }
    }
  }

  fn extract(
    self,
    kind: Kind,
    budget: &mut Budget,
  ) -> Check<Self> {
    match kind {
      Kind::Blocks => {
        unreachable!("cell extraction is never blocks")
      }
      Kind::Text => Ok(Self::Text(self.text(budget)?)),
      Kind::Inline => match self {
        Self::Inline(..) | Self::PlainInline(_) => Ok(self),
        _ => Ok(Self::PlainInline(self.text(budget)?)),
      },
      Kind::Number => self
        .numeric(budget)?
        .map(Self::Number)
        .ok_or_else(|| FAILED_NUMBER.into()),
    }
  }

  /// A nonnumeric cell is not a failure during aggregation. Do not
  /// swallow budget or projection errors with the conversion failure.
  fn numeric(&self, budget: &mut Budget) -> Check<Option<f64>> {
    if let Self::Number(n) = self {
      return Ok(Some(*n));
    }
    if self.has_image(budget)? {
      return Ok(None);
    }
    let text = self.text(budget)?;
    budget.step(text.len() / 64)?;
    Ok(decimal(text.trim()))
  }

  fn has_image(&self, budget: &mut Budget) -> Check<bool> {
    if let Self::Inline(_, nodes) = self {
      let nodes = nodes.as_ref();
      budget.step(nodes.len())?;
      return Ok(
        nodes.iter().any(|n| matches!(n, Inline::Image(_))),
      );
    }
    Ok(false)
  }

  // Charge exactly once, including for a forward reference. A dependency
  // that cannot be displayed must not return a usable value to its callers.
  fn reserve(
    &self,
    key: NodeKey,
    budget: &mut Budget,
  ) -> Check<()> {
    let size = match self {
      Self::Number(n) => display(*n).len(),
      Self::Text(s) => s.len(),
      Self::Blocks(blocks) => encoded_size(blocks.as_ref()),
      Self::List { bytes, .. } => *bytes,
      _ => self.inline_size(budget)?,
    };
    if matches!(self, Self::Blocks(_) | Self::List { .. })
      && let Some(sizes) = &budget.excerpt_sizes
    {
      // Recomputing a dependency with a different clip pays the increase
      // only. A separate result() output has its own reservation.
      let paid = sizes.get(&key).copied().unwrap_or(0);
      if size > paid {
        budget.output(size - paid)?;
        budget
          .excerpt_sizes
          .as_mut()
          .unwrap()
          .insert(key, size);
      }
      return Ok(());
    }
    budget.output(size)
  }

  fn inline_size(&self, budget: &mut Budget) -> Check<usize> {
    match self {
      Self::PlainInline(s) => {
        // Measure the JSON projection, including string escaping. Borrow
        // the text here so a failed reservation never clones it.
        #[derive(Serialize)]
        struct Text<'a> {
          r#type: &'static str,
          text: &'a str,
        }
        let node = [Text {
          r#type: "text",
          text: s,
        }];
        let size =
          encoded_size(&node[..usize::from(!s.is_empty())]);
        budget.step(size / 64)?;
        Ok(size)
      }
      Self::Inline(key, children) => {
        let children = children.as_ref();
        budget.step(children.len())?;
        budget.size(*key, children)
      }
      _ => unreachable!("typed inline value"),
    }
  }

  fn inlines(&self) -> Vec<Inline> {
    match self {
      Self::Inline(_, children) => children.as_ref().to_vec(),
      Self::PlainInline(s) if s.is_empty() => Vec::new(),
      Self::PlainInline(s) => vec![Inline::Text {
        key: None,
        text: s.to_string(),
      }],
      _ => unreachable!("typed inline value"),
    }
  }

  fn output(self) -> Output {
    match self {
      Self::Number(n) => Output::Number { text: display(n) },
      Self::Text(s) => Output::Text {
        text: s.to_string(),
      },
      Self::Inline(..) | Self::PlainInline(_) => {
        Output::Inline {
          children: self.inlines(),
        }
      }
      Self::Blocks(blocks) => Output::Blocks {
        children: (*blocks).clone(),
      },
      Self::List { items, .. } => Output::Blocks {
        children: Blocks {
          nodes: list::blocks(&items),
          ..Blocks::default()
        },
      },
    }
  }
}

#[derive(Default)]
struct Budget {
  excerpt_sizes: Option<HashMap<NodeKey, usize>>,
  regex_builds: usize,
  regex_bytes: usize,
  steps: usize,
  bytes: usize,
  sizes: HashMap<NodeKey, usize>,
  texts: HashMap<NodeKey, Check<Rc<str>>>,
}

impl Budget {
  fn step(&mut self, n: usize) -> Check<()> {
    self.steps = self.steps.saturating_add(n);
    if self.steps > MAX_STEPS {
      Err("計算の処理上限を超えました".into())
    } else {
      Ok(())
    }
  }

  fn output(&mut self, n: usize) -> Check<()> {
    if n > MAX_BYTES - self.bytes {
      return Err(SIZE.into());
    }
    self.bytes += n;
    Ok(())
  }

  // Count before cloning. In particular, many cells may all point at one
  // richly formatted value with large attributes, images or empty wrappers.
  fn size(
    &mut self,
    key: NodeKey,
    nodes: &[Inline],
  ) -> Check<usize> {
    if let Some(&size) = self.sizes.get(&key) {
      return if size <= MAX_BYTES {
        Ok(size)
      } else {
        Err(SIZE.into())
      };
    }
    let size = encoded_size(nodes);
    self.sizes.insert(key, size);
    self.step(size / 64)?;
    if size > MAX_BYTES {
      return Err(SIZE.into());
    }
    Ok(size)
  }

  fn text(
    &mut self,
    key: NodeKey,
    nodes: &[Inline],
  ) -> Check<Rc<str>> {
    if let Some(text) = self.texts.get(&key) {
      return text.clone();
    }
    let text = self.project_text(nodes);
    self.texts.insert(key, text.clone());
    text
  }

  fn project_text(
    &mut self,
    nodes: &[Inline],
  ) -> Check<Rc<str>> {
    // Bound the allocation before collecting text. Keys, link attributes
    // and ruby readings are not part of the .text() projection.
    fn measure(
      nodes: &[Inline],
      remaining: &mut usize,
      budget: &mut Budget,
    ) -> Check<()> {
      for node in nodes {
        budget.step(1)?;
        let bytes = match node {
          Inline::Text { text, .. }
          | Inline::Code { text, .. } => text.len(),
          Inline::Image(image) => {
            image.alt.len() + image.element_description.len()
          }
          _ => {
            measure(node.children(), remaining, budget)?;
            continue;
          }
        };
        *remaining =
          remaining.checked_sub(bytes).ok_or(SIZE)?;
        budget.step(bytes / 64)?;
      }
      Ok(())
    }
    let mut remaining = MAX_BYTES;
    measure(nodes, &mut remaining, self)?;
    let text = inline_text(nodes);
    // Formatting may have added spaces before or after image labels.
    if text.len() > MAX_BYTES {
      return Err(SIZE.into());
    }
    Ok(text.into())
  }
}

fn encoded_size<T: Serialize + ?Sized>(nodes: &T) -> usize {
  let mut counter = CountBytes(0);
  if serde_json::to_writer(&mut counter, nodes).is_ok() {
    counter.0
  } else {
    MAX_BYTES + 1
  }
}

struct CountBytes(usize);

impl io::Write for CountBytes {
  fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
    if bytes.len() > MAX_BYTES - self.0 {
      return Err(io::Error::other(SIZE));
    }
    self.0 += bytes.len();
    Ok(bytes.len())
  }
  fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }
}

// Store the longest dependency path even on failure, so evaluation order
// cannot allow a previously cached suffix to bypass the depth limit.
type Evaluated<'a> = (Result<Value<'a>, Box<Issue>>, usize);
struct Run<'a> {
  tables: Tables<'a>,
  outputs: HashMap<
    (NodeKey, NodeKey),
    (&'a FunctionOutput, Placement, Option<Kind>),
  >,
  preview: Option<(NodeKey, &'a str)>,
  language_version: Option<u8>,
  inputs: Inputs<'a>,
  budget: Budget,
  stack: Vec<NodeKey>,
  cyclic: HashSet<NodeKey>,
  cache: HashMap<NodeKey, Evaluated<'a>>,
  lookups: lookup::Indexes,
  aggregates: aggregate::Summaries<'a>,
  #[cfg(any(test, feature = "formula-metrics"))]
  metrics: Metrics,
  strategy: Strategy,
}

enum Strategy {
  Indexed,
  #[cfg(any(test, feature = "formula-metrics"))]
  Direct,
}

#[cfg(any(test, feature = "formula-metrics"))]
#[derive(Default, Serialize)]
struct Metrics {
  candidates: usize,
  aggregate_cells: usize,
  lookup_hits: usize,
  aggregate_hits: usize,
  steps: usize,
  output_bytes: usize,
}

impl<'a> Run<'a> {
  fn dependency(
    &mut self,
    target: impl Into<Target<'a>>,
    depth: &mut usize,
  ) -> Check<Value<'a>> {
    let mut usage = 0;
    let result = self.read(target, &mut usage);
    *depth = (*depth).max(usage + 1);
    result.map_err(|e| e.failure)
  }

  /// Cached scans store the maximum depth of the cells they consumed,
  /// excluding the calling expression. Their cost in stack frames persists.
  fn reuse_depth(
    &self,
    usage: usize,
    depth: &mut usize,
  ) -> Check<()> {
    if self.stack.len() + usage > MAX_DEPTH {
      return Err(ErrorKind::Depth.into());
    }
    *depth = (*depth).max(usage + 1);
    Ok(())
  }

  // The depth to the back edge depends on which member we enter
  // first. Only reuse a cycle after unwinding its entire loop.
  fn reusable(
    &self,
    result: &Result<Value<'a>, Box<Issue>>,
  ) -> bool {
    match result.as_ref().err().map(|e| e.failure.kind()) {
      Some(ErrorKind::Depth) => false,
      Some(ErrorKind::Cycle) => {
        !self.stack.iter().any(|k| self.cyclic.contains(k))
      }
      _ => true,
    }
  }

  fn read(
    &mut self,
    target: impl Into<Target<'a>>,
    usage: &mut usize,
  ) -> Result<Value<'a>, Box<Issue>> {
    let target = target.into();
    let key = target.key();
    let preview = self.preview.filter(|(k, _)| *k == key);
    let source = match target {
      Target::Body(output, _) => preview.map_or(
        output.formula.source.as_str(),
        |(_, source)| source,
      ),
      Target::Cell(slot) => {
        if let Some((_, source)) = preview {
          let grid = &self.tables[&slot.table];
          if grid.index(slot, Axis::Row) < 0
            || grid.index(slot, Axis::Column) < 0
          {
            return Err(Box::new(Issue::new(
              0,
              0,
              "見出しには関数を設定できません",
            )));
          }
          source
        } else {
          match slot.cell {
            Cell::Inline { children, .. } => {
              return self.inputs.read(key, children).map_err(
                |failure| Box::new(Issue::at(0, 0, failure)),
              );
            }
            Cell::Function { formula, .. } => &formula.source,
            Cell::Dummy { .. } => {
              unreachable!("slot is a real cell")
            }
          }
        }
      }
    };
    let issue =
      |failure| Box::new(Issue::at(0, source.len(), failure));
    if let Some(i) = self.stack.iter().position(|k| *k == key) {
      self.cyclic.extend(&self.stack[i..]);
      return Err(issue(ErrorKind::Cycle.into()));
    }
    if let Some((result, depth)) = self.cache.get(&key)
      && self.reusable(result)
    {
      if self.stack.len() + depth > MAX_DEPTH {
        return Err(issue(ErrorKind::Depth.into()));
      }
      *usage = (*usage).max(*depth);
      return result.clone();
    }
    if self.stack.len() >= MAX_DEPTH {
      return Err(issue(ErrorKind::Depth.into()));
    }
    self.budget.step(1).map_err(issue)?;
    self.stack.push(key);
    let mut depth = 1;
    let result = self
      .execute(target, source, &mut depth)
      .and_then(|value| {
        value.reserve(key, &mut self.budget).map_err(issue)?;
        Ok(value)
      })
      .map_err(|e| e.authored(key));
    self.stack.pop();
    *usage = (*usage).max(depth);
    // A block selection (including a failed one) is relative to the
    // remaining excerpt. Never replay it in a new section's wider window.
    let clipped = self.budget.excerpt_sizes.is_some()
      && matches!(target, Target::Body(o, _) if o.kind == Kind::Blocks);
    if !clipped && self.reusable(&result) {
      self.cache.insert(key, (result.clone(), depth));
    }
    result
  }

  fn named_result(
    &mut self,
    region: NodeKey,
    key: NodeKey,
    kind: Kind,
    depth: &mut usize,
  ) -> Check<Value<'a>> {
    let &(output, placement, declared) = self
      .outputs
      .get(&(region, key))
      .ok_or("参照先の出力がありません")?;
    if declared.is_some_and(|actual| actual != kind) {
      return Err(TYPE_CHANGED.into());
    }
    let value = self
      .dependency(Target::Body(output, placement), depth)?;
    if value.kind() != kind {
      return Err(TYPE_CHANGED.into());
    }
    Ok(value)
  }

  fn bounds(
    &mut self,
    slot: Option<&Slot<'a>>,
    table: TableRef,
    area: Area,
    operands: &mut Vec<Value<'a>>,
  ) -> Check<Bounds> {
    select(&self.tables, slot, table)?.bounds(
      area,
      operands,
      &mut self.budget,
      &mut self.inputs,
    )
  }

  fn resolve_cell(
    &mut self,
    slot: Option<&Slot<'a>>,
    reference: Reference,
    operands: &mut Vec<Value<'a>>,
  ) -> Check<Slot<'a>> {
    let table = match reference {
      Reference::Absolute(table)
      | Reference::Header(table, _) => table,
      Reference::Offset => TableRef::Current,
    };
    select(&self.tables, slot, table)?.resolve(
      slot,
      reference,
      operands,
      &mut self.budget,
      &mut self.inputs,
    )
  }

  fn read_selected(
    &mut self,
    key: NodeKey,
    input: &Selection,
    kind: Kind,
    selected: &mut Option<Value<'a>>,
  ) -> Check<Value<'a>> {
    let content = if let Some(value) = selected {
      value.clone()
    } else {
      let resolver =
        self.inputs.resolve.as_mut().ok_or(UNRESOLVED)?;
      let value = match resolver.selected(
        key,
        input,
        kind == Kind::Blocks,
      )? {
        Content::Inline(nodes) => {
          Value::Inline(key, Inlines::Expanded(nodes.into()))
        }
        Content::Blocks(blocks) => Value::Blocks(blocks.into()),
      };
      *selected = Some(value.clone());
      value
    };
    if kind == Kind::Blocks {
      Ok(content)
    } else {
      content.extract(kind, &mut self.budget)
    }
  }

  fn find_row_name(
    &mut self,
    slot: Option<&Slot<'a>>,
    table: TableRef,
    operands: &mut Vec<Value<'a>>,
    depth: &mut usize,
  ) -> Check<Value<'a>> {
    let Some(Value::Text(name)) = operands.pop() else {
      unreachable!("typed row name");
    };
    let query =
      select(&self.tables, slot, table)?.row_name(name)?;
    let row = self
      .search(query, depth)?
      .ok_or("一致する行名がありません")?;
    Ok(Value::Number(
      self.tables[&row.table].index(row, Axis::Row) as f64,
    ))
  }

  fn find_cell(
    &mut self,
    slot: Option<&Slot<'a>>,
    table: TableRef,
    spec: Lookup,
    operands: &mut Vec<Value<'a>>,
    depth: &mut usize,
  ) -> Check<Option<Slot<'a>>> {
    let query = select(&self.tables, slot, table)?.search(
      spec,
      operands,
      &mut self.budget,
      &mut self.inputs,
    )?;
    self.search(query, depth)
  }

  fn search(
    &mut self,
    query: Search,
    depth: &mut usize,
  ) -> Check<Option<Slot<'a>>> {
    match self.strategy {
      Strategy::Indexed => self.lookup(query, depth),
      #[cfg(any(test, feature = "formula-metrics"))]
      Strategy::Direct => self.direct_lookup(query, depth),
    }
  }

  fn extract_cell(
    &mut self,
    cell: Slot<'a>,
    kind: Kind,
    depth: &mut usize,
  ) -> Check<Value<'a>> {
    self
      .dependency(cell, depth)?
      .extract(kind, &mut self.budget)
  }

  fn program(
    &mut self,
    target: Target<'a>,
    source: &str,
  ) -> Result<(parser::Program, Option<&'a Selection>), Issue>
  {
    let placement = match target {
      Target::Cell(_) => Placement::Cell,
      Target::Body(_, placement) => placement,
    };
    let program = parse(source, placement)?;
    let input = match target {
      Target::Body(output, _) => {
        output.formula.input.as_deref()
      }
      Target::Cell(slot) => match slot.cell {
        Cell::Function { formula, .. } => {
          formula.input.as_deref()
        }
        _ => None,
      },
    };
    program.check_input(input)?;
    if self.preview.is_some_and(|(key, _)| key == target.key())
    {
      self.language_version = Some(program.language_version());
    }
    self
      .budget
      .step(program.tokens)
      .map_err(|e| Issue::at(0, source.len(), e))?;
    Ok((program, input))
  }

  // Keep recursive frames small: a linked input can evaluate another
  // document while a full chain of formula dependencies is active.
  fn execute(
    &mut self,
    target: Target<'a>,
    source: &str,
    depth: &mut usize,
  ) -> Result<Value<'a>, Box<Issue>> {
    let (program, input) = self.program(target, source)?;
    let slot = match &target {
      Target::Cell(slot) => Some(slot),
      Target::Body(..) => None,
    };
    let mut selected = None;
    let mut operands = Vec::new();
    let mut instructions = program.instructions.into_iter();
    while let Some(instruction) = instructions.next() {
      let at = |e| {
        Box::new(Issue::at(
          instruction.start,
          instruction.end,
          e,
        ))
      };
      self.budget.step(1).map_err(at)?;
      let value = match instruction.op {
        Op::Number(n) => Ok(Value::Number(n)),
        Op::Text(s) => Ok(Value::Text(s.into())),
        Op::Sign(negative) => {
          let n = number(&mut operands);
          Ok(Value::Number(if negative { -n } else { n }))
        }
        Op::Binary(op) => binary(op, &mut operands),
        Op::Index(axis) => {
          let slot = slot.expect("typed cell context");
          Ok(Value::Number(
            self.tables[&slot.table].index(*slot, axis) as f64,
          ))
        }
        Op::Selected(kind) => self.read_selected(
          target.key(),
          input.expect("checked input"),
          kind,
          &mut selected,
        ),
        Op::Result(region, key, kind) => {
          self.named_result(region, key, kind, depth)
        }
        Op::List(table) => self
          .bounds(
            slot,
            table,
            Area::Line(Axis::Column),
            &mut operands,
          )
          .and_then(|bounds| self.list(bounds, depth)),
        Op::Count(table, axis) => {
          select(&self.tables, slot, table)
            .map(|grid| Value::Number(grid.count(axis) as f64))
        }
        Op::Read(reference, kind) => self
          .resolve_cell(slot, reference, &mut operands)
          .and_then(|cell| {
            self.extract_cell(cell, kind, depth)
          }),
        Op::RowName(table) => {
          self.find_row_name(slot, table, &mut operands, depth)
        }
        Op::Lookup {
          table,
          spec,
          kind,
          fallback,
        } => {
          let Some(cell) = self
            .find_cell(slot, table, spec, &mut operands, depth)
            .map_err(at)?
          else {
            if fallback == 0 {
              return Err(at(
                "検索に一致するセルがありません".into(),
              ));
            }
            continue;
          };
          if fallback > 0 {
            instructions.nth(fallback - 1);
          }
          self.extract_cell(cell, kind, depth)
        }
        Op::Aggregate(table, area, stat) => self
          .bounds(slot, table, area, &mut operands)
          .and_then(|bounds| match self.strategy {
            Strategy::Indexed => {
              self.aggregate(bounds, stat, depth)
            }
            #[cfg(any(test, feature = "formula-metrics"))]
            Strategy::Direct => {
              self.direct_aggregate(bounds, stat, depth)
            }
          })
          .map(Value::Number),
      }
      .map_err(at)?;
      operands.push(value);
    }
    Ok(operands.pop().expect("one expression"))
  }
}

fn binary<'a>(
  op: char,
  operands: &mut Vec<Value<'a>>,
) -> Check<Value<'a>> {
  let b = number(operands);
  let a = number(operands);
  let n = match op {
    '+' => a + b,
    '-' => a - b,
    '*' => a * b,
    '/' | '%' if b == 0.0 => {
      return Err("0 で割れません".into());
    }
    '/' => a / b,
    '%' => a % b,
    _ => unreachable!("typed operator"),
  };
  if !n.is_finite() {
    return Err("計算結果が有限の数値ではありません".into());
  }
  Ok(Value::Number(n))
}

fn number(stack: &mut Vec<Value<'_>>) -> f64 {
  let Some(Value::Number(n)) = stack.pop() else {
    unreachable!("typed numeric operand")
  };
  n
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  #[test]
  fn preview_can_replace_an_ordinary_cell_without_mutating_the_draft()
   {
    let body = serde_json::from_str::<Body>(include_str!(
      "../../tests/fixtures/functions.json"
    ))
    .unwrap()
    .validate_draft()
    .unwrap();
    let preview = |key: &str, source: &str| {
      let result = body
        .evaluate_draft(Some(key.into()), Some(source.into()))
        .unwrap();
      let value = serde_json::to_value(result).unwrap();
      assert_eq!(value.as_object().unwrap().len(), 1);
      value[key].clone()
    };
    assert_eq!(
      preview("ageCell000A", "1 + 2"),
      json!({"kind":"number","text":"3"})
    );
    assert_eq!(
      preview("ageCell000A", "cell_ref(self, 0, 1).number()")["message"],
      "セル参照が循環しています"
    );
    assert_eq!(preview("heading001A", "1")["kind"], "error");
    let issue = preview("doubled000A", r#""日本語" + 1"#);
    assert_eq!(issue["start"], 12);
    assert_eq!(issue["end"], 13);
    assert_eq!(preview("doubled000A", "-1")["text"], "-1");
    assert!(
      body
        .evaluate_draft(Some("ageCell000A".into()), None)
        .is_err()
    );
    assert!(
      body
        .evaluate_draft(
          Some("aaaaaaaaaaA".into()),
          Some("42".into())
        )
        .is_err()
    );
    let actual = serde_json::to_value(
      body.evaluate_draft(None, None).unwrap(),
    )
    .unwrap();
    assert_eq!(actual["doubled000A"]["text"], "48");
  }
}
