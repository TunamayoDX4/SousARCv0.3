use super::{
  Block, Cell, Document, ImageElement, Inline, ListItem,
  NodeKey, plain_text::collect_inline_text,
};

type SearchField = (String, String, String);

/// Text for display and independently searchable readings. Offsets are
/// UTF-8 byte indices in the unannotated text, never in the export string.
pub struct SearchText {
  pub field: &'static str,
  pub anchor: String,
  pub key: String,
  /// In a resolved projection this key identifies the host insertion.
  pub is_reference: bool,
  pub text: String,
  pub readings: Vec<(usize, String)>,
}

pub fn searchable_nodes(
  document: &Document,
) -> Vec<SearchText> {
  with_groups(document, &Groups::default())
}

type Groups = std::collections::HashMap<NodeKey, NodeKey>;
pub(super) fn with_groups(
  document: &Document,
  groups: &Groups,
) -> Vec<SearchText> {
  let mut nodes = Vec::new();
  document.0.root.search(
    "",
    groups,
    &mut |field, anchor, key, text, readings| {
      nodes.push(SearchText {
        field,
        is_reference: false,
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
  groups: &Groups,
  visit: &mut Visitor<'_>,
) {
  let mut start = 0;
  let mut current = key;
  for (index, child) in children.iter().enumerate() {
    let boundary = matches!(
      child,
      Inline::Image(_)
        | Inline::Reference { .. }
        | Inline::Function(_)
    );
    let group = if groups.is_empty() {
      key
    } else {
      groups
        .get(&super::external::inline_key(child))
        .copied()
        .or(key)
    };
    if boundary || group != current {
      search_inline_text(
        &children[start..index],
        section,
        current,
        visit,
      );
      start = index;
      current = group;
    }
    if boundary {
      if let Inline::Image(image) = child {
        search_image(image, section, visit);
      } else if let Inline::Function(region) = child {
        search_function(region, section, visit);
      }
      start += 1;
    }
  }
  search_inline_text(
    &children[start..],
    section,
    current,
    visit,
  );
}

// Source search can find a definition by either label or the exact expression.
// Every hit points to the enclosing authored node, never a generated child.
fn search_function(
  region: &super::FunctionRegion,
  section: &str,
  visit: &mut Visitor<'_>,
) {
  let mut emit = |text: &str| {
    visit(
      "body",
      section,
      region.key,
      text.to_owned(),
      Vec::new(),
    )
  };
  if let Some(name) = &region.name {
    emit(name);
  }
  for output in &region.outputs {
    if let Some(name) = &output.name {
      emit(name);
    }
    emit(&output.formula.source);
  }
}

fn search_inline_text(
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

fn search_image(
  image: &ImageElement,
  section: &str,
  visit: &mut Visitor<'_>,
) {
  for text in [&image.alt, &image.element_description] {
    if !text.trim().is_empty() {
      visit(
        "body",
        section,
        image.key,
        text.clone(),
        Vec::new(),
      );
    }
  }
}

impl Block {
  fn search(
    &self,
    section: &str,
    groups: &Groups,
    visit: &mut Visitor<'_>,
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
          Vec::new(),
        );
        for block in children {
          block.search(&section, groups, visit);
        }
      }
      Self::Paragraph { key, children } => {
        search_inline(children, section, *key, groups, visit);
      }
      Self::Function(region) => {
        search_function(region, section, visit)
      }
      Self::Reference { .. } | Self::HorizontalRule { .. } => {}
      Self::Image(image) => search_image(image, section, visit),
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
          block.search(section, groups, visit);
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
          block.search(section, groups, visit);
        }
      }
      Self::List { children, .. } => {
        for ListItem::ListItem { children, .. } in children {
          for block in children {
            block.search(section, groups, visit);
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
          match cell {
            Cell::Inline { key, children, .. } => {
              search_inline(
                children, section, *key, groups, visit,
              )
            }
            Cell::Function { key, formula, .. } => {
              visit(
                "body",
                section,
                *key,
                formula.source.clone(),
                Vec::new(),
              );
            }
            Cell::Dummy { .. } => {}
          }
        }
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  #[test]
  fn images_split_text_and_keep_node_keys_and_ruby_offsets() {
    let image = |kind, key, alt, description| {
      json!({"type": kind, "key": key,
        "image_key": "019b2a41-72c4-7000-8000-123456789abc",
        "viewer_enabled": true, "alt": alt,
        "element_description": description})
    };
    let doc: Document = serde_json::from_value(json!({
      "schema_version": 9,
      "doc-root": {"type":"section", "anchor":"AAAAAAAAAAE", "heading":{"level":1,"title":"本文"}, "children":[
        {"type":"paragraph","key":"AAAAAAAAAAI","children":[
          {"type":"text","key":"AAAAAAAAAAM","text":"前"},
          image("inline_image", "AAAAAAAAAAQ", "挿絵", "図の説明"),
          {"type":"text","key":"AAAAAAAAAAU","text":"後"},
          {"type":"ruby","key":"AAAAAAAAAAY","reading":"つき","children":[{"type":"text","key":"AAAAAAAAAAc","text":"月"}]},
          image("inline_image", "AAAAAAAAAAg", "", " "),
          {"type":"text","key":"AAAAAAAAAAk","text":"末"}
        ]},
        {"type":"table","header":{"metadata":{"key":"AAAAAAAAAAo","id":"moon","display_name":"名称","description":"表の説明"},"settings":{}},"body":{"rows":[
          {"type":"table_row","key":"AAAAAAAAAAs","cols":[
            {"type":"table_cell","key":"AAAAAAAAAAw","colspan":2,"children":[
              image("inline_image", "AAAAAAAAAA0", "セル画像", ""),
              {"type":"text","key":"AAAAAAAAAA4","text":"セル"},
              image("inline_image", "AAAAAAAAAA8", "", "セル画像の説明"),
              image("inline_image", "AAAAAAAAABA", "", ""),
              {"type":"ruby","key":"AAAAAAAAABE","reading":"ほし","children":[{"type":"text","key":"AAAAAAAAABI","text":"星"}]}
            ]},
            {"type":"dummy","count":1},
            {"type":"table_cell","key":"AAAAAAAAABM","children":[]},
            {"type":"table_cell","key":"AAAAAAAAABQ","children":[
              image("inline_image", "AAAAAAAAABU", "画像のみ", "")
            ]}
          ]}
        ]}},
        image("image", "AAAAAAAAABY", "ブロック画像", "ブロックの説明")
      ]}
    })).unwrap();

    let nodes = searchable_nodes(&doc);
    assert_eq!(
      nodes
        .iter()
        .map(|node| (
          node.field,
          node.key.as_str(),
          node.text.as_str()
        ))
        .collect::<Vec<_>>(),
      [
        ("heading", "AAAAAAAAAAE", "本文"),
        ("body", "AAAAAAAAAAI", "前"),
        ("body", "AAAAAAAAAAQ", "挿絵"),
        ("body", "AAAAAAAAAAQ", "図の説明"),
        ("body", "AAAAAAAAAAI", "後月"),
        ("body", "AAAAAAAAAAI", "末"),
        ("table", "AAAAAAAAAAo", "moon"),
        ("table", "AAAAAAAAAAo", "名称"),
        ("table", "AAAAAAAAAAo", "表の説明"),
        ("body", "AAAAAAAAAA0", "セル画像"),
        ("body", "AAAAAAAAAAw", "セル"),
        ("body", "AAAAAAAAAA8", "セル画像の説明"),
        ("body", "AAAAAAAAAAw", "星"),
        ("body", "AAAAAAAAABU", "画像のみ"),
        ("body", "AAAAAAAAABY", "ブロック画像"),
        ("body", "AAAAAAAAABY", "ブロックの説明"),
      ]
    );
    for node in &nodes {
      assert_eq!(
        node.anchor,
        if node.field == "table" {
          "AAAAAAAAAAo"
        } else {
          "AAAAAAAAAAE"
        }
      );
      match node.text.as_str() {
        "後月" => assert_eq!(
          node.readings,
          [("後".len(), "つき".into())]
        ),
        "星" => {
          assert_eq!(node.readings, [(0, "ほし".into())])
        }
        _ => assert!(node.readings.is_empty()),
      }
    }
  }
}
