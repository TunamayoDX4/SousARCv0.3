pub(crate) mod scroll;
mod selection;
use crate::display::{self, InputPolicy};
use anyhow::{Context, Result};
use ratatui::{
  Frame, Terminal,
  backend::CrosstermBackend,
  crossterm::{
    cursor::Show,
    event::{
      self, DisableBracketedPaste, EnableBracketedPaste, Event,
      KeyCode, KeyEvent, KeyModifiers,
    },
    execute,
    terminal::{
      EnterAlternateScreen, LeaveAlternateScreen,
      disable_raw_mode, enable_raw_mode,
    },
  },
  layout::{Constraint, Layout, Rect},
  style::{Color, Style, Stylize},
  text::Line,
  widgets::{Block, List, ListState, Paragraph, Wrap},
};
use scroll::Scroll;
pub(crate) use selection::{Selection, moved_index};
use std::io::{self, IsTerminal, Write};
use tui_input::{Input, InputRequest};

#[expect(
  clippy::disallowed_methods,
  reason = "Only probes whether stdout is a terminal"
)]
pub fn has_terminal() -> bool {
  io::stdin().is_terminal() && io::stdout().is_terminal()
}

pub fn available() -> bool {
  has_terminal()
    && !std::env::var_os("TERM")
      .is_some_and(|term| term == "dumb")
}

pub(crate) trait View {
  type Output;
  fn draw(&self, frame: &mut Frame<'_>);
  fn event(&mut self, event: Event) -> Option<Self::Output>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum Flow {
  Done,
  Cancel,
  Back,
}

pub(crate) fn run_job<V: View>(
  view: &mut V,
  mut perform: impl FnMut(&mut V, &V::Output) -> Result<Flow>,
) -> Result<()> {
  run_job_with_state(view, |view, action, _: &mut ()| {
    perform(view, action)
  })
}

/// Only a retry of this exact submission may reuse its approved data.
/// Going back, cancelling or completing the operation drops the state.
pub(crate) fn run_job_with_state<V: View, S: Default>(
  view: &mut V,
  mut perform: impl FnMut(
    &mut V,
    &V::Output,
    &mut S,
  ) -> Result<Flow>,
) -> Result<()> {
  'form: loop {
    let action = run(view)?;
    let mut state = S::default();
    // Retain the form across attempts. The ordinary terminal only receives
    // approved progress and the fixed failure notice.
    loop {
      let error = match perform(view, &action, &mut state) {
        Ok(Flow::Done | Flow::Cancel) => return Ok(()),
        Ok(Flow::Back) => continue 'form,
        Err(error)
          if error.is::<crate::conflict::Cancelled>() =>
        {
          continue 'form;
        }
        Err(error) if error.is::<crate::RollbackFailed>() => {
          return Err(error);
        }
        Err(error) => error,
      };
      let mut failure = Failure::new(&error);
      loop {
        let choice = run(&mut failure)
          .context("Display operation failure")?;
        match choice {
          Recovery::Retry => break,
          Recovery::Back => continue 'form,
          Recovery::Cancel => return Ok(()),
          Recovery::Logs => failure
            .show_logs()
            .context("Show the operation log")?,
        }
      }
    }
  }
}

#[expect(
  clippy::disallowed_methods,
  reason = "Interactive alternate-screen backend for reviewed views"
)]
pub(crate) fn run<V: View>(view: &mut V) -> Result<V::Output> {
  anyhow::ensure!(available(), "対話端末が必要です。");
  let mut restore = RestoreTerminal(true);
  let result = (|| -> io::Result<_> {
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen)?;
    bracketed_paste(true)?;
    let mut terminal =
      Terminal::new(CrosstermBackend::new(io::stdout()))?;
    loop {
      terminal.draw(|frame| view.draw(frame))?;
      match event::read() {
        Ok(event) => {
          if let Some(output) = view.event(event) {
            return Ok(output);
          }
        }
        Err(error)
          if error.kind() == io::ErrorKind::Interrupted => {}
        Err(error) => return Err(error),
      }
    }
  })();
  restore
    .restore()
    .context(crate::diagnostic::Cause::TerminalRestore)?;
  result.context("Run the interactive terminal")
}

