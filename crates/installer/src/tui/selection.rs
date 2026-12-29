//! Menu and wizard defaults and actions follow stable values. Positions
//! are used only to navigate the current display order.
use ratatui::{Frame, crossterm::event::KeyCode, layout::Rect};

pub(crate) struct Selection<T> {
  rows: Vec<(T, &'static str)>,
  initial: T,
  cursor: T,
}

impl<T: Copy + Eq> Selection<T> {
  pub(crate) fn new(
    initial: T,
    rows: impl Into<Vec<(T, &'static str)>>,
  ) -> Self {
    let rows = rows.into();
    debug_assert!(rows.iter().any(|&(v, _)| v == initial));
    debug_assert!(rows.iter().all(|&(value, _)| {
      rows.iter().filter(|&&(v, _)| v == value).count() == 1
    }));
    Self {
      rows,
      initial,
      cursor: initial,
    }
  }

  pub(crate) fn contains(&self, value: T) -> bool {
    self.rows.iter().any(|&(v, _)| v == value)
  }

  pub(crate) fn selected(&self) -> T {
    if self.contains(self.cursor) {
      self.cursor
    } else {
      self.initial
    }
  }

  pub(crate) fn index(&self) -> usize {
    let selected = self.selected();
    self
      .rows
      .iter()
      .position(|&(v, _)| v == selected)
      .expect("menu must include its default choice")
  }

  pub(crate) fn move_cursor(&mut self, key: KeyCode) {
    let next = moved_index(self.index(), self.rows.len(), key);
    self.cursor = self.rows[next].0;
  }

  pub(crate) fn labels(&self) -> (Vec<&'static str>, usize) {
    (
      self.rows.iter().map(|&(_, label)| label).collect(),
      self.index(),
    )
  }

  pub(crate) fn label(&self) -> &'static str {
    self.rows[self.index()].1
  }

  pub(crate) fn rows(&self) -> &[(T, &'static str)] {
    &self.rows
  }

  pub(crate) fn draw(&self, frame: &mut Frame<'_>, area: Rect) {
    let (labels, index) = self.labels();
    super::draw_choices(frame, area, &labels, index);
  }

  #[cfg(test)]
  pub(crate) fn rows_mut(
    &mut self,
  ) -> &mut Vec<(T, &'static str)> {
    &mut self.rows
  }
}

pub(crate) fn moved_index(
  index: usize,
  count: usize,
  key: KeyCode,
) -> usize {
  let last = count.saturating_sub(1);
  match key {
    KeyCode::Up => index.saturating_sub(1),
    KeyCode::Down => (index + 1).min(last),
    KeyCode::Home => 0,
    KeyCode::End => last,
    KeyCode::PageUp => index.saturating_sub(5),
    KeyCode::PageDown => (index + 5).min(last),
    _ => index,
  }
}
