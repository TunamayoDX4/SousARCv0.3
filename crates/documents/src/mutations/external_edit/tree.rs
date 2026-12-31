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

fn key_pointer(node: &Value) -> Option<&'static str> {
  match node.get("type")?.as_str()? {
    "section" => Some("/anchor"),
    "table" => Some("/header/metadata/key"),
    "dummy" => None,
    _ => Some("/key"),
  }
}

fn identity(node: &Value) -> Option<&str> {
  node.pointer(key_pointer(node)?)?.as_str()
}

fn children_pointer(node: &Value) -> &'static str {
  match node["type"].as_str() {
    Some("table") => "/body/rows",
    Some("table_row") => "/cols",
    _ => "/children",
  }
}

fn children(node: &Value) -> Option<&Vec<Value>> {
  node.pointer(children_pointer(node))?.as_array()
}

fn children_mut(node: &mut Value) -> Option<&mut Vec<Value>> {
  let pointer = children_pointer(node);
  node.pointer_mut(pointer)?.as_array_mut()
}

fn required_version(node: &Value) -> u8 {
  match node["type"].as_str() {
    Some("inline_function" | "block_function") => {
      if node["outputs"].as_array().is_some_and(|outputs| {
        outputs
          .iter()
          .any(|o| o["formula"]["language_version"] == 4)
      }) {
        15
      } else {
        14
      }
    }
    Some("function_cell")
      if node["formula"]["language_version"] == 4 =>
    {
      15
    }
    Some("function_cell")
      if node["formula"]["language_version"] == 3 =>
    {
      14
    }
    Some("inline_reference") => 13,
    Some("block_reference")
      if matches!(
        node["ref"]["target"]["kind"].as_str(),
        Some("row" | "rect")
      ) =>
    {
      13
    }
    Some("block_reference") => 11,
    Some("function_cell")
      if node["formula"]["language_version"] == 2 =>
    {
      12
    }
    _ => children(node)
      .and_then(|nodes| {
        nodes.iter().map(required_version).max()
      })
      .unwrap_or(10),
  }
}

fn visit_keys(node: &Value, keys: &mut HashSet<String>) {
  if let Some(key) = identity(node) {
    keys.insert(key.to_owned());
  }
  // Outputs own durable keys but are edited as part of their region.
  // They are not independently addressable SSDF child nodes.
  if let Some(outputs) = node["outputs"].as_array() {
    for output in outputs {
      if let Some(key) = output["key"].as_str() {
        keys.insert(key.to_owned());
      }
    }
  }
  if let Some(children) = children(node) {
    for child in children {
      visit_keys(child, keys);
    }
  }
}

#[derive(Clone, Copy)]
struct Step {
  array: &'static str,
  index: usize,
}

fn child_depth(array: &str) -> usize {
  // Each path component is a map key, followed by an array index.
  if array == "/body/rows" { 3 } else { 2 }
}

