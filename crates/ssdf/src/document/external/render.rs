use super::super::{
  Block, Document, Inline, ListItem, Row, validate_link,
};
use super::{
  Subtree, code_language, code_requires_html,
  markdown_code_html, preserve_markdown_link,
};
use anyhow::{Context, Result};
use comrak::{
  Arena, Node, Options, format_commonmark, format_html, html,
  nodes::{
    ListDelimType, NodeCode, NodeCodeBlock, NodeHeading,
    NodeHtmlBlock, NodeLink, NodeList, NodeValue as V,
  },
};
use serde::Deserialize;
use serde_json::Value;

mod metadata;
mod table;
mod text;
pub(crate) use text::render_text;

pub(crate) fn render(
  metadata: &Value,
  include_metadata: bool,
  body: Option<&Value>,
  markdown: bool,
) -> Result<String> {
  let arena = Arena::new();
  let renderer = Renderer {
    arena: &arena,
    markdown,
  };
  let root = arena.alloc(V::Document.into());
  let title = if include_metadata {
    metadata::title(metadata)
  } else {
    body
      .and_then(|node| node.pointer("/heading/title"))
      .and_then(Value::as_str)
  };
  if include_metadata {
    renderer.metadata(root, metadata);
    if let Some(body) = body {
      let document = Document::deserialize(body)
        .context("decode export document")?;
      renderer.block(root, &document.0.root);
    }
  } else if let Some(body) = body {
    renderer.subtree(root, Subtree::parse(body)?)?;
  }

  let mut options = Options::default();
  options.extension.autolink = true;
  options.extension.strikethrough = true;
  options.extension.table = true;
  options.extension.tasklist = true;
  options.render.prefer_fenced = true;
  if markdown {
    let mut output = String::new();
    format_commonmark(root, &options, &mut output)?;
    return Ok(output);
  }

  let mut output = String::from(
    "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<title>",
  );
  html::escape(&mut output, title.unwrap_or("SousARC"))?;
  output.push_str("</title>\n<style>.ssdf-emphasis { font-style: normal; text-emphasis: dot; }</style>\n</head>\n<body>\n");
  format_html(root, &options, &mut output)?;
  output.push_str("</body>\n</html>\n");
  Ok(output)
}

struct Renderer<'a> {
  arena: &'a Arena<'a>,
  markdown: bool,
}

// Markdown emphasis delimiters next to a BR can lose their flanking
// condition (for example, an underscore between a tag and a letter).
fn multiline(inlines: &[Inline]) -> bool {
  inlines.iter().any(|node| match node {
    Inline::Text { text, .. } | Inline::Code { text, .. } => {
      text.contains('\n')
    }
    Inline::Strong { children, .. }
    | Inline::Emphasis { children, .. }
    | Inline::Italic { children, .. }
    | Inline::Small { children, .. }
    | Inline::Strike { children, .. }
    | Inline::Link { children, .. } => multiline(children),
  })
}

