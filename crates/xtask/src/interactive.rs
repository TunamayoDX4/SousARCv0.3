use crate::config::{
  self, Certificates, DEFAULT_DB_ENV, Database, TLS_FIELDS,
  valid_env_name,
};
use crate::{
  Cli, Component, Options, PreviewAction, Target, Task,
  system_destination,
};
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
  Prepare,
  Verify,
}

pub(crate) const BUILD_TARGETS: [(&str, Component); 5] = [
  ("両サーバーと Web", Component::All),
  ("権威サーバー", Component::Authority),
  ("コンテンツサーバーと Web", Component::Content),
  ("両サーバーのみ", Component::Servers),
  ("Web のみ", Component::Web),
];

pub(crate) const TARGETS: [(&str, Target); 3] = [
  ("両サーバーと Web", Target::All),
  ("権威サーバー", Target::Authority),
  ("コンテンツサーバーと Web", Target::Content),
];

pub(crate) fn deployment_targets(
  update: bool,
) -> Vec<(&'static str, Option<Target>)> {
  let mut choices = Vec::new();
  if update {
    choices.push(("配置済みの全サービス", None));
  }
  choices.extend(
    TARGETS.map(|(label, target)| (label, Some(target))),
  );
  choices
}

pub(crate) fn profiles(
  update: bool,
) -> [(&'static str, bool); 2] {
  [
    (
      if update {
        "既存のプロファイルを引き継ぐ"
      } else {
        "debug"
      },
      false,
    ),
    ("release", true),
  ]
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
    ("開発用ビルド", Operation::Build),
    ("新規展開・サービス追加", Operation::Deploy),
    ("開発用証明書を生成", Operation::DevCerts),
    ("WASM 往復試験", Operation::TestWasm),
    ("コマンドと引数の一覧", Operation::Help),
  ];
  if cfg!(target_os = "linux") {
    options.push(("systemd プレビュー", Operation::Preview));
  }
  options.push(("設定ファイルを作成", Operation::GenConfig));
  // Append to preserve the existing operation numbers.
  options.push(("配備済みサービスの更新", Operation::Update));
  options
    .push(("システム用の成果物を準備", Operation::Prepare));
  options.push(("配備の検証", Operation::Verify));

  loop {
    let Some(operation) = dialog
      .select("実行する操作を選んでください。", &options)?
    else {
      return Ok(None);
    };
    match operation {
      Operation::Build => return dialog.build(root),
      Operation::Update => return dialog.deploy(root, true),
      Operation::Deploy => return dialog.deploy(root, false),
      Operation::Prepare => return dialog.prepare(root),
      Operation::Verify => {
        let Some(dest) =
          dialog.directory("検証する配備ルート")?
        else {
          return Ok(None);
        };
        return dialog.confirm(root, Task::Verify { dest });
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
          dialog.directory("設定を作成する配備ルート")?;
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

  fn profile(
    &mut self,
    update: bool,
  ) -> io::Result<Option<bool>> {
    self.select(
      "ビルドプロファイルを選んでください。",
      &profiles(update),
    )
  }

  fn confirm(
    &mut self,
    root: &Path,
    task: Task,
  ) -> io::Result<Option<Task>> {
    writeln!(self.output, "{}", summary(root, &task))?;
    Ok(
      self
        .select(
          "実行内容を確認してください。",
          &[("実行", ())],
        )?
        .map(|()| task),
    )
  }

  fn deploy(
    &mut self,
    root: &Path,
    update: bool,
  ) -> io::Result<Option<Task>> {
    let Some(dest) = self.directory(
      "配備ルート（/ には管理者権限と準備物が必要）",
    )?
    else {
      return Ok(None);
    };
    let options = if system_destination(&dest) {
      let Some(from) =
        self.directory("準備物のディレクトリ")?
      else {
        return Ok(None);
      };
      let Some(digest) =
        self.ask("準備物の SHA-256（空欄で省略）")?
      else {
        return Ok(None);
      };
      Options {
        interactive: false,
        target: None,
        dest,
        release: false,
        from: Some(from),
        sha256: (!digest.is_empty()).then_some(digest),
      }
    } else {
      let Some(target) = self.select(
        "対象を選んでください。",
        &deployment_targets(update),
      )?
      else {
        return Ok(None);
      };
      let Some(release) = self.profile(update)? else {
        return Ok(None);
      };
      Options {
        interactive: false,
        target,
        dest,
        release,
        from: None,
        sha256: None,
      }
    };
    let task = if update {
      Task::Update(options)
    } else {
      Task::Deploy {
        debug: options.from.is_none() && !options.release,
        options,
      }
    };
    self.confirm(root, task)
  }

  fn build(&mut self, root: &Path) -> io::Result<Option<Task>> {
    let Some(component) = self
      .select("ビルド対象を選んでください。", &BUILD_TARGETS)?
    else {
      return Ok(None);
    };
    let Some(release) = self.profile(false)? else {
      return Ok(None);
    };
    let Some(path) =
      self.ask("開発用配備ルート（空欄で .sousarc/dev）")?
    else {
      return Ok(None);
    };
    let dest = (!path.is_empty()).then(|| PathBuf::from(path));
    self.confirm(
      root,
      Task::DevBuild {
        component,
        release,
        dest,
      },
    )
  }

  fn prepare(
    &mut self,
    root: &Path,
  ) -> io::Result<Option<Task>> {
    let Some(target) = self
      .select("準備する対象を選んでください。", &TARGETS)?
    else {
      return Ok(None);
    };
    let Some(release) = self.profile(false)? else {
      return Ok(None);
    };
    let Some(out) =
      self.directory("準備物の新規出力先ディレクトリ")?
    else {
      return Ok(None);
    };
    self.confirm(
      root,
      Task::Prepare {
        target,
        out,
        release,
      },
    )
  }
}

pub(crate) fn summary(root: &Path, task: &Task) -> String {
  let profile =
    |release| if release { "release" } else { "debug" };
  match task {
    Task::Build(args) => {
      let resources = crate::compile::Resource::INDIVIDUAL
        .into_iter()
        .filter(|&r| args.selected(r))
        .map(|r| r.label())
        .collect::<Vec<_>>()
        .join("、");
      format!(
        "SousARCのコンパイル\n対象  {resources}\nプロファイル  {}\n出力先  {}\n実行環境は展開しません。",
        profile(!args.debug),
        args.output(root).display(),
      )
    }
    Task::DevBuild {
      component,
      release,
      dest,
    } => {
      let dir = dest.clone().unwrap_or_else(|| {
        root.join(sousarc_layout::DEFAULT_ROOT)
      });
      format!(
        "開発用ビルド\n対象  {}\nプロファイル  {}\n配備ルート  {}",
        component.label(),
        profile(*release),
        dir.display()
      )
    }
    Task::Deploy { options, .. } | Task::Update(options) => {
      let update = matches!(task, Task::Update(_));
      let command = if update {
        "配備済みサービスの更新"
      } else {
        "新規展開・サービス追加"
      };
      let mut summary = format!(
        "{command}\n配備ルート  {}",
        options.dest.display()
      );
      if let Some(from) = &options.from {
        summary.push_str(&format!("\n準備物  {}\n対象・プロファイルは準備物に従います。\n/ への適用には管理者権限が必要です。", from.display()));
        if let Some(digest) = &options.sha256 {
          summary.push_str(&format!("\nSHA-256  {digest}"));
        }
      } else {
        let target = options
          .target
          .map(Target::label)
          .unwrap_or(if update {
            "配置済みの全サービス"
          } else {
            "all"
          });
        let profile = if update && !options.release {
          "既存のプロファイルを引き継ぐ"
        } else {
          profile(!matches!(
            task,
            Task::Deploy { debug: true, .. }
          ))
        };
        summary.push_str(&format!(
          "\n対象  {target}\nプロファイル  {profile}"
        ));
      }
      if update {
        summary.push_str(
          "\n稼働中のサービスの停止・起動は行いません。",
        );
      }
      summary
    }
    Task::Prepare {
      target,
      out,
      release,
    } => format!(
      "システム用の成果物を準備\n対象  {}\nプロファイル  {}\n出力先  {}",
      target.label(),
      profile(*release),
      out.display()
    ),
    Task::Verify { dest } => format!(
      "配備された全サービスの鍵・署名・配置・権限を検証\n配備ルート  {}",
      dest.display()
    ),
    Task::DevCerts { dir } => format!(
      "localhost 用の開発証明書と秘密鍵を生成\n保存先  {}",
      dir.display()
    ),
    Task::TestWasm => {
      "SSDF の Rust・WASM・Node.js 間の往復試験を実行します。"
        .into()
    }
    Task::Preview { action } => format!(
      "Linux の systemd ユーザープレビュー\n{}",
      match action {
        PreviewAction::Status =>
          "権威・コンテンツの状態を確認します。",
        PreviewAction::Start => "両サーバーを起動します。",
        PreviewAction::Stop => "両サーバーを停止します。",
        PreviewAction::Restart => "両サーバーを再起動します。",
        PreviewAction::Deploy =>
          "ビルド後、稼働中の成果物を更新し、プレビューを起動します。",
      }
    ),
    Task::Check(_)
    | Task::Config(_)
    | Task::GenConfig { .. } => {
      unreachable!(
        "settings and read-only checks do not need this review"
      )
    }
    Task::VerifyExternalApi(_) => unreachable!(
      "external API verification is command-line only"
    ),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn update_number() -> usize {
    if cfg!(target_os = "linux") { 8 } else { 7 }
  }

  #[test]
  fn selects_each_development_component_and_profile()
  -> io::Result<()> {
    let root = Path::new("workspace");
    for (index, (_, component)) in
      BUILD_TARGETS.into_iter().enumerate()
    {
      for (release, path) in
        [(true, "出力先 with spaces"), (false, "")]
      {
        let mut output = Vec::new();
        let answers = format!(
          "1\n{}\n{}\n{path}\n1\n",
          index + 1,
          usize::from(release) + 1
        );
        let task =
          choose_task(root, answers.as_bytes(), &mut output)?;
        assert!(
          matches!(task, Some(Task::DevBuild { component: selected, release: selected_release, dest })
          if component == selected && release == selected_release && dest == (!path.is_empty()).then(|| PathBuf::from(path)))
        );
        let output = String::from_utf8(output).unwrap();
        assert!(output.contains("cargo xtask help"));
        let expected = if path.is_empty() {
          root.join(sousarc_layout::DEFAULT_ROOT)
        } else {
          PathBuf::from(path)
        };
        assert!(output.contains(expected.to_str().unwrap()));
      }
    }
    Ok(())
  }

  #[test]
  fn update_preserves_profile_and_requires_confirmation()
  -> io::Result<()> {
    let root = Path::new("workspace");
    for confirm in ["", "0\n", "1\n"] {
      let mut output = Vec::new();
      let answers = format!(
        "{}\n配備 先\n1\n1\n{confirm}",
        update_number()
      );
      let task =
        choose_task(root, answers.as_bytes(), &mut output)?;
      if confirm == "1\n" {
        assert!(
          matches!(task, Some(Task::Update(Options { target: None, release: false, dest, from: None, sha256: None, interactive: false })) if dest == Path::new("配備 先"))
        );
      } else {
        assert!(task.is_none());
      }
      let output = String::from_utf8(output).unwrap();
      assert!(output.contains("既存のプロファイルを引き継ぐ"));
      assert!(output.contains("配備 先"));
      assert!(output.contains("停止・起動は行いません"));
    }
    Ok(())
  }

  #[test]
  fn selects_production_prepare_and_verify_options()
  -> io::Result<()> {
    let root = Path::new("workspace");
    let select = |answers: &str| {
      choose_task(root, answers.as_bytes(), io::sink())
    };
    assert!(
      matches!(select("2\n配備 先\n2\n2\n1\n")?, Some(Task::Deploy { options: Options { target: Some(Target::Authority), release: true, dest, from: None, sha256: None, interactive: false }, .. }) if dest == Path::new("配備 先"))
    );
    assert!(matches!(
      select(&format!(
        "{}\n配備 先\n4\n2\n1\n",
        update_number()
      ))?,
      Some(Task::Update(Options {
        target: Some(Target::Content),
        release: true,
        ..
      }))
    ));
    assert!(
      matches!(select(&format!("{}\n3\n2\n準備 先\n1\n", update_number() + 1))?, Some(Task::Prepare { target: Target::Content, release: true, out }) if out == Path::new("準備 先"))
    );
    assert!(
      matches!(select(&format!("{}\n配備 先\n1\n", update_number() + 2))?, Some(Task::Verify { dest }) if dest == Path::new("配備 先"))
    );
    Ok(())
  }

  #[cfg(unix)]
  #[test]
  fn system_install_inherits_target_and_profile_from_bundle()
  -> io::Result<()> {
    let digest = "a".repeat(64);
    for (number, expected_update) in
      [(2, false), (update_number(), true)]
    {
      let answers =
        format!("{number}\n/\n準備 物\n{digest}\n1\n");
      let task = choose_task(
        Path::new("."),
        answers.as_bytes(),
        io::sink(),
      )?;
      assert_eq!(
        matches!(task, Some(Task::Update(_))),
        expected_update
      );
      assert!(
        matches!(task, Some(Task::Deploy { options, .. } | Task::Update(options))
        if options.dest == Path::new("/") && options.from.as_deref() == Some(Path::new("準備 物")) && options.sha256.as_deref() == Some(digest.as_str()) && options.target.is_none() && !options.release)
      );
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
