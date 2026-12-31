use clap::{Parser, Subcommand, error::ErrorKind};
use sousarc_layout::ServerArgs;
use std::{
  io::{self, Write},
  path::{Component, PathBuf},
  process::ExitCode,
};

#[derive(Parser)]
#[command(name = "sousarc-authority-server")]
pub(crate) struct Args {
  #[command(flatten)]
  pub server: ServerArgs,
  #[command(subcommand)]
  pub command: Option<Command>,
}

#[derive(Subcommand)]
pub(crate) enum Command {
  Serve,
  SeedSprites {
    #[arg(long, required_unless_present = "owner_file")]
    owner: Option<String>,
    #[arg(long, conflicts_with = "owner")]
    owner_file: bool,
    #[arg(long)]
    fresh_keys: bool,
  },
  Reindex {
    #[arg(long, required_unless_present = "owner_file")]
    owner: Option<String>,
    #[arg(long, conflicts_with = "owner")]
    owner_file: bool,
  },
  ViewLogs {
    #[arg(long, value_parser = view_root)]
    view_root: PathBuf,
  },
  AuditLookup,
  AuditKeys,
}

fn view_root(raw: &str) -> Result<PathBuf, &'static str> {
  let path = PathBuf::from(raw);
  if path.is_absolute()
    && path.parent().is_some()
    && !path
      .components()
      .any(|part| part == Component::ParentDir)
  {
    Ok(path)
  } else {
    Err(
      "閲覧先には専用ディレクトリの絶対パスを指定してください。",
    )
  }
}

impl Args {
  pub fn parse_safe() -> Result<Self, ExitCode> {
    match Self::try_parse() {
      Ok(args)
        if args.command.is_some() != args.server.build_info =>
      {
        Ok(args)
      }
      Err(error) if error.kind() == ErrorKind::DisplayHelp => {
        Err(if Notice::Help.publish().is_ok() {
          ExitCode::SUCCESS
        } else {
          ExitCode::FAILURE
        })
      }
      _ => {
        let _ = Notice::Usage.publish();
        Err(ExitCode::from(2))
      }
    }
  }
}

const HELP: &str = "\
sousarc-authority-server [--sousarc-root-dir PATH] COMMAND
  serve                     権威 API を起動
  seed-sprites --owner-file [--fresh-keys]  サンプルを投入
  reindex --owner-file      検索索引を更新
  view-logs --view-root PATH  閲覧用ログを受渡し
  audit-lookup              承認済みの本人照会
  audit-keys                承認済みの鍵管理
  --build-info              ビルド情報を表示
  -h, --help                ヘルプを表示
保守の --owner-file は Authority データ領域の log-admin/owner を読みます。
旧 --owner ID は互換用です。引数や履歴に ID が残るため --owner-file を推奨します。
照会と鍵管理はサーバー停止中に保護された依頼ファイルを使います。
";

/// Only static help, usage and maintenance completion messages.
pub(crate) enum Notice {
  Help,
  Usage,
  Seeded,
  Indexed,
}

impl Notice {
  #[expect(
    clippy::disallowed_methods,
    reason = "Static Authority CLI help, usage and maintenance completion only"
  )]
  pub fn publish(self) -> io::Result<()> {
    let message = match self {
      Self::Help => HELP,
      Self::Usage => return io::stderr().lock().write_all(
        "引数が不正です。sousarc-authority-server --help で使用法を確認してください。\n".as_bytes()
      ),
      Self::Seeded => "スプライト文書を確認しました。\n",
      Self::Indexed => "検索索引を更新しました。\n",
    };
    let mut output = io::stdout().lock();
    output.write_all(message.as_bytes())?;
    output.flush()
  }
}
