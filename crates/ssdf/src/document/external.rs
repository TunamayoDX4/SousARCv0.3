use super::{
  Block, Cell, Document, Inline, ListItem, NodeKey, Row,
};
use crate::external::{HeadingEntry, Selection, heading_uuid};
use anyhow::{Result, bail};
use comrak::{Arena, html, nodes::NodeValue as V};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
  collections::{HashMap, HashSet},
  ops::RangeInclusive,
};
use uuid::Uuid;

mod fragment;
#[cfg(not(target_arch = "wasm32"))]
mod links;
mod render;
pub(super) use fragment::{Focus, Fragment};
pub(crate) use render::{annotated, render};
pub(super) use render::{resolved, resolved_annotated};

pub(crate) fn preserve_markdown_link<'a>(
  arena: &'a Arena<'a>,
  node: comrak::Node<'a>,
) {
  // An AST link with an identical first text child is formatted as a raw
  // autolink, even if other children follow or the URL contains angle brackets.
  node.prepend(arena.alloc(V::Text("".into()).into()));
  if let V::Link(link) = &mut node.data_mut().value {
    link.url = link.url.replace('&', "&amp;");
  }
}

pub(crate) fn code_requires_html(text: &str) -> bool {
  text.is_empty()
    || text
      .contains(['`', '<', '>', '[', ']', '&', '|', '\r', '\n'])
}

pub(crate) fn markdown_code_html(text: &str) -> String {
  let mut code = String::from("<code>");
  html::escape(&mut code, text).expect("writing to a String");
  code.push_str("</code>");
  single_line_html(&code).replace('|', "&#124;")
}

fn single_line_html(html: &str) -> String {
  html.replace('\r', "&#13;").replace('\n', "&#10;")
}

// A fence language must fit on its info line without changing Markdown syntax.
pub(crate) fn code_language(language: &str) -> &str {
  if language.bytes().all(|byte| {
    byte.is_ascii_alphanumeric() || b"_+-.#".contains(&byte)
  }) {
    language
  } else {
    ""
  }
}

