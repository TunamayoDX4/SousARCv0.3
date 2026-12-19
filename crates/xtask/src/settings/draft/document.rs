//! Paths are segmented because a storage name can itself contain a dot.
use std::collections::BTreeSet;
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
    self
      .0
      .iter()
      .map(|key| {
        Key::new(crate::display::label(key)).to_string()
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
    // Inline tables are compared recursively by changed_paths when they occur as fields.
    _ => a.to_string() == b.to_string(),
  }
}

/// List actual changed setting names without serializing values into diagnostics.
pub(super) fn changed_paths(
  before: Option<&DocumentMut>,
  after: &DocumentMut,
) -> Vec<Path> {
  let mut changes = Vec::new();
  compare_tables(
    &Path(Vec::new()),
    before.map(|doc| doc.as_table() as &dyn TableLike),
    Some(after.as_table()),
    &mut changes,
  );
  changes
}

fn compare_tables(
  path: &Path,
  before: Option<&dyn TableLike>,
  after: Option<&dyn TableLike>,
  changes: &mut Vec<Path>,
) {
  let names: BTreeSet<_> = before
    .into_iter()
    .chain(after)
    .flat_map(|table| table.iter().map(|(key, _)| key))
    .collect();
  for key in names {
    let child = path.child(key);
    let old = before.and_then(|table| table.get(key));
    let new = after.and_then(|table| table.get(key));
    let old_table = old.and_then(Item::as_table_like);
    let new_table = new.and_then(Item::as_table_like);
    if (old_table.is_some() || old.is_none())
      && (new_table.is_some() || new.is_none())
    {
      let previous = changes.len();
      compare_tables(&child, old_table, new_table, changes);
      if changes.len() == previous
        && (old.is_none() || new.is_none())
      {
        changes.push(child);
      }
    } else if !matches!((old, new), (Some(a), Some(b)) if match (a.as_value(), b.as_value()) {
      (Some(a), Some(b)) => same_value(a, b),
      _ => a.to_string() == b.to_string(),
    }) {
      changes.push(child);
    }
  }
}
