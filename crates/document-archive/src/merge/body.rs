use super::{Hash, Merge, diff::MAX_BYTES, hash, order};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sousarc_ssdf::Document;
use std::{
  borrow::Cow,
  collections::{BTreeMap, BTreeSet},
};

// T = Value for the two live documents, Hash for the persisted base.
// Containers own their heading/settings, never their children's text.
// Paragraph inlines and whole table grids remain atomic.
#[derive(
  Debug, Clone, Serialize, Deserialize, PartialEq, Eq,
)]
pub(super) struct Body<T> {
  metadata: T,
  root: Block<T>,
}

#[derive(
  Debug, Clone, Serialize, Deserialize, PartialEq, Eq,
)]
struct Block<T> {
  key: String,
  fields: T,
  children: Vec<Block<T>>,
}

pub(super) fn snapshot(
  doc: Option<&Document>,
) -> Result<Option<Body<Hash>>> {
  doc.map(|doc| Body::read(doc)?.snapshot()).transpose()
}

impl Body<Value> {
  fn read(doc: &Document) -> Result<Self> {
    let mut value = serde_json::to_value(doc)?;
    Ok(Self {
      metadata: value
        .get_mut("metadata")
        .map(Value::take)
        .unwrap_or_default(),
      root: Block::read(value["doc-root"].take())?,
    })
  }

  fn snapshot(&self) -> Result<Body<Hash>> {
    Ok(Body {
      metadata: hash(&self.metadata)?,
      root: self.root.snapshot()?,
    })
  }

  fn validate(self, version: u8) -> Result<Document> {
    let mut value = json!({"schema_version": version});
    value["doc-root"] = self.root.into_value();
    if !self.metadata.is_null() {
      value["metadata"] = self.metadata;
    }
    // Recheck document-wide invariants such as unique inline keys
    // and table identifiers, even when every input block was valid.
    serde_json::from_value(value).context("invalid merged SSDF")
  }
}

fn container(fields: &Value) -> bool {
  matches!(
    fields["type"].as_str(),
    Some(
      "section"
        | "quote"
        | "collapse"
        | "box"
        | "list"
        | "list_item"
    )
  )
}

impl Block<Value> {
  fn read(mut fields: Value) -> Result<Self> {
    let key = match fields["type"].as_str() {
      Some("section") => &fields["anchor"],
      Some("table") => &fields["header"]["metadata"]["key"],
      _ => &fields["key"],
    }
    .as_str()
    .context("missing SSDF block key")?
    .to_owned();
    let children = if container(&fields) {
      let Value::Array(children) = fields["children"].take()
      else {
        anyhow::bail!("missing SSDF block children");
      };
      children
        .into_iter()
        .map(Self::read)
        .collect::<Result<_>>()?
    } else {
      vec![]
    };
    Ok(Self {
      key,
      fields,
      children,
    })
  }

  fn snapshot(&self) -> Result<Block<Hash>> {
    Ok(Block {
      key: self.key.clone(),
      fields: hash(&self.fields)?,
      children: self
        .children
        .iter()
        .map(Self::snapshot)
        .collect::<Result<_>>()?,
    })
  }

  fn into_value(mut self) -> Value {
    if container(&self.fields) {
      self.fields["children"] = Value::Array(
        self
          .children
          .into_iter()
          .map(Self::into_value)
          .collect(),
      );
    }
    self.fields
  }

  fn label(&self) -> String {
    let kind = match self.fields["type"].as_str() {
      Some("section") => "見出し",
      Some("paragraph") => "段落",
      Some("table") => "表",
      Some("image") => "画像",
      Some("code_block") => "コード",
      Some("quote") => "引用",
      Some("list" | "list_item") => "リスト",
      Some("box" | "collapse") => "囲み",
      _ => "ブロック",
    };
    format!("{kind}（{}）", self.key)
  }
}

