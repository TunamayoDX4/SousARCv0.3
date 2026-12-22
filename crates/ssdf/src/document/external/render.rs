use super::super::{
  Block, BoxKind, Document, Inline, ListItem, Row,
  plain_text::append_image_text, validate_link,
};
use super::{
  Focus, Node as Source, Subtree, code_language,
  code_requires_html, markdown_code_html,
  preserve_markdown_link, single_line_html,
};
use crate::external::ImageKind;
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
use std::slice;

mod annotated;
mod metadata;
mod table;
mod text;

use annotated::Annotations;
pub(crate) use annotated::annotated;
pub(super) use table::header_position;

enum View<'a> {
  Metadata,
  Document(Option<&'a Block>),
  Subtree(Source<'a>, Vec<Source<'a>>),
  Blocks(&'a [Block]),
}

impl<'a> View<'a> {
  fn projected(
    document: &'a Document,
    focus: Focus,
  ) -> Result<Self> {
    let root = &document.0.root;
    Ok(match focus {
      Focus::Document => Self::Document(Some(root)),
      Focus::Section => {
        Self::Subtree(Source::Block(root), vec![])
      }
      Focus::Open(key) | Focus::TablePart(key) => {
        let mut ancestors = Vec::new();
        let node = Source::Block(root)
          .find(
            &mut |n| n.descriptor().0 == key,
            &mut ancestors,
          )
          .context("missing projected selection")?;
        Self::Subtree(node, ancestors)
      }
      Focus::Children | Focus::Inline => {
        let Block::Section { children, .. } = root else {
          unreachable!()
        };
        // A synthetic paragraph must disappear with an empty inline result.
        if matches!(focus, Focus::Inline)
          && matches!(children.as_slice(), [Block::Paragraph {children,..}] if children.is_empty())
        {
          Self::Blocks(&[])
        } else {
          Self::Blocks(children)
        }
      }
    })
  }

  fn title(&self, metadata: &'a Value) -> Option<&'a str> {
    match self {
      Self::Metadata | Self::Document(_) => {
        metadata::title(metadata)
      }
      Self::Subtree(
        Source::Block(Block::Section { heading, .. }),
        _,
      ) => Some(&heading.title),
      _ => None,
    }
  }

  fn write<'b>(
    &self,
    renderer: &mut Renderer<'b, '_>,
    root: Node<'b>,
  ) -> Result<()> {
    match self {
      Self::Subtree(node, path) => {
        renderer.subtree(root, *node, path)?
      }
      Self::Blocks(blocks) => renderer.blocks(root, blocks),
      Self::Document(Some(block)) => {
        renderer.block(root, block)
      }
      Self::Document(None) | Self::Metadata => {}
    }
    Ok(())
  }
}

// A projection can contain repeated table names and nested H1s. Render
// the display tree directly without passing it through SSDF validation.
pub(in crate::document) fn resolved(
  metadata: &Value,
  document: &Document,
  focus: Focus,
  format: &str,
) -> Result<String> {
  export(metadata, View::projected(document, focus)?, format)
}

pub(in crate::document) fn resolved_annotated(
  document: &Document,
  focus: Focus,
  options: crate::external::AnnotatedOptions,
) -> Result<crate::external::Annotated> {
  annotated::present(View::projected(document, focus)?, options)
}

pub(crate) fn render(
  metadata: &Value,
  part: &str,
  body: Option<&Value>,
  format: &str,
) -> Result<String> {
  match part {
    "document" => {
      let document = body
        .map(Document::deserialize)
        .transpose()
        .context("decode export document")?;
      export(
        metadata,
        View::Document(document.as_ref().map(|d| &d.0.root)),
        format,
      )
    }
    "metadata" => export(metadata, View::Metadata, format),
    "node" => {
      let subtree =
        Subtree::parse(body.context("missing SSDF subtree")?)?;
      export(
        metadata,
        View::Subtree(subtree.as_node(), vec![]),
        format,
      )
    }
    _ => anyhow::bail!("unsupported export part"),
  }
}

fn export(
  metadata: &Value,
  view: View<'_>,
  format: &str,
) -> Result<String> {
  let markdown = match format {
    "text" => return Ok(text::render_text(metadata, view)),
    "markdown" => true,
    "html" => false,
    _ => anyhow::bail!("unsupported export format"),
  };
  let arena = Arena::new();
  let mut renderer = Renderer {
    arena: &arena,
    markdown,
    annotations: None,
  };
  let root = arena.alloc(V::Document.into());
  let title = view.title(metadata);
  match view {
    View::Document(body) if markdown => {
      if let Some(title) = title
        && !matches!(body, Some(Block::Section { heading, .. })
          if heading.level.0 == 1 && heading.title == title)
      {
        renderer.heading(root, 1, title);
      }
    }
    View::Document(_) | View::Metadata => {
      renderer.metadata(root, metadata)
    }
    _ => {}
  }
  view.write(&mut renderer, root)?;

  let options = render_options();
  if markdown {
    let mut output = String::new();
    format_commonmark(root, &options, &mut output)?;
    return Ok(output);
  }

  let mut output = String::from(
    "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<title>",
  );
  html::escape(&mut output, title.unwrap_or("SousARC"))?;
  output.push_str(concat!(
    "</title>\n<style>",
    ".ssdf-emphasis { font-style: normal; text-emphasis: dot; }\n",
    ".ssdf-box { border: 1px solid; padding: 0.75em; margin-block: 1em; }\n",
    ".ssdf-box > header { font-weight: bold; }",
    "</style>\n</head>\n<body>\n",
  ));
  format_html(root, &options, &mut output)?;
  output.push_str("</body>\n</html>\n");
  Ok(output)
}

fn render_options() -> Options<'static> {
  let mut options = Options::default();
  options.extension.autolink = true;
  options.extension.strikethrough = true;
  options.extension.table = true;
  options.extension.tasklist = true;
  options.render.prefer_fenced = true;
  options
}

