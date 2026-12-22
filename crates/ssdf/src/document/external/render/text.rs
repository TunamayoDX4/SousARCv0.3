use super::super::{Node, Subtree};
use super::metadata::{self, Item};
use crate::{
  Document,
  document::{
    Block, Cell, Inline,
    plain_text::{export_inline_text as plain_text, row_text},
  },
  overview::analyze_overview,
};
use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::Value;

// The search projection omits references. Source exports retain a local
// marker even when the caller requested only this inline node.
fn export_inline_text(nodes: &[Inline]) -> String {
  let mut output = String::new();
  let mut start = 0;
  for (i, node) in nodes.iter().enumerate() {
    let marker = match node {
      Inline::Reference { key, spec } => spec.marker(*key),
      Inline::Function(region) => region
        .outputs
        .first()
        .map(|o| o.formula.source.clone())
        .unwrap_or_default(),
      _ => continue,
    };
    output.push_str(&plain_text(&nodes[start..i]));
    output.push_str(&marker);
    start = i + 1;
  }
  if start == 0 {
    return plain_text(nodes);
  }
  output.push_str(&plain_text(&nodes[start..]));
  output
}

pub(crate) fn render_text(
  metadata: &Value,
  include_metadata: bool,
  body: Option<&Value>,
) -> Result<String> {
  let mut text = Text::default();
  if include_metadata {
    metadata::visit(metadata, |item| match item {
      Item::Title(title) | Item::Paragraph(title) => {
        text.block(title)
      }
      Item::Field(label, value) => {
        text.block(&format!("{label}: {value}"))
      }
      Item::Overview(overview) => {
        text.block(&analyze_overview(overview).text)
      }
    });
    if let Some(body) = body {
      let document = Document::deserialize(body)
        .context("decode export document")?;
      text.node(Node::Block(&document.0.root));
    }
  } else if let Some(body) = body {
    text.node(Subtree::parse(body)?.as_node());
  }
  Ok(text.0)
}

#[derive(Default)]
struct Text(String);

impl Text {
  fn block(&mut self, text: &str) {
    if text.is_empty() {
      return;
    }
    if !self.0.is_empty() {
      self.0.push_str("\n\n");
    }
    self.0.push_str(text);
  }

  fn node(&mut self, node: Node<'_>) {
    match node {
      Node::Block(Block::Section { heading, .. }) => {
        self.block(&heading.title);
        self.children(node);
      }
      Node::Block(Block::Quote { .. } | Block::List { .. })
      | Node::Item(_) => self.children(node),
      Node::Block(
        Block::Collapse { title, .. }
        | Block::Box { title, .. },
      ) => {
        if let Some(title) = title {
          self.block(title);
        }
        self.children(node);
      }
      Node::Block(Block::Paragraph { children, .. }) => {
        self.block(&export_inline_text(children));
      }
      Node::Block(Block::Function(region)) => {
        for output in &region.outputs {
          self.block(&output.formula.source);
        }
      }
      Node::Block(Block::Reference { key, spec }) => {
        self.block(&spec.marker(*key))
      }
      Node::Block(Block::HorizontalRule { .. }) => {
        self.block("---")
      }
      Node::Block(Block::Image(image)) => {
        self.block(&image.alt);
        self.block(&image.element_description);
      }
      Node::Block(Block::Code { text, .. }) => self.block(text),
      Node::Block(Block::Table { header, body }) => {
        if let Some(name) = &header.metadata.display_name {
          self.block(name);
        }
        if let Some(id) = &header.metadata.id {
          self.block(&id.0);
        }
        if let Some(description) = &header.metadata.description
        {
          self.block(description);
        }
        let mut table = String::new();
        for (index, row) in body.rows.iter().enumerate() {
          if index > 0 {
            table.push('\n');
          }
          table.push_str(&row_text(row, export_inline_text));
        }
        self.block(&table);
      }
      Node::Cell(Cell::Inline { children, .. }) => {
        self.block(&export_inline_text(children));
      }
      Node::Cell(Cell::Function { formula, .. }) => {
        self.block(&formula.source);
      }
      Node::Cell(Cell::Dummy { .. }) => {}
      Node::Row(row) => {
        self.block(&row_text(row, export_inline_text))
      }
      Node::Inline(inline) => {
        self.block(&export_inline_text(std::slice::from_ref(
          inline,
        )));
      }
    }
  }

  fn children(&mut self, node: Node<'_>) {
    for child in node.children() {
      self.node(child);
    }
  }
}