#[derive(Clone, Copy)]
enum Node<'a> {
  Block(&'a Block),
  Inline(&'a Inline),
  Item(&'a ListItem),
  Row(&'a Row),
  Cell(&'a Cell),
}

enum Subtree {
  Block(Block),
  Inline(Inline),
  Item(ListItem),
  Row(Row),
  Cell(Cell),
}

impl Subtree {
  fn parse(body: &Value) -> Result<Self> {
    Ok(match body.get("type").and_then(Value::as_str) {
      Some(
        "section" | "paragraph" | "code_block" | "quote"
        | "list" | "table" | "horizontal_rule" | "collapse"
        | "box" | "image" | "block_reference"
        | "block_function",
      ) => Self::Block(Block::deserialize(body)?),
      Some("list_item") => {
        Self::Item(ListItem::deserialize(body)?)
      }
      Some("table_row") => Self::Row(Row::deserialize(body)?),
      Some("table_cell" | "function_cell") => {
        Self::Cell(Cell::deserialize(body)?)
      }
      Some(
        "text" | "code" | "strong" | "emphasis" | "italic"
        | "small" | "strike" | "link" | "ruby" | "text_color"
        | "background_color" | "inline_image"
        | "inline_reference" | "inline_function",
      ) => Self::Inline(Inline::deserialize(body)?),
      _ => bail!("unknown SSDF subtree type"),
    })
  }

  fn as_node(&self) -> Node<'_> {
    match self {
      Self::Block(block) => Node::Block(block),
      Self::Inline(inline) => Node::Inline(inline),
      Self::Item(item) => Node::Item(item),
      Self::Row(row) => Node::Row(row),
      Self::Cell(cell) => Node::Cell(cell),
    }
  }
}

impl<'a> Node<'a> {
  fn descriptor(
    self,
  ) -> (NodeKey, &'static str, Option<&'a str>) {
    let (key, kind, heading) = match self {
      Self::Block(Block::Section {
        anchor, heading, ..
      }) => (anchor, "section", Some(heading.title.as_str())),
      Self::Block(Block::Table { header, .. }) => {
        (&header.metadata.key, "table", None)
      }
      Self::Block(Block::Paragraph { key, .. }) => {
        (key, "paragraph", None)
      }
      Self::Block(Block::Function(region)) => {
        (&region.key, "block_function", None)
      }
      Self::Inline(Inline::Function(region)) => {
        (&region.key, "inline_function", None)
      }
      Self::Block(Block::Reference { key, .. }) => {
        (key, "block_reference", None)
      }
      Self::Block(Block::HorizontalRule { key }) => {
        (key, "horizontal_rule", None)
      }
      Self::Block(Block::Image(image)) => {
        (&image.key, "image", None)
      }
      Self::Block(Block::Code { key, .. }) => {
        (key, "code_block", None)
      }
      Self::Block(Block::Quote { key, .. }) => {
        (key, "quote", None)
      }
      Self::Block(Block::Collapse { key, .. }) => {
        (key, "collapse", None)
      }
      Self::Block(Block::Box { key, .. }) => (key, "box", None),
      Self::Block(Block::List { key, .. }) => {
        (key, "list", None)
      }
      Self::Inline(Inline::Image(image)) => {
        (&image.key, "inline_image", None)
      }
      Self::Inline(Inline::Reference { key, .. }) => {
        (key, "inline_reference", None)
      }
      Self::Inline(Inline::Text { key, .. }) => {
        (key, "text", None)
      }
      Self::Inline(Inline::Code { key, .. }) => {
        (key, "code", None)
      }
      Self::Inline(Inline::Strong { key, .. }) => {
        (key, "strong", None)
      }
      Self::Inline(Inline::Emphasis { key, .. }) => {
        (key, "emphasis", None)
      }
      Self::Inline(Inline::Italic { key, .. }) => {
        (key, "italic", None)
      }
      Self::Inline(Inline::Small { key, .. }) => {
        (key, "small", None)
      }
      Self::Inline(Inline::Strike { key, .. }) => {
        (key, "strike", None)
      }
      Self::Inline(Inline::Link { key, .. }) => {
        (key, "link", None)
      }
      Self::Inline(Inline::Ruby { key, .. }) => {
        (key, "ruby", None)
      }
      Self::Inline(Inline::TextColor { key, .. }) => {
        (key, "text_color", None)
      }
      Self::Inline(Inline::BackgroundColor { key, .. }) => {
        (key, "background_color", None)
      }
      Self::Item(ListItem::ListItem { key, .. }) => {
        (key, "list_item", None)
      }
      Self::Row(Row::TableRow { key, .. }) => {
        (key, "table_row", None)
      }
      Self::Cell(Cell::Inline { key, .. }) => {
        (key, "table_cell", None)
      }
      Self::Cell(Cell::Function { key, .. }) => {
        (key, "function_cell", None)
      }
      Self::Cell(Cell::Dummy { .. }) => {
        unreachable!("dummy cells have no node handle")
      }
    };
    (
      key.expect("validated SSDF node has a key"),
      kind,
      heading,
    )
  }

  fn children(self) -> impl Iterator<Item = Self> {
    (0..)
      .map_while(move |index| match self {
        Self::Block(
          Block::Section { children, .. }
          | Block::Quote { children, .. }
          | Block::Collapse { children, .. }
          | Block::Box { children, .. },
        )
        | Self::Item(ListItem::ListItem { children, .. }) => {
          children.get(index).map(Self::Block)
        }
        Self::Block(Block::List { children, .. }) => {
          children.get(index).map(Self::Item)
        }
        Self::Block(Block::Table { body, .. }) => {
          body.rows.get(index).map(Self::Row)
        }
        Self::Row(Row::TableRow { cols, .. }) => {
          cols.get(index).map(Self::Cell)
        }
        Self::Cell(Cell::Inline { children, .. })
        | Self::Block(Block::Paragraph { children, .. }) => {
          children.get(index).map(Self::Inline)
        }
        Self::Inline(inline) => {
          inline.children().get(index).map(Self::Inline)
        }
        Self::Block(
          Block::Code { .. }
          | Block::Function(_)
          | Block::Reference { .. }
          | Block::HorizontalRule { .. }
          | Block::Image(_),
        )
        | Self::Cell(
          Cell::Dummy { .. } | Cell::Function { .. },
        ) => None,
      })
      // Filter after map_while: a covered coordinate does not end a row.
      .filter(|node| {
        !matches!(node, Self::Cell(Cell::Dummy { .. }))
      })
  }

  fn find(
    self,
    matches: &mut impl FnMut(Self) -> bool,
    ancestors: &mut Vec<Self>,
  ) -> Option<Self> {
    if matches(self) {
      return Some(self);
    }
    ancestors.push(self);
    let found = self
      .children()
      .find_map(|child| child.find(matches, ancestors));
    if found.is_none() {
      ancestors.pop();
    }
    found
  }

  fn collect_images(
    self,
    requested: &mut HashSet<NodeKey>,
    output: &mut HashMap<String, Uuid>,
  ) {
    match self {
      Self::Block(Block::Image(image))
      | Self::Inline(Inline::Image(image)) => {
        let key = self.descriptor().0;
        if requested.remove(&key) {
          output.insert(key.into(), image.image_key);
        }
      }
      // Inline images can only be direct children of paragraphs or real cells.
      Self::Inline(_) => {}
      _ => {
        for child in self.children() {
          child.collect_images(requested, output);
          if requested.is_empty() {
            break;
          }
        }
      }
    }
  }

  fn collect(
    self,
    parent: Option<NodeKey>,
    filter: Option<&str>,
    output: &mut Vec<Value>,
  ) {
    let (key, kind, heading) = self.descriptor();
    let filter = filter.filter(|title| Some(*title) != heading);
    if filter.is_none() {
      let mut value = json!({
        "node_handle": String::from(key),
        "parent": parent.map(String::from),
        "type": kind,
      });
      if let Some(heading) = heading {
        value["heading"] = json!(heading);
      }
      output.push(value);
    }
    for child in self.children() {
      child.collect(Some(key), filter, output);
    }
  }

  fn collect_headings(
    self,
    parent_id: Option<Uuid>,
    depth: usize,
    page: &mut HeadingPage,
  ) {
    let (parent_id, depth) = match self {
      Self::Block(Block::Section {
        anchor, heading, ..
      }) => {
        let anchor =
          anchor.expect("validated section has a key");
        let heading_id =
          heading_uuid(page.document_key, &anchor.0);
        if page.levels.contains(&heading.level.0) {
          if page.total >= page.offset
            && page.items.len() < page.limit
          {
            let node_handle = String::from(anchor);
            page.items.push(HeadingEntry {
              heading_id,
              parent_id,
              level: heading.level.0,
              depth,
              title: heading.title.clone(),
              href: format!(
                "sarcdoc:{}#{node_handle}",
                page.document_key
              ),
              node_handle,
            });
          }
          page.total += 1;
        }
        (Some(heading_id), depth + 1)
      }
      Self::Block(
        Block::Quote { .. }
        | Block::List { .. }
        | Block::Collapse { .. }
        | Block::Box { .. },
      )
      | Self::Item(_) => (parent_id, depth),
      _ => return,
    };
    for child in self.children() {
      child.collect_headings(parent_id, depth, page);
    }
  }

  fn to_value(self) -> serde_json::Result<Value> {
    match self {
      Self::Block(node) => serde_json::to_value(node),
      Self::Inline(node) => serde_json::to_value(node),
      Self::Item(node) => serde_json::to_value(node),
      Self::Row(node) => serde_json::to_value(node),
      Self::Cell(node) => serde_json::to_value(node),
    }
  }
}

struct HeadingPage {
  document_key: Uuid,
  levels: RangeInclusive<u8>,
  offset: usize,
  limit: usize,
  items: Vec<HeadingEntry>,
  total: usize,
}

pub(crate) fn heading_page(
  document_key: Uuid,
  body: &Document,
  levels: RangeInclusive<u8>,
  offset: usize,
  limit: usize,
) -> (Vec<HeadingEntry>, usize) {
  let mut page = HeadingPage {
    document_key,
    levels,
    offset,
    limit,
    items: Vec::new(),
    total: 0,
  };
  Node::Block(&body.0.root)
    .collect_headings(None, 1, &mut page);
  (page.items, page.total)
}

pub(crate) fn image_keys_for_nodes(
  body: &Document,
  nodes: &[impl AsRef<str>],
) -> HashMap<String, Uuid> {
  let mut requested: HashSet<_> = nodes
    .iter()
    .filter_map(|key| {
      NodeKey::try_from(key.as_ref().to_owned()).ok()
    })
    .collect();
  let mut output = HashMap::new();
  if !requested.is_empty() {
    Node::Block(&body.0.root)
      .collect_images(&mut requested, &mut output);
  }
  output
}

// Keep the original path for inherited colors and table header positions.
// No sibling or ancestor subtrees are materialized.
fn select<'a>(
  body: &'a Document,
  selection: Selection<'_>,
  ancestors: &mut Vec<Node<'a>>,
) -> Option<Node<'a>> {
  let root = Node::Block(&body.0.root);
  match selection {
    Selection::Document => Some(root),
    Selection::Node(key) => {
      let key = NodeKey::try_from(key.to_owned()).ok()?;
      root.find(&mut |n| n.descriptor().0 == key, ancestors)
    }
    Selection::SectionById { document_key, heading_id } => {
      root.find(&mut |node| {
        matches!(node, Node::Block(Block::Section { anchor: Some(anchor), .. })
          if heading_uuid(document_key, &anchor.0) == heading_id)
      }, ancestors)
    }
    Selection::Section { heading, occurrence } => {
      let mut remaining = occurrence.get();
      root.find(&mut |node| {
        if node.descriptor().2 != Some(heading) {
          return false;
        }
        remaining -= 1;
        remaining == 0
      }, ancestors)
    }
  }
}

fn selected_value(
  body: &Document,
  selection: Selection<'_>,
) -> Result<Option<Value>> {
  Ok(
    select(body, selection, &mut Vec::new())
      .map(Node::to_value)
      .transpose()?,
  )
}

pub(crate) fn section_by_id(
  document_key: Uuid,
  body: &Document,
  id: Uuid,
) -> Result<Option<Value>> {
  selected_value(
    body,
    Selection::SectionById {
      document_key,
      heading_id: id,
    },
  )
}

pub(crate) fn nodes(
  body: &Document,
  heading: Option<&str>,
) -> Vec<Value> {
  let mut output = Vec::new();
  Node::Block(&body.0.root).collect(None, heading, &mut output);
  output
}

pub(crate) fn node(
  body: &Document,
  key: &str,
) -> Result<Option<Value>> {
  selected_value(body, Selection::Node(key))
}

pub(crate) fn section(
  body: &Document,
  heading: &str,
  occurrence: std::num::NonZeroUsize,
) -> Result<Option<Value>> {
  selected_value(
    body,
    Selection::Section {
      heading,
      occurrence,
    },
  )
}

pub(super) fn inline_key(node: &Inline) -> NodeKey {
  Node::Inline(node).descriptor().0
}

impl Document {
  /// Visit authored expression identities, including outputs in closed frames.
  /// The key is a function cell or an individual body output for diagnostics.
  pub fn visit_formulas(
    &self,
    mut visit: impl FnMut(String, String),
  ) {
    fn walk(
      n: Node<'_>,
      anchor: Option<NodeKey>,
      visit: &mut impl FnMut(String, String),
    ) {
      let anchor = match n {
        Node::Block(Block::Section { anchor, .. }) => *anchor,
        Node::Cell(Cell::Function {
          key: Some(key), ..
        }) => {
          visit(
            anchor.expect("root is a section").into(),
            (*key).into(),
          );
          return;
        }
        Node::Inline(Inline::Function(region))
        | Node::Block(Block::Function(region)) => {
          for output in &region.outputs {
            visit(
              anchor.expect("root is a section").into(),
              output
                .key
                .expect("validated function output")
                .into(),
            );
          }
          return;
        }
        Node::Inline(_) | Node::Cell(_) => return,
        _ => anchor,
      };
      for child in n.children() {
        walk(child, anchor, visit);
      }
    }
    walk(Node::Block(&self.0.root), None, &mut visit)
  }

  pub(super) fn reserve_image_handles(
    &self,
    reserved: &mut HashSet<NodeKey>,
  ) {
    self.0.root.reserve_image_handles(reserved);
  }
}

impl Block {
  pub(super) fn reserve_image_handles(
    &self,
    reserved: &mut HashSet<NodeKey>,
  ) {
    fn walk(n: Node<'_>, reserved: &mut HashSet<NodeKey>) {
      match n {
        Node::Block(Block::Image(_))
        | Node::Inline(Inline::Image(_)) => {
          reserved.insert(n.descriptor().0);
        }
        Node::Inline(_) => {}
        _ => {
          for child in n.children() {
            walk(child, reserved);
          }
        }
      }
    }
    walk(Node::Block(self), reserved)
  }
}