#[expect(
  clippy::disallowed_methods,
  reason = "Only fixed bracketed-paste commands"
)]
fn bracketed_paste(enable: bool) -> io::Result<()> {
  let result = if enable {
    execute!(io::stdout(), EnableBracketedPaste)
  } else {
    execute!(io::stdout(), DisableBracketedPaste)
  };
  match result {
    Err(error)
      if error.kind() == io::ErrorKind::Unsupported =>
    {
      Ok(())
    }
    result => result,
  }
}

struct RestoreTerminal(bool);

impl RestoreTerminal {
  #[expect(
    clippy::disallowed_methods,
    reason = "Only fixed terminal restoration commands"
  )]
  fn restore(&mut self) -> io::Result<()> {
    let paste = bracketed_paste(false);
    let raw_mode = disable_raw_mode();
    let screen =
      execute!(io::stdout(), LeaveAlternateScreen, Show);
    let result = raw_mode.and(screen).and(paste);
    self.0 = result.is_err();
    result
  }
}

impl Drop for RestoreTerminal {
  fn drop(&mut self) {
    if self.0 {
      let _ = self.restore();
    }
  }
}

enum Recovery {
  Retry,
  Back,
  Cancel,
  Logs,
}

struct Failure<'a> {
  details: crate::diagnostic::Diagnostic<'a>,
  scroll: Scroll,
}

impl<'a> Failure<'a> {
  fn new(error: &'a anyhow::Error) -> Self {
    Self {
      details: crate::diagnostic::Diagnostic::new(
        crate::diagnostic::Stage::Menu,
        error,
      ),
      scroll: Scroll::default(),
    }
  }

  fn write_details(
    &self,
    mut output: impl Write,
  ) -> io::Result<()> {
    writeln!(output, "\n{}", self.details)?;
    writeln!(output, "Enter でエラー画面に戻ります。")?;
    output.flush()
  }

  #[expect(
    clippy::disallowed_methods,
    reason = "Only the closed diagnostic view is printed"
  )]
  fn show_logs(&self) -> io::Result<()> {
    self.write_details(io::stdout().lock())?;
    let _echo = crate::interactive::disable_echo()?;
    if io::stdin().read_line(&mut String::new())? == 0 {
      return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(())
  }
}

impl View for Failure<'_> {
  type Output = Recovery;

  fn draw(&self, frame: &mut Frame<'_>) {
    let (body, footer) = draw_page(
      frame,
      "SousARC v0.3",
      "操作を完了できませんでした",
      "",
      None,
    );
    self.scroll.draw(
      frame,
      body,
      &self.details.to_string(),
      Color::LightRed,
    );
    draw_controls(
      frame,
      footer,
      "Enter 再試行   Esc 戻る   L ログ表示   ↑ ↓ スクロール",
    );
  }

  fn event(&mut self, event: Event) -> Option<Recovery> {
    let Event::Key(key) = event else { return None };
    if key.kind == event::KeyEventKind::Release {
      return None;
    }
    match key.code {
      KeyCode::Up
      | KeyCode::Down
      | KeyCode::Home
      | KeyCode::End
      | KeyCode::PageUp
      | KeyCode::PageDown => self.scroll.key(key.code),
      _ if key.kind == event::KeyEventKind::Repeat => {}
      KeyCode::Enter => return Some(Recovery::Retry),
      KeyCode::Esc => return Some(Recovery::Back),
      KeyCode::Char('l' | 'L') if !control(key) => {
        return Some(Recovery::Logs);
      }
      KeyCode::Char('c' | 'C') if control(key) => {
        return Some(Recovery::Cancel);
      }
      _ => {}
    }
    None
  }
}

pub(crate) fn control(key: KeyEvent) -> bool {
  // Some Windows keyboards report AltGr as Ctrl+Alt.
  key.modifiers.contains(KeyModifiers::CONTROL)
    && !key.modifiers.contains(KeyModifiers::ALT)
}

