//! Keep full diagnostics accessible on the alternate screen, including
//! validation failures. Release the deployment lock before waiting for input.
use crate::{
  checks::{self, Report},
  commands::Check,
  tui::{self, Flow, View, scroll::Scroll},
};
use anyhow::Result;
use ratatui::{
  Frame,
  crossterm::event::{Event, KeyCode, KeyEventKind},
  style::Color,
};

pub(super) fn show(check: &Check) -> Result<Flow> {
  loop {
    let mut page = Results::new(checks::inspect(check));
    match tui::run(&mut page)? {
      Action::Return(flow) => return Ok(flow),
      Action::Retry => {}
    }
  }
}

enum Action {
  Return(Flow),
  Retry,
}

struct Results {
  title: String,
  details: String,
  scroll: Scroll,
}

impl Results {
  fn new(result: Result<Report>) -> Self {
    let (title, details) = match result {
      Ok(report) => {
        let title = if report.failures == 0 {
          "検証結果　失敗なし".to_owned()
        } else {
          format!("検証結果　{} 項目で失敗", report.failures)
        };
        (title, report.lines.join("\n"))
      }
      Err(error) => (
        "検証を完了できませんでした".into(),
        format!("{error:#}"),
      ),
    };
    Self {
      title,
      details,
      scroll: Scroll::default(),
    }
  }
}

impl View for Results {
  type Output = Action;

  fn draw(&self, frame: &mut Frame<'_>) {
    let (body, footer) = tui::draw_page(
      frame,
      "SousARC v0.3  /  検証",
      &self.title,
      "",
      None,
    );
    self
      .scroll
      .draw(frame, body, &self.details, Color::Reset);
    tui::draw_controls(
      frame,
      footer,
      "↑↓ / PageUp・Down スクロール   R 再検証   Enter / Esc 戻る",
    );
  }

  fn event(&mut self, event: Event) -> Option<Action> {
    let Event::Key(key) = event else { return None };
    if key.kind == KeyEventKind::Release {
      return None;
    }
    if key.kind == KeyEventKind::Press {
      match key.code {
        KeyCode::Esc | KeyCode::Enter => {
          return Some(Action::Return(Flow::Back));
        }
        KeyCode::Char('r' | 'R') if !tui::control(key) => {
          return Some(Action::Retry);
        }
        KeyCode::Char('c' | 'C') if tui::control(key) => {
          return Some(Action::Return(Flow::Cancel));
        }
        _ => {}
      }
    }
    self.scroll.key(key.code);
    None
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use ratatui::{
    Terminal,
    backend::TestBackend,
    crossterm::event::{KeyEvent, KeyModifiers},
  };

  #[test]
  fn failures_include_details_and_can_be_rechecked_or_left()
  -> Result<()> {
    let mut page = Results::new(Ok(Report {
      lines: vec![
        "正常  署名".into(),
        "失敗  authority.listen".into(),
      ],
      failures: 1,
      ..Report::default()
    }));
    let mut term = Terminal::new(TestBackend::new(38, 10))?;
    term.draw(|frame| page.draw(frame))?;
    let screen = term
      .backend()
      .buffer()
      .content()
      .iter()
      .map(|c| c.symbol())
      .collect::<String>();
    assert!(screen.contains("authority.listen"));
    let mut key = |code| {
      page.event(Event::Key(KeyEvent::new(
        code,
        KeyModifiers::NONE,
      )))
    };
    assert!(matches!(
      key(KeyCode::Char('r')),
      Some(Action::Retry)
    ));
    assert!(matches!(
      key(KeyCode::Esc),
      Some(Action::Return(Flow::Back))
    ));
    Ok(())
  }
}
