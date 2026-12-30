//! Line-oriented fallback for the legacy `gen-config --interactive` command.
use crate::config::{
  Certificates, Choice, DATABASES, DEFAULT_DB_ENV, Database,
  TLS_FIELDS, TLS_MODES, TlsChoices, valid_env_name,
};
use std::io::{self, BufRead, Write};

/// Preserve canonical line editing and signal handling while disabling
/// local echo for the line-mode fallback. Pipes have no terminal echo.
#[cfg(unix)]
pub(crate) struct Echo(Option<libc::termios>);

#[cfg(unix)]
pub(crate) fn disable_echo() -> io::Result<Echo> {
  use std::io::IsTerminal;
  if !io::stdin().is_terminal() {
    return Ok(Echo(None));
  }
  let mut settings =
    std::mem::MaybeUninit::<libc::termios>::uninit();
  // SAFETY: tcgetattr initializes the termios buffer on success.
  if unsafe {
    libc::tcgetattr(libc::STDIN_FILENO, settings.as_mut_ptr())
  } != 0
  {
    return Err(io::Error::last_os_error());
  }
  let original = unsafe { settings.assume_init() };
  let mut hidden = original;
  hidden.c_lflag &= !(libc::ECHO | libc::ECHONL);
  // SAFETY: both pointers refer to initialized termios for stdin.
  if unsafe {
    libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &hidden)
  } != 0
  {
    return Err(io::Error::last_os_error());
  }
  Ok(Echo(Some(original)))
}

#[cfg(unix)]
impl Drop for Echo {
  fn drop(&mut self) {
    if let Some(original) = &self.0 {
      // SAFETY: the original settings belong to stdin and remain initialized.
      unsafe {
        libc::tcsetattr(
          libc::STDIN_FILENO,
          libc::TCSANOW,
          original,
        );
      }
    }
  }
}

#[cfg(not(unix))]
pub(crate) fn disable_echo() -> io::Result<()> {
  use std::io::IsTerminal;
  if io::stdin().is_terminal() {
    return Err(io::Error::new(
      io::ErrorKind::Unsupported,
      "interactive terminal required",
    ));
  }
  Ok(())
}

pub(crate) fn configure(
  input: impl BufRead,
  output: impl Write,
  authority: &mut toml::Table,
  content: &mut toml::Table,
) -> anyhow::Result<Option<TlsChoices>> {
  use toml::Value;

  let mut dialog = Dialog { input, output };
  let Some(driver) = dialog.select(
    "権威サーバーの保存先を選んでください。",
    &DATABASES,
  )?
  else {
    return Ok(None);
  };
  let value = match driver {
    Database::Fjall => String::new(),
    Database::Postgres => {
      writeln!(
        dialog.output,
        "UTF-8 の PostgreSQL データベースと、テーブルを作成できる接続ユーザーを用意してください。\n権威サーバーの起動環境で接続 URLを環境変数に設定し、ここでは変数名を入力します。"
      )?;
      loop {
        let Some(name) = dialog.with_default(
          "DB接続URLの環境変数名",
          DEFAULT_DB_ENV,
        )?
        else {
          return Ok(None);
        };
        if valid_env_name(&name) {
          break name;
        }
        writeln!(
          dialog.output,
          "変数名には英字・数字・アンダースコアを使用し、先頭は英字かアンダースコアにしてください。"
        )?;
      }
    }
  };
  authority.insert("storage".into(), driver.table(value));

  let Some(internal) = dialog.select(
    "サーバー間の相互 TLS の準備方法を選んでください。",
    &TLS_MODES,
  )?
  else {
    return Ok(None);
  };
  let Some(https) = dialog.select(
    "公開 HTTPS の準備方法を選んでください。自動生成時は利用端末で public-ca.pem の信頼設定が必要です。",
    &TLS_MODES,
  )? else {
    return Ok(None);
  };
  let certificates = TlsChoices { internal, https };
  if internal == Certificates::Existing
    || https == Certificates::Existing
  {
    writeln!(
      dialog.output,
      "公開鍵を含む証明書、秘密鍵、信頼する CA はすべて PEM ファイルのパスで指定します。相対パスの基準は各 TOML の保存先です。"
    )?;
    for field in TLS_FIELDS.into_iter().filter(|&field| {
      certificates.mode(field) == Certificates::Existing
    }) {
      let spec = field.spec();
      let Some(path) =
        dialog.with_default(spec.label, spec.default)?
      else {
        return Ok(None);
      };
      anyhow::ensure!(
        crate::display::visible_text(&path),
        "証明書や秘密鍵はファイルに保存し、そのパスを指定してください。"
      );
      *spec.path_mut(authority, content)? = Value::String(path);
    }
  }
  Ok(Some(certificates))
}