impl<'a> Renderer<'a> {
  fn append(&self, parent: Node<'a>, value: V) -> Node<'a> {
    let node = self.arena.alloc(value.into());
    parent.append(node);
    node
  }

  fn raw(&self, parent: Node<'a>, html: impl Into<String>) {
    self.append(parent, V::Raw(html.into()));
  }

  fn html_block(&self, parent: Node<'a>, html: String) {
    let value = if self.markdown {
      V::HtmlBlock(NodeHtmlBlock::new(html))
    } else {
      V::Raw(html + "\n")
    };
    self.append(parent, value);
  }

  fn text(&self, parent: Node<'a>, text: &str) {
    self.append(parent, V::Text(text.to_owned().into()));
  }

  fn inline_text(&self, parent: Node<'a>, text: &str) {
    for (index, line) in text.split('\n').enumerate() {
      if index > 0 {
        // An inline tag preserves even leading, adjacent and trailing
        // breaks when the exported Markdown is parsed again.
        self.raw(parent, "<br>");
      }
      if !line.is_empty() {
        self.text(parent, line);
      }
    }
  }

  fn heading(&self, parent: Node<'a>, level: u8, title: &str) {
    let heading =
      self.append(parent, V::Heading(NodeHeading::new(level)));
    self.text(heading, title);
  }

  fn subtree(
    &self,
    root: Node<'a>,
    node: Subtree,
  ) -> Result<()> {
    match node {
      Subtree::Block(block) => self.block(root, &block),
      Subtree::Item(item) => self.list(root, false, &[item]),
      Subtree::Row(row) => {
        self.table(root, None, None, None, &[row])?
      }
      Subtree::Cell(cell) => {
        self.table(
          root,
          None,
          None,
          None,
          &[Row::TableRow {
            key: None,
            children: vec![cell],
          }],
        )?;
      }
      Subtree::Inline(inline) => {
        let paragraph = self.append(root, V::Paragraph);
        self.inlines(paragraph, &[inline]);
      }
    }
    Ok(())
  }

  fn block(&self, parent: Node<'a>, block: &Block) {
    match block {
      Block::Section {
        anchor,
        heading,
        children,
      } => {
        if !self.markdown {
          if let Some(anchor) = anchor {
            self.raw(
              parent,
              format!(
                "<section id=\"{}\">\n",
                String::from(*anchor)
              ),
            );
          } else {
            self.raw(parent, "<section>\n");
          }
        }
        self.heading(parent, heading.level.0, &heading.title);
        self.blocks(parent, children);
        if !self.markdown {
          self.raw(parent, "</section>\n");
        }
      }
      Block::Paragraph { children, .. } => {
        let paragraph = self.append(parent, V::Paragraph);
        self.inlines(paragraph, children);
      }
      Block::HorizontalRule { .. } => {
        // A literal block keeps Comrak's blank lines and container
        // prefixes without its five-dash thematic break spelling.
        let rule = if self.markdown { "---" } else { "<hr>" };
        self.html_block(parent, rule.into());
      }
      Block::Code { language, text, .. } => {
        // CommonMark also treats bare carriage returns as line breaks, so
        // normalize them before formatting the surrounding quote/list prefix.
        let text = if self.markdown && text.contains('\r') {
          text.replace("\r\n", "\n").replace('\r', "\n")
        } else {
          text.clone()
        };
        self.append(
          parent,
          V::CodeBlock(Box::new(NodeCodeBlock::fenced(
            code_language(language),
            text,
          ))),
        );
      }
      Block::Quote { children, .. } => {
        let quote = self.append(parent, V::BlockQuote);
        self.blocks(quote, children);
      }
      Block::List {
        ordered, children, ..
      } => self.list(parent, *ordered, children),
      Block::Table {
        anchor,
        caption,
        header_position,
        children,
      } => {
        self
          .table(
            parent,
            *anchor,
            caption.as_deref(),
            *header_position,
            children,
          )
          .expect("writing HTML to a String");
      }
    }
  }

  fn blocks(&self, parent: Node<'a>, children: &[Block]) {
    for block in children {
      self.block(parent, block);
    }
  }

  fn list(
    &self,
    parent: Node<'a>,
    ordered: bool,
    children: &[ListItem],
  ) {
    let kind = if ordered {
      NodeList::ordered(1, ListDelimType::Period, false)
    } else {
      NodeList::bullet(b'-', false)
    };
    let list = self.append(parent, V::List(kind.clone()));
    for ListItem::ListItem { children, .. } in children {
      let item = self.append(list, V::Item(kind.clone()));
      self.blocks(item, children);
    }
  }

  fn inlines(&self, parent: Node<'a>, children: &[Inline]) {
    for (index, node) in children.iter().enumerate() {
      let adjacent_code = || {
        matches!(
          index.checked_sub(1).and_then(|i| children.get(i)),
          Some(Inline::Code { .. })
        ) || matches!(
          children.get(index + 1),
          Some(Inline::Code { .. })
        )
      };
      match node {
        Inline::Text { text, .. } => {
          self.inline_text(parent, text)
        }
        Inline::Code { text, .. } if text.contains('\n') => {
          self.raw(parent, "<code>");
          self.inline_text(parent, text);
          self.raw(parent, "</code>");
        }
        Inline::Code { text, .. } => {
          // CommonMark code spans fold newlines and can collide with adjacent
          // delimiters. Use escaped HTML when the literal needs those bytes.
          if self.markdown
            && (code_requires_html(text) || adjacent_code())
          {
            self.raw(parent, markdown_code_html(text));
          } else {
            self.append(parent, V::Code(NodeCode::new(text)));
          }
        }
        Inline::Strong { children, .. }
          if self.markdown && multiline(children) =>
        {
          self.mark(parent, "<strong>", "</strong>", children)
        }
        Inline::Strong { children, .. } => {
          let strong =
            self.append(parent, V::Strong(Default::default()));
          self.inlines(strong, children);
        }
        Inline::Emphasis { children, .. }
          if self.markdown && !multiline(children) =>
        {
          let emphasis =
            self.append(parent, V::Emph(Default::default()));
          self.inlines(emphasis, children);
        }
        Inline::Emphasis { children, .. } => self.mark(
          parent,
          "<em class=\"ssdf-emphasis\">",
          "</em>",
          children,
        ),
        Inline::Italic { children, .. } => {
          self.mark(parent, "<i>", "</i>", children)
        }
        Inline::Small { children, .. } => {
          self.mark(parent, "<small>", "</small>", children)
        }
        Inline::Strike { children, .. }
          if self.markdown && !multiline(children) =>
        {
          let strike = self.append(
            parent,
            V::Strikethrough(Default::default()),
          );
          self.inlines(strike, children);
        }
        Inline::Strike { children, .. } => {
          self.mark(parent, "<s>", "</s>", children)
        }
        Inline::Link { href, children, .. } => {
          let target = if validate_link(href).is_ok() {
            let link = self.append(
              parent,
              V::Link(Box::new(NodeLink::new(href, ""))),
            );
            if self.markdown {
              preserve_markdown_link(self.arena, link);
            }
            link
          } else {
            parent
          };
          self.inlines(target, children);
        }
      }
    }
  }

  fn mark(
    &self,
    parent: Node<'a>,
    start: &'static str,
    end: &'static str,
    children: &[Inline],
  ) {
    self.raw(parent, start);
    self.inlines(parent, children);
    self.raw(parent, end);
  }
}
