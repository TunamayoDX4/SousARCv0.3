//! Diagnostics for the offline tool. Never render a clap,
//! PostgreSQL, document, converter or runtime error.
use super::Mode;
use std::{
  fmt,
  io::{self, Write},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
  Runtime,
  Database,
  Inspect,
  ConverterStart,
  Converter,
  InvalidBody,
  Conflict,
  UnknownCommit,
  ReadBack,
  Index,
}

impl fmt::Display for Failure {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self{
      Self::Runtime=>"実行環境を初期化できません。スレッド設定を確認してください。",
      Self::Database=>"既存の PostgreSQL に接続できません。環境変数と接続設定を確認してください。",
      Self::Inspect=>"確定前の検査に失敗しました。形式・版・容量と保存先を確認してください。",
      Self::ConverterStart=>"変換処理を起動できません。Node.js と変換設定を確認してください。",
      Self::Converter=>"変換に失敗しました。起動設定・時間・容量を確認してください。",
      Self::InvalidBody=>"変換結果を検証できません。保存は実施していません。",
      Self::Conflict=>"検査後に変更がありました。未確定です。停止を確認してから再検査してください。",
      Self::UnknownCommit=>"確定結果が不明です。再適用を止め、保存済みの状態を確認してください。",
      Self::ReadBack=>"適用後の読戻しに失敗しました。再適用を止め、保存済みの状態を確認してください。",
      Self::Index=>"適用後の索引再構築が未完了です。保存状態を検査し索引を再構築してください。",
    })
  }
}
impl std::error::Error for Failure {}

pub enum LogWrapperMigration {
  Usage,
  Counts(Mode, usize, usize, usize),
  Version(u64, usize),
  Indexed,
  Failed(Failure),
}

impl fmt::Display for LogWrapperMigration {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match *self{
      Self::Usage=>f.write_str("sousarc-ssdf-migrate [check|apply|verify] [--max-bytes N] [--converter FILE]\ncheck は検査のみ、apply は停止中の DB に適用、verify は保存済みの版を検査します。"),
      Self::Counts(mode,saved,working,convert)=>{
        let step=match mode{Mode::Check=>"check",Mode::Apply=>"apply",Mode::Verify=>"verify"};
        write!(f,"SSDF {step} saved={saved} working={working} convert={convert}")
      }
      Self::Version(version,count)=>write!(f,"SSDF v{version} count={count}"),
      Self::Indexed=>f.write_str("SSDF verified, search indexes ready"),
      Self::Failed(error)=>write!(f,"SSDF {error}"),
    }
  }
}

#[expect(
  clippy::disallowed_methods,
  reason = "Migration counts and fixed phases"
)]
pub fn progress(row: LogWrapperMigration) {
  let _ = writeln!(io::stdout().lock(), "{row}");
}
#[expect(
  clippy::disallowed_methods,
  reason = "Fixed migration diagnostic"
)]
pub fn diagnostic(row: LogWrapperMigration) {
  let _ = writeln!(io::stderr().lock(), "{row}");
}
