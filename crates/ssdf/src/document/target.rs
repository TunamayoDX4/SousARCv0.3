//! Resolve an authored target against one keyed, unexpanded body.
use super::{
  Block, FunctionRegion, Inline, ListItem, NodeKey,
  body_function::FunctionOutput, reference::Target,
};

/// Heading and section both yield the section. The caller decides
/// whether to include its children in the rendered result.
pub(super) fn target_blocks<'a>(
  root: &'a Block,
  target: &Target,
) -> Option<&'a [Block]> {
  locate_target(root, target).map(|(blocks, _)| blocks)
}

/// The reader exposes stable anchors on sections and tables. A range
/// inside a quote, box or list item links back to its enclosing section.
pub(super) fn locate_target<'a>(
  root: &'a Block,
  target: &Target,
) -> Option<(&'a [Block], NodeKey)> {
  let key = match target {
    Target::Heading { key }
    | Target::Section { key }
    | Target::Table { key } => key,
    Target::Blocks { parent, .. } => parent,
    _ => return None,
  };
  find(
    root,
    NodeKey::try_from(key.as_str()).ok()?,
    target,
    None,
  )
}

fn find<'a>(
  block: &'a Block,
  key: NodeKey,
  target: &Target,
  section: Option<NodeKey>,
) -> Option<(&'a [Block], NodeKey)> {
  let section = match block {
    Block::Section { anchor, .. } => *anchor,
    _ => section,
  };
  let children = |parent: Option<NodeKey>,
                  children: &'a [Block]| {
    if parent == Some(key) {
      return Some((siblings(children, target)?, section?));
    }
    children
      .iter()
      .find_map(|child| find(child, key, target, section))
  };
  match block {
    _ if matches!(target, Target::Result { .. })
      && region_at(block, key).is_some() =>
    {
      Some((std::slice::from_ref(block), section?))
    }
    Block::Section { anchor, .. }
      if *anchor == Some(key)
        && matches!(
          target,
          Target::Heading { .. } | Target::Section { .. }
        ) =>
    {
      Some((std::slice::from_ref(block), key))
    }
    Block::Table { header, .. }
      if header.metadata.key == Some(key)
        && matches!(target, Target::Table { .. }) =>
    {
      Some((std::slice::from_ref(block), key))
    }
    Block::Section {
      anchor: parent,
      children: blocks,
      ..
    }
    | Block::Quote {
      key: parent,
      children: blocks,
    }
    | Block::Collapse {
      key: parent,
      children: blocks,
      ..
    }
    | Block::Box {
      key: parent,
      children: blocks,
      ..
    } => children(*parent, blocks),
    Block::List {
      children: items, ..
    } => items.iter().find_map(
      |ListItem::ListItem {
         key,
         children: blocks,
       }| children(*key, blocks),
    ),
    _ => None,
  }
}

fn siblings<'a>(
  children: &'a [Block],
  target: &Target,
) -> Option<&'a [Block]> {
  let Target::Blocks { keys, .. } = target else {
    return None;
  };
  let first = NodeKey::try_from(keys.first()?.as_str()).ok()?;
  let start = children
    .iter()
    .position(|block| block_key(block) == Some(first))?;
  let range = children.get(start..start + keys.len())?;
  for (block, key) in range.iter().zip(keys) {
    if block_key(block)
      != Some(NodeKey::try_from(key.as_str()).ok()?)
    {
      return None;
    }
  }
  Some(range)
}

fn block_key(block: &Block) -> Option<NodeKey> {
  match block {
    Block::Section { anchor, .. } => *anchor,
    Block::Table { header, .. } => header.metadata.key,
    Block::Image(image) => image.key,
    Block::Function(region) => region.key,
    Block::Paragraph { key, .. }
    | Block::HorizontalRule { key }
    | Block::Reference { key, .. }
    | Block::Code { key, .. }
    | Block::Quote { key, .. }
    | Block::Collapse { key, .. }
    | Block::Box { key, .. }
    | Block::List { key, .. } => *key,
  }
}

pub(super) fn table<'a>(
  root: &'a Block,
  key: &str,
) -> Option<&'a [Block]> {
  target_blocks(root, &Target::Table { key: key.into() })
}

fn region_at(
  block: &Block,
  key: NodeKey,
) -> Option<&FunctionRegion> {
  match block {
    Block::Function(region) if region.key == Some(key) => {
      Some(region)
    }
    Block::Paragraph { children, .. } => {
      children.iter().find_map(|node| match node {
        Inline::Function(region) if region.key == Some(key) => {
          Some(region)
        }
        _ => None,
      })
    }
    _ => None,
  }
}

/// Keep the block identity for cycle detection. Only the selected expression
/// may be materialized, including for a multi-output block.
pub(super) struct SelectedOutput<'a> {
  pub block: &'a [Block],
  pub anchor: NodeKey,
  pub region: &'a FunctionRegion,
  pub output: &'a FunctionOutput,
}

pub(super) fn result<'a>(
  root: &'a Block,
  target: &Target,
) -> Option<SelectedOutput<'a>> {
  let Target::Result { region, output } = target else {
    return None;
  };
  let key = NodeKey::try_from(region.as_str()).ok()?;
  let output = NodeKey::try_from(output.as_str()).ok()?;
  let (block, anchor) = find(root, key, target, None)?;
  let region = region_at(&block[0], key)?;
  let output =
    region.outputs.iter().find(|o| o.key == Some(output))?;
  Some(SelectedOutput {
    block,
    anchor,
    region,
    output,
  })
}

pub(super) fn valid(root: &Block, target: &Target) -> bool {
  match target {
    Target::Result { .. } => result(root, target).is_some(),
    Target::Cell { table: key, .. } => table(root, key)
      .and_then(|t| super::grid_target::cell(&t[0], target))
      .is_some(),
    Target::Row { table: key, .. }
    | Target::Rect { table: key, .. } => table(root, key)
      .and_then(|t| super::grid_target::select(&t[0], target))
      .is_some(),
    Target::Range { .. } => {
      super::range_target::select(root, target).is_some()
    }
    _ => target_blocks(root, target).is_some(),
  }
}

impl super::Document {
  /// Verify a consumer's partial selection without consulting its access token.
  pub fn range_basis(
    &self,
    document: uuid::Uuid,
    target: &Target,
  ) -> Option<String> {
    super::range_target::basis(document, &self.0.root, target)
  }
}

#[cfg(target_arch = "wasm32")]
impl super::Body {
  pub(crate) fn range_basis(
    &self,
    document: uuid::Uuid,
    target: &Target,
  ) -> Option<String> {
    super::range_target::basis(document, &self.root, target)
  }
}
