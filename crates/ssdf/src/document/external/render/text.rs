use super::super::{Node, Subtree, single_line_text};
use super::metadata::{self, Item};
use crate::{
  Document,
  document::{Block, Cell, Row, node_search::inline_text},
  overview::analyze_overview,
};
use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::Value;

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
      Node::Block(Block::Paragraph { children, .. })
      | Node::Cell(Cell::TableCell { children, .. }) => {
        self.block(&inline_text(children));
      }
      Node::Block(Block::Code { text, .. }) => self.block(text),
      Node::Block(Block::Table {
        caption, children, ..
      }) => {
        if let Some(caption) = caption {
          self.block(caption);
        }
        let mut table = String::new();
        for (index, row) in children.iter().enumerate() {
          if index > 0 {
            table.push('\n');
          }
          table.push_str(&row_text(row));
        }
        self.block(&table);
      }
      Node::Row(row) => self.block(&row_text(row)),
      Node::Inline(inline) => {
        self.block(&inline_text(std::slice::from_ref(inline)));
      }
    }
  }

  fn children(&mut self, node: Node<'_>) {
    for child in node.children() {
      self.node(child);
    }
  }
}

fn row_text(row: &Row) -> String {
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
