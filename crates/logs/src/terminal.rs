//! 唯一の端末出力経路。診断は固定文、画面は読取権を確認した表示モデルを使う。
use crate::cli::{Options, Parse};
use std::{
  io::Write,
  process::ExitCode,
  sync::atomic::{AtomicBool, Ordering},
};

static PANIC: AtomicBool = AtomicBool::new(false);

struct Emergency;

#[cfg_attr(
  unix,
  expect(
    clippy::disallowed_methods,
    reason = "One fixed panic message on the standard error descriptor"
  )
)]
fn panic_notice(_: Emergency) {
  if PANIC.swap(true, Ordering::Relaxed) {
    return;
  }
  #[cfg(unix)]
  {
    let message = "sousarc-logs: 内部障害\n".as_bytes();
    // A panic in a writer must not try to acquire the same lock.
    let _ = nix::unistd::write(std::io::stderr(), message);
  }
}

pub fn run() -> ExitCode {
  protected(start)
}

fn protected(start: fn() -> Result<(), Failure>) -> ExitCode {
  std::panic::set_hook(Box::new(|_| panic_notice(Emergency)));
  match std::panic::catch_unwind(start) {
    Ok(Ok(())) if !PANIC.load(Ordering::Relaxed) => {
      ExitCode::SUCCESS
    }
    Ok(Err(error)) if !PANIC.load(Ordering::Relaxed) => {
      diagnostic(error)
    }
    _ => ExitCode::FAILURE,
  }
}

pub(crate) enum Failure {
  Usage,
  #[cfg(target_os = "linux")]
  Terminal,
  #[cfg(target_os = "linux")]
  Access,
  #[cfg(target_os = "linux")]
  TooManyFiles,
  Io,
  #[cfg(not(target_os = "linux"))]
  Platform,
}

#[expect(
  clippy::disallowed_methods,
  reason = "Only fixed diagnostics from Failure"
)]
fn diagnostic(error: Failure) -> ExitCode {
  let (code, message) = match error {
    Failure::Usage => (
      2,
      "引数が不正です。sousarc-logs --help を参照してください。\n",
    ),
    #[cfg(target_os = "linux")]
    Failure::Terminal => (
      1,
      "対話端末が必要です。標準入力と標準出力を確認してください。\n",
    ),
    #[cfg(target_os = "linux")]
    Failure::Access => (
      1,
      "ログを読めません。配備ルート、対象と読取権限を確認してください。\n",
    ),
    #[cfg(target_os = "linux")]
    Failure::TooManyFiles => (
      1,
      "保存世代を含むファイル数が上限を超えました。--role や --file で対象を絞ってください。\n",
    ),
    Failure::Io => {
      (1, "端末または読取処理に障害が発生しました。\n")
    }
    #[cfg(not(target_os = "linux"))]
    Failure::Platform => (1, "Linux で実行してください。\n"),
  };
  let _ = std::io::stderr().write_all(message.as_bytes());
  ExitCode::from(code)
}

fn start() -> Result<(), Failure> {
  match Options::read() {
    Ok(options) => session(options),
    Err(Parse::Usage) => Err(Failure::Usage),
    Err(info) => information(info),
  }
}

#[expect(
  clippy::disallowed_methods,
  reason = "Static help and package version only"
)]
fn information(info: Parse) -> Result<(), Failure> {
  let text = match info {
    Parse::Usage => return Err(Failure::Usage),
    Parse::Version => {
      concat!("sousarc-logs ", env!("CARGO_PKG_VERSION"), "\n")
    }
    Parse::Help => concat!(
      "sousarc-logs  配備先の SousARC JSONL v1 原本を閲覧します\n",
      "使い方  sousarc-logs --root ROOT [--role authority|content] [--file 固定名] [--no-color]\n",
      "  --root       配備ルートの相対パスまたは絶対パス（. と / を使用可）\n",
      "  --role       初期表示の役割\n",
      "  --file       初期表示のファイル（例 application.log）\n",
      "  --no-color   単色で表示\n",
      "  -h, --help   この説明を表示\n",
      "  -V, --version  バージョンを表示\n",
      "初回は直近を表示します。/ で検索と全世代の選択、? で操作説明、q で終了します。\n",
    ),
  };
  std::io::stdout()
    .write_all(text.as_bytes())
    .map_err(|_| Failure::Io)
}

#[cfg(not(target_os = "linux"))]
fn session(_: Options) -> Result<(), Failure> {
  Err(Failure::Platform)
}

#[cfg(target_os = "linux")]
use {
  crate::app::App,
  crossterm::{
    cursor::{Hide, Show},
    event::{
      self, DisableBracketedPaste, EnableBracketedPaste,
    },
    execute,
    style::{Attribute, ResetColor, SetAttribute},
    terminal::{
      self, Clear, ClearType, EnterAlternateScreen,
      LeaveAlternateScreen,
    },
  },
  ratatui::{
    Terminal, TerminalOptions, Viewport,
    backend::CrosstermBackend, layout::Rect,
  },
  signal_hook::consts::signal::{SIGHUP, SIGINT, SIGTERM},
  sousarc_log_reader::Deployment,
  std::{
    env,
    io::{self, IsTerminal, Stdout},
    sync::Arc,
    time::Duration,
  },
};