// Plain, authored text only. Keys and JSON syntax obscure Japanese edits.
fn text(fields: &Value) -> Cow<'_, str> {
  fn append(value: &Value, output: &mut String) {
    if output.len() > MAX_BYTES {
      return;
    }
    match value {
      // Keep just enough to signal the diff limit, even if a code
      // block contains megabytes of text.
      Value::String(s) => {
        let end =
          s.ceil_char_boundary(MAX_BYTES + 1 - output.len());
        output.push_str(&s[..end]);
      }
      Value::Array(values) => {
        for item in values {
          append(item, output);
        }
      }
      Value::Object(map) => {
        for name in [
          "heading",
          "title",
          "header",
          "metadata",
          "display_name",
          "description",
          "body",
          "rows",
          "cols",
          "children",
          "text",
          "formula",
          "source",
          "alt",
          "element_description",
          "links",
          "href",
        ] {
          if let Some(v) = map.get(name) {
            append(v, output);
          }
        }
      }
      _ => {}
    }
  }
  let mut output = String::new();
  append(fields, &mut output);
  Cow::Owned(output)
}

impl Merge<'_> {
  pub(super) fn body(
    &mut self,
    base: Option<&Body<Hash>>,
    current: Option<&Document>,
    incoming: Option<&Document>,
  ) -> Result<Option<Document>> {
    if current == incoming {
      return Ok(current.cloned());
    }
    let (Some(old), Some(left), Some(right)) =
      (base, current, incoming)
    else {
      if snapshot(incoming)?.as_ref() == base {
        return Ok(current.cloned());
      }
      let take = snapshot(current)?.as_ref() == base
        || self.conflict("body".into(), "本文".into(), "", "");
      return Ok(
        if take { incoming } else { current }.cloned(),
      );
    };
    let version =
      left.schema_version().max(right.schema_version());
    let left = Body::read(left)?;
    let right = Body::read(right)?;
    let metadata = self.field(
      "body.metadata",
      "本文のリンク",
      old.metadata,
      &left.metadata,
      &right.metadata,
      text,
    )?;
    let (base, left, right) =
      (&old.root, &left.root, &right.root);
    let root = if base.key != left.key
      || base.key != right.key
      || conflicting_move(base, left, right)?
    {
      if left == right || &right.snapshot()? == base {
        left.clone()
      } else if &left.snapshot()? == base
        || self.conflict(
          "body.root".into(),
          "本文の構成".into(),
          "",
          "",
        )
      {
        right.clone()
      } else {
        left.clone()
      }
    } else {
      self.block(base, left, right)?
    };
    Body { metadata, root }.validate(version).map(Some)
  }

  fn block(
    &mut self,
    base: &Block<Hash>,
    left: &Block<Value>,
    right: &Block<Value>,
  ) -> Result<Block<Value>> {
    if left == right {
      return Ok(left.clone());
    }
    // A changed grammar (e.g. quote to paragraph) must include
    // the subtree. Never splice block children into an inline list.
    if left.fields["type"] != right.fields["type"] {
      if &right.snapshot()? == base {
        return Ok(left.clone());
      }
      if &left.snapshot()? == base {
        return Ok(right.clone());
      }
      return Ok(if self.pick_block(Some(left), Some(right)) {
        right.clone()
      } else {
        left.clone()
      });
    }
    let fields = self.field(
      &format!("block:{}", base.key),
      &left.label(),
      base.fields,
      &left.fields,
      &right.fields,
      text,
    )?;
    let children = if container(&fields) {
      self.children(base, left, right)?
    } else {
      vec![]
    };
    Ok(Block {
      key: base.key.clone(),
      fields,
      children,
    })
  }

  fn pick_block(
    &mut self,
    left: Option<&Block<Value>>,
    right: Option<&Block<Value>>,
  ) -> bool {
    let node =
      left.or(right).expect("at least one side present");
    let mut label = node.label();
    if left.is_none() || right.is_none() {
      label.push_str("の削除と変更");
    }
    self.conflict(
      format!("block:{}", node.key),
      label,
      &left.map(|b| text(&b.fields)).unwrap_or_default(),
      &right.map(|b| text(&b.fields)).unwrap_or_default(),
    )
  }

  fn children(
    &mut self,
    base: &Block<Hash>,
    left: &Block<Value>,
    right: &Block<Value>,
  ) -> Result<Vec<Block<Value>>> {
    fn index<T>(node: &Block<T>) -> BTreeMap<&str, &Block<T>> {
      node
        .children
        .iter()
        .map(|n| (n.key.as_str(), n))
        .collect()
    }
    fn keys<T>(node: &Block<T>) -> Vec<&str> {
      node.children.iter().map(|n| n.key.as_str()).collect()
    }
    let order = order::merge(
      &keys(base),
      &keys(left),
      &keys(right),
      || {
        self.conflict(
          format!("order:{}", base.key),
          format!("ブロックの並び順（{}）", base.key),
          "",
          "",
        )
      },
    );
    let old = index(base);
    let current = index(left);
    let incoming = index(right);
    // Traverse in preview order regardless of the selected ordering.
    // This keeps the conflict list and its shared diff budget stable.
    let mut children = BTreeMap::new();
    for key in keys(left).into_iter().chain(
      keys(right)
        .into_iter()
        .filter(|k| !current.contains_key(k)),
    ) {
      let l = current.get(key).copied();
      let r = incoming.get(key).copied();
      let node = match (old.get(key), l, r) {
        (Some(b), Some(l), Some(r)) => {
          children.insert(key, self.block(b, l, r)?);
          continue;
        }
        (Some(b), Some(n), None) | (Some(b), None, Some(n)) => {
          if !order.moved.contains(key) && &n.snapshot()? == *b
          {
            continue;
          }
          if self.pick_block(l, r) { r } else { l }
        }
        (None, Some(a), Some(b)) if a != b => {
          if self.pick_block(l, r) { r } else { l }
        }
        _ => l.or(r),
      };
      if let Some(node) = node {
        children.insert(key, node.clone());
      }
    }
    Ok(
      order
        .keys
        .into_iter()
        .filter_map(|key| children.remove(key))
        .collect(),
    )
  }
}

