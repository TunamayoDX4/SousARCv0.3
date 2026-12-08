use super::{
  Block, Cell, Document, Inline, ListItem, NodeKey, Row,
};

type SearchField = (String, String, String);

/// 見出しと本文を、そのセクションのアンカーと組にして検索に渡す。
pub fn search_fields(document: &Document) -> Vec<SearchField> {
  let mut fields = Vec::new();
  document
    .0
    .root
    .search("", &mut |field, section, _, text| {
      fields.push((field.into(), section.into(), text));
    });
  fields
}

/// Visits the same fragments as `search_fields`, supplying the actual SSDF
/// key as well as the containing section anchor. Code lines share a node key.
pub fn search_node_fields(
  document: &Document,
  mut visit: impl FnMut(&'static str, &str, String, String),
) {
  document.0.root.search(
    "",
    &mut |field, section, key, text| {
      visit(
        field,
        section,
        key.expect("validated search node has a key").into(),
        text,
      );
    },
  );
}

impl Block {
  fn search(
    &self,
    section: &str,
    visit: &mut impl FnMut(
      &'static str,
      &str,
      Option<NodeKey>,
      String,
    ),
  ) {
    match self {
      Self::Section {
        anchor,
        heading,
        children,
      } => {
        let section = String::from(
          anchor.expect("validated section has a key"),
        );
        visit(
          "heading",
          &section,
          *anchor,
          heading.title.clone(),
        );
        for block in children {
          block.search(&section, visit);
        }
      }
      Self::Paragraph { key, children } => {
        let text = inline_text(children);
        if !text.trim().is_empty() {
          visit("body", section, *key, text);
        }
      }
      Self::Code { key, text, .. } => {
        for line in
          text.lines().filter(|line| !line.trim().is_empty())
        {
          visit("body", section, *key, line.to_owned());
        }
      }
      Self::Quote { children, .. } => {
        for block in children {
          block.search(section, visit);
        }
      }
      Self::List { children, .. } => {
        for ListItem::ListItem { children, .. } in children {
          for block in children {
            block.search(section, visit);
          }
        }
      }
      Self::Table { children, .. } => {
        for Row::TableRow { children, .. } in children {
          for Cell::TableCell { key, children, .. } in children
          {
            let text = inline_text(children);
            if !text.trim().is_empty() {
              visit("body", section, *key, text);
            }
          }
        }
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
