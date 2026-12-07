//! Human-readable views of the structured public API results.
use super::presentation::invalid_response;
use serde_json::Value;
use sousarc_mcp::RpcError;
use std::fmt::Write;

struct Listing {
  markdown: bool,
  lines: Vec<String>,
}

impl Listing {
  fn label(&self, s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
      if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
      {
        out.push(' ');
      } else if self.markdown && c == '&' {
        out.push_str("&amp;");
      } else {
        if self.markdown && "\\`*_{}[]<>()#+-.!|>~".contains(c)
        {
          out.push('\\');
        }
        out.push(c);
      }
    }
    out
  }

  fn excerpt(&self, s: &str) -> String {
    match s.char_indices().nth(240) {
      Some((end, _)) => format!("{}…", self.label(&s[..end])),
      None => self.label(s),
    }
  }

  // Literal spans keep opaque handles and pagination cursors copyable.
  fn literal(&self, s: &str) -> String {
    let s = s.replace(
      |c: char| {
        c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
      },
      " ",
    );
    if !self.markdown {
      return s;
    }
    if !s.contains('`') {
      return format!("`{s}`");
    }
    let longest =
      s.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    format!("{fence} {s} {fence}")
  }

  fn field(
    &self,
    line: &mut String,
    label: &str,
    value: &Value,
  ) {
    let text = match value {
      Value::String(s) => self.literal(s),
      Value::Number(n) => n.to_string(),
      Value::Bool(b) => b.to_string(),
      _ => return,
    };
    if !line.is_empty() {
      line.push_str(" · ");
    }
    let _ = write!(line, "{label} {text}");
  }

  fn row(&mut self, text: String) {
    self.lines.push(if self.markdown {
      format!("- {text}")
    } else {
      text
    });
  }

  fn doc(&self, v: &Value, handle: &Value) -> String {
    let mut line = v["title"]
      .as_str()
      .map(|s| self.label(s))
      .unwrap_or_default();
    self.field(&mut line, "handle", handle);
    for key in [
      "key",
      "kind",
      "id",
      "revision",
      "heading_id",
      "node_handle",
      "hop",
    ] {
      self.field(&mut line, key, &v[key]);
    }
    for text in [
      &v["summary"],
      &v["snippet"]["text"],
      &v["description"]["text"],
    ]
    .into_iter()
    .filter_map(Value::as_str)
    {
      let _ = write!(line, " — {}", self.excerpt(text));
    }
    line
  }

  fn session(&mut self, s: &Value) {
    let mut state = String::new();
    self.field(&mut state, "Session", &s["session_code"]);
    for key in [
      "revision",
      "can_back",
      "can_forward",
      "idle_seconds",
      "expires_at",
    ] {
      self.field(&mut state, key, &s[key]);
    }
    let current = &s["current"];
    state.push_str(" · Current: ");
    if current.is_null() {
      state.push_str("none");
    } else {
      state.push_str(&self.doc(current, &current["handle"]));
    }
    self.row(state);
  }

  fn search(&mut self, v: &Value) -> Result<(), RpcError> {
    let hits = array(v, "hits")?;
    let nodes = array(v, "node_hits")?;
    self.lines.push(format!(
      "{} document matches, {} node matches{}.",
      hits.len(),
      nodes.len(),
      if v["incomplete"] == true {
        " (incomplete results)"
      } else {
        ""
      }
    ));
    for hit in hits {
      let mut line =
        self.doc(&hit["entry"], &hit["document_handle"]);
      if let Some(snippet) = hit["snippet"].as_str() {
        let _ = write!(line, " — {}", self.excerpt(snippet));
      }
      self.row(line);
    }
    for hit in nodes {
      let mut line = String::new();
      self.field(&mut line, "handle", &hit["document_handle"]);
      self.field(&mut line, "node", &hit["node_handle"]);
      if let Some(snippet) = hit["snippet"].as_str() {
        let _ = write!(line, " — {}", self.excerpt(snippet));
      }
      self.row(line);
    }
    Ok(())
  }

  fn relations(&mut self, v: &Value) -> Result<(), RpcError> {
    if let Some(parent) = v.get("parent") {
      self.lines.push(if parent.is_null() {
        "Parent: none".into()
      } else {
        format!(
          "Parent: {}",
          self.doc(parent, &parent["handle"])
        )
      });
    }
    if let Some(ancestors) = v["ancestors"].as_array() {
      self
        .lines
        .push(format!("{} ancestors", ancestors.len()));
      for doc in ancestors {
        self.row(self.doc(doc, &doc["handle"]));
      }
    }
    let items = array(v, "items")?;
    self
      .lines
      .push(format!("{} related documents", items.len()));
    for doc in items {
      self.row(self.doc(doc, &doc["handle"]));
    }
    Ok(())
  }

  fn index(&mut self, v: &Value) -> Result<(), RpcError> {
    let items: Vec<sousarc_ssdf::external::HeadingEntry> =
      serde::Deserialize::deserialize(&v["items"])
        .map_err(|_| invalid_response())?;
    let total =
      v["total"].as_u64().ok_or_else(invalid_response)?;
    self
      .lines
      .push(format!("{} of {total} headings", items.len()));
    if !items.is_empty() {
      let outline = if self.markdown {
        sousarc_ssdf::external::index_markdown(&items)
      } else {
        sousarc_ssdf::external::index_text(&items)
      };
      self.lines.push(outline.trim_end().to_owned());
    }
    Ok(())
  }
}

fn array<'a>(
  v: &'a Value,
  key: &str,
) -> Result<&'a Vec<Value>, RpcError> {
  v[key].as_array().ok_or_else(invalid_response)
}

pub(super) fn render(
  name: &str,
  v: &Value,
  markdown: bool,
  closed: bool,
) -> Result<String, RpcError> {
  let mut out = Listing {
    markdown,
    lines: Vec::new(),
  };
  match name {
    "search" => out.search(v)?,
    "get_index" => out.index(v)?,
    "list_document_relations" => out.relations(v)?,
    "list_nodes" => {
      let nodes = array(v, "nodes")?;
      out.lines.push(format!("{} nodes", nodes.len()));
      for node in nodes {
        let mut line = node["heading"]
          .as_str()
          .map(|s| out.label(s))
          .unwrap_or_default();
        for key in ["type", "node_handle", "parent"] {
          out.field(&mut line, key, &node[key]);
        }
        out.row(line);
      }
    }
    "get_handle" | "resolve_document" => {
      let mut line =
        out.doc(v.get("document").unwrap_or(v), &v["handle"]);
      out.field(&mut line, "expires_at", &v["expires_at"]);
      out.lines.push(line);
    }
    "manage_session" | "move_cursor" => {
      if closed {
        let mut line = "Session closed".to_owned();
        out.field(
          &mut line,
          "session_code",
          &v["session_code"],
        );
        out.lines.push(line);
      } else if let Some(sessions) = v["sessions"].as_array() {
        out
          .lines
          .push(format!("{} active sessions", sessions.len()));
        for session in sessions {
          out.session(session);
        }
      } else {
        out.session(v);
      }
    }
    _ => return Err(invalid_response()),
  }
  if let Some(cursor) = v["next_cursor"].as_str() {
    out
      .lines
      .push(format!("Next cursor: {}", out.literal(cursor)));
  }
  Ok(out.lines.join("\n"))
}