struct Renderer<'a, 'b> {
  arena: &'a Arena<'a>,
  markdown: bool,
  annotations: Option<&'b mut Annotations>,
}

// Markdown emphasis delimiters next to a BR can lose their flanking
// condition (for example, an underscore between a tag and a letter).
fn multiline(inlines: &[Inline]) -> bool {
  inlines.iter().any(|node| match node {
    Inline::Text { text, .. } | Inline::Code { text, .. } => {
      text.contains('\n')
    }
    _ => multiline(node.children()),
  })
}

// Expansion can put a mark starting with punctuation directly after a
// word, or join two runs of delimiters (e.g. ~~a~~~~b~~). In either case
// Markdown can display the delimiters literally. Keep native syntax when
// the mark has clear boundaries, otherwise use the existing HTML fallback.
fn markdown_mark(siblings: &[Inline], index: usize) -> bool {
  let children = siblings[index].children();
  let left = match siblings[..index].last() {
    None => true,
    Some(Inline::Text { text, .. }) => {
      text.ends_with(char::is_whitespace)
        || matches!(children.first(), Some(Inline::Text { text, .. })
          if text.starts_with(char::is_alphanumeric))
    }
    _ => false,
  };
  let right = match siblings.get(index + 1) {
    None => true,
    Some(Inline::Text { text, .. }) => {
      text.starts_with(char::is_whitespace)
        || matches!(children.last(), Some(Inline::Text { text, .. })
          if text.ends_with(char::is_alphanumeric))
    }
    _ => false,
  };
  left && right && !multiline(children)
}