pub(crate) const INVALID_INPUT: &str = "認証情報、PEM 本文、制御文字は入力できません。URL のホストとポートも確認してください。";
pub(crate) const INVALID_URL: &str = "URL に @、クエリ、フラグメント、認証情報、PEM 本文、制御文字は使えません。ホストとポートも確認してください。";

fn allows_change(
  policy: InputPolicy,
  before: &str,
  after: &str,
) -> bool {
  if matches!(policy, InputPolicy::Url) {
    return policy.visible(after);
  }
  // Removing a marker in the middle of masked text could expose
  // its entire tail. Backspacing from the end and clearing the
  // line are safe because the tail disappears first.
  if before.starts_with(after) {
    return true;
  }
  if !display::visible_text(before) {
    return !display::visible_text(after);
  }
  display::visible_input(before)
    || !display::visible_input(after)
}

pub(crate) fn edit(
  input: &mut Input,
  key: KeyEvent,
) -> Result<bool, &'static str> {
  edit_with_policy(input, key, InputPolicy::Text)
}

pub(crate) fn edit_with_policy(
  input: &mut Input,
  key: KeyEvent,
  policy: InputPolicy,
) -> Result<bool, &'static str> {
  let control = control(key);
  let request = match key.code {
    KeyCode::Char('u' | 'U') if control => {
      InputRequest::DeleteLine
    }
    KeyCode::Char(ch) if !control => {
      if ch.is_control() {
        return Err("制御文字は入力できません。");
      }
      InputRequest::InsertChar(ch)
    }
    KeyCode::Left => InputRequest::GoToPrevChar,
    KeyCode::Right => InputRequest::GoToNextChar,
    KeyCode::Home => InputRequest::GoToStart,
    KeyCode::End => InputRequest::GoToEnd,
    KeyCode::Backspace => InputRequest::DeletePrevChar,
    KeyCode::Delete => InputRequest::DeleteNextChar,
    _ => return Ok(false),
  };
  if matches!(policy, InputPolicy::Text)
    && policy.visible(input.value())
  {
    input.handle(request);
  } else {
    let mut next = input.clone();
    next.handle(request);
    if !allows_change(policy, input.value(), next.value()) {
      return Err(match policy {
        InputPolicy::Url => INVALID_URL,
        InputPolicy::Text => {
          "非表示の内容は Ctrl+U で消去してから入力し直してください。"
        }
      });
    }
    *input = next;
  }
  Ok(true)
}

pub(crate) fn paste(input: &mut Input, text: &str) -> bool {
  paste_with_policy(
    input,
    text.trim_end_matches(['\r', '\n']),
    InputPolicy::Text,
  )
}

pub(crate) fn paste_with_policy(
  input: &mut Input,
  text: &str,
  policy: InputPolicy,
) -> bool {
  if !display::visible_text(text) {
    return false;
  }
  let mut next = input.clone();
  for ch in text.chars() {
    next.handle(InputRequest::InsertChar(ch));
  }
  // A pasted fragment can complete a sensitive value already in the input.
  if !display::visible_text(next.value())
    || !allows_change(policy, input.value(), next.value())
  {
    return false;
  }
  *input = next;
  true
}

pub(crate) fn draw_page(
  frame: &mut Frame<'_>,
  heading: &str,
  title: &str,
  hint: &str,
  error: Option<&str>,
) -> (Rect, Rect) {
  use Constraint::{Length, Min};
  let [header, prompt, body, message, footer] =
    Layout::vertical([
      Length(1),
      Length(if hint.is_empty() { 2 } else { 3 }),
      Min(3),
      Length(if error.is_some() { 2 } else { 0 }),
      Length(2),
    ])
    .areas(frame.area());
  frame
    .render_widget(Line::from(heading).bold().cyan(), header);
  frame.render_widget(
    Paragraph::new(vec![
      Line::from(title).bold(),
      Line::from(hint),
    ])
    .wrap(Wrap { trim: false }),
    prompt,
  );
  if let Some(error) = error {
    frame.render_widget(
      Paragraph::new(error)
        .light_red()
        .wrap(Wrap { trim: false }),
      message,
    );
  }
  (body, footer)
}

