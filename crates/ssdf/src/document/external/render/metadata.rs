use super::{Node, Renderer, V};
use crate::overview::{analyze_overview, export_overview};
use serde_json::Value;

fn entry(metadata: &Value) -> &Value {
  metadata.get("entry").unwrap_or(metadata)
}

pub(super) fn title(metadata: &Value) -> Option<&str> {
  entry(metadata).get("title").and_then(Value::as_str)
}

pub(super) enum Item<'a> {
  Title(&'a str),
  Paragraph(&'a str),
  Field(&'static str, &'a str),
  Overview(&'a str),
}

pub(super) fn visit(
  metadata: &Value,
  mut emit: impl FnMut(Item<'_>),
) {
  if let Some(title) = title(metadata) {
    emit(Item::Title(title));
  }
  if let Some(summary) = metadata["short_summary"].as_str() {
    emit(Item::Paragraph(summary));
  }

  for (field, label) in [
    ("kind", "Kind"),
    ("id", "ID"),
    ("key", "Key"),
    ("parent", "Parent"),
    ("workshop", "Workshop"),
    ("scope", "Scope"),
  ] {
    if let Some(value) = entry(metadata)[field].as_str() {
      emit(Item::Field(label, value));
    }
  }
  if let Some(revision) = metadata["revision"].as_str() {
    emit(Item::Field("Revision", revision));
  }
  for (field, label) in [
    ("can_create_child_page", "Can create child pages"),
    ("can_update_document", "Can update document"),
  ] {
    if let Some(value) = metadata[field].as_bool() {
      emit(Item::Field(
        label,
        if value { "Yes" } else { "No" },
      ));
    }
  }

  if let Some(crumbs) = metadata["breadcrumbs"].as_array() {
    let path = crumbs
      .iter()
      .filter_map(|crumb| {
        title(crumb).or_else(|| crumb["segment"].as_str())
      })
      .collect::<Vec<_>>();
    if !path.is_empty() {
      emit(Item::Field("Path", &path.join(" / ")));
    }
  }
  if let Some(tags) = metadata["tags"].as_array() {
    let names =
      tags.iter().filter_map(title).collect::<Vec<_>>();
    if !names.is_empty() {
      emit(Item::Field("Tags", &names.join(", ")));
    }
  }

  if let Some(overview) = metadata["overview_markdown"].as_str()
  {
    emit(Item::Overview(overview));
  } else if let Some(summary) = metadata["summary"].as_str() {
    emit(Item::Paragraph(summary));
  }
}

impl<'a> Renderer<'a, '_> {
  pub(super) fn metadata(
    &self,
    root: Node<'a>,
    metadata: &Value,
  ) {
    visit(metadata, |item| match item {
      Item::Title(title) => self.heading(root, 1, title),
      Item::Paragraph(text) => {
        let paragraph = self.append(root, V::Paragraph);
        self.text(paragraph, text);
      }
      Item::Field(label, value) => {
        self.metadata_field(root, label, value);
      }
      Item::Overview(overview) if self.markdown => {
        export_overview(self.arena, root, overview);
      }
      Item::Overview(overview) => {
        self.raw(root, analyze_overview(overview).html);
      }
    });
  }

  fn metadata_field(
    &self,
    root: Node<'a>,
    label: &str,
    value: &str,
  ) {
    let paragraph = self.append(root, V::Paragraph);
    let label_node =
      self.append(paragraph, V::Strong(Default::default()));
    self.text(label_node, label);
    self.text(paragraph, &format!(": {value}"));
  }
}
