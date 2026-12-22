//! Traverse only authored nodes. In particular, exports and projected
//! descendants do not add occurrences to the importing document.
use super::{
  Block, Document, Inline, ListItem, NodeKey,
  reference::Reference,
};

impl Document {
  /// Visit each authored reference in document order, with its enclosing
  /// section anchor and its own insertion key (including inside tables).
  pub fn visit_references(
    &self,
    mut visit: impl FnMut(String, String, &Reference),
  ) {
    if self.schema_version() >= 11 {
      walk(&self.0.root, None, &mut visit);
    }
  }
}

fn walk(
  block: &Block,
  section: Option<NodeKey>,
  visit: &mut impl FnMut(String, String, &Reference),
) {
  let section = match block {
    Block::Section { anchor, .. } => *anchor,
    _ => section,
  };
  // Validation guarantees a keyed root section and keyed reference leaves.
  let anchor = section.expect("validated section");
  let mut inline = |node: &Inline| {
    if let Inline::Reference { key, spec } = node {
      visit(
        anchor.into(),
        key.expect("validated reference").into(),
        spec,
      );
    }
  };
  match block {
    Block::Section { children, .. }
    | Block::Quote { children, .. }
    | Block::Collapse { children, .. }
    | Block::Box { children, .. } => {
      for child in children {
        walk(child, section, visit);
      }
    }
    Block::List { children, .. } => {
      for ListItem::ListItem { children, .. } in children {
        for child in children {
          walk(child, section, visit);
        }
      }
    }
    Block::Reference { key, spec } => {
      visit(
        anchor.into(),
        key.expect("validated reference").into(),
        spec,
      );
    }
    // Inline references can only be direct paragraph or cell children.
    Block::Paragraph { children, .. } => {
      children.iter().for_each(&mut inline)
    }
    Block::Table { body, .. } => {
      body.inlines().for_each(inline)
    }
    Block::Image(_)
    | Block::Function(_)
    | Block::HorizontalRule { .. }
    | Block::Code { .. } => {}
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn visits_nested_sections_and_inline_cells_in_order() {
    let document = "01900123-4567-7000-8000-000000000001";
    let export_id = "01900123-4567-7000-8000-000000000002";
    let doc: Document = serde_json::from_value(json!({
      "schema_version":13,
      "doc-root":{"type":"section","anchor":"AAAAAAAAAAE","heading":{"level":1,"title":"Root"},"children":[
        {"type":"block_reference","key":"AAAAAAAAAAI","ref":{"kind":"index"}},
        {"type":"section","anchor":"AAAAAAAAAAM","heading":{"level":2,"title":"Sub"},"children":[
          {"type":"list","key":"AAAAAAAAAAQ","ordered":true,"children":[
            {"type":"list_item","key":"AAAAAAAAAAU","children":[
              {"type":"paragraph","key":"AAAAAAAAAAY","children":[
                {"type":"inline_reference","key":"AAAAAAAAAAc","ref":{"kind":"import","document":document,"export_id":export_id}}
              ]}
            ]}
          ]},
          {"type":"table","header":{"metadata":{"key":"AAAAAAAAAAg"},"settings":{}},"body":{"rows":[
            {"type":"table_row","key":"AAAAAAAAAAk","cols":[
              {"type":"table_cell","key":"AAAAAAAAAAo","children":[
                {"type":"inline_reference","key":"AAAAAAAAAAs","ref":{"kind":"retrieve","document":document,"target":{"kind":"cell","table":"AAAAAAAAAAg","key":"AAAAAAAAAAo"}}}
              ]}
            ]}
          ]}}
        ]},
        {"type":"block_reference","key":"AAAAAAAAAAw","ref":{"kind":"snippet","document":document}}
      ]}
    })).unwrap();
    let mut found = Vec::new();
    doc.visit_references(|section, key, spec| {
      let kind = match spec {
        Reference::Index { .. } => "index",
        Reference::Snippet(_) => "snippet",
        Reference::Import { .. } => "import",
        Reference::Retrieve { .. } => "retrieve",
      };
      found.push(format!("{section}/{key}/{kind}"));
    });
    assert_eq!(
      found,
      [
        "AAAAAAAAAAE/AAAAAAAAAAI/index",
        "AAAAAAAAAAM/AAAAAAAAAAc/import",
        "AAAAAAAAAAM/AAAAAAAAAAs/retrieve",
        "AAAAAAAAAAE/AAAAAAAAAAw/snippet",
      ]
    );
  }
}
