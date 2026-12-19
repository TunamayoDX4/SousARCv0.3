//! Line-oriented fallback for the legacy `gen-config --interactive` command.
use crate::config::{
  self, Certificates, DEFAULT_DB_ENV, Database, TLS_FIELDS,
  valid_env_name,
};
use std::io::{self, BufRead, Write};

pub(crate) fn configure(
  input: impl BufRead,
  output: impl Write,
  authority: &mut toml::Table,
  content: &mut toml::Table,
) -> anyhow::Result<Option<Certificates>> {
  use anyhow::Context;
  use toml::Value;

  let mut dialog = Dialog { input, output };
  let Some(driver) = dialog.select(
    "権威サーバーの保存先を選んでください。",
    &[
      ("Fjall（配備ルート内の DB）", Database::Fjall),
      ("PostgreSQL", Database::Postgres),
    ],
  )?
  else {
    return Ok(None);
  };
  let value = if driver == Database::Fjall {
    String::new()
  } else {
    writeln!(
      dialog.output,
      "UTF-8 の PostgreSQL データベースと、テーブルを作成できる接続ユーザーを用意してください。\n権威サーバーの起動環境で接続 URL（例 postgresql://sousarc@localhost/sousarc）を環境変数に設定し、ここでは変数名を入力します。"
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
  };
  authority.insert("storage".into(), driver.table(value));

  let Some(certificates) = dialog.select(
    "TLS 証明書と秘密鍵を準備する方法を選んでください。",
    &[
      (
        "既存の PEM ファイルのパスを指定",
        Certificates::Existing,
      ),
      (
        "localhost 用の開発証明書と秘密鍵を各サービスの tls/ に生成",
        Certificates::Generate,
      ),
    ],
  )?
  else {
    return Ok(None);
  };
  if certificates == Certificates::Existing {
    writeln!(
      dialog.output,
      "公開鍵を含む証明書、秘密鍵、信頼する CA はすべて PEM ファイルのパスで指定します。相対パスの基準は各 TOML の保存先です。"
    )?;
    for (section, key, label) in TLS_FIELDS {
      let setting =
        config::tls_path_mut(authority, content, section, key)?;
      let default = setting.as_str().with_context(|| {
        format!("Expected a TLS path for {section}.{key}")
      })?;
      let Some(path) = dialog.with_default(label, default)?
      else {
        return Ok(None);
      };
      anyhow::ensure!(
        !path.trim_start().starts_with("-----BEGIN "),
        "証明書や秘密鍵はファイルに保存し、そのパスを指定してください。"
      );
      *setting = Value::String(path);
    }
  }
  Ok(Some(certificates))
}

struct Dialog<R, W> {
  input: R,
  output: W,
}

impl<R: BufRead, W: Write> Dialog<R, W> {
  fn ask(
    &mut self,
    prompt: &str,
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
    prompt: &str,
    default: &str,
  ) -> io::Result<Option<String>> {
    Ok(self.ask(&format!("{prompt} [Enter: {default}]"))?.map(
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
    title: &str,
    choices: &[(&str, T)],
  ) -> io::Result<Option<T>> {
    writeln!(self.output, "\n{title}")?;
    for (index, (label, _)) in choices.iter().enumerate() {
      writeln!(self.output, "  {}. {label}", index + 1)?;
    }
    writeln!(self.output, "  0. 終了")?;
    while let Some(answer) = self.ask("番号")? {
      match answer.trim().parse::<usize>() {
        Ok(0) => return Ok(None),
        Ok(number) if number <= choices.len() => {
          return Ok(Some(choices[number - 1].1));
        }
        _ => writeln!(
          self.output,
          "0〜{} の番号を入力してください。",
          choices.len()
        )?,
      }
    }
    Ok(None)
  }
}
