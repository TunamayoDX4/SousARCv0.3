use super::{
  Block, Cell, Document, Inline, ListItem, NodeKey,
  plain_text::collect_inline_text,
};

type SearchField = (String, String, String);

/// Text for display and independently searchable readings. Offsets are
/// UTF-8 byte indices in the unannotated text, never in the export string.
pub struct SearchText {
  pub field: &'static str,
  pub anchor: String,
  pub key: String,
  pub text: String,
  pub readings: Vec<(usize, String)>,
}

pub fn searchable_nodes(
  document: &Document,
) -> Vec<SearchText> {
  let mut nodes = Vec::new();
  document.0.root.search(
    "",
    &mut |field, anchor, key, text, readings| {
      nodes.push(SearchText {
        field,
        anchor: anchor.into(),
        key: key
          .expect("validated search node has a key")
          .into(),
        text,
        readings,
      });
    },
  );
  nodes
}

pub fn search_fields(document: &Document) -> Vec<SearchField> {
  let mut fields = Vec::new();
  search_node_fields(document, |field, section, _, text| {
    fields.push((field.into(), section.into(), text));
  });
  fields
}

/// Ruby readings share the same node and section as their base text.
pub fn search_node_fields(
  document: &Document,
  mut visit: impl FnMut(&'static str, &str, String, String),
) {
  for node in searchable_nodes(document) {
    visit(
      node.field,
      &node.anchor,
      node.key.clone(),
      node.text,
    );
    for (_, reading) in node.readings {
      visit(
        node.field,
        &node.anchor,
        node.key.clone(),
        reading,
      );
    }
  }
}

type Visitor<'a> = dyn FnMut(
    &'static str,
    &str,
    Option<NodeKey>,
    String,
    Vec<(usize, String)>,
  ) + 'a;

fn search_inline(
  children: &[Inline],
  section: &str,
  key: Option<NodeKey>,
  visit: &mut Visitor<'_>,
) {
  let mut readings = Vec::new();
  let text =
    collect_inline_text(children, &mut |_, reading, offset| {
      readings.push((offset, reading.to_owned()));
    });
  if !text.trim().is_empty() {
    visit("body", section, key, text, readings);
  }
}

impl Block {
  fn search(&self, section: &str, visit: &mut Visitor<'_>) {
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
          Vec::new(),
        );
        for block in children {
          block.search(&section, visit);
        }
      }
      Self::Paragraph { key, children } => {
        search_inline(children, section, *key, visit);
      }
      Self::HorizontalRule { .. } => {}
      Self::Image {
        key,
        alt,
        element_description,
        ..
      } => {
        for text in [alt, element_description] {
          if !text.trim().is_empty() {
            visit(
              "body",
              section,
              *key,
              text.clone(),
              Vec::new(),
            );
          }
        }
      }
      Self::Code { key, text, .. } => {
        for line in
          text.lines().filter(|line| !line.trim().is_empty())
        {
          visit(
            "body",
            section,
            *key,
            line.to_owned(),
            Vec::new(),
          );
        }
      }
      Self::Quote { children, .. } => {
        for block in children {
          block.search(section, visit);
        }
      }
      Self::Collapse {
        key,
        title,
        children,
        ..
      }
      | Self::Box {
        key,
        title,
        children,
        ..
      } => {
        if let Some(title) = title {
          visit(
            "body",
            section,
            *key,
            title.clone(),
            Vec::new(),
          );
        }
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
      Self::Table { header, body } => {
        let metadata = &header.metadata;
        let anchor = String::from(
          metadata.key.expect("validated table has a key"),
        );
        for text in [
          metadata.id.as_ref().map(|id| &id.0),
          metadata.display_name.as_ref(),
          metadata.description.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
          visit(
            "table",
            &anchor,
            metadata.key,
            text.clone(),
            Vec::new(),
          );
        }
        for cell in body.cells() {
          if let Cell::TableCell { key, children, .. } = cell {
            for block in children {
              if let Self::Paragraph { children, .. } = block {
                search_inline(children, section, *key, visit);
              } else {
                block.search(section, visit);
              }
            }
          }
        }
      }
    }
  }
}
