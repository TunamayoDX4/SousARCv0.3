//! Apply an ordered edit batch to an isolated SSDF tree. Only node identity
//! and placement are handled here; the SSDF codec validates the final body.
use super::invalid;
use crate::api::ApiError;
use anyhow::{Context, Result};
use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sousarc_ssdf::Document;
use std::collections::BTreeMap;
use std::collections::HashSet;
use uuid::Uuid;

pub(in crate::mutations) type NodeKeys =
  BTreeMap<String, String>;

#[derive(Serialize, Deserialize, Clone)]
#[serde(
  tag = "op",
  rename_all = "snake_case",
  deny_unknown_fields
)]
pub(in crate::mutations) enum NodeOperation {
  Insert {
    target: String,
    position: Position,
    node: Value,
  },
  Replace {
    target: String,
    node: Value,
  },
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub(in crate::mutations) enum Position {
  Before,
  After,
  FirstChild,
  LastChild,
}

fn key_field(node: &Value) -> Result<&'static str, ApiError> {
  match node.get("type").and_then(Value::as_str) {
    Some("section" | "table") => Ok("anchor"),
    Some(_) => Ok("key"),
    None => Err(invalid()),
  }
}

fn identity(node: &Value) -> Option<&str> {
  node.get(key_field(node).ok()?)?.as_str()
}

fn visit_keys(node: &Value, keys: &mut HashSet<String>) {
  if let Some(key) = identity(node) {
    keys.insert(key.to_owned());
  }
  if let Some(children) = node["children"].as_array() {
    for child in children {
      visit_keys(child, keys);
    }
  }
}

fn locate(
  node: &Value,
  key: &str,
  path: &mut Vec<usize>,
) -> bool {
  if identity(node) == Some(key) {
    return true;
  }
  if let Some(children) = node["children"].as_array() {
    for (index, child) in children.iter().enumerate() {
      path.push(index);
      if locate(child, key, path) {
        return true;
      }
      path.pop();
    }
  }
  false
}

fn at<'a>(
  mut node: &'a mut Value,
  path: &[usize],
) -> &'a mut Value {
  for &i in path {
    node = &mut node["children"][i];
  }
  node
}

struct Identities {
  // Include retired keys: a later insert may not resurrect a deleted node.
  allocated: HashSet<String>,
  temps: NodeKeys,
}

impl Identities {
  fn generate(&mut self) -> String {
    loop {
      let hash = Sha256::digest(Uuid::now_v7().as_bytes());
      let key = URL_SAFE_NO_PAD.encode(&hash[..8]);
      if self.allocated.insert(key.clone()) {
        return key;
      }
    }
  }

  fn assign(
    &mut self,
    node: &mut Value,
    inherited: Option<&str>,
    reusable: &mut HashSet<String>,
    depth: usize,
  ) -> Result<(), ApiError> {
    // SSDF storage permits 128 MessagePack levels. The root map, node
    // fields and children arrays leave room for 62 child edges. Check the
    // combined depth even when shallow inserts grow the same branch.
    if depth > 62 {
      return Err(invalid());
    }
    let field = key_field(node)?;
    let supplied = node
      .get(field)
      .map(|v| v.as_str().ok_or_else(invalid))
      .transpose()?;
    let existing = supplied
      .map(|id| self.temps.get(id).map_or(id, String::as_str));
    let fresh_temp = supplied.filter(|id| {
      id.starts_with("tmp:") && !self.temps.contains_key(*id)
    });
    let key = if let Some(target) = inherited {
      if fresh_temp.is_none()
        && existing.is_some_and(|id| id != target)
      {
        return Err(invalid());
      }
      reusable.remove(target);
      target.to_owned()
    } else if fresh_temp.is_some() || supplied.is_none() {
      self.generate()
    } else {
      let key = existing.ok_or_else(invalid)?;
      if !reusable.remove(key) {
        return Err(invalid());
      }
      key.to_owned()
    };
    if let Some(temp) = fresh_temp {
      self.temps.insert(temp.to_owned(), key.clone());
    }
    node[field] = Value::String(key);
    if let Some(children) = node.get_mut("children") {
      for child in
        children.as_array_mut().ok_or_else(invalid)?
      {
        self.assign(child, None, reusable, depth + 1)?;
      }
    }
    Ok(())
  }