impl<'a> Renderer<'a, '_> {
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
    &mut self,
    root: Node<'a>,
    node: Source<'_>,
    ancestors: &[Source<'_>],
  ) -> Result<()> {
    match node {
      Source::Block(block) => self.block(root, block),
      Source::Item(item) => {
        let ordered = matches!(
          ancestors.last(),
          Some(Source::Block(Block::List {
            ordered: true,
            ..
          }))
        );
        self.list(root, ordered, slice::from_ref(item));
      }
      Source::Row(Row::TableRow { cols, .. }) => {
        self.table(
          root,
          None,
          table::header_position(node, ancestors),
          [cols.as_slice()],
        )?;
      }
      Source::Cell(cell) => {
        self.table(
          root,
          None,
          table::header_position(node, ancestors),
          [slice::from_ref(cell)],
        )?;
      }
      Source::Inline(inline) => {
        let paragraph = self.append(root, V::Paragraph);
        self.inlines(paragraph, slice::from_ref(inline));
      }
    }
    Ok(())
  }

  fn block(&mut self, parent: Node<'a>, block: &Block) {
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
      Block::Function(region) => {
        for output in &region.outputs {
          let paragraph = self.append(parent, V::Paragraph);
          self.text(paragraph, &output.formula.source);
        }
      }
      Block::Reference { key, spec } => {
        let paragraph = self.append(parent, V::Paragraph);
        self.text(paragraph, &spec.marker(*key));
      }
      Block::HorizontalRule { .. } => {
        // A literal block keeps Comrak's blank lines and container
        // prefixes without its five-dash thematic break spelling.
        let rule = if self.markdown { "---" } else { "<hr>" };
        self.html_block(parent, rule.into());
      }
      Block::Image(image) => {
        if let Some(marker) =
          self.annotations.as_mut().and_then(|notes| {
            notes.image(image, ImageKind::Image)
          })
        {
          let paragraph = self.append(parent, V::Paragraph);
          self.raw(paragraph, marker);
        }
        self.image(
          parent,
          &image.alt,
          &image.element_description,
        );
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
      Block::Collapse {
        title,
        default_close,
        children,
        ..
      } => {
        let title = title.as_deref().unwrap_or("詳細");
        if let Some(notes) = &mut self.annotations {
          let (marker, omitted) = notes.collapse(
            Source::Block(block).descriptor().0,
            title,
            *default_close,
          );
          if omitted {
            let paragraph = self.append(parent, V::Paragraph);
            self.raw(paragraph, marker);
            self.text(paragraph, title);
          } else {
            self.frame(
              parent,
              "<details open>",
              "</details>",
              Some(("summary", &format!("{marker}{title}"))),
              children,
            );
          }
          return;
        }
        self.frame(
          parent,
          if *default_close {
            "<details>"
          } else {
            "<details open>"
          },
          "</details>",
          Some(("summary", title)),
          children,
        );
      }
      Block::Box {
        title,
        kind,
        children,
        ..
      } => {
        let (kind, fallback) = match kind {
          BoxKind::Plain => ("plain", None),
          BoxKind::Note => ("note", Some("補足")),
          BoxKind::Tip => ("tip", Some("ヒント")),
          BoxKind::Important => ("important", Some("重要")),
          BoxKind::Warning => ("warning", Some("警告")),
          BoxKind::Caution => ("caution", Some("注意")),
        };
        self.frame(
          parent,
          &format!(
            "<aside class=\"ssdf-box\" data-kind=\"{kind}\">"
          ),
          "</aside>",
          title
            .as_deref()
            .or(fallback)
            .map(|text| ("header", text)),
          children,
        );
      }
      Block::List {
        ordered, children, ..
      } => self.list(parent, *ordered, children),
      Block::Table { header, body } => {
        self
          .table(
            parent,
            Some(header),
            header.settings.header_position,
            body.rows.iter().map(
              |Row::TableRow { cols, .. }| cols.as_slice(),
            ),
          )
          .expect("writing HTML to a String");
      }
    }
  }

  fn blocks(&mut self, parent: Node<'a>, children: &[Block]) {
    for block in children {
      self.block(parent, block);
    }
  }

  fn image(
    &self,
    parent: Node<'a>,
    alt: &str,
    description: &str,
  ) {
    if alt.is_empty() && description.is_empty() {
      return;
    }
    if self.markdown {
      for text in [alt, description] {
        if !text.is_empty() {
          let paragraph = self.append(parent, V::Paragraph);
          let text =
            text.replace("\r\n", "\n").replace('\r', "\n");
          self.inline_text(paragraph, &text);
        }
      }
    } else {
      let mut figure = String::from("<figure>\n");
      for (tag, text) in
        [("p", alt), ("figcaption", description)]
      {
        if !text.is_empty() {
          figure.push_str(&format!("<{tag}>"));
          html::escape(&mut figure, text)
            .expect("writing HTML to a String");
          figure.push_str(&format!("</{tag}>\n"));
        }
      }
      figure.push_str("</figure>");
      self.html_block(parent, figure);
    }
  }

  fn frame(
    &mut self,
    parent: Node<'a>,
    open: &str,
    close: &str,
    title: Option<(&str, &str)>,
    children: &[Block],
  ) {
    if self.markdown {
      // Preserve the frame and its content as one CommonMark HTML block.
      let arena = Arena::new();
      let root = arena.alloc(V::Document.into());
      let mut renderer = Renderer {
        arena: &arena,
        markdown: false,
        annotations: self.annotations.as_deref_mut(),
      };
      renderer.html_frame(root, open, close, title, children);
      let mut output = String::new();
      format_html(root, &Options::default(), &mut output)
        .expect("writing HTML to a String");
      self.html_block(
        parent,
        single_line_html(output.trim_end()),
      );
    } else {
      self.html_frame(parent, open, close, title, children);
    }
  }

  fn html_frame(
    &mut self,
    parent: Node<'a>,
    open: &str,
    close: &str,
    title: Option<(&str, &str)>,
    children: &[Block],
  ) {
    self.raw(parent, format!("{open}\n"));
    if let Some((tag, text)) = title {
      let mut title = format!("<{tag}>");
      html::escape(&mut title, text)
        .expect("writing HTML to a String");
      title.push_str(&format!("</{tag}>\n"));
      self.raw(parent, title);
    }
    self.blocks(parent, children);
    self.raw(parent, format!("{close}\n"));
  }

  fn list(
    &mut self,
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

  fn inlines(&mut self, parent: Node<'a>, children: &[Inline]) {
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
      // The selected color applies to all descendant text/code leaves.
      // Annotated Markdown identifies each leaf once, even with both colors.
      if let Some(notes) = &mut self.annotations
        && notes.enter_style(node)
      {
        self.inlines(parent, node.children());
        if let Some(notes) = &mut self.annotations {
          notes.leave_style();
        }
        continue;
      }
      // Annotated colors are flattened, so these siblings do not include
      // the text outside the color or the annotation after each leaf.
      let delimiters = || {
        !self
          .annotations
          .as_deref()
          .is_some_and(Annotations::in_style)
          && markdown_mark(children, index)
      };
      match node {
        Inline::Function(region) => {
          if let Some(output) = region.outputs.first() {
            self.inline_text(parent, &output.formula.source)
          }
        }
        Inline::Reference { key, spec } => {
          self.inline_text(parent, &spec.marker(*key))
        }
        Inline::Image(image) => {
          if let Some(marker) =
            self.annotations.as_mut().and_then(|notes| {
              notes.image(image, ImageKind::InlineImage)
            })
          {
            self.raw(parent, marker);
          }
          let mut fallback = String::new();
          append_image_text(
            &mut fallback,
            &image.alt,
            &image.element_description,
          );
          if !fallback.is_empty() {
            self.raw(
              parent,
              "<span class=\"ssdf-inline-image\">",
            );
            let fallback = fallback
              .replace("\r\n", "\n")
              .replace('\r', "\n");
            self.inline_text(parent, &fallback);
            self.raw(parent, "</span>");
          }
        }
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
          // Flattening a color in the annotated view can also put two spans
          // next to each other even though their source parents differ.
          if self.markdown
            && (code_requires_html(text)
              || adjacent_code()
              || self.annotations.is_some()
                && parent.last_child().is_some_and(
                  |previous| {
                    matches!(previous.data().value, V::Code(_))
                  },
                ))
          {
            self.raw(parent, markdown_code_html(text));
          } else {
            self.append(parent, V::Code(NodeCode::new(text)));
          }
        }
        Inline::Strong { children, .. }
          if self.markdown && !delimiters() =>
        {
          self.mark(parent, "<strong>", "</strong>", children)
        }
        Inline::Strong { children, .. } => {
          let strong =
            self.append(parent, V::Strong(Default::default()));
          self.inlines(strong, children);
        }
        Inline::Emphasis { children, .. }
          if self.markdown && delimiters() =>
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
          if self.markdown && delimiters() =>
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
        Inline::Ruby {
          reading, children, ..
        } => {
          self.raw(parent, "<ruby>");
          self.inlines(parent, children);
          self.raw(parent, "<rt>");
          self.text(parent, reading);
          self.raw(parent, "</rt></ruby>");
        }
        Inline::TextColor {
          color, children, ..
        } => self.mark(
          parent,
          format!("<span style=\"color: {color}\">"),
          "</span>",
          children,
        ),
        Inline::BackgroundColor {
          color, children, ..
        } => self.mark(
          parent,
          format!("<span style=\"background-color: {color}\">"),
          "</span>",
          children,
        ),
      }
      if let Some(marker) = self
        .annotations
        .as_mut()
        .and_then(|notes| notes.target(node))
      {
        self.raw(parent, marker);
      }
    }
  }

  fn mark(
    &mut self,
    parent: Node<'a>,
    start: impl Into<String>,
    end: &'static str,
    children: &[Inline],
  ) {
    self.raw(parent, start);
    self.inlines(parent, children);
    self.raw(parent, end);
  }
}