#[cfg(target_os = "linux")]
#[expect(
  clippy::disallowed_methods,
  reason = "Checked interactive TTY for the approved Ratatui view"
)]
fn session(options: Options) -> Result<(), Failure> {
  let output = std::io::stdout();
  let term = env::var("TERM").unwrap_or_default();
  if !io::stdin().is_terminal()
    || !output.is_terminal()
    || term == "dumb"
  {
    return Err(Failure::Terminal);
  }
  let color = !options.no_color
    && env::var_os("NO_COLOR").is_none()
    && !matches!(
      term.as_str(),
      "" | "vt100"
        | "vt102"
        | "vt220"
        | "ansi-mono"
        | "xterm-mono"
    )
    && !term.ends_with("-mono");
  let deployment = Deployment::open(&options.root)
    .map_err(|_| Failure::Access)?;
  let stop = Arc::new(AtomicBool::new(false));
  for signal in [SIGINT, SIGTERM, SIGHUP] {
    signal_hook::flag::register(signal, stop.clone())
      .map_err(|_| Failure::Io)?;
  }
  let mut app = App::new(deployment, &options, color)?;
  let mut guard = Restore::enter(output)?;
  let result = guard.run(&mut app, stop);
  drop(guard);
  result
}

#[cfg(target_os = "linux")]
struct Restore(Stdout);

#[cfg(target_os = "linux")]
impl Restore {
  fn enter(output: Stdout) -> Result<Self, Failure> {
    let mut guard = Self(output);
    terminal::enable_raw_mode().map_err(|_| Failure::Io)?;
    execute!(
      guard.0,
      EnterAlternateScreen,
      Hide,
      EnableBracketedPaste,
      Clear(ClearType::All)
    )
    .map_err(|_| Failure::Io)?;
    Ok(guard)
  }

  fn run(
    &mut self,
    app: &mut App,
    stop: Arc<AtomicBool>,
  ) -> Result<(), Failure> {
    let mut area = viewport()?;
    let mut screen = Terminal::with_options(
      CrosstermBackend::new(&mut self.0),
      TerminalOptions {
        viewport: Viewport::Fixed(area),
      },
    )
    .map_err(|_| Failure::Io)?;
    let mut redraw = true;
    while !stop.load(Ordering::Relaxed)
      && !PANIC.load(Ordering::Relaxed)
    {
      redraw |= app.tick()?;
      if redraw {
        app.check()?;
        screen
          .draw(|frame| app.draw(frame))
          .map_err(|_| Failure::Io)?;
        redraw = false;
      }
      if !event::poll(Duration::from_millis(50))
        .map_err(|_| Failure::Io)?
      {
        continue;
      }
      let input = event::read().map_err(|_| Failure::Io)?;
      app.check()?;
      if matches!(input, event::Event::Resize(..)) {
        area = viewport()?;
        screen.resize(area).map_err(|_| Failure::Io)?;
      } else if app.input(input)? {
        break;
      }
      redraw = true;
    }
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn viewport() -> Result<Rect, Failure> {
  let (width, height) =
    terminal::size().map_err(|_| Failure::Io)?;
  Ok(Rect::new(
    0,
    0,
    width.clamp(1, 240),
    height.clamp(1, 100),
  ))
}

#[cfg(target_os = "linux")]
impl Drop for Restore {
  fn drop(&mut self) {
    // 初期化の途中や書込失敗でも、残りの復元を個別に試す。
    let _ = execute!(self.0, DisableBracketedPaste);
    let _ = execute!(
      self.0,
      ResetColor,
      SetAttribute(Attribute::Reset),
      Clear(ClearType::All)
    );
    let _ = execute!(self.0, LeaveAlternateScreen);
    let _ = execute!(self.0, Show);
    let _ = terminal::disable_raw_mode();
  }
}

#[cfg(all(target_os = "linux", test))]
mod tests {
  use super::*;

  #[test]
  fn panic_restores_tty_and_discards_payload() {
    use std::process::Command;
    const CHILD: &str = "SOUSARC_TEST_LOG_TTY_PANIC";
    if std::env::var_os(CHILD).is_some() {
      let status = protected(|| {
        let _screen = Restore::enter(test_output())?;
        panic!("private-panic-marker")
      });
      assert!(
        status == ExitCode::FAILURE
          && PANIC.load(Ordering::Relaxed)
      );
      return;
    }
    let result = Command::new("python3")
      .args([
        "-I",
        "-B",
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/panic.py"),
      ])
      .arg(std::env::current_exe().unwrap())
      .output()
      .unwrap();
    assert!(
      result.status.success()
        && result.stdout.is_empty()
        && result.stderr.is_empty()
    );
  }

  #[expect(
    clippy::disallowed_methods,
    reason = "Child process PTY for testing Restore"
  )]
  fn test_output() -> Stdout {
    std::io::stdout()
  }
}