fn locate(
  node: &Value,
  key: &str,
  path: &mut Vec<Step>,
) -> bool {
  if identity(node) == Some(key) {
    return true;
  }
  if let Some(children) = children(node) {
    let array = children_pointer(node);
    for (index, child) in children.iter().enumerate() {
      path.push(Step { array, index });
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
  path: &[Step],
) -> &'a mut Value {
  for step in path {
    node =
      &mut node.pointer_mut(step.array).unwrap()[step.index];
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

  fn assign_key(
    &mut self,
    object: &mut serde_json::Map<String, Value>,
    field: &str,
    inherited: Option<&str>,
    reusable: &mut HashSet<String>,
  ) -> Result<(), ApiError> {
    let supplied = object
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
    object.insert(field.to_owned(), Value::String(key));
    Ok(())
  }

  fn assign(
    &mut self,
    node: &mut Value,
    inherited: Option<&str>,
    reusable: &mut HashSet<String>,
    depth: usize,
  ) -> Result<(), ApiError> {
    // Keep the combined path within the MessagePack nesting limit.
    // Table body/rows adds an extra map to the usual child-array path.
    let max_depth =
      if node["type"] == "table" { 123 } else { 124 };
    if depth > max_depth {
      return Err(invalid());
    }
    if node["type"] == "dummy" {
      // Dummy runs are coordinate placeholders, never keyed nodes.
      if inherited.is_some() || node.get("key").is_some() {
        return Err(invalid());
      }
      return Ok(());
    }
    let pointer = key_pointer(node).ok_or_else(invalid)?;
    let (container, field) = pointer.rsplit_once('/').unwrap();
    let object = node
      .pointer_mut(container)
      .and_then(Value::as_object_mut)
      .ok_or_else(invalid)?;
    self.assign_key(object, field, inherited, reusable)?;
    if matches!(
      node["type"].as_str(),
      Some("inline_function" | "block_function")
    ) {
      let outputs = node
        .get_mut("outputs")
        .and_then(Value::as_array_mut)
        .ok_or_else(invalid)?;
      for output in outputs {
        self.assign_key(
          output.as_object_mut().ok_or_else(invalid)?,
          "key",
          None,
          reusable,
        )?;
      }
    }
    let array = children_pointer(node);
    if let Some(children) = node.pointer_mut(array) {
      for child in
        children.as_array_mut().ok_or_else(invalid)?
      {
        self.assign(
          child,
          None,
          reusable,
          depth + child_depth(array),
        )?;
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
    let depth: usize =
      path.iter().map(|step| child_depth(step.array)).sum();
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
                i.index
                  + usize::from(matches!(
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
        let parent_depth: usize = parent_path
          .iter()
          .map(|step| child_depth(step.array))
          .sum();
        self.assign(
          &mut node,
          None,
          &mut reusable,
          parent_depth + child_depth(children_pointer(parent)),
        )?;
        Document::validate_edit_child(
          parent["type"].as_str(),
          &node,
        )
        .map_err(|_| invalid())?;
        let children =
          children_mut(parent).ok_or_else(invalid)?;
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
    if let Some(children) = children_mut(node) {
      for child in children {
        self.resolve_links(child, doc, live)?;
      }
    }
    Ok(())
  }
}

pub(in crate::mutations) fn edit_body(
  document: &Document,
  key: Uuid,
  operations: Vec<NodeOperation>,
) -> Result<(Document, NodeKeys), ApiError> {
  let mut body = serde_json::to_value(document)
    .context("project validated SSDF for editing")?;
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
  // Only the completed tree determines promotion. A later step in the
  // same batch may have replaced a newly inserted reference or formula.
  let version = required_version(root);
  body["schema_version"] =
    document.schema_version().max(version).into();
  let document =
    serde_json::from_value(body).map_err(|_| invalid())?;
  Ok((document, ids.temps))
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  #[test]
  fn table_identity_assignment_and_array_paths_skip_dummy_runs()
  {
    let doc = Uuid::now_v7();
    let mut table = json!({
      "type":"table","header":{"metadata":{"key":"tmp:table"},"settings":{}},
      "body":{"rows":[{"type":"table_row","cols":[
        {"type":"dummy","count":2},
        {"type":"table_cell","key":"tmp:cell","children":[
          {"type":"link","href":format!("sarcdoc:{doc}#tmp:table"),"children":[]}
        ]}
      ]}]}
    });
    let mut ids = Identities {
      allocated: HashSet::new(),
      temps: NodeKeys::new(),
    };
    ids
      .assign(&mut table, None, &mut HashSet::new(), 0)
      .map_err(|e| e.0)
      .unwrap();
    let mut keys = HashSet::new();
    visit_keys(&table, &mut keys);
    assert_eq!(keys, ids.allocated);
    assert_eq!(keys.len(), 4);
    assert_eq!(
      identity(&table),
      Some(ids.temps["tmp:table"].as_str())
    );
    let mut path = Vec::new();
    assert!(locate(&table, &ids.temps["tmp:cell"], &mut path));
    assert_eq!(path[0].array, "/body/rows");
    assert_eq!(path[1].array, "/cols");
    assert_eq!(path[1].index, 1);
    assert_eq!(at(&mut table, &path)["type"], "table_cell");
    ids
      .resolve_links(&mut table, doc, &keys)
      .map_err(|e| e.0)
      .unwrap();
    let cols = &table["body"]["rows"][0]["cols"];
    assert_eq!(cols[0], json!({"type":"dummy","count":2}));
    assert_eq!(
      cols[1]["children"][0]["href"],
      format!("sarcdoc:{doc}#{}", ids.temps["tmp:table"])
    );
  }

  #[test]
  fn image_subtrees_keep_v10_even_after_removal() {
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
      10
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
      10
    );
    assert!(replaced.image_keys().is_empty());
  }
}
