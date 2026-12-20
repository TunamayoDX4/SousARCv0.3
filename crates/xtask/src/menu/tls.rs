use crate::{
  config::Certificates,
  display,
  settings::Decision,
  tui::{self, Selection, View},
};
use anyhow::Result;
use ratatui::{
  Frame,
  crossterm::event::{Event, KeyCode, KeyEventKind},
};

pub(crate) fn choose_internal_tls(
  origin: &str,
) -> Result<Decision<Certificates>> {
  tui::run(&mut Prompt::new(origin))
}

struct Prompt<'a> {
  origin: &'a str,
  choices: Selection<Certificates>,
}

impl<'a> Prompt<'a> {
  fn new(origin: &'a str) -> Self {
    Self {
      origin,
      choices: Selection::new(
        Certificates::Existing,
        [
          (
            Certificates::Existing,
            "既存の証明書・秘密鍵を使用する",
          ),
          (
            Certificates::Generate,
            "相互 TLS 用の 6 ファイルを自動生成する（Ed25519）",
          ),
        ],
      ),
    }
  }
}

impl View for Prompt<'_> {
  type Output = Decision<Certificates>;

  fn event(&mut self, event: Event) -> Option<Self::Output> {
    let Event::Key(key) = event else { return None };
    match key.kind {
      KeyEventKind::Release => return None,
      KeyEventKind::Press => match key.code {
        KeyCode::Enter => {
          return Some(Decision::Accept(
            self.choices.selected(),
          ));
        }
        KeyCode::Esc => return Some(Decision::Back),
        KeyCode::Char('c' | 'C') if tui::control(key) => {
          return Some(Decision::Cancel);
        }
        _ => {}
      },
      _ => {}
    }
    self.choices.move_cursor(key.code);
    None
  }

  fn draw(&self, frame: &mut Frame<'_>) {
    let (body, footer) = tui::draw_page(
      frame,
      "SousARC  /  新規展開",
      "サーバー間の相互 TLS",
      &format!(
        "Authority 接続先  {}",
        display::label(self.origin)
      ),
      None,
    );
    self.choices.draw(frame, body);
    tui::draw_controls(
      frame,
      footer,
      "公開 HTTPS は別途用意してください。  ↑↓ 選択   Enter 展開   Esc 下書きを破棄して戻る",
    );
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use ratatui::crossterm::event::{KeyEvent, KeyModifiers};

  #[test]
  fn selection_defaults_to_existing_even_if_reordered() {
    let mut prompt = Prompt::new("https://localhost:9443");
    let key = |code| {
      Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
    };
    prompt.choices.rows_mut().reverse();
    assert_eq!(
      prompt.event(key(KeyCode::Enter)),
      Some(Decision::Accept(Certificates::Existing))
    );
    assert_eq!(prompt.event(key(KeyCode::Up)), None);
    assert_eq!(
      prompt.event(key(KeyCode::Enter)),
      Some(Decision::Accept(Certificates::Generate))
    );
    assert_eq!(
      prompt.event(key(KeyCode::Esc)),
      Some(Decision::Back)
    );
    assert_eq!(
      prompt.event(Event::Key(KeyEvent::new(
        KeyCode::Char('c'),
        KeyModifiers::CONTROL
      ))),
      Some(Decision::Cancel)
    );
  }
}
