//! Make a display copy of just the authored selection. Keep the enclosing
//! section for search anchors and a container for each replaceable node.
//! A function or reference can disappear or produce multiple siblings.
use super::{Node, Selection, select};
use crate::document::{
  Block, Document, Inline, NodeKey, Row, TableBody,
};

#[derive(Clone, Copy)]
pub(in crate::document) enum Focus {
  Document,
  Section,
  Children,
  Inline,
  // Only rows, cells and directly opened frames need a retained handle.
  TablePart(NodeKey),
  Open(NodeKey),
}

pub(in crate::document) struct Fragment {
  pub root: Block,
  pub focus: Focus,
}

impl Fragment {
  pub fn select(
    body: &Document,
    selection: Selection<'_>,
  ) -> Option<Self> {
    let mut path = Vec::new();
    let node = select(body, selection, &mut path)?;
    let key = node.descriptor().0;
    let (block, focus) = match node {
      Node::Block(block @ Block::Section { .. }) => {
        return Some(Self {
          root: block.clone(),
          focus: Focus::Section,
        });
      }
      Node::Block(block @ Block::Collapse { .. }) => {
        (block.clone(), Focus::Open(key))
      }
      Node::Block(block) => (block.clone(), Focus::Children),
      Node::Item(item) => {
        let Some(Node::Block(Block::List {
          key, ordered, ..
        })) = path.last()
        else {
          unreachable!()
        };
        (
          Block::List {
            key: *key,
            ordered: *ordered,
            children: vec![item.clone()],
          },
          Focus::Children,
        )
      }
      Node::Inline(inline) => {
        let mut child = inline.clone();
        // Colors are inherited by selected leaves. Other inline ancestors
        // (for example a link around a word) are outside the selection.
        while let Some(Node::Inline(ancestor)) = path.last() {
          child = match ancestor {
            Inline::TextColor { key, color, .. } => {
              Inline::TextColor {
                key: *key,
                color: color.clone(),
                children: vec![child],
              }
            }
            Inline::BackgroundColor { key, color, .. } => {
              Inline::BackgroundColor {
                key: *key,
                color: color.clone(),
                children: vec![child],
              }
            }
            _ => child,
          };
          path.pop();
        }
        let parent =
          path.last().expect("inline container").descriptor().0;
        (
          Block::Paragraph {
            key: Some(parent),
            children: vec![child],
          },
          Focus::Inline,
        )
      }
      Node::Row(_) | Node::Cell(_) => {
        let position =
          super::render::header_position(node, &path);
        let row = match node {
          Node::Row(row) => row.clone(),
          Node::Cell(cell) => {
            let Some(Node::Row(Row::TableRow { key, .. })) =
              path.pop()
            else {
              unreachable!()
            };
            Row::TableRow {
              key: *key,
              cols: vec![cell.clone()],
            }
          }
          _ => unreachable!(),
        };
        let Some(Node::Block(Block::Table { header, .. })) =
          path.last()
        else {
          unreachable!()
        };
        let mut header = header.clone();
        header.settings.header_position = position;
        header.metadata.id = None;
        header.metadata.display_name = None;
        header.metadata.description = None;
        (
          Block::Table {
            header,
            body: TableBody { rows: vec![row] },
          },
          Focus::TablePart(key),
        )
      }
    };
    let (anchor, heading) = path
      .iter()
      .rev()
      .find_map(|n| match n {
        Node::Block(Block::Section {
          anchor, heading, ..
        }) => Some((*anchor, heading.clone())),
        _ => None,
      })
      .expect("selection is inside a section");
    Some(Self {
      root: Block::Section {
        anchor,
        heading,
        children: vec![block],
      },
      focus,
    })
  }
}

impl Focus {
  // A directly requested collapse opens one level, including during
  // discovery. Nested or imported frames still obey the caller's policy.
  pub fn inputs(self, root: &mut Block) -> &mut [Block] {
    if let Self::Open(_) = self {
      let Block::Section { children, .. } = root else {
        unreachable!()
      };
      let [Block::Collapse { children, .. }] =
        children.as_mut_slice()
      else {
        unreachable!()
      };
      return children;
    }
    std::slice::from_mut(root)
  }
}
