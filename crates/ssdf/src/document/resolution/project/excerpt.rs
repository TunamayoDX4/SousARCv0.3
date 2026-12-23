//! Expand copied blocks in display order. A heading or an earlier cell can
//! exhaust the excerpt before another reference or formula becomes visible.
use super::*;
use snippet::{Bounds, Excerpt, Window};
use std::cell::{Cell as Counter, RefCell};

// Evaluation and projection alternate. The evaluator can call into the
// same resolver to read a dependency, but never while publishing a result.
struct Input<'r, 's> {
  render: &'r RefCell<&'r mut Render<'s>>,
  owner: Uuid,
  bounds: &'r Counter<Bounds>,
}

impl formula::Input for Input<'_, '_> {
  fn expand(
    &mut self,
    key: NodeKey,
    nodes: &[Inline],
  ) -> formula::Check<Vec<Inline>> {
    inline::Inputs {
      values: &mut self.render.borrow_mut().values,
      owner: self.owner,
      excerpt: Some(self.bounds.get()),
    }
    .expand(key, nodes)
  }

  fn selected(
    &mut self,
    key: NodeKey,
    spec: &Reference,
    blocks: bool,
  ) -> formula::Check<formula::Content> {
    inline::Inputs {
      values: &mut self.render.borrow_mut().values,
      owner: self.owner,
      excerpt: Some(self.bounds.get()),
    }
    .selected(key, spec, blocks)
  }
}

impl<'s> Render<'s> {
  pub(super) fn expand_excerpt(
    &mut self,
    blocks: &mut Vec<Block>,
    owner: Uuid,
    site: Site,
    bounds: Bounds,
    nesting: usize,
  ) -> Result<()> {
    let source = self.session.sources[&owner]
      .as_ref()
      .expect("visible source");
    let doc = source.document().expect("selected body");
    let preview = self.values.override_for(owner);
    for block in blocks.iter_mut() {
      self.projection.assign(
        block,
        Some(owner),
        Destination::Insertion(site),
        false,
      )?;
    }
    let render = RefCell::new(self);
    let position = Counter::new(bounds);
    let mut input = Input {
      render: &render,
      owner,
      bounds: &position,
    };
    let mut evaluate =
      doc.0.excerpt_evaluator(preview, &mut input);
    let mut context = |keys: &[NodeKey], bounds| {
      position.set(bounds);
      let linked = Some(evaluate(keys));
      Context {
        owner,
        site: Some(site),
        excerpt: Some(bounds),
        batch: inline::Batch { source, linked },
      }
    };
    Reader {
      render: &render,
      context: &mut context,
      cursor: Excerpt::cursor(bounds),
    }
    .children(blocks, nesting)
  }
}

struct Reader<'r, 'h, 's> {
  render: &'r RefCell<&'h mut Render<'s>>,
  context: &'r mut dyn FnMut(&[NodeKey], Bounds) -> Context<'s>,
  cursor: Excerpt,
}

impl Reader<'_, '_, '_> {
  fn authored(&self, key: NodeKey) -> NodeKey {
    self.render.borrow().projection.authored(key)
  }

  fn children(
    &mut self,
    blocks: &mut Vec<Block>,
    nesting: usize,
  ) -> Result<()> {
    for mut block in mem::take(blocks) {
      if let Block::Reference { spec, .. } = &block
        && self.render.borrow().purpose().skip(spec, true)
      {
        continue;
      }
      if self.cursor.full() {
        // Let final formatting mark the omission on the last visible line.
        blocks.push(block);
        break;
      }
      let collapse = matches!(block, Block::Collapse { .. });
      match &mut block {
        Block::Section {
          heading, children, ..
        } => {
          self.cursor.heading(heading);
          self.children(children, nesting + 1)?;
        }
        Block::Quote { children, .. } => {
          self.children(children, nesting + 1)?
        }
        Block::Collapse {
          children, title, ..
        }
        | Block::Box {
          children, title, ..
        } => {
          if let Some(title) = title {
            self.cursor.body(title, false);
          }
          if collapse
            && self.render.borrow().purpose().omit_collapses()
          {
            children.clear();
          } else {
            self.children(children, nesting + 1)?;
          }
        }
        Block::List { children, .. } => {
          for ListItem::ListItem { children, .. } in children {
            self.children(children, nesting + 2)?;
          }
        }
        _ if self.cursor.body_full() => {}
        Block::Table { header, body } => {
          header.metadata.id = None;
          // Decide which cells to read incrementally. Commit the table
          // through the formatter, including any trailing ellipsis.
          let mut cells = Excerpt::cursor(self.cursor.bounds);
          let window = Window::new(header, cells.bounds.lines);
          for row in window.rows_mut(body) {
            if cells.body_full() {
              break;
            }
            for cell in row {
              if cells.body_full() {
                break;
              }
              let key = match cell {
                Cell::Function { key: Some(k), .. } => {
                  Some(self.authored(*k))
                }
                Cell::Inline { .. } => None,
                _ => continue,
              };
              let context =
                (self.context)(key.as_slice(), cells.bounds);
              let mut render = self.render.borrow_mut();
              render.expand_cell(cell, &context, None)?;
              if let Cell::Inline { key, children, .. } = cell {
                cells.cell(*key, children, &render);
              }
            }
            cells.bounds.lines -= 1;
          }
          self.cursor.block(&block, &self.render.borrow());
        }
        Block::Function(region) => {
          for output in &region.outputs {
            if self.cursor.body_full() {
              break;
            }
            let key = self
              .authored(output.key.expect("validated output"));
            self.leaf(
              blocks,
              output_block(region, output),
              &[key],
              nesting,
            )?;
          }
          continue;
        }
        Block::Paragraph { children, .. } => {
          let keys: Vec<_> = children
            .iter()
            .filter_map(|node| match node {
              Inline::Function(region) => region.outputs[0]
                .key
                .map(|key| self.authored(key)),
              _ => None,
            })
            .collect();
          self.leaf(blocks, block, &keys, nesting)?;
          continue;
        }
        Block::Reference { .. } => {
          self.leaf(blocks, block, &[], nesting)?;
          continue;
        }
        _ => self.cursor.block(&block, &self.render.borrow()),
      }
      blocks.push(block);
    }
    Ok(())
  }

  fn leaf(
    &mut self,
    blocks: &mut Vec<Block>,
    block: Block,
    keys: &[NodeKey],
    nesting: usize,
  ) -> Result<()> {
    let context = (self.context)(keys, self.cursor.bounds);
    let mut render = self.render.borrow_mut();
    let mut expanded = vec![block];
    render.children(&mut expanded, &context, None, nesting)?;
    for block in &expanded {
      self.cursor.block(block, &render);
    }
    blocks.extend(expanded);
    Ok(())
  }
}