struct Dialog<R, W> {
  input: R,
  output: W,
}

enum Prompt {
  Number,
  Setting {
    label: &'static str,
    default: &'static str,
  },
}

impl std::fmt::Display for Prompt {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    match self {
      Self::Number => f.write_str("番号"),
      Self::Setting { label, default } => {
        write!(f, "{label} [Enter: {default}]")
      }
    }
  }
}

impl<R: BufRead, W: Write> Dialog<R, W> {
  fn ask(
    &mut self,
    prompt: Prompt,
  ) -> io::Result<Option<String>> {
    write!(self.output, "{prompt} > ")?;
    self.output.flush()?;
    let mut answer = String::new();
    if self.input.read_line(&mut answer)? == 0 {
      writeln!(self.output)?;
      return Ok(None);
    }
    answer
      .truncate(answer.trim_end_matches(['\r', '\n']).len());
    Ok(Some(answer))
  }

  fn with_default(
    &mut self,
    label: &'static str,
    default: &'static str,
  ) -> io::Result<Option<String>> {
    Ok(self.ask(Prompt::Setting { label, default })?.map(
      |value| {
        if value.is_empty() {
          default.to_owned()
        } else {
          value
        }
      },
    ))
  }

  fn select<T: Copy>(
    &mut self,
    title: &'static str,
    choices: &[Choice<T>],
  ) -> io::Result<Option<T>> {
    writeln!(self.output, "\n{title}")?;
    for choice in choices {
      let label = choice.line_label.unwrap_or(choice.label);
      writeln!(self.output, "  {}. {label}", choice.number)?;
    }
    writeln!(self.output, "  0. 終了")?;
    while let Some(answer) = self.ask(Prompt::Number)? {
      if let Ok(number) = answer.trim().parse::<usize>() {
        if number == 0 {
          return Ok(None);
        }
        if let Some(choice) =
          choices.iter().find(|choice| choice.number == number)
        {
          return Ok(Some(choice.id));
        }
      }
      writeln!(
        self.output,
        "表示された選択肢の番号を入力してください。"
      )?;
    }
    Ok(None)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::config::tables;
  use anyhow::Result;
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  #[test]
  fn answers_follow_the_printed_numbers_after_reordering()
  -> Result<()> {
    let mut databases = DATABASES;
    let mut modes = TLS_MODES;
    databases.reverse();
    modes.reverse();
    let mut dialog = Dialog {
      input: &b"9\n2\n1\n1\n2\n0\n"[..],
      output: Vec::new(),
    };
    assert_eq!(
      dialog.select("DB", &databases)?,
      Some(Database::Postgres)
    );
    assert_eq!(
      dialog.select("DB", &databases)?,
      Some(Database::Fjall)
    );
    assert_eq!(
      dialog.select("TLS", &modes)?,
      Some(Certificates::Existing)
    );
    assert_eq!(
      dialog.select("TLS", &modes)?,
      Some(Certificates::Generate)
    );
    assert_eq!(dialog.select("DB", &databases)?, None);
    assert_eq!(dialog.select("TLS", &modes)?, None);
    let output = String::from_utf8(dialog.output)?;
    assert!(output.contains("2. PostgreSQL"));
    assert!(output.contains("1. Fjall"));
    assert!(output.contains("1. 既存の PEM"));
    assert!(output.contains("2. localhost"));
    Ok(())
  }

  #[test]
  fn line_mode_keeps_defaults_and_never_echoes_invalid_names()
  -> Result<()> {
    let (mut authority, mut content) = tables()?;
    let original = (authority.clone(), content.clone());
    let answers =
      format!("1\n1\n1\n{}", "\n".repeat(TLS_FIELDS.len()));
    let mode = configure(
      answers.as_bytes(),
      io::sink(),
      &mut authority,
      &mut content,
    )?;
    assert_eq!(mode, Some(TlsChoices::default()));
    assert_eq!(
      (&authority, &content),
      (&original.0, &original.1)
    );

    let mut output = Vec::new();
    let answers = "2\npostgresql://demo:FAKE_PASSWORD@db.invalid/example\n-----BEGIN FAKE PEM-----\n\n2\n2\n";
    let mode = configure(
      answers.as_bytes(),
      &mut output,
      &mut authority,
      &mut content,
    )?;
    assert_eq!(
      mode,
      Some(TlsChoices {
        internal: Certificates::Generate,
        https: Certificates::Generate
      })
    );
    assert_eq!(
      authority["storage"]["url_env"].as_str(),
      Some(DEFAULT_DB_ENV)
    );
    let output = String::from_utf8(output)?;
    assert!(!output.contains("FAKE"));
    Ok(())
  }
}
