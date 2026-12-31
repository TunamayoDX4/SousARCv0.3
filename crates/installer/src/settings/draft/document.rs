//! Paths are segmented because a storage name can itself contain a dot.
use toml_edit::{
  DocumentMut, Item, Key, Table, TableLike, Value,
};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Path(Vec<String>);

impl Path {
  pub(super) fn new(key: &str) -> Self {
    Self(key.split('.').map(str::to_owned).collect())
  }

  pub(super) fn child(&self, key: &str) -> Self {
    let mut path = self.clone();
    path.0.push(key.to_owned());
    path
  }

  pub(super) fn rejected_group(&self) -> &'static str {
    match self.0.as_slice() {
      [group, field, ..]
        if group == "auth" && field == "api_verifier" =>
      {
        "auth.api_verifier"
      }
      [group, field, ..]
        if group == "images" && field == "storages" =>
      {
        "images.storages"
      }
      [group, field, ..]
        if group == "logging" && field == "authority" =>
      {
        "logging.authority"
      }
      [group, field, ..]
        if group == "logging" && field == "rolling" =>
      {
        "logging.rolling"
      }
      [group, ..] if group == "logging" => "logging",
      _ => "images",
    }
  }

  pub(super) fn is_logging(&self) -> bool {
    self.0.first().is_some_and(|name| name == "logging")
  }

  pub(super) fn is_active_storage(&self) -> bool {
    matches!(&self.0[..], [group, key] if group == "images" && key == "active_storage")
  }

  pub(super) fn name(&self) -> String {
    self
      .0
      .iter()
      .map(|key| Key::new(key).to_string())
      .collect::<Vec<_>>()
      .join(".")
  }

  // Redact untrusted segments before TOML escaping hides control characters.
  pub(super) fn display_name(&self) -> String {
    self.display_with(&super::StorageLabels::default())
  }

  pub(super) fn display_with(
    &self,
    labels: &super::StorageLabels,
  ) -> String {
    let storage = matches!(&self.0[..], [group, field, ..] if group == "images" && field == "storages");
    self
      .0
      .iter()
      .enumerate()
      .map(|(index, key)| {
        let shown = if storage && index == 2 {
          labels.label(key)
        } else {
          crate::display::label(key)
        };
        Key::new(shown).to_string()
      })
      .collect::<Vec<_>>()
      .join(".")
  }

  /// Err means a parent was present with the wrong type.
  pub(super) fn get<'a>(
    &self,
    doc: &'a DocumentMut,
  ) -> Result<Option<&'a Item>, ()> {
    let mut table: &dyn TableLike = doc.as_table();
    let (key, parents) =
      self.0.split_last().expect("nonempty path");
    for parent in parents {
      let Some(item) = table.get(parent) else {
        return Ok(None);
      };
      table = item.as_table_like().ok_or(())?;
    }
    Ok(table.get(key))
  }

  pub(super) fn table<'a>(
    &self,
    doc: &'a DocumentMut,
  ) -> Option<&'a dyn TableLike> {
    self.get(doc).ok().flatten()?.as_table_like()
  }

  pub(super) fn text<'a>(
    &self,
    doc: &'a DocumentMut,
  ) -> Option<&'a str> {
    self.get(doc).ok().flatten()?.as_str()
  }

  /// Used only for explicit edits, or defaults whose parents are known to be tables.
  fn parent_mut<'a>(
    &self,
    doc: &'a mut DocumentMut,
  ) -> &'a mut dyn TableLike {
    let mut table: &mut dyn TableLike = doc.as_table_mut();
    for parent in &self.0[..self.0.len() - 1] {
      if !table
        .get(parent)
        .is_some_and(|item| item.as_table_like().is_some())
      {
        table.insert(parent, Item::Table(Table::new()));
      }
      table = table
        .get_mut(parent)
        .unwrap()
        .as_table_like_mut()
        .unwrap();
    }
    table
  }

  pub(super) fn set(
    &self,
    doc: &mut DocumentMut,
    value: Option<Value>,
  ) {
    let key = self.0.last().unwrap();
    let table = self.parent_mut(doc);
    match value {
      Some(mut value) => {
        if let Some(old) =
          table.get(key).and_then(Item::as_value)
        {
          if same_value(old, &value) {
            return;
          }
          *value.decor_mut() = old.decor().clone();
        }
        // Replacing through get_mut preserves the original spelling of the key.
        if let Some(item) = table.get_mut(key) {
          *item = Item::Value(value);
        } else {
          table.insert(key, Item::Value(value));
        }
      }
      None => {
        table.remove(key);
      }
    }
  }

  pub(super) fn remove(&self, doc: &mut DocumentMut) {
    if self.get(doc).is_ok_and(|item| item.is_some()) {
      self.parent_mut(doc).remove(self.0.last().unwrap());
    }
  }
}

pub(super) fn same_value(a: &Value, b: &Value) -> bool {
  match (a, b) {
    (Value::String(a), Value::String(b)) => {
      a.value() == b.value()
    }
    (Value::Integer(a), Value::Integer(b)) => {
      a.value() == b.value()
    }
    (Value::Float(a), Value::Float(b)) => {
      a.value().to_bits() == b.value().to_bits()
    }
    (Value::Boolean(a), Value::Boolean(b)) => {
      a.value() == b.value()
    }
    (Value::Datetime(a), Value::Datetime(b)) => {
      a.value() == b.value()
    }
    (Value::Array(a), Value::Array(b)) => {
      a.len() == b.len()
        && a.iter().zip(b.iter()).all(|(a, b)| same_value(a, b))
    }
    // Inline tables are compared recursively by apply_changes when they occur as fields.
    _ => a.to_string() == b.to_string(),
  }
}

/// Apply the final values to the original tables. Equal items keep their
/// spelling, comments, key order and table syntax even after a delete/add.
pub(super) fn apply_changes(
  output: &mut DocumentMut,
  edited: &DocumentMut,
) -> Vec<Path> {
  let mut changes = Vec::new();
  update_table(
    &Path(Vec::new()),
    output.as_table_mut(),
    edited.as_table(),
    &mut changes,
  );
  changes.sort();
  changes
}

fn update_table(
  path: &Path,
  output: &mut dyn TableLike,
  edited: &dyn TableLike,
  changes: &mut Vec<Path>,
) {
  let removed: Vec<_> = output
    .iter()
    .filter(|(key, _)| edited.get(key).is_none())
    .map(|(key, _)| key.to_owned())
    .collect();
  for key in removed {
    let old = output.remove(&key).expect("existing key");
    list_paths(path.child(&key), &old, changes);
  }
  for (key, new) in edited.iter() {
    let child = path.child(key);
    let Some(old) = output.get_mut(key) else {
      list_paths(child, new, changes);
      output.insert(key, new.clone());
      continue;
    };
    if let (Some(table), Some(next)) =
      (old.as_table_like_mut(), new.as_table_like())
    {
      update_table(&child, table, next, changes);
      continue;
    }
    let same = match (old.as_value(), new.as_value()) {
      (Some(a), Some(b)) => same_value(a, b),
      _ => old.to_string() == new.to_string(),
    };
    if !same {
      *old = new.clone();
      changes.push(child);
    }
  }
}

fn list_paths(
  path: Path,
  item: &Item,
  changes: &mut Vec<Path>,
) {
  if let Some(table) = item.as_table_like()
    && !table.is_empty()
  {
    for (key, value) in table.iter() {
      list_paths(path.child(key), value, changes);
    }
  } else {
    changes.push(path);
  }
}
