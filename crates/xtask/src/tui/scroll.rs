//! Scrollable, column-wrapped text shared by help, reviews and diagnostics.
use ratatui::{
  Frame,
  crossterm::event::KeyCode,
  layout::Rect,
  style::{Color, Stylize},
  text::Line,
  widgets::Paragraph,
};
use std::cell::Cell;

#[derive(Default)]
pub(crate) struct Scroll {
  offset: Cell<usize>,
  height: Cell<usize>,
}

impl Scroll {
  pub(crate) fn key(&mut self, code: KeyCode) {
    let offset = self.offset.get();
    let page = self.height.get().max(1);
    self.offset.set(match code {
      KeyCode::Up => offset.saturating_sub(1),
      KeyCode::Down => offset.saturating_add(1),
      KeyCode::PageUp => offset.saturating_sub(page),
      KeyCode::PageDown => offset.saturating_add(page),
      KeyCode::Home => 0,
      KeyCode::End => usize::MAX,
      _ => offset,
    });
  }

  pub(crate) fn draw(
    &self,
    frame: &mut Frame<'_>,
    area: Rect,
    text: &str,
    color: Color,
  ) {
    let rows = wrap_rows(text, usize::from(area.width));
    let total = rows.len();
    let show_position =
      total > usize::from(area.height) && area.height > 1;
    let height =
      usize::from(area.height - u16::from(show_position));
    let top =
      self.offset.get().min(rows.len().saturating_sub(height));
    self.offset.set(top);
    self.height.set(height);
    frame.render_widget(
      Paragraph::new(
        rows
          .into_iter()
          .skip(top)
          .take(height)
          .map(Line::from)
          .collect::<Vec<_>>(),
      )
      .fg(color),
      Rect {
        height: height as u16,
        ..area
      },
    );
    if show_position {
      frame.render_widget(
        Line::from(format!(
          "{}–{} / {} 行",
          top + 1,
          top + height,
          total
        ))
        .gray(),
        Rect {
          y: area.y + height as u16,
          height: 1,
          ..area
        },
      );
    }
  }
}

pub(crate) fn width(value: &str) -> usize {
  Line::from(value).width()
}

// Wrap on display columns rather than bytes, including unbroken paths and
// Japanese text. Controls are replaced so stored values cannot alter the TUI.
pub(crate) fn wrap_rows(
  value: &str,
  cols: usize,
) -> Vec<String> {
  if cols == 0 {
    return Vec::new();
  }
  let mut rows = Vec::new();
  for line in value.split('\n') {
    let mut row = String::new();
    let mut used = 0;
    for ch in line.chars() {
      let ch = if ch.is_control() { ' ' } else { ch };
      let mut buf = [0; 4];
      let n = width(ch.encode_utf8(&mut buf));
      if used > 0 && used + n > cols {
        rows.push(std::mem::take(&mut row));
        used = 0;
      }
      row.push(ch);
      used += n;
    }
    rows.push(row);
  }
  rows
}