  fn apply(
    &mut self,
    root: &mut Value,
    op: NodeOperation,
  ) -> Result<(), ApiError> {
    let (target, position, mut node) = match op {
      NodeOperation::Insert {
        target,
        position,
        node,
      } => (target, Some(position), node),
      NodeOperation::Replace { target, node } => {
        (target, None, node)
      }
    };
    let key =
      self.temps.get(&target).cloned().unwrap_or(target);
    let mut path = Vec::new();
    if !locate(root, &key, &mut path) {
      return Err(invalid());
    }
    let mut reusable = HashSet::new();
    let depth = path.len();
    match position {
      None => {
        let parent_type =
          path.split_last().map(|(_, parent)| {
            at(root, parent)["type"]
              .as_str()
              .unwrap()
              .to_owned()
          });
        let target = at(root, &path);
        visit_keys(target, &mut reusable);
        self.assign(
          &mut node,
          Some(&key),
          &mut reusable,
          depth,
        )?;
        Document::validate_edit_child(
          parent_type.as_deref(),
          &node,
        )
        .map_err(|_| invalid())?;
        *target = node;
      }
      Some(position) => {
        let (parent_path, offset) = match position {
          Position::Before | Position::After => {
            let (i, parent) =
              path.split_last().ok_or_else(invalid)?;
            (
              parent,
              Some(
                *i + usize::from(matches!(
                  position,
                  Position::After
                )),
              ),
            )
          }
          Position::FirstChild => (path.as_slice(), Some(0)),
          Position::LastChild => (path.as_slice(), None),
        };
        let parent = at(root, parent_path);
        self.assign(
          &mut node,
          None,
          &mut reusable,
          parent_path.len() + 1,
        )?;
        Document::validate_edit_child(
          parent["type"].as_str(),
          &node,
        )
        .map_err(|_| invalid())?;
        let children = parent
          .get_mut("children")
          .and_then(Value::as_array_mut)
          .ok_or_else(invalid)?;
        children.insert(offset.unwrap_or(children.len()), node);
      }
    }
    Ok(())
  }

  fn resolve_links(
    &self,
    node: &mut Value,
    doc: Uuid,
    live: &HashSet<String>,
  ) -> Result<(), ApiError> {
    if node["type"] == "link"
      && let Some((target, temp)) =
        node["href"].as_str().and_then(|s| s.split_once('#'))
      && target.starts_with("sarcdoc:")
      && temp.starts_with("tmp:")
    {
      let key = self
        .temps
        .get(temp)
        .filter(|key| live.contains(*key))
        .ok_or_else(invalid)?;
      if target != format!("sarcdoc:{doc}") {
        return Err(invalid());
      }
      node["href"] = Value::String(format!("{target}#{key}"));
    }
    if let Some(children) =
      node.get_mut("children").and_then(Value::as_array_mut)
    {
      for child in children {
        self.resolve_links(child, doc, live)?;
      }
    }
    Ok(())
  }
}

// Legacy tables are migrated on unpack. Keep the v4 table grammar
// for edits and raise the minimum to match the final tree.
fn edit_version(node: &Value) -> u64 {
  let minimum = match node["type"].as_str() {
    Some("image") => 8,
    Some(
      "collapse" | "box" | "ruby" | "text_color"
      | "background_color",
    ) => 7,
    Some("horizontal_rule") => 6,
    _ => 4,
  };
  node["children"]
    .as_array()
    .into_iter()
    .flatten()
    .map(edit_version)
    .fold(minimum, u64::max)
}

pub(in crate::mutations) fn edit_body(
  document: &Document,
  key: Uuid,
  operations: Vec<NodeOperation>,
) -> Result<(Document, NodeKeys), ApiError> {
  let mut body = serde_json::to_value(document)
    .context("project validated SSDF for editing")?;
  let version = body["schema_version"]
    .as_u64()
    .context("SSDF version")?;
  let root = &mut body["doc-root"];
  let mut ids = Identities {
    allocated: HashSet::new(),
    temps: BTreeMap::new(),
  };
  visit_keys(root, &mut ids.allocated);
  for op in operations {
    ids.apply(root, op)?;
  }
  let mut live = HashSet::new();
  visit_keys(root, &mut live);
  ids.resolve_links(root, key, &live)?;
  body["schema_version"] =
    Value::from(version.max(edit_version(root)));
  let document =
    serde_json::from_value(body).map_err(|_| invalid())?;
  Ok((document, ids.temps))
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn image_subtrees_raise_the_schema_version_and_removal_keeps_it()
   {
    let id = Uuid::now_v7();
    let original = Document::empty_with_title("Root").unwrap();
    let body = serde_json::to_value(&original).unwrap();
    let root = body["doc-root"]["anchor"].as_str().unwrap();
    let (illustrated, keys) = edit_body(
      &original,
      id,
      vec![NodeOperation::Insert {
        target: root.to_owned(),
        position: Position::LastChild,
        node: json!({"type":"quote","key":"tmp:quote","children":[{
          "type":"image",
          "image_key":"019b2a41-72c4-7000-8000-123456789abc",
          "viewer_enabled":true,
          "alt":"",
          "element_description":"Caption"
        }]}),
      }],
    )
    .map_err(|error| error.0)
    .expect("insert nested image");
    assert_eq!(
      serde_json::to_value(&illustrated).unwrap()["schema_version"],
      8
    );
    let (replaced, _) = edit_body(
      &illustrated,
      id,
      vec![NodeOperation::Replace {
        target: keys["tmp:quote"].clone(),
        node: json!({"type":"paragraph","children":[]}),
      }],
    )
    .map_err(|error| error.0)
    .expect("remove the last image");
    assert_eq!(
      serde_json::to_value(&replaced).unwrap()["schema_version"],
      8
    );
    assert!(replaced.image_keys().is_empty());
  }
}