pub(crate) fn draw_controls(
  frame: &mut Frame<'_>,
  footer: Rect,
  controls: &str,
) {
  frame.render_widget(
    Paragraph::new(format!("{controls}   Ctrl+C 中止"))
      .gray()
      .wrap(Wrap { trim: false }),
    footer,
  );
}

pub(crate) fn draw_choices(
  frame: &mut Frame<'_>,
  area: Rect,
  options: &[&str],
  selected: usize,
) {
  let list = List::new(options.iter().copied())
    .highlight_symbol("› ")
    .highlight_style(
      Style::new().fg(Color::Black).bg(Color::Cyan).bold(),
    );
  frame.render_stateful_widget(
    list,
    area,
    &mut ListState::default().with_selected(Some(selected)),
  );
}

pub(crate) fn draw_input(
  frame: &mut Frame<'_>,
  area: Rect,
  input: &Input,
) {
  draw_input_with_policy(frame, area, input, InputPolicy::Text);
}

pub(crate) fn draw_input_with_policy(
  frame: &mut Frame<'_>,
  area: Rect,
  input: &Input,
  policy: InputPolicy,
) {
  let inside = if area.height >= 3 && area.width >= 3 {
    let field = Rect { height: 3, ..area };
    let block = Block::bordered()
      .border_style(Style::new().fg(Color::Cyan));
    let inside = block.inner(field);
    frame.render_widget(block, field);
    inside
  } else {
    area
  };
  if inside.width == 0 || inside.height == 0 {
    return;
  }
  if !policy.visible(input.value()) {
    // Keep the placeholder fixed even for long values and tiny
    // terminals. Neither scroll nor position the cursor by length.
    frame.render_widget(display::HIDDEN, inside);
    return;
  }
  let width = usize::from(inside.width.saturating_sub(1));
  let scroll = input.visual_scroll(width);
  let scroll_columns =
    u16::try_from(scroll).unwrap_or(u16::MAX);
  let cursor =
    input.visual_cursor().saturating_sub(scroll).min(width)
      as u16;
  frame.render_widget(
    Paragraph::new(input.value()).scroll((0, scroll_columns)),
    inside,
  );
  frame.set_cursor_position((inside.x + cursor, inside.y));
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn failure_screen_and_log_key_share_only_the_fixed_diagnostic()
  -> Result<()> {
    use ratatui::{
      backend::TestBackend, crossterm::event::KeyEvent,
    };
    let err = anyhow::anyhow!("PrivateValue\n\x1b[31m")
      .context("private filename")
      .context(crate::diagnostic::Stage::Build);
    let mut failure = Failure::new(&err);
    let mut term = Terminal::new(TestBackend::new(70, 16))?;
    term.draw(|frame| failure.draw(frame))?;
    let screen = term
      .backend()
      .buffer()
      .content()
      .iter()
      .map(|c| c.symbol())
      .collect::<String>()
      .replace(' ', "");
    let key = |code, modifiers| {
      Event::Key(KeyEvent::new(code, modifiers))
    };
    assert!(matches!(
      failure
        .event(key(KeyCode::Char('l'), KeyModifiers::NONE)),
      Some(Recovery::Logs)
    ));
    let mut bytes = Vec::new();
    failure.write_details(&mut bytes)?;
    let details = String::from_utf8(bytes)?;
    for text in [&screen, &details] {
      assert!(text.contains("ビルド"));
      assert!(
        !text.contains("PrivateValue")
          && !text.contains("private filename")
          && !text.contains('\x1b')
      );
    }
    assert!(details.contains(&failure.details.to_string()));
    assert!(matches!(
      failure.event(key(KeyCode::Enter, KeyModifiers::NONE)),
      Some(Recovery::Retry)
    ));
    assert!(matches!(
      failure.event(key(KeyCode::Esc, KeyModifiers::NONE)),
      Some(Recovery::Back)
    ));
    assert!(matches!(
      failure
        .event(key(KeyCode::Char('c'), KeyModifiers::CONTROL)),
      Some(Recovery::Cancel)
    ));
    Ok(())
  }
}
