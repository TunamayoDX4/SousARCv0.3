//! Excerpts inspect original headings. Only the selected prose is expanded;
//! an imported heading never changes which sections match a query.
use super::super::{
  Cell, Heading, Row, TableBody, TableHeader,
  plain_text::inline_text,
  reference::{Mode, Snippet},
  table::HeaderPosition,
};
use super::*;
use project::{Render, Site, link, paragraph, text};

const MAX_CHARS: usize = 1200;
const MAX_COLUMNS: usize = 8;
const MAX_ROWS: usize = 4;
const MAX_CELL: usize = 120;

// Expansion and formatting must use the same logical coordinates as
// the excerpt. A visible formula still reads the complete source table.
pub(super) struct Window {
  rows: usize,
}

impl Window {
  pub fn new(header: &TableHeader, lines: usize) -> Self {
    let header_row = header.settings.header_position
      == Some(HeaderPosition::FirstRow);
    Self {
      rows: lines.min(MAX_ROWS + usize::from(header_row)),
    }
  }

  fn columns(&self, cols: &[Cell]) -> usize {
    let mut width = 0;
    for (i, cell) in cols.iter().enumerate() {
      if width >= MAX_COLUMNS {
        return i;
      }
      width = width.saturating_add(match cell {
        Cell::Dummy { count } => count.get() as usize,
        _ => 1,
      });
    }
    cols.len()
  }

  pub fn rows_mut<'a>(
    &self,
    body: &'a mut TableBody,
  ) -> impl Iterator<Item = &'a mut [Cell]> {
    body.rows.iter_mut().take(self.rows).map(
      |Row::TableRow { cols, .. }| {
        let end = self.columns(cols);
        &mut cols[..end]
      },
    )
  }
}

