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
      Block::Reference { .. }
      | Block::Function(_)
      | Block::HorizontalRule { .. } => Continue(()),
      Block::Image(image) => {
        self.push(&image.alt)?;
        self.push(&image.element_description)
      }
      Block::Code { text, .. } => self.push(text),
      Block::Quote { children, .. } => {
        children.iter().try_for_each(|block| self.block(block))
      }
      Block::Collapse {
        title, children, ..
      }
      | Block::Box {
        title, children, ..
      } => {
        if let Some(title) = title {
          self.push(title)?;
        }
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
      Block::Table { header, body } => {
        if let Some(name) = &header.metadata.display_name {
          self.push(name)?;
        }
        body.rows.iter().try_for_each(|row| {
          self.push(&row_text(row, inline_text))
        })
      }
    }
  }
}

pub(super) fn inline_text(nodes: &[Inline]) -> String {
  collect_inline_text(nodes, &mut |_, _, _| {})
}

pub(super) fn export_inline_text(nodes: &[Inline]) -> String {
  collect_inline_text(nodes, &mut |output, reading, _| {
    output.push('（');
    output.push_str(reading);
    output.push('）');
  })
}

pub(super) fn collect_inline_text(
  nodes: &[Inline],
  on_ruby: &mut impl FnMut(&mut String, &str, usize),
) -> String {
  fn append(
    nodes: &[Inline],
    output: &mut String,
    on_ruby: &mut impl FnMut(&mut String, &str, usize),
  ) {
    let mut after_image = false;
    for node in nodes {
      let start = output.len();
      let image = matches!(node, Inline::Image(_));
      match node {
        Inline::Text { text, .. }
        | Inline::Code { text, .. } => output.push_str(text),
        Inline::Image(image) => append_image_text(
          output,
          &image.alt,
          &image.element_description,
        ),
        Inline::Ruby {
          reading, children, ..
        } => {
          let start = output.len();
          append(children, output, on_ruby);
          on_ruby(output, reading, start);
        }
        _ => append(node.children(), output, on_ruby),
      }
      // A text-only fallback should not join the image label to a
      // neighboring word. Preserve explicit whitespace and line breaks.
      if start != output.len() {
        if (image || after_image)
          && start > 0
          && !output[..start].ends_with(char::is_whitespace)
          && !output[start..].starts_with(char::is_whitespace)
        {
          output.insert(start, ' ');
        }
        after_image = image;
      }
    }
  }
  let mut text = String::new();
  append(nodes, &mut text, on_ruby);
  text
}

pub(super) fn row_text(
  row: &Row,
  render_inline: fn(&[Inline]) -> String,
) -> String {
  let Row::TableRow { cols, .. } = row;
  cols
    .iter()
    .filter_map(|cell| match cell {
      Cell::Inline { children, .. } => {
        Some(cell_text(children, render_inline))
      }
      Cell::Function { formula, .. } => {
        Some(single_line_text(&formula.source))
      }
      Cell::Dummy { .. } => None,
    })
    .collect::<Vec<_>>()
    .join("\t")
}

pub(super) fn cell_text(
  children: &[Inline],
  render_inline: fn(&[Inline]) -> String,
) -> String {
  // A line break or tab inside a cell must not look like a row or cell boundary.
  single_line_text(&render_inline(children))
}

pub(super) fn append_image_text(
  output: &mut String,
  alt: &str,
  description: &str,
) {
  output.push_str(alt);
  if !alt.is_empty() && !description.is_empty() {
    output.push(' ');
  }
  output.push_str(description);
}

pub(crate) fn single_line_text(text: &str) -> String {
  text
    .replace("\r\n", "\n")
    .replace(['\r', '\n', '\t', '\u{2028}', '\u{2029}'], " ")
}
