use crate::config::{
  self, Certificates, DEFAULT_DB_ENV, Database, TLS_FIELDS,
  valid_env_name,
};
use crate::{Cli, Component, PreviewAction, Task, update};
use clap::CommandFactory;
use std::{
  io::{self, BufRead, Write},
  path::{Path, PathBuf},
};

#[derive(Clone, Copy)]
enum Operation {
  Build,
  Deploy,
  Update,
  DevCerts,
  TestWasm,
  Help,
  Preview,
  GenConfig,
}

pub(crate) fn choose_task(
  root: &Path,
  input: impl BufRead,
  output: impl Write,
) -> io::Result<Option<Task>> {
  let mut dialog = Dialog { input, output };
  writeln!(
    dialog.output,
    "SousARC の作業メニュー\nコマンドと引数の一覧は cargo xtask help で確認できます。\n個別の引数を見るには cargo xtask help build のようにコマンド名を指定します。"
  )?;

  let mut options = vec![
    ("ビルド", Operation::Build),
    ("新規インストール（配備先を作成）", Operation::Deploy),
    ("開発用証明書を生成", Operation::DevCerts),
    ("WASM 往復試験", Operation::TestWasm),
    ("コマンドと引数の一覧", Operation::Help),
  ];
  if cfg!(target_os = "linux") {
    options.push(("systemd プレビュー", Operation::Preview));
  }
  options.push(("設定ファイルを作成", Operation::GenConfig));
  // Append to preserve the existing operation numbers.
  options.push((
    "アップデート（サーバーと Web を更新）",
    Operation::Update,
  ));

  loop {
    let Some(operation) = dialog
      .select("実行する操作を選んでください。", &options)?
    else {
      return Ok(None);
    };
    match operation {
      Operation::Build => return dialog.build(),
      Operation::Update => return dialog.update(root),
      Operation::Deploy => {
        let Some(dest) =
          dialog.directory("配備先の新規ディレクトリ")?
        else {
          return Ok(None);
        };
        return Ok(
          dialog
            .profile()?
            .map(|release| Task::Deploy { dest, release }),
        );
      }
      Operation::DevCerts => {
        return Ok(
          dialog
            .directory("証明書の出力先ディレクトリ")?
            .map(|dir| Task::DevCerts { dir }),
        );
      }
      Operation::TestWasm => return Ok(Some(Task::TestWasm)),
      Operation::GenConfig => {
        let dir =
          dialog.directory("設定の出力先ディレクトリ")?;
        return Ok(dir.map(|dir| Task::GenConfig {
          dir,
          interactive: true,
        }));
      }
      Operation::Help => {
        Cli::command().write_long_help(&mut dialog.output)?;
        writeln!(dialog.output)?;
      }
      Operation::Preview => {
        return Ok(
          dialog
            .select(
              "プレビューの操作を選んでください。",
              &[
                ("状態を確認", PreviewAction::Status),
                ("起動", PreviewAction::Start),
                ("停止", PreviewAction::Stop),
                ("再起動", PreviewAction::Restart),
                ("ビルドして更新", PreviewAction::Deploy),
              ],
            )?
            .map(|action| Task::Preview { action }),
        );
      }
    }
  }
}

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
      ("Fjall（ローカルディレクトリ）", Database::Fjall),
      ("PostgreSQL", Database::Postgres),
    ],
  )?
  else {
    return Ok(None);
  };
  let value = if driver == Database::Fjall {
    let prompt =
      "Fjall の保存先（authority.toml を基準に指定）";
    let Some(path) = dialog.with_default(prompt, "data")?
    else {
      return Ok(None);
    };
    path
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
        "localhost 用の開発証明書と秘密鍵を certs/ に新規生成",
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

  fn directory(
    &mut self,
    prompt: &str,
  ) -> io::Result<Option<PathBuf>> {
    while let Some(answer) = self.ask(prompt)? {
      if !answer.is_empty() {
        return Ok(Some(PathBuf::from(answer)));
      }
      writeln!(
        self.output,
        "ディレクトリのパスを入力してください。"
      )?;
    }
    Ok(None)
  }

  fn profile(&mut self) -> io::Result<Option<bool>> {
    self.select(
      "サーバーのビルドプロファイルを選んでください。",
      &[("debug", false), ("release", true)],
    )
  }

  fn update(
    &mut self,
    root: &Path,
  ) -> io::Result<Option<Task>> {
    let Some(release) = self.profile()? else {
      return Ok(None);
    };
    let profile = if release { "release" } else { "debug" };
    let Some(bin) = self.ask(&format!(
      "バイナリの出力先（空欄で target/{profile}）"
    ))?
    else {
      return Ok(None);
    };
    let Some(web) =
      self.ask("Web の出力先（空欄で web/dist）")?
    else {
      return Ok(None);
    };
    let options =
      update::Options::from_input(release, &bin, &web);
    writeln!(self.output, "{}", options.summary(root))?;
    Ok(
      self
        .select(
          "更新内容を確認してください。",
          &[("実行", ())],
        )?
        .map(|()| Task::Update(options)),
    )
  }

  fn build(&mut self) -> io::Result<Option<Task>> {
    let Some(component) = self.select(
      "ビルド対象を選んでください。",
      &[
        ("サーバーと Web", Component::All),
        ("サーバーのみ", Component::Servers),
        ("Web のみ", Component::Web),
      ],
    )?
    else {
      return Ok(None);
    };
    let release = if matches!(component, Component::Web) {
      false
    } else {
      let Some(release) = self.profile()? else {
        return Ok(None);
      };
      release
    };
    let web_out_dir = if matches!(component, Component::Servers)
    {
      None
    } else {
      let Some(path) =
        self.ask("Web の出力先（空欄で web/dist）")?
      else {
        return Ok(None);
      };
      (!path.is_empty()).then(|| PathBuf::from(path))
    };
    Ok(Some(Task::Build {
      component,
      release,
      web_out_dir,
    }))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn selects_build_profile_and_web_directory() -> io::Result<()>
  {
    let mut output = Vec::new();
    let answers = "1\n1\n2\n出力先 with spaces\n";
    let task = choose_task(
      Path::new("."),
      answers.as_bytes(),
      &mut output,
    )?;
    assert!(matches!(
      task,
      Some(Task::Build {
        component: Component::All,
        release: true,
        web_out_dir: Some(ref path),
      }) if path == &PathBuf::from("出力先 with spaces")
    ));
    assert!(
      String::from_utf8(output)
        .unwrap()
        .contains("cargo xtask help")
    );
    Ok(())
  }

  #[test]
  fn update_requires_confirmation_after_both_paths()
  -> io::Result<()> {
    let root = Path::new("workspace");
    let number = if cfg!(target_os = "linux") { 8 } else { 7 };
    for confirm in ["", "0\n", "1\n"] {
      let mut output = Vec::new();
      let answers =
        format!("{number}\n2\n\n公開 Web\n{confirm}");
      let task =
        choose_task(root, answers.as_bytes(), &mut output)?;
      assert_eq!(
        matches!(task, Some(Task::Update(_))),
        confirm == "1\n"
      );
      let output = String::from_utf8(output).unwrap();
      assert!(output.contains(
        root.join("target/release").to_str().unwrap()
      ));
      assert!(output.contains("公開 Web"));
      assert!(output.contains("停止・起動は行いません"));
    }
    Ok(())
  }

  #[test]
  fn displays_help_and_can_exit() -> io::Result<()> {
    let mut output = Vec::new();
    assert!(
      choose_task(
        Path::new("."),
        &b"invalid\n5\n0\n"[..],
        &mut output
      )?
      .is_none()
    );
    let output = String::from_utf8(output).unwrap();
    assert!(output.contains("番号を入力してください"));
    assert!(output.contains("Usage: cargo xtask"));
    assert!(output.contains("dev-certs"));
    Ok(())
  }

  #[test]
  fn end_of_input_during_required_arguments_cancels()
  -> io::Result<()> {
    assert!(
      choose_task(Path::new("."), &b"2\n\n"[..], io::sink())?
        .is_none()
    );
    Ok(())
  }
}
