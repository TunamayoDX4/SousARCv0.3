//! Range endpoints address leaves of the keyed, unexpanded source.
use super::{
  Block, Cell, Inline, ListItem, NodeKey, reference::Target,
};
use sha2::{Digest, Sha256};
use std::ops::Range;
use unicode_segmentation::{
  GraphemeCursor, UnicodeSegmentation,
};
use uuid::Uuid;

pub(super) fn select(
  root: &Block,
  target: &Target,
) -> Option<(Vec<Inline>, NodeKey)> {
  let range = resolve(root, target)?;
  let inlines = clip(range.children, &range.span, &mut 0);
  Some((inlines, range.anchor))
}

pub(super) fn basis(
  document: Uuid,
  root: &Block,
  target: &Target,
) -> Option<String> {
  let range = resolve(root, target)?;
  // Whole leaves can change in place. A cut inside a leaf
  // depends on its entire text, including the unselected part.
  let identity: Vec<_> = range
    .leaves
    .iter()
    .map(|leaf| {
      let partial = range.span.start > leaf.from
        || range.span.end < leaf.from + leaf.text.len();
      (leaf.key, partial.then_some(leaf.text))
    })
    .collect();
  let mut hash = Sha256::new();
  serde_json::to_writer(
    &mut hash,
    &("ssdf-range-v1", document, target, identity),
  )
  .ok()?;
  Some(format!("{:x}", hash.finalize()))
}

fn find_parent(
  block: &Block,
  parent: NodeKey,
  section: Option<NodeKey>,
) -> Option<(&[Inline], NodeKey)> {
  let section = match block {
    Block::Section { anchor, .. } => *anchor,
    _ => section,
  };
  let visit = |child| find_parent(child, parent, section);
  match block {
    Block::Paragraph { key, children }
      if *key == Some(parent) =>
    {
      Some((children, section?))
    }
    Block::Table { body, .. } => {
      body.cells().find_map(|cell| match cell {
        Cell::Inline { key, children, .. }
          if *key == Some(parent) =>
        {
          Some((children.as_slice(), section?))
        }
        _ => None,
      })
    }
    Block::Section { children, .. }
    | Block::Quote { children, .. }
    | Block::Box { children, .. }
    | Block::Collapse { children, .. } => {
      children.iter().find_map(visit)
    }
    Block::List { children, .. } => children.iter().find_map(
      |ListItem::ListItem { children, .. }| {
        children.iter().find_map(visit)
      },
    ),
    _ => None,
  }
}

struct Leaf<'a> {
  key: NodeKey,
  from: usize,
  text: &'a str,
}

impl Leaf<'_> {
  fn position(
    &self,
    offset: u32,
    start: bool,
  ) -> Option<usize> {
    let byte = self
      .text
      .grapheme_indices(true)
      .map(|(at, _)| at)
      .chain(std::iter::once(self.text.len()))
      .nth(offset as usize)?;
    // Only the first and last included leaves own endpoints.
    if (start && byte == self.text.len())
      || (!start && byte == 0)
    {
      return None;
    }
    Some(self.from + byte)
  }
}

fn flatten<'a>(
  nodes: &'a [Inline],
  text: &mut String,
  leaves: &mut Vec<Leaf<'a>>,
) -> Option<()> {
  for node in nodes {
    let (key, value) = match node {
      Inline::Text { key, text }
      | Inline::Code { key, text } => (*key, text.as_str()),
      // Control characters force breaks even beside combining marks.
      Inline::Image(image) => (image.key, "\0"),
      Inline::Function(region) => (region.key, "\0"),
      Inline::Reference { key, .. }
      | Inline::Ruby { key, .. } => (*key, "\0"),
      _ => {
        flatten(node.children(), text, leaves)?;
        continue;
      }
    };
    if !value.is_empty() {
      leaves.push(Leaf {
        key: key?,
        from: text.len(),
        text: value,
      });
      text.push_str(value);
    }
  }
  Some(())
}

struct Selection<'a> {
  anchor: NodeKey,
  children: &'a [Inline],
  span: Range<usize>,
  leaves: Vec<Leaf<'a>>,
}

fn resolve<'a>(
  root: &'a Block,
  target: &Target,
) -> Option<Selection<'a>> {
  let Target::Range { parent, start, end } = target else {
    return None;
  };
  let parent = NodeKey::try_from(parent.as_str()).ok()?;
  let (children, anchor) = find_parent(root, parent, None)?;
  let mut text = String::new();
  let mut leaves = Vec::new();
  flatten(children, &mut text, &mut leaves)?;
  let index = |key: &str| {
    let key = NodeKey::try_from(key).ok()?;
    leaves.iter().position(|leaf| leaf.key == key)
  };
  let first = index(&start.key)?;
  let last = index(&end.key)?;
  let from = leaves[first].position(start.offset, true)?;
  let to = leaves[last].position(end.offset, false)?;
  if from >= to {
    return None;
  }
  // Marks can split a single extended grapheme across several leaves.
  for at in [from, to] {
    if !GraphemeCursor::new(at, text.len(), true)
      .is_boundary(&text, 0)
      .ok()?
    {
      return None;
    }
  }
  leaves.truncate(last + 1);
  leaves.drain(..first);
  Some(Selection {
    anchor,
    children,
    span: from..to,
    leaves,
  })
}

// Copy only selected content. Wrapper keys and attributes are retained
// so link, image and reference provenance survives projection.
fn clip(
  nodes: &[Inline],
  span: &Range<usize>,
  cursor: &mut usize,
) -> Vec<Inline> {
  let mut result = Vec::new();
  for node in nodes {
    let from = *cursor;
    if from >= span.end {
      break;
    }
    let selected = match node {
      Inline::Text { key, text }
      | Inline::Code { key, text } => {
        *cursor += text.len();
        if *cursor <= span.start || text.is_empty() {
          continue;
        }
        let text = text[span.start.saturating_sub(from)
          ..span.end.min(*cursor) - from]
          .to_owned();
        if matches!(node, Inline::Text { .. }) {
          Inline::Text { key: *key, text }
        } else {
          Inline::Code { key: *key, text }
        }
      }
      Inline::Ruby { .. }
      | Inline::Function(_)
      | Inline::Image(_)
      | Inline::Reference { .. } => {
        *cursor += 1;
        if from < span.start {
          continue;
        }
        node.clone()
      }
      _ => {
        let children = clip(node.children(), span, cursor);
        if children.is_empty() {
          continue;
        }
        match node {
          Inline::Strong { key, .. } => Inline::Strong {
            key: *key,
            children,
          },
          Inline::Emphasis { key, .. } => Inline::Emphasis {
            key: *key,
            children,
          },
          Inline::Italic { key, .. } => Inline::Italic {
            key: *key,
            children,
          },
          Inline::Small { key, .. } => Inline::Small {
            key: *key,
            children,
          },
          Inline::Strike { key, .. } => Inline::Strike {
            key: *key,
            children,
          },
          Inline::Link { key, href, .. } => Inline::Link {
            key: *key,
            href: href.clone(),
            children,
          },
          Inline::TextColor { key, color, .. } => {
            Inline::TextColor {
              key: *key,
              color: color.clone(),
              children,
            }
          }
          Inline::BackgroundColor { key, color, .. } => {
            Inline::BackgroundColor {
              key: *key,
              color: color.clone(),
              children,
            }
          }
          _ => unreachable!(
            "only formatting wrappers have selectable children"
          ),
        }
      }
    };
    result.push(selected);
  }
  result
}

#[cfg(test)]
mod tests;
