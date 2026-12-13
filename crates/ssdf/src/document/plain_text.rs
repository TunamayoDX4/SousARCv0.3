use super::{Block, Cell, Document, Inline, ListItem, Row};
use std::ops::ControlFlow::{self, Break, Continue};

const MAX_LINES: usize = 5;
const MAX_CHARS: usize = 400;

impl Document {
  /// Returns the first five nonempty body lines with a 400-character limit.
  pub fn collection_snippet(
    &self,
    title: &str,
  ) -> Option<String> {
    let Block::Section {
      heading, children, ..
    } = &self.0.root
    else {
      unreachable!("validated document has a root section");
    };
    let mut snippet = Snippet::default();
    let heading = if heading.title == title {
      Continue(())
    } else {
      snippet.push(&heading.title)
    };
    if heading.is_break()
      || children
        .iter()
        .try_for_each(|block| snippet.block(block))
        .is_break()
    {
      if snippet.text.chars().count() == MAX_CHARS {
        snippet.text.pop();
      }
      snippet.text.push('…');
    }
    (!snippet.text.is_empty()).then_some(snippet.text)
  }
}

#[derive(Default)]
struct Snippet {
  text: String,
  lines: usize,
}

impl Snippet {
  fn push(&mut self, text: &str) -> ControlFlow<()> {
    for line in text.split(['\r', '\n', '\u{2028}', '\u{2029}'])
    {
      let line = line.trim_end();
      if line.is_empty() {
        continue;
      }
      let newline = self.lines > 0;
      let used =
        self.text.chars().count() + usize::from(newline);
      if self.lines == MAX_LINES || used >= MAX_CHARS {
        return Break(());
      }
      if newline {
        self.text.push('\n');
      }
      if let Some((end, _)) =
        line.char_indices().nth(MAX_CHARS - used)
      {
        self.text.push_str(&line[..end]);
        return Break(());
      }
      self.text.push_str(line);
      self.lines += 1;
    }
    Continue(())
  }

  fn block(&mut self, block: &Block) -> ControlFlow<()> {
    match block {
      Block::Section {
        heading, children, ..
      } => {
        self.push(&heading.title)?;
        children.iter().try_for_each(|block| self.block(block))
      }
      Block::Paragraph { children, .. } => {
        self.push(&inline_text(children))
      }
      Block::HorizontalRule { .. } => Continue(()),
      Block::Code { text, .. } => self.push(text),
      Block::Quote { children, .. } => {
        children.iter().try_for_each(|block| self.block(block))
      }
      Block::List { children, .. } => {
        children.iter().try_for_each(
          |ListItem::ListItem { children, .. }| {
            children
              .iter()
              .try_for_each(|block| self.block(block))
          },
        )
      }
      Block::Table {
        caption, children, ..
      } => {
        if let Some(caption) = caption {
          self.push(caption)?;
        }
        children
          .iter()
          .try_for_each(|row| self.push(&row_text(row)))
      }
    }
  }
}

pub(super) fn inline_text(nodes: &[Inline]) -> String {
  fn append(nodes: &[Inline], output: &mut String) {
    for node in nodes {
      match node {
        Inline::Text { text, .. }
        | Inline::Code { text, .. } => output.push_str(text),
        Inline::Strong { children, .. }
        | Inline::Emphasis { children, .. }
        | Inline::Italic { children, .. }
        | Inline::Small { children, .. }
        | Inline::Strike { children, .. }
        | Inline::Link { children, .. } => {
          append(children, output)
        }
      }
    }
  }
  let mut text = String::new();
  append(nodes, &mut text);
  text
}

pub(super) fn row_text(row: &Row) -> String {
  let Row::TableRow { children, .. } = row;
  let mut text = String::new();
  for (index, Cell::TableCell { children, .. }) in
    children.iter().enumerate()
  {
    if index > 0 {
      text.push('\t');
    }
    // A line break or tab inside a cell must not look like a row or cell boundary.
    text.push_str(&single_line_text(&inline_text(children)));
  }
  text
}

pub(crate) fn single_line_text(text: &str) -> String {
  text
    .replace("\r\n", "\n")
    .replace(['\r', '\n', '\t', '\u{2028}', '\u{2029}'], " ")
}
