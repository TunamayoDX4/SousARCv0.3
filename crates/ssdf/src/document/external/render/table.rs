use super::super::single_line_html;
use super::{Node, Renderer, Row, V, html};
use crate::document::{Cell, NodeKey, table::HeaderPosition};
use comrak::{Arena, Options};
use std::fmt::Write;

impl<'a> Renderer<'a> {
  pub(super) fn table(
    &self,
    parent: Node<'a>,
    anchor: Option<NodeKey>,
    caption: Option<&str>,
    header_position: Option<HeaderPosition>,
    rows: &[Row],
  ) -> std::fmt::Result {
    // GFM tables cannot represent captions, missing headers, column headers,
    // or merged cells. Use the same accessible HTML table in both exports.
    let arena = Arena::new();
    let renderer = Renderer {
      arena: &arena,
      markdown: false,
    };
    let table = arena.alloc(V::Document.into());
    if let Some(anchor) = anchor {
      renderer.raw(
        table,
        format!("<table id=\"{}\">", String::from(anchor)),
      );
    } else {
      renderer.raw(table, "<table>");
    }
    if let Some(caption) = caption {
      renderer.raw(table, "<caption>");
      renderer.text(table, caption);
      renderer.raw(table, "</caption>");
    }

    let first_row =
      header_position == Some(HeaderPosition::FirstRow);
    let mut first_column_end = 0;
    if !first_row || rows.is_empty() {
      renderer.raw(table, "<tbody>");
    }
    for (row, Row::TableRow { children, .. }) in
      rows.iter().enumerate()
    {
      if first_row && row == 0 {
        renderer.raw(table, "<thead>");
      }
      renderer.raw(table, "<tr>");
      for (
        index,
        Cell::TableCell {
          header,
          rowspan,
          colspan,
          children,
          ..
        },
      ) in children.iter().enumerate()
      {
        let height = rowspan.map_or(1, |value| value.get());
        let width = colspan.map_or(1, |value| value.get());
        let scope = match header_position {
          Some(HeaderPosition::FirstRow) if row == 0 => {
            Some("col")
          }
          // In a rectangular table, the first cell of this row starts in
          // column zero exactly when an earlier header no longer covers it.
          Some(HeaderPosition::FirstColumn)
            if index == 0 && row >= first_column_end =>
          {
            first_column_end = row.saturating_add(
              usize::try_from(height).unwrap_or(usize::MAX),
            );
            Some("row")
          }
          None if *header == Some(true) => Some("col"),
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
        renderer.inlines(table, children);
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
    // The generated tags supply the table structure. Format the inline nodes
    // directly so Comrak does not add paragraph wrappers around cell contents.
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
