//! Compressed byte trie. Edges may split inside a UTF-8 sequence, so all
//! offsets index bytes only. Each edge borrows its label from a whole key.
use super::super::{Budget, Check};
use super::{Hit, Matches};
use std::{collections::HashMap, rc::Rc};

#[derive(Default)]
struct Node {
  parent: usize,
  sample: Rc<str>,
  len: usize,
  exact: Matches,
  prefix: Matches,
}

// Arena indices keep both traversal and destruction iterative.
pub(super) struct Trie {
  nodes: Vec<Node>,
  children: HashMap<(usize, u8), usize>,
}

impl Default for Trie {
  fn default() -> Self {
    Self {
      nodes: vec![Node::default()],
      children: HashMap::new(),
    }
  }
}

impl Trie {
  // Return the deepest edge visited and the matched byte count. A partial
  // edge is sufficient for prefix queries and identifies a split on insert.
  fn locate(
    &self,
    key: &[u8],
    budget: &mut Budget,
  ) -> Check<(usize, usize)> {
    let mut id = 0;
    let mut len = 0;
    while len < key.len() {
      budget.step(1)?;
      let Some(&child) = self.children.get(&(id, key[len]))
      else {
        break;
      };
      let node = &self.nodes[child];
      let end = key.len().min(node.len);
      budget.step((end - len) / 64)?;
      let label = &node.sample.as_bytes()[len..end];
      len += label
        .iter()
        .zip(&key[len..end])
        .take_while(|(a, b)| a == b)
        .count();
      id = child;
      if len < node.len {
        break;
      }
    }
    Ok((id, len))
  }

  pub(super) fn find(
    &self,
    term: &str,
    prefix: bool,
    budget: &mut Budget,
  ) -> Check<Matches> {
    let (id, len) = self.locate(term.as_bytes(), budget)?;
    let node = &self.nodes[id];
    Ok(if len != term.len() {
      Matches::default()
    } else if prefix {
      node.prefix
    } else if len == node.len {
      node.exact
    } else {
      Matches::default()
    })
  }

  fn attach(&mut self, node: Node) -> usize {
    let id = self.nodes.len();
    let byte =
      node.sample.as_bytes()[self.nodes[node.parent].len];
    self.children.insert((node.parent, byte), id);
    self.nodes.push(node);
    id
  }

  pub(super) fn insert(
    &mut self,
    key: Rc<str>,
    hit: Hit,
    end: i64,
    budget: &mut Budget,
  ) -> Check<()> {
    // The descent pays per visited node for the return walk as well.
    // Complete all fallible work before changing the index.
    budget.step(1 + key.len() / 64)?;
    let (mut id, len) = self.locate(key.as_bytes(), budget)?;
    let node = &self.nodes[id];
    if len < node.len {
      // All previous matches below this edge share the new prefix.
      let byte = node.sample.as_bytes()[len];
      let branch = self.attach(Node {
        parent: node.parent,
        sample: key.clone(),
        len,
        prefix: node.prefix,
        exact: Matches::default(),
      });
      self.nodes[id].parent = branch;
      self.children.insert((branch, byte), id);
      id = branch;
    }
    if len < key.len() {
      id = self.attach(Node {
        parent: id,
        len: key.len(),
        sample: key,
        ..Node::default()
      });
    }
    self.nodes[id].exact.record(hit, end);
    loop {
      let node = &mut self.nodes[id];
      node.prefix.record(hit, end);
      if id == 0 {
        return Ok(());
      }
      id = node.parent;
    }
  }
}
