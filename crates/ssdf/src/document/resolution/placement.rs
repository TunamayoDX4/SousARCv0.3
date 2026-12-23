//! The browser requests a subset of insertions, but their parents are in
//! the entire draft. Match the depth passed by Render::children on the server.
use super::*;

#[derive(Default)]
pub(super) struct Placements {
  parents: HashMap<NodeKey, usize>,
}

impl Placements {
  pub fn new(root: &Block) -> Self {
    let mut positions = Self::default();
    positions.visit(root, 0);
    positions
  }

  fn visit(&mut self, block: &Block, depth: usize) {
    match block {
      Block::Section { children, .. }
      | Block::Collapse { children, .. }
      | Block::Box { children, .. }
      | Block::Quote { children, .. } => {
        self.children(children, depth)
      }
      Block::List { children, .. } => {
        for ListItem::ListItem { children, .. } in children {
          self.children(children, depth + 1);
        }
      }
      _ => {}
    }
  }

  fn children(&mut self, blocks: &[Block], parent: usize) {
    for block in blocks {
      match block {
        Block::Reference { key: Some(key), .. } => {
          self.parents.insert(*key, parent);
        }
        Block::Function(region) => {
          for output in &region.outputs {
            self.parents.insert(
              output.key.expect("validated output"),
              parent,
            );
          }
        }
        _ => self.visit(block, parent + 1),
      }
    }
  }

  pub fn reference(&self, key: NodeKey) -> usize {
    // A picker can request a standalone sample before an insertion exists.
    // Confirmation uses the key in the prospective draft.
    self.parents.get(&key).copied().unwrap_or(0) + 1
  }

  pub fn apply(
    &self,
    evaluation: &mut super::super::formula::Evaluation,
  ) {
    // Wait until result() and all other dependencies have read the value.
    // A trial returns only its target, even if other outputs were evaluated.
    for (&key, &parent) in &self.parents {
      if let Some(value) =
        evaluation.results.displayed_blocks(key)
        && parent + value.nesting > MAX_NESTING
      {
        evaluation.reject_placement(key);
      }
    }
  }
}
