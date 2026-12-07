use super::{
  Node, Renderer, V, analyze_overview, export_overview,
};
use serde_json::Value;

fn entry(metadata: &Value) -> &Value {
  metadata.get("entry").unwrap_or(metadata)
}

pub(super) fn title(metadata: &Value) -> Option<&str> {
  entry(metadata).get("title").and_then(Value::as_str)
}

impl<'a> Renderer<'a> {
  pub(super) fn metadata(
    &self,
    root: Node<'a>,
    metadata: &Value,
  ) {
    if let Some(title) = title(metadata) {
      self.heading(root, 1, title);
    }
    if let Some(summary) = metadata["short_summary"].as_str() {
      let paragraph = self.append(root, V::Paragraph);
      self.text(paragraph, summary);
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
        self.metadata_field(root, label, value);
      }
    }
    if let Some(revision) = metadata["revision"].as_str() {
      self.metadata_field(root, "Revision", revision);
    }
    for (field, label) in [
      ("can_create_child_page", "Can create child pages"),
      ("can_update_document", "Can update document"),
    ] {
      if let Some(value) = metadata[field].as_bool() {
        self.metadata_field(
          root,
          label,
          if value { "Yes" } else { "No" },
        );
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
        self.metadata_field(root, "Path", &path.join(" / "));
      }
    }
    if let Some(tags) = metadata["tags"].as_array() {
      let names =
        tags.iter().filter_map(title).collect::<Vec<_>>();
      if !names.is_empty() {
        self.metadata_field(root, "Tags", &names.join(", "));
      }
    }

    if let Some(overview) =
      metadata["overview_markdown"].as_str()
    {
      if self.markdown {
        export_overview(self.arena, root, overview);
      } else {
        self.raw(root, analyze_overview(overview).html);
      }
    } else if let Some(summary) = metadata["summary"].as_str() {
      let paragraph = self.append(root, V::Paragraph);
      self.text(paragraph, summary);
    }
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
