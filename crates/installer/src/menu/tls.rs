use crate::{
  certs,
  config::Certificates,
  display,
  distribution::TlsOptions,
  settings::Decision,
  tui::{self, Selection, View},
};
use anyhow::Result;
use ratatui::{
  Frame,
  crossterm::event::{Event, KeyCode, KeyEventKind},
};
use tui_input::Input;

pub(crate) fn choose_tls(
  request: &TlsOptions,
  paired: bool,
  internal: Option<&str>,
  public: Option<&str>,
) -> Result<Decision<TlsOptions>> {
  let Some(mut wizard) =
    Wizard::new(request, paired, internal, public)
  else {
    return Ok(Decision::Accept(request.clone()));
  };
  tui::run(&mut wizard)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
  Internal,
  Https,
  Host,
}

struct Wizard<'a> {
  request: &'a TlsOptions,
  internal: Option<&'a str>,
  public: Option<&'a str>,
  need_host: bool,
  step: Step,
  mtls: Selection<Certificates>,
  https: Selection<Certificates>,
  host: Input,
  error: Option<&'static str>,
}

fn choices(label: &'static str) -> Selection<Certificates> {
  Selection::new(
    Certificates::Existing,
    [
      (
        Certificates::Existing,
        "証明書と秘密鍵を自分で用意する",
      ),
      (Certificates::Generate, label),
    ],
  )
}

impl<'a> Wizard<'a> {
  fn new(
    request: &'a TlsOptions,
    paired: bool,
    internal: Option<&'a str>,
    public: Option<&'a str>,
  ) -> Option<Self> {
    let need_host = !paired && request.public_host.is_none();
    let step = if internal.is_some() {
      Step::Internal
    } else if request.public_https.is_none() {
      Step::Https
    } else if need_host
      && request.public_https == Some(Certificates::Generate)
    {
      Step::Host
    } else {
      return None;
    };
    Some(Self {
      request,
      internal,
      public,
      need_host,
      step,
      mtls: choices(
        "相互 TLS 用の 6 ファイルを自動生成する（Ed25519）",
      ),
      https: choices(
        "ローカル CA と公開用の証明書・秘密鍵を自動生成する",
      ),
      host: Input::default(),
      error: None,
    })
  }

  fn next(&self) -> Option<Step> {
    match self.step {
      Step::Internal if self.request.public_https.is_none() => {
        Some(Step::Https)
      }
      Step::Https
        if self.need_host
          && self.https.selected()
            == Certificates::Generate =>
      {
        Some(Step::Host)
      }
      _ => None,
    }
  }

  fn accept(&mut self) -> Option<Decision<TlsOptions>> {
    if let Some(next) = self.next() {
      self.step = next;
      return None;
    }
    let mut result = self.request.clone();
    if self.internal.is_some() {
      result.internal_tls = Some(self.mtls.selected());
    }
    result.public_https.get_or_insert(self.https.selected());
    if self.step == Step::Host {
      if certs::validate_public_host(self.host.value()).is_err()
      {
        self.error = Some(HOST_HINT);
        return None;
      }
      result.public_host = Some(self.host.value().to_owned());
    }
    Some(Decision::Accept(result))
  }

  fn back(&mut self) -> Option<Decision<TlsOptions>> {
    self.error = None;
    self.step = match self.step {
      Step::Host if self.request.public_https.is_none() => {
        Step::Https
      }
      Step::Https if self.internal.is_some() => Step::Internal,
      _ => return Some(Decision::Back),
    };
    None
  }
}

const HOST_HINT: &str = "公開オリジンの DNS ホスト名だけを入力してください。例 app.example.test";

fn host_char(c: char) -> bool {
  c.is_ascii_alphanumeric() || matches!(c, '-' | '.')
}