// Cross-parent moves appear as removal and insertion in two different
// child lists. If the other side also moved, deleted or edited the node,
// select a coherent tree instead of duplicating or losing the subtree.
fn conflicting_move(
  base: &Block<Hash>,
  left: &Block<Value>,
  right: &Block<Value>,
) -> Result<bool> {
  fn positions<T>(
    root: &Block<T>,
  ) -> BTreeMap<&str, (&str, &Block<T>)> {
    fn visit<'a, T>(
      node: &'a Block<T>,
      out: &mut BTreeMap<&'a str, (&'a str, &'a Block<T>)>,
    ) {
      for child in &node.children {
        out.insert(&child.key, (&node.key, child));
        visit(child, out);
      }
    }
    let mut map =
      BTreeMap::from([(root.key.as_str(), ("", root))]);
    visit(root, &mut map);
    map
  }
  if base.children.iter().all(|n| n.children.is_empty())
    && left.children.iter().all(|n| n.children.is_empty())
    && right.children.iter().all(|n| n.children.is_empty())
  {
    return Ok(false);
  }
  let old = positions(base);
  let current = positions(left);
  let incoming = positions(right);
  for (&key, &(parent, _)) in &current {
    if let Some(&(other, _)) = incoming.get(key)
      && parent != other
      && !old.contains_key(key)
    {
      return Ok(true);
    }
  }
  let mut checked = BTreeSet::new();
  for (&key, &(parent, node)) in &old {
    let l = current.get(key).copied();
    let r = incoming.get(key).copied();
    match (l, r) {
      (Some((a, _)), Some((b, _))) if a == b => {}
      (Some((a, x)), Some((b, y))) => {
        let (stationary, changed, target, node_here) =
          if a == parent {
            (&current, &incoming, b, x)
          } else if b == parent {
            (&incoming, &current, a, y)
          } else {
            return Ok(true);
          };
        // A move cannot be independently accepted at one endpoint
        // and rejected at the other. Check sibling order only once
        // per source parent and side, even for a bulk move.
        if !changed.contains_key(parent)
          || (old.contains_key(target)
            && !stationary.contains_key(target))
          || &node_here.snapshot()? != node
        {
          return Ok(true);
        }
        if checked.insert((parent, a == parent)) {
          let before = &old[parent].1.children;
          let after = &stationary[parent].1.children;
          if !before
            .iter()
            .map(|n| &n.key)
            .eq(after.iter().map(|n| &n.key))
          {
            return Ok(true);
          }
        }
      }
      (Some((a, _)), None) | (None, Some((a, _)))
        if a != parent =>
      {
        return Ok(true);
      }
      _ => {}
    }
  }
  Ok(false)
}