enum Part<'a> {
  Heading(&'a Heading),
  Title(&'a str),
  Leaf(&'a Block),
}

fn visit(
  blocks: &[Block],
  opts: &Snippet,
  purpose: Purpose,
  emit: &mut impl FnMut(Part<'_>) -> bool,
) {
  let terms: Vec<_> = opts
    .query
    .as_deref()
    .unwrap_or_default()
    .split_whitespace()
    .map(str::to_lowercase)
    .collect();
  let mut filter = Filter {
    purpose,
    mode: opts.mode.unwrap_or_default(),
    depth: if opts.target.is_some() {
      1
    } else {
      opts.depth.unwrap_or(6) as usize
    },
    terms,
    path: Vec::new(),
  };
  filter.walk(blocks, true, emit);
}

struct Filter<'a> {
  purpose: Purpose,
  mode: Mode,
  depth: usize,
  terms: Vec<String>,
  path: Vec<&'a str>,
}

impl<'a> Filter<'a> {
  fn matches(&self) -> bool {
    if self.terms.is_empty() {
      return true;
    }
    let path = self.path.join(" ").to_lowercase();
    self.terms.iter().all(|term| path.contains(term))
  }

  fn walk(
    &mut self,
    blocks: &'a [Block],
    include: bool,
    emit: &mut impl FnMut(Part<'_>) -> bool,
  ) -> bool {
    blocks.iter().all(|block| match block {
      Block::Section {
        heading, children, ..
      } => {
        if self.path.len() >= self.depth {
          return true;
        }
        self.path.push(&heading.title);
        let matched = self.matches();
        let more = (!matched || emit(Part::Heading(heading)))
          && self.walk(
            children,
            matched && self.mode != Mode::Headings,
            emit,
          );
        self.path.pop();
        more
      }
      Block::Quote { children, .. } => {
        self.walk(children, include, emit)
      }
      Block::Collapse { title, .. }
        if self.purpose.omit_collapses() =>
      {
        !include
          || title
            .as_deref()
            .is_none_or(|s| emit(Part::Title(s)))
      }
      Block::Box {
        title, children, ..
      }
      | Block::Collapse {
        title, children, ..
      } => {
        (!include
          || title
            .as_deref()
            .is_none_or(|s| emit(Part::Title(s))))
          && self.walk(children, include, emit)
      }
      Block::List { children, .. } => children.iter().all(
        |ListItem::ListItem { children, .. }| {
          self.walk(children, include, emit)
        },
      ),
      Block::Reference {
        spec: Reference::Snippet(_) | Reference::Index { .. },
        ..
      }
      | Block::HorizontalRule { .. } => true,
      // A list can fill several lines and an empty value none. Check
      // the excerpt bounds between outputs, before following more inputs.
      Block::Function(region)
        if include && region.outputs.len() > 1 =>
      {
        region.outputs.iter().all(|output| {
          emit(Part::Leaf(&output_block(region, output)))
        })
      }
      _ => !include || emit(Part::Leaf(block)),
    })
  }
}

impl Render<'_> {
  pub(super) fn snippet(
    &mut self,
    document: Uuid,
    source: &Snapshot,
    site: Site,
    selected: &Selection<'_>,
    opts: &Snippet,
    nesting: usize,
  ) -> Result<Result<Vec<Block>, Issue>> {
    let mut excerpt = Excerpt::new(opts, &source.title);
    let mut error = None;
    visit(
      selected.selected(),
      opts,
      self.purpose(),
      &mut |part| {
        if excerpt.full() {
          excerpt.truncated = true;
          return false;
        }
        match part {
          Part::Heading(heading) => excerpt.heading(heading),
          Part::Title(title) => excerpt.body(title, false),
          Part::Leaf(
            block @ Block::Paragraph { children, .. },
          ) if !super::has_inline(block) => {
            // Authored keys do not identify hidden display markers.
            excerpt.body(&inline_text(children), false)
          }
          Part::Leaf(
            block @ (Block::Reference { .. }
            | Block::Table { .. }
            | Block::Function(_)
            | Block::Paragraph { .. }),
          ) => {
            if excerpt.bounds.section == 0 {
              excerpt.truncated = true;
              return true;
            }
            let copies = match self.copy(
              std::slice::from_ref(block),
              document,
              site,
              Some(excerpt.bounds),
              nesting,
            ) {
              Ok(Ok(copies)) => copies,
              failed => {
                error = Some(failed);
                return false;
              }
            };
            for block in copies {
              excerpt.block(&block, self);
            }
          }
          Part::Leaf(block) => excerpt.block(block, self),
        }
        true
      },
    );
    if let Some(error) = error {
      return error;
    }
    if excerpt.content.is_empty() {
      return Ok(Err(Issue::Empty));
    }
    excerpt.mark_omission();
    let mut blocks = Vec::new();
    for (mut block, hidden) in excerpt.content {
      self.generated(&mut block, site, hidden)?;
      blocks.push(block);
    }
    let mut href = format!("sarcdoc:{document}");
    if let Some(anchor) = &selected.anchor {
      href.push('#');
      href.push_str(anchor);
    }
    let mut attribution =
      paragraph(vec![link(href, &excerpt.attribution)]);
    self.generated(&mut attribution, site, true)?;
    blocks.push(attribution);
    Ok(Ok(blocks))
  }
}

// Each selected value is expanded with the allowance at its use site.
// Copying just the counters avoids aliasing the visible output or carrying
// its attribution through an evaluator or a nested reference.
#[derive(Clone, Copy)]
pub(super) struct Bounds {
  chars: usize,
  small_heading: bool,
  keep_breaks: bool,
  remaining: usize,
  pub(super) lines: usize,
  section: usize,
}

pub(super) struct Excerpt {
  content: Vec<(Block, bool)>,
  attribution: String,
  pub(super) bounds: Bounds,
  truncated: bool,
}

impl Excerpt {
  pub(super) fn cursor(bounds: Bounds) -> Self {
    Self {
      bounds,
      content: Vec::new(),
      attribution: String::new(),
      truncated: false,
    }
  }

  fn new(options: &Snippet, title: &str) -> Self {
    let attribution = format!("出典　{}", shorten(title, 256));
    let remaining = MAX_CHARS - attribution.chars().count();
    let chars = usize::from(options.chars.unwrap_or(360));
    Self {
      attribution,
      ..Self::cursor(Bounds {
        small_heading: options.small_heading.unwrap_or(false),
        keep_breaks: options.keep_breaks.unwrap_or(true),
        chars,
        section: chars,
        remaining,
        lines: usize::from(options.lines.unwrap_or(24)),
      })
    }
  }

  pub(super) fn body_full(&self) -> bool {
    self.full() || self.bounds.section == 0
  }

  pub(super) fn full(&self) -> bool {
    self.bounds.lines == 0 || self.bounds.remaining == 0
  }

  // Keep the ellipsis on the last visible line. The attribution has its
  // own line and its length has already been reserved from MAX_CHARS.
  fn mark_omission(&mut self) {
    if !std::mem::take(&mut self.truncated) {
      return;
    }
    let Some((block, false)) = self.content.last_mut() else {
      return;
    };
    let (end, full) = match block {
      Block::Paragraph { children, .. } => {
        match children.last_mut() {
          Some(
            Inline::Small { children, .. }
            | Inline::Strong { children, .. },
          ) => (children.last_mut(), false),
          leaf => (leaf, self.bounds.section == 0),
        }
      }
      Block::Table { body, .. } => {
        let Some(Row::TableRow { cols, .. }) =
          body.rows.last_mut()
        else {
          return;
        };
        let Some(Cell::Inline { children, .. }) =
          cols.last_mut()
        else {
          return;
        };
        let full = self.bounds.section == 0
          || matches!(children.last(),
          Some(Inline::Text { text, .. }) if text.chars().count() >= MAX_CELL);
        (children.last_mut(), full)
      }
      _ => return,
    };
    if let Some(Inline::Text { text, .. }) = end {
      if text.ends_with('…') {
        return;
      }
      if full || self.bounds.remaining == 0 {
        if text.pop().is_none() {
          return;
        }
      } else {
        self.bounds.remaining -= 1;
        self.bounds.section =
          self.bounds.section.saturating_sub(1);
      }
      text.push('…');
    }
  }

  pub(super) fn heading(&mut self, heading: &Heading) {
    // A cut in this section should never mark an unrelated later section.
    self.mark_omission();
    self.bounds.section = self.bounds.chars;
    let Some(title) = self.take(&heading.title, true) else {
      return;
    };
    let children = vec![text(&title)];
    let title = if self.bounds.small_heading {
      Inline::Small {
        key: None,
        children,
      }
    } else {
      Inline::Strong {
        key: None,
        children,
      }
    };
    self.content.push((paragraph(vec![title]), false));
  }

  pub(super) fn body(&mut self, value: &str, hidden: bool) {
    if let Some(value) = self.take(value, false) {
      self
        .content
        .push((paragraph(vec![text(&value)]), hidden));
    }
  }

  fn take(
    &mut self,
    value: &str,
    heading: bool,
  ) -> Option<String> {
    if value.trim().is_empty() {
      return None;
    }
    let budget = if heading {
      self.bounds.remaining
    } else {
      self.bounds.remaining.min(self.bounds.section)
    };
    if self.bounds.lines == 0 || budget == 0 {
      self.truncated = true;
      return None;
    }
    let mut out = String::new();
    let mut used = 0;
    let mut lines = 1;
    let keep = self.bounds.keep_breaks;
    let mut chars = value.trim().chars().peekable();
    while let Some(mut ch) = chars.next() {
      if ch == '\r' {
        chars.next_if_eq(&'\n');
      }
      if matches!(ch, '\r' | '\n' | '\u{2028}' | '\u{2029}') {
        ch = if keep { '\n' } else { ' ' };
      }
      if used == budget
        || (ch == '\n' && lines == self.bounds.lines)
      {
        if used == budget {
          out.pop();
        } else {
          used += 1;
        }
        out.push('…');
        break;
      }
      used += 1;
      lines += usize::from(ch == '\n');
      out.push(ch);
    }
    self.bounds.lines -= lines;
    self.bounds.remaining -= used;
    if !heading {
      self.bounds.section -= used;
    }
    Some(out)
  }

  pub(super) fn block(
    &mut self,
    block: &Block,
    render: &Render<'_>,
  ) {
    if self.full() {
      self.truncated = true;
      return;
    }
    match block {
      Block::Section {
        heading, children, ..
      } => {
        self.heading(heading);
        for child in children {
          self.block(child, render);
        }
      }
      Block::Quote { children, .. } => {
        for child in children {
          self.block(child, render);
        }
      }
      Block::Box {
        title, children, ..
      }
      | Block::Collapse {
        title, children, ..
      } => {
        if let Some(title) = title {
          self.body(title, false);
        }
        for child in children {
          self.block(child, render);
        }
      }
      Block::List { children, .. } => {
        for ListItem::ListItem { children, .. } in children {
          for child in children {
            self.block(child, render);
          }
        }
      }
      Block::Paragraph { key, children } => self.body(
        &excerpt_text(children, render),
        render.hidden(*key),
      ),
      Block::Image(image) => self.body(&image.alt, false),
      Block::Code { text, .. } => self.body(text, false),
      Block::Table { header, body } => {
        self.table(header, body, render)
      }
      Block::Function(_) | Block::Reference { .. } => {
        // An exhausted section skips the read, but the next heading
        // still needs to mark this section's omission.
        self.truncated = true;
      }
      Block::HorizontalRule { .. } => {}
    }
  }

  // Advance through exactly the same clipped text during expansion and
  // final projection. Hidden failures do not consume the next cell's space.
  pub(super) fn cell(
    &mut self,
    key: Option<NodeKey>,
    children: &[Inline],
    render: &Render<'_>,
  ) -> String {
    if render.hidden(key) {
      return String::new();
    }
    let value = excerpt_text(children, render)
      .split_whitespace()
      .collect::<Vec<_>>()
      .join(" ");
    let limit = MAX_CELL
      .min(self.bounds.remaining)
      .min(self.bounds.section);
    let clipped = shorten(&value, limit);
    let used = clipped.chars().count();
    self.truncated |= limit == 0 && !value.is_empty();
    self.bounds.remaining -= used;
    self.bounds.section -= used;
    clipped
  }

  // Clip logical coordinates, including dummy runs. Do not retain a span
  // pointing outside the excerpt or allocate every cell of a huge merged row.
  fn table(
    &mut self,
    header: &TableHeader,
    body: &TableBody,
    render: &Render<'_>,
  ) {
    let limit = Window::new(header, self.bounds.lines).rows;
    let mut rows = Vec::new();
    let mut width = 0;
    for Row::TableRow { cols, .. } in &body.rows {
      if rows.len() == limit
        || self.bounds.remaining.min(self.bounds.section) == 0
      {
        self.truncated = true;
        break;
      }
      let mut values = Vec::new();
      for cell in cols {
        let room = MAX_COLUMNS - values.len();
        if room == 0 {
          self.truncated = true;
          break;
        }
        if self.bounds.remaining.min(self.bounds.section) == 0 {
          self.truncated = true;
          break;
        }
        match cell {
          Cell::Dummy { count } => {
            let count = count.get() as usize;
            self.truncated |= count > room;
            values.resize(
              values.len() + count.min(room),
              String::new(),
            );
          }
          Cell::Inline { key, children, .. } => {
            values.push(self.cell(*key, children, render));
          }
          Cell::Function { .. } => {
            unreachable!("calculated cell")
          }
        }
      }
      width = width.max(values.len());
      rows.push(values);
      self.bounds.lines -= 1;
    }
    if rows.is_empty() || width == 0 {
      return;
    }
    let rows = rows
      .into_iter()
      .map(|mut values| {
        values.resize(width, String::new());
        let cols = values
          .into_iter()
          .map(|value| Cell::Inline {
            key: None,
            rowspan: None,
            colspan: None,
            children: vec![text(&value)],
          })
          .collect();
        Row::TableRow { key: None, cols }
      })
      .collect();
    let mut header = header.clone();
    header.metadata.key = None;
    header.metadata.id = None;
    header.metadata.description = None;
    header.metadata.display_name = None;
    self.content.push((
      Block::Table {
        header,
        body: TableBody { rows },
      },
      false,
    ));
    self.mark_omission();
  }
}

// Failed insertions must not become searchable prose in a flattened excerpt.
fn excerpt_text(
  nodes: &[Inline],
  render: &Render<'_>,
) -> String {
  let visible = |n: &Inline| {
    !render.hidden(Some(super::super::external::inline_key(n)))
  };
  if nodes.iter().all(visible) {
    return inline_text(nodes);
  }
  let mut out = String::new();
  for run in nodes.split(|n| !visible(n)) {
    if !run.is_empty() {
      if !out.is_empty() {
        out.push(' ');
      }
      out.push_str(&inline_text(run));
    }
  }
  out
}

fn shorten(value: &str, max: usize) -> String {
  if max == 0 {
    return String::new();
  }
  let mut chars = value.chars();
  let mut clipped =
    chars.by_ref().take(max).collect::<String>();
  if chars.next().is_some() {
    clipped.pop();
    clipped.push('…');
  }
  clipped
}
