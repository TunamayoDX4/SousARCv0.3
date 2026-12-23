use super::super::single_line_html;
use super::{Block, Node, Renderer, Row, Source, V, html};
use crate::document::{
  Cell, TableHeader, table::HeaderPosition,
};
use comrak::{Arena, Options};
use std::fmt::Write;

// A row or cell exported on its own has no caption, but can still be a
// header. A leading dummy occupies column zero even in a partial selection.
pub(in crate::document::external) fn header_position(
  node: Source<'_>,
  ancestors: &[Source<'_>],
) -> Option<HeaderPosition> {
  let (table, row, first_column) = match (ancestors, node) {
    ([.., Source::Block(table)], Source::Row(row)) => {
      (*table, row, true)
    }
    (
      [.., Source::Block(table), Source::Row(row)],
      Source::Cell(cell),
    ) => {
      let Row::TableRow { cols, .. } = row;
      (
        *table,
        *row,
        cols
          .first()
          .is_some_and(|first| std::ptr::eq(cell, first)),
      )
    }
    _ => return None,
  };
  let Block::Table { header, body } = table else {
    return None;
  };
  header.settings.header_position.filter(|position| {
    match position {
      HeaderPosition::FirstRow => body
        .rows
        .first()
        .is_some_and(|first| std::ptr::eq(row, first)),
      HeaderPosition::FirstColumn => first_column,
    }
  })
}

impl<'a> Renderer<'a, '_> {
  pub(super) fn table<'r>(
    &mut self,
    parent: Node<'a>,
    header: Option<&TableHeader>,
    header_position: Option<HeaderPosition>,
    rows: impl IntoIterator<Item = &'r [Cell]>,
  ) -> std::fmt::Result {
    // GFM tables cannot represent captions, missing headers,
    // column headers, or merged cells. Use the same HTML table in both exports.
    let arena = Arena::new();
    let mut renderer = Renderer {
      annotations: self.annotations.as_deref_mut(),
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

    let mut rows = rows.into_iter().peekable();
    let first_row =
      header_position == Some(HeaderPosition::FirstRow);
    if !first_row || rows.peek().is_none() {
      renderer.raw(table, "<tbody>");
    }
    for (row, cols) in rows.enumerate() {
      if first_row && row == 0 {
        renderer.raw(table, "<thead>");
      }
      renderer.raw(table, "<tr>");
      for (index, cell) in cols.iter().enumerate() {
        let (rowspan, colspan) = match cell {
          Cell::Inline {
            rowspan, colspan, ..
          }
          | Cell::Function {
            rowspan, colspan, ..
          } => (rowspan, colspan),
          Cell::Dummy { .. } => continue,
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
        match cell {
          Cell::Inline { children, .. } => {
            renderer.inlines(table, children)
          }
          Cell::Function { formula, .. } => {
            renderer.inline_text(table, &formula.source)
          }
          Cell::Dummy { .. } => unreachable!(),
        }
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
