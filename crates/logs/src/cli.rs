use clap::{Parser, error::ErrorKind};
use sousarc_log_reader::LogFile;
use sousarc_log_schema::Service;
use std::path::{Component, PathBuf};

#[derive(Parser)]
#[command(
  name = "sousarc-logs",
  version,
  about = "許可済みの SousARC JSONL v1 を閲覧します"
)]
pub struct Options {
  /// grant.json を置いた閲覧専用ディレクトリの絶対パス
  #[arg(long)]
  pub root: PathBuf,
  /// 初期表示の役割（authority または content）
  #[arg(long)]
  pub role: Option<Service>,
  /// 初期表示のファイル（役割に対応する固定名）
  #[arg(long)]
  pub(crate) file: Option<String>,
  /// 重大度を文字だけで表示
  #[arg(long)]
  pub no_color: bool,
}

pub enum Parse {
  Help,
  Version,
  Usage,
}

impl Options {
  pub fn read() -> Result<Self, Parse> {
    let options =
      Self::try_parse().map_err(|error| {
        match error.kind() {
          ErrorKind::DisplayHelp => Parse::Help,
          ErrorKind::DisplayVersion => Parse::Version,
          _ => Parse::Usage,
        }
      })?;
    if !options.root.is_absolute()
      || options
        .root
        .components()
        .any(|part| part == Component::ParentDir)
      || options.root.as_os_str().len() > 4096
      || (options.file.is_some() && options.file().is_none())
    {
      return Err(Parse::Usage);
    }
    Ok(options)
  }

  pub fn file(&self) -> Option<LogFile> {
    let name = self.file.as_deref()?;
    Service::ALL
      .iter()
      .filter(|&&role| self.role.is_none_or(|r| r == role))
      .flat_map(|&role| LogFile::all(role))
      .find(|file| file.name() == name)
  }
}
