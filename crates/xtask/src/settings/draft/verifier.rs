//! The TOML uses one ordered array. Expose protocol toggles and an order
//! selector while preserving the original array unless it actually changes.
use super::document::Path;
use crate::settings::{Field, Kind, State};
use anyhow::{Result, ensure};
use toml_edit::{Array, DocumentMut, Item, Value};

const ENABLED: &str = "auth.api_verifier.enabled";
fn defaults() -> Vec<&'static str> {
  use sousarc_config::VerifierProtocol;
  VerifierProtocol::DEFAULT_ORDER
    .into_iter()
    .map(|protocol| match protocol {
      VerifierProtocol::Http => "http",
      VerifierProtocol::Mcp => "mcp",
    })
    .collect()
}

#[derive(Clone, Copy)]
pub(super) enum Edit {
  Protocol(&'static str),
  Order,
}

#[derive(Clone, Copy)]
enum Status {
  Stored,
  Defaulted,
  Invalid,
}

impl Status {
  fn state(self) -> State {
    match self {
      Self::Stored => State::Stored,
      Self::Defaulted => State::Defaulted,
      Self::Invalid => State::Invalid,
    }
  }
}

fn read(doc: &DocumentMut) -> (Status, Vec<&'static str>) {
  let parse = |item: &Item| -> Option<Vec<&'static str>> {
    let mut values = Vec::new();
    for value in item.as_array()?.iter() {
      let protocol = match value.as_str()? {
        "http" => "http",
        "mcp" => "mcp",
        _ => return None,
      };
      if !values.contains(&protocol) {
        values.push(protocol);
      }
    }
    Some(values)
  };
  match Path::new(ENABLED).get(doc) {
    Ok(None) => (Status::Defaulted, defaults()),
    Ok(Some(item)) => match parse(item) {
      Some(values) => (Status::Stored, values),
      None => (Status::Invalid, defaults()),
    },
    Err(()) => (Status::Invalid, defaults()),
  }
}

pub(super) fn check_enabled(doc: &DocumentMut) -> Result<()> {
  if let Ok(Some(item)) = Path::new(ENABLED).get(doc)
    && matches!(read(doc).0, Status::Invalid)
  {
    // A scalar is repairable. Never rebuild an unfamiliar collection
    // from the default protocols, even if the server accepts it.
    ensure!(
      item.as_value().is_some()
        && item.as_array().is_none()
        && item.as_table_like().is_none(),
      "authority / {ENABLED} の形式は設定エディタでは非対応です。検証方式を文字列の配列で指定してください。"
    );
  }
  Ok(())
}

pub(super) fn fields(doc: &DocumentMut) -> Vec<(Field, Edit)> {
  let (status, protocols) = read(doc);
  let mut fields = Vec::new();
  for (protocol, label) in
    [("http", "HTTP による検証"), ("mcp", "MCP による検証")]
  {
    fields.push((Field {
      group: "API 検証", label: label.into(), key: format!("{ENABLED}.{protocol}"),
      hint: "利用者の API 検証画面にこの検証方式を表示します。両方を無効にすると検証画面を非表示にします。",
      kind: Kind::Boolean, state: status.state(), value: protocols.contains(&protocol).to_string(),
    }, Edit::Protocol(protocol)));
  }
  if protocols.len() == 2 {
    fields.push((
      Field {
        group: "API 検証",
        label: "検証方式の表示順".into(),
        key: format!("{ENABLED}.order"),
        hint: "両方を有効にしたときのプルダウンの表示順です。",
        kind: Kind::Choice(vec![
          "http,mcp".into(),
          "mcp,http".into(),
        ]),
        state: status.state(),
        value: protocols.join(","),
      },
      Edit::Order,
    ));
  }
  fields
}

fn write(doc: &mut DocumentMut, protocols: &[&str]) {
  let path = Path::new(ENABLED);
  let mut array = path
    .get(doc)
    .ok()
    .flatten()
    .and_then(Item::as_array)
    .cloned()
    .unwrap_or_else(Array::new);
  let original: Vec<_> = array.iter().cloned().collect();
  array.clear();
  for protocol in protocols {
    let mut values = original
      .iter()
      .filter(|value| value.as_str() == Some(*protocol))
      .peekable();
    if values.peek().is_none() {
      array.push(*protocol);
    } else {
      for value in values {
        array.push_formatted(value.clone());
      }
    }
  }
  if array.is_empty() {
    array.set_trailing_comma(false);
  }
  path.set(doc, Some(Value::Array(array)));
}

pub(super) fn set(
  doc: &mut DocumentMut,
  edit: Edit,
  value: &str,
) -> Result<()> {
  let (status, current) = read(doc);
  let mut protocols = current.clone();
  match edit {
    Edit::Protocol(protocol) => {
      ensure!(
        matches!(value, "true" | "false"),
        "検証方式の有効・無効を選択してください。"
      );
      if value == "true" {
        if !protocols.contains(&protocol) {
          protocols.push(protocol);
        }
      } else {
        protocols.retain(|existing| *existing != protocol);
      }
    }
    Edit::Order => {
      ensure!(
        protocols.len() == 2
          && matches!(value, "http,mcp" | "mcp,http"),
        "検証方式の表示順を選択してください。"
      );
      protocols = if value == "http,mcp" {
        vec!["http", "mcp"]
      } else {
        vec!["mcp", "http"]
      };
    }
  }
  if !matches!(status, Status::Stored) || protocols != current {
    write(doc, &protocols);
  }
  Ok(())
}

pub(super) fn complete(
  doc: &mut DocumentMut,
  initial: Option<&DocumentMut>,
) {
  let (status, protocols) = read(doc);
  if matches!(status, Status::Defaulted) {
    write(doc, &defaults());
  } else if let Some(before) = initial
    && let (Status::Stored, original) = read(before)
    && original == protocols
  {
    // Protocols are deduplicated by the server. Restoring their order
    // also restores any repeated entries that the toggles collapsed.
    let path = Path::new(ENABLED);
    if let Ok(Some(Item::Value(value))) = path.get(before) {
      path.set(doc, Some(value.clone()));
    }
  }
}
