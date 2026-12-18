use super::super::single_line_html;
use super::{Node, Renderer, Row, V, html};
use crate::document::{
  Cell, TableHeader, table::HeaderPosition,
};
use comrak::{Arena, Options};
use std::fmt::Write;

impl<'a> Renderer<'a> {
  pub(super) fn table(
    &self,
    parent: Node<'a>,
    header: Option<&TableHeader>,
    rows: &[Row],
  ) -> std::fmt::Result {
    // GFM tables cannot represent captions, multiple blocks, missing headers,
    // column headers, or merged cells. Use the same HTML table in both exports.
    let arena = Arena::new();
    let renderer = Renderer {
      arena: &arena,
      markdown: false,
    };
    let table = arena.alloc(V::Document.into());
    let mut open = String::from("<table");
    if let Some(header) = header {
      if let Some(key) = header.metadata.key {
        write!(open, " id=\"{}\"", String::from(key))?;
      }
      if let Some(id) = &header.metadata.id {
        open.push_str(" data-table-id=\"");
        html::escape(&mut open, &id.0)?;
        open.push('"');
      }
    }
    open.push('>');
    renderer.raw(table, open);
    if let Some(header) = header {
      let name = header.metadata.display_name.as_deref();
      let description = header.metadata.description.as_deref();
      if name.is_some() || description.is_some() {
        renderer.raw(table, "<caption>");
        if let Some(name) = name {
          renderer.text(table, name);
        }
        if let Some(description) = description {
          if name.is_some() {
            renderer.raw(table, "<br>");
          }
          renderer.inline_text(table, description);
        }
        renderer.raw(table, "</caption>");
      }
    }

    let header_position =
      header.and_then(|h| h.settings.header_position);
    let first_row =
      header_position == Some(HeaderPosition::FirstRow);
    if !first_row || rows.is_empty() {
      renderer.raw(table, "<tbody>");
    }
    for (row, Row::TableRow { cols, .. }) in
      rows.iter().enumerate()
    {
      if first_row && row == 0 {
        renderer.raw(table, "<thead>");
      }
      renderer.raw(table, "<tr>");
      for (index, cell) in cols.iter().enumerate() {
        let Cell::TableCell {
          rowspan,
          colspan,
          children,
          ..
        } = cell
        else {
          continue;
        };
        let height = rowspan.map_or(1, |value| value.get());
        let width = colspan.map_or(1, |value| value.get());
        let scope = match header_position {
          Some(HeaderPosition::FirstRow) if row == 0 => {
            Some("col")
          }
          // A leading dummy means an earlier row owns column zero.
          Some(HeaderPosition::FirstColumn) if index == 0 => {
            Some("row")
          }
          _ => None,
        };
        let tag = if scope.is_some() { "th" } else { "td" };
        let mut open = format!("<{tag}");
        if let Some(scope) = scope {
          write!(open, " scope=\"{scope}\"")?;
        }
        if height > 1 {
          write!(open, " rowspan=\"{height}\"")?;
        }
        if width > 1 {
          write!(open, " colspan=\"{width}\"")?;
        }
        open.push('>');
        renderer.raw(table, open);
        renderer.blocks(table, children);
        renderer.raw(
          table,
          if scope.is_some() { "</th>" } else { "</td>" },
        );
      }
      renderer.raw(table, "</tr>");
      if first_row && row == 0 {
        renderer.raw(table, "</thead><tbody>");
      }
    }
    renderer.raw(table, "</tbody></table>");
    let mut output = String::new();
    html::format_document_with_formatter(
      table,
      &Options::default(),
      &mut output,
      &Default::default(),
      html::format_node_default,
      (),
    )?;
    // A blank line within an HTML table would end a CommonMark HTML block.
    if self.markdown {
      output = single_line_html(&output);
    }
    self.html_block(parent, output);
    Ok(())
  }
}