impl View for Wizard<'_> {
  type Output = Decision<TlsOptions>;

  fn event(&mut self, event: Event) -> Option<Self::Output> {
    let key = match event {
      Event::Key(key) => key,
      Event::Paste(value) if self.step == Step::Host => {
        self.error = (!value.chars().all(host_char)
          || !tui::paste(&mut self.host, &value))
        .then_some(HOST_HINT);
        return None;
      }
      _ => return None,
    };
    match key.kind {
      KeyEventKind::Release => return None,
      KeyEventKind::Press => match key.code {
        KeyCode::Enter => return self.accept(),
        KeyCode::Esc => return self.back(),
        KeyCode::Char('c' | 'C') if tui::control(key) => {
          return Some(Decision::Cancel);
        }
        _ => {}
      },
      _ => {}
    }
    match self.step {
      Step::Internal => self.mtls.move_cursor(key.code),
      Step::Https => self.https.move_cursor(key.code),
      Step::Host => {
        self.error = match key.code {
          KeyCode::Char(c)
            if !tui::control(key) && !host_char(c) =>
          {
            Some(HOST_HINT)
          }
          _ => tui::edit(&mut self.host, key).err(),
        };
      }
    }
    None
  }

  fn draw(&self, frame: &mut Frame<'_>) {
    let (title, hint) = match self.step {
      Step::Internal => (
        "サーバー間の相互 TLS",
        format!(
          "Authority 接続先  {}",
          display::label(self.internal.unwrap_or_default())
        ),
      ),
      Step::Https => {
        let hint = match self.public {
          Some(url) => format!("公開オリジン  {}", display::label(url)),
          None => "Content 単独の自動生成では、次に公開ホスト名を入力します。".into(),
        };
        ("公開 HTTPS の証明書", hint)
      }
      Step::Host => {
        ("公開 HTTPS のホスト名", HOST_HINT.to_owned())
      }
    };
    let (body, footer) = tui::draw_page(
      frame,
      "SousARC  /  新規展開",
      title,
      &hint,
      self.error,
    );
    match self.step {
      Step::Internal => self.mtls.draw(frame, body),
      Step::Https => self.https.draw(frame, body),
      Step::Host => tui::draw_input(frame, body, &self.host),
    }
    let help = match self.step {
      Step::Internal => "↑↓ 選択",
      Step::Https => {
        "自動生成時は利用端末で public-ca.pem の信頼設定が必要です。\n↑↓ 選択"
      }
      Step::Host => "Ctrl+U 消去",
    };
    let action = if self.next().is_some() {
      "次へ"
    } else {
      "展開"
    };
    let back = match self.step {
      Step::Host if self.request.public_https.is_none() => {
        "戻る"
      }
      Step::Https if self.internal.is_some() => "戻る",
      _ => "下書きを破棄して戻る",
    };
    tui::draw_controls(
      frame,
      footer,
      &format!("{help}   Enter {action}   Esc {back}"),
    );
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use Certificates::{Existing, Generate};
  use KeyCode::{Down, Enter, Esc, Up};
  use ratatui::crossterm::event::{KeyEvent, KeyModifiers};

  fn key(code: KeyCode) -> Event {
    Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
  }

  #[test]
  fn each_question_has_its_own_default_and_back_preserves_choices()
   {
    let request = TlsOptions::default();
    for internal in [Existing, Generate] {
      for web in [Existing, Generate] {
        let mut w = Wizard::new(
          &request,
          true,
          Some("https://a:9443"),
          Some("https://web"),
        )
        .unwrap();
        w.mtls.rows_mut().reverse();
        assert_eq!(w.event(key(Esc)), Some(Decision::Back));
        if internal == Generate {
          w.event(key(Up));
        }
        assert_eq!(w.event(key(Enter)), None);
        assert_eq!(w.step, Step::Https);
        assert_eq!(w.https.selected(), Existing);
        if web == Generate {
          w.event(key(Down));
        }
        assert_eq!(w.event(key(Esc)), None);
        assert_eq!(w.step, Step::Internal);
        assert_eq!(w.event(key(Enter)), None);
        assert_eq!(
          w.event(key(Enter)),
          Some(Decision::Accept(TlsOptions {
            internal_tls: Some(internal),
            public_https: Some(web),
            public_host: None
          }))
        );
      }
    }
  }

  #[test]
  fn explicit_flags_skip_only_their_own_question() {
    let mut request = TlsOptions {
      internal_tls: Some(Generate),
      ..Default::default()
    };
    let mut w =
      Wizard::new(&request, true, None, Some("https://web"))
        .unwrap();
    assert_eq!(w.step, Step::Https);
    assert_eq!(
      w.event(Event::Key(KeyEvent::new(
        KeyCode::Char('c'),
        KeyModifiers::CONTROL
      ))),
      Some(Decision::Cancel)
    );
    request.public_https = Some(Existing);
    assert!(Wizard::new(&request, true, None, None).is_none());
    request.internal_tls = None;
    let mut w =
      Wizard::new(&request, true, Some("https://a"), None)
        .unwrap();
    w.event(key(Down));
    assert!(matches!(
      w.event(key(Enter)),
      Some(Decision::Accept(TlsOptions {
        internal_tls: Some(Generate),
        public_https: Some(Existing),
        ..
      }))
    ));
  }

  #[test]
  fn standalone_content_asks_for_host_only_when_issuing() {
    let request = TlsOptions::default();
    let mut w =
      Wizard::new(&request, false, None, None).unwrap();
    assert_eq!(w.step, Step::Https);
    w.event(key(Down));
    assert_eq!(w.event(key(Enter)), None);
    assert_eq!(w.step, Step::Host);
    w.event(Event::Paste("user:secret@example.test".into()));
    assert!(w.host.value().is_empty());
    assert_eq!(w.event(key(Enter)), None);
    w.event(Event::Paste("web.example.test".into()));
    assert_eq!(w.event(key(Esc)), None);
    assert_eq!(w.event(key(Enter)), None);
    assert_eq!(
      w.event(key(Enter)),
      Some(Decision::Accept(TlsOptions {
        internal_tls: None,
        public_https: Some(Generate),
        public_host: Some("web.example.test".into())
      }))
    );
  }
}
