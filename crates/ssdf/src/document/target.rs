//! Resolve an authored target against one keyed, unexpanded body.
use super::{Block, ListItem, NodeKey, reference::Target};

/// Heading and section both yield the section. The caller decides
/// whether to include its children in the rendered result.
pub(super) fn target_blocks<'a>(
  root: &'a Block,
  target: &Target,
) -> Option<&'a [Block]> {
  let key = match target {
    Target::Heading { key }
    | Target::Section { key }
    | Target::Table { key } => key,
    Target::Blocks { parent, .. } => parent,
  };
  find(root, NodeKey::try_from(key.as_str()).ok()?, target)
}

fn find<'a>(
  block: &'a Block,
  key: NodeKey,
  target: &Target,
) -> Option<&'a [Block]> {
  let children = |parent: Option<NodeKey>,
                  children: &'a [Block]| {
    if parent == Some(key) {
      return siblings(children, target);
    }
    children
      .iter()
      .find_map(|child| find(child, key, target))
  };
  match block {
    Block::Section { anchor, .. }
      if *anchor == Some(key)
        && matches!(
          target,
          Target::Heading { .. } | Target::Section { .. }
        ) =>
    {
      Some(std::slice::from_ref(block))
    }
    Block::Table { header, .. }
      if header.metadata.key == Some(key)
        && matches!(target, Target::Table { .. }) =>
    {
      Some(std::slice::from_ref(block))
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
