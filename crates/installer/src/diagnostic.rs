//! The shared CLI and retry screen render only closed diagnostic types.
use crate::{RollbackFailed, Task};
use anyhow::Result;
use clap::{Command, FromArgMatches, error::ErrorKind};
use sousarc_startup::StartupError;
use std::{
  fmt,
  io::{self, Write},
  process::ExitCode,
};

#[derive(Clone, Copy, Debug)]
pub enum Stage {
  Menu,
  Build,
  Install,
  Update,
  Verify,
  Settings,
  Keys,
  Check,
  Preview,
  ExternalApi,
  Tool,
}

impl Stage {
  fn hints(self) -> (&'static str, &'static str) {
    match self {
      Self::Menu => {
        ("対話端末", "端末の接続と復元状態を確認してください。")
      }
      Self::Build => (
        "ビルド・配布",
        "ツールチェーン、依存関係、出力先の権限と空き容量を確認してください。",
      ),
      Self::Install => (
        "配備",
        "準備物の署名と構成、設定、配備先の権限と既存ファイルを確認してください。",
      ),
      Self::Update => (
        "更新",
        "準備物の署名と構成、設定、配備先の権限と稼働状態を確認してください。",
      ),
      Self::Verify => (
        "配備の照合",
        "署名・ハッシュ・ビルド情報・鍵と権限を確認してください。",
      ),
      Self::Settings => (
        "設定",
        "設定ファイルの構文、対象、権限と両サービスの整合性を確認してください。",
      ),
      Self::Keys => (
        "鍵・証明書",
        "OpenSSL、既存ファイル、秘密鍵の保管先と権限を確認してください。",
      ),
      Self::Check => (
        "検査",
        "対象の設定、配備と照会権限を確認してください。",
      ),
      Self::Preview => (
        "プレビュー",
        "ユニットの状態と各役割の application.log・error.log を確認してください。",
      ),
      Self::ExternalApi => (
        "外部 API",
        "認証、TLS と応答形式を確認してください。書き込み結果が不明な場合は再送前に確認してください。",
      ),
      Self::Tool => {
        ("実行準備", "作業環境と出力先を確認してください。")
      }
    }
  }
}

impl Task {
  pub fn stage(&self) -> Stage {
    match self {
      Self::Build(_)
      | Self::Installer(_)
      | Self::PrepareInstall { .. } => Stage::Build,
      Self::Deploy { .. } => Stage::Install,
      Self::Update { .. } => Stage::Update,
      Self::Verify { .. } => Stage::Verify,
      Self::Config(_) => Stage::Settings,
      Self::Keys(_) | Self::DevCerts { .. } => Stage::Keys,
      Self::Check(_) => Stage::Check,
    }
  }
}

#[derive(Debug)]
pub enum Cause {
  AmbiguousSettings,
  InteractiveRequired,
  Duplicate,
  InvalidPermissions,
  Access,
  BuildProcess,
  InvalidOutput,
  Checks(usize),
  Conflict,
  OutputChanged,
  Http(u16),
  UnknownWrite,
  ApiRead,
  ApiWrite,
  MissingLogDirectory,
  LogsMissing,
  LogsUnavailable,
  LogsIncompatible,
  InvalidSignature,
  LimitsMismatch,
  ApiTimeout,
  ApiConnection,
  PublicOrigin,
  PublicPath,
  TerminalRestore,
}

impl fmt::Display for Cause {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::AmbiguousSettings => f.write_str("両方に設定があります。対象を明示してください。"),
      Self::InteractiveRequired => f.write_str("設定を確認して --interactive を指定してください。"),
      Self::Duplicate => f.write_str("配置先が重複しています。"),
      Self::InvalidPermissions => f.write_str("所有者・権限またはファイル形式が不正です。"),
      Self::Access => f.write_str("ファイルへのアクセスに失敗しました。"),
      Self::BuildProcess => f.write_str("ビルドの子プロセスが失敗しました。"),
      Self::InvalidOutput => f.write_str("子プロセスの応答を検証できません。"),
      Self::PublicOrigin => f.write_str("content.public_url と auth.public_origin の公開オリジンが不一致です。ホスト名とポートを確認してください。"),
      Self::PublicPath => f.write_str("content.public_url と auth.public_path の配置パスが不一致です。直下では auth.public_path を省略してください。"),
      Self::TerminalRestore => f.write_str("端末の復元に失敗しました。端末の状態を確認してください。"),
      Self::MissingLogDirectory => f.write_str("ログ管理ディレクトリがありません。旧配備は更新してください。"),
      Self::LogsMissing => f.write_str("指定されたログ閲覧ツールがありません。配備記録と署名済みの配布物を確認してください。"),
      Self::LogsUnavailable => f.write_str("閲覧ツールの追加・更新には Linux 用の索引 v3 が必要です。"),
      Self::LogsIncompatible => f.write_str("閲覧ツールとサーバーのログ形式が一致しません。対象の全サーバーの対応版を確認してください。"),
      Self::InvalidSignature => f.write_str("署名、ハッシュまたはビルド情報の検証に失敗しました。"),
      Self::LimitsMismatch => f.write_str("文書サイズ、関係探索、画像サイズの上限を両サーバーで一致させてください。"),
      Self::Http(status) => write!(f, "HTTP {status}"),
      Self::UnknownWrite => f.write_str("書き込みの結果 unknown。再送前に操作結果を確認してください。"),
      Self::ApiRead => f.write_str("検索・文書取得・出力形式の検証に失敗しました。"),
      Self::ApiWrite => f.write_str("作成・編集・再送の検証に失敗しました。"),
      Self::ApiTimeout => f.write_str("HTTPS の応答がタイムアウトしました。"),
      Self::ApiConnection => f.write_str("HTTPS 接続に失敗しました。"),
      Self::Conflict => f.write_str("既存ファイルの置換には確認が必要です。"),
      Self::OutputChanged => f.write_str("確認後に出力先が変更されました。対象を確認し直してください。"),
      Self::Checks(count) => write!(f, "検証に失敗しました（{count} 項目）。"),
    }
  }
}

pub struct Diagnostic<'a> {
  stage: Stage,
  error: &'a anyhow::Error,
}

impl<'a> Diagnostic<'a> {
  pub fn new(stage: Stage, error: &'a anyhow::Error) -> Self {
    Self { stage, error }
  }

  #[expect(
    clippy::disallowed_methods,
    reason = "Only the closed diagnostic formatter writes to stderr"
  )]
  pub fn report(&self) -> ExitCode {
    let _ = writeln!(io::stderr().lock(), "{self}");
    ExitCode::FAILURE
  }
}

impl fmt::Display for Diagnostic<'_> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let (stage, remedy) = self
      .error
      .downcast_ref::<Stage>()
      .copied()
      .unwrap_or(self.stage)
      .hints();
    if let Some(diagnostic) =
      self.error.downcast_ref::<StartupError>()
    {
      if matches!(self.stage, Stage::Preview)
        && (self.error.is::<RollbackFailed>()
          || self.error.is::<crate::checks::Report>())
      {
        f.write_str(
          "cargo xtask preview の起動に失敗しました。\n",
        )?;
      }
      write!(f, "{diagnostic}")?;
      if let Some(report) =
        self.error.downcast_ref::<crate::checks::Report>()
      {
        write!(f, "\n{report}")?;
      }
      if matches!(
        self.error.downcast_ref::<Cause>(),
        Some(Cause::InteractiveRequired)
      ) {
        f.write_str(
          "\n設定を確認して --interactive を指定してください。",
        )?;
      }
    } else {
      write!(f, "工程　{stage}\n原因　")?;
      if let Some(reason) = self.error.downcast_ref::<Cause>() {
        write!(f, "{reason}")?;
      } else if self.error.downcast_ref::<io::Error>().is_some()
      {
        write!(f, "{}", Cause::Access)?;
      } else {
        f.write_str("操作を完了できませんでした。")?;
      }
      let remedy = match self.error.downcast_ref::<Cause>() {
        Some(Cause::Conflict) => {
          "対話端末で選択するか、--on-conflict backup（退避）または --on-conflict overwrite（上書き）を指定してください。"
        }
        Some(Cause::OutputChanged) => {
          "出力先を確認し、最初からやり直してください。"
        }
        _ => remedy,
      };
      write!(f, "\n修正　{remedy}")?;
    }
    if self.error.is::<RollbackFailed>() {
      f.write_str("\n復元失敗。退避あり。再実行を停止し、管理者が取引記録を確認してください。")?;
    }
    Ok(())
  }
}

#[derive(Clone, Copy)]
enum Program {
  Installer,
  Xtask,
}

impl Program {
  fn name(self) -> &'static str {
    match self {
      Self::Installer => "sousarc-installer",
      Self::Xtask => "cargo xtask",
    }
  }

  #[expect(
    clippy::disallowed_methods,
    reason = "Fixed parser usage with a closed program name"
  )]
  fn invalid(self) -> ExitCode {
    let _ = writeln!(
      io::stderr().lock(),
      "引数が不正です。入力値は非表示です。{} --help で使用法を確認してください。",
      self.name()
    );
    ExitCode::from(2)
  }
}

struct GeneratedHelp(String);

impl GeneratedHelp {
  fn render(mut command: Command, version: bool) -> Self {
    // Select a static subcommand definition. Neither the parser
    // error nor option values are used to render the text.
    command.build();
    let mut selected = &command;
    for word in std::env::args_os().skip(1) {
      if word == "help" {
        continue;
      }
      let Some(next) = selected.find_subcommand(&word) else {
        break;
      };
      selected = next;
    }
    let mut definition = selected.clone();
    Self(if version {
      definition.render_version()
    } else {
      definition.render_long_help().to_string()
    })
  }

  #[expect(
    clippy::disallowed_methods,
    reason = "Generated command documentation only"
  )]
  fn publish(self) -> ExitCode {
    if io::stdout().lock().write_all(self.0.as_bytes()).is_ok()
    {
      ExitCode::SUCCESS
    } else {
      Diagnostic::new(
        Stage::Tool,
        &anyhow::anyhow!("help output"),
      )
      .report()
    }
  }
}

pub(crate) fn with_conflict_option(
  command: Command,
) -> Command {
  use crate::conflict::Choice;
  use clap::builder::EnumValueParser;
  let option = clap::Arg::new("on-conflict")
    .long("on-conflict")
    .global(true)
    .value_name("ACTION")
    .value_parser(EnumValueParser::<Choice>::new())
    .help("Replace existing outputs (default: ask on a terminal, otherwise refuse)");
  command.arg(option)
}

/// Never render argv[0], clap errors or errors returned by a custom parser.
pub fn parse<T: FromArgMatches>(
  command: Command,
) -> Result<(T, Option<crate::conflict::Choice>), ExitCode> {
  let command = with_conflict_option(command);
  let program = match command.get_name() {
    "sousarc-installer" => Program::Installer,
    "cargo xtask" => Program::Xtask,
    _ => return Err(ExitCode::from(2)),
  };
  let matches = command
    .clone()
    .try_get_matches_from(
      std::iter::once(std::ffi::OsString::from(program.name()))
        .chain(std::env::args_os().skip(1)),
    )
    .map_err(|error| match error.kind() {
      ErrorKind::DisplayHelp => {
        GeneratedHelp::render(command, false).publish()
      }
      ErrorKind::DisplayVersion => {
        GeneratedHelp::render(command, true).publish()
      }
      _ => program.invalid(),
    })?;
  let choice = matches
    .get_one::<crate::conflict::Choice>("on-conflict")
    .copied();
  T::from_arg_matches(&matches)
    .map(|task| (task, choice))
    .map_err(|_| program.invalid())
}

pub fn stage<T>(result: Result<T>, stage: Stage) -> Result<T> {
  result.map_err(|error| error.context(stage))
}

impl fmt::Display for Stage {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.hints().0)
  }
}

/// Public artifact fingerprints must consist of exactly 32 bytes in hex.
pub struct Fingerprint<'a>(&'a str);

impl<'a> Fingerprint<'a> {
  pub fn new(value: &'a str) -> Result<Self> {
    anyhow::ensure!(
      value.len() == 64
        && value.bytes().all(|b| b.is_ascii_hexdigit()),
      Cause::InvalidOutput
    );
    Ok(Self(value))
  }
}

impl fmt::Display for Fingerprint<'_> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.0)
  }
}

/// Fixed progress notices. Only typed public values can be provided.
pub enum Progress<'a> {
  Installed(sousarc_layout::Role),
  LogsInstalled,
  LogsVerified,
  Config(sousarc_layout::Role, bool),
  SingleService(sousarc_layout::Role),
  Verified,
  Updated,
  TlsRequired,
  InternalTls,
  PublicTls,
  DevCertificates,
  KeyPair,
  Backup(u128),
  Cancelled,
  Compiled,
  Index(Fingerprint<'a>),
  Bundle(Fingerprint<'a>),
  Archive {
    archive: Fingerprint<'a>,
    index: Fingerprint<'a>,
  },
  PreviewBackup,
  PreviewReady,
  PreviewUnchecked,
  PreviewStatus(sousarc_layout::Role, PreviewState),
  ApiVerified,
  ApiReads,
  ApiWrites,
}

pub enum PreviewState {
  Active,
  Inactive,
  Failed,
  Transition,
  Missing,
  Unknown,
}

impl Progress<'_> {
  #[expect(
    clippy::disallowed_methods,
    reason = "Only closed progress notices and validated public fingerprints"
  )]
  pub fn send(self) -> Result<()> {
    use Progress::*;
    let mut out = io::stdout().lock();
    match self {
      Cancelled => writeln!(out, "キャンセルしました。")?,
      Backup(id) => writeln!(
        out,
        "各対象の親ディレクトリの .sousarc-backup.{id}/ に退避しました。"
      )?,
      Installed(role) => writeln!(
        out,
        "{}  サーバー・ビルド情報・設定を配置しました。",
        role.name()
      )?,
      LogsInstalled => writeln!(
        out,
        "sousarc-logs  閲覧ツールを配置しました。次回の起動から有効です。"
      )?,
      LogsVerified => writeln!(
        out,
        "sousarc-logs  release  署名・ビルド情報・権限を確認しました。"
      )?,
      Config(role, changed) => writeln!(
        out,
        "{} の設定  {}",
        role.name(),
        if changed {
          "保存しました"
        } else {
          "変更なし"
        }
      )?,
      SingleService(role) => writeln!(
        out,
        "未確認  {}",
        crate::settings::public_url_guidance(role)
      )?,
      Verified => writeln!(out, "配備の検証に成功しました。")?,
      Updated => writeln!(
        out,
        "更新が完了しました。稼働中のサーバーには再起動後に反映されます。"
      )?,
      TlsRequired => writeln!(
        out,
        "TLS 証明書、接続先と認証設定を確認してから起動してください。"
      )?,
      InternalTls => writeln!(
        out,
        "相互 TLS 用の 6 ファイルを配置しました。"
      )?,
      PublicTls => writeln!(
        out,
        "公開 HTTPS 用の 3 ファイルを配置しました。利用端末で public-ca.pem を信頼してください。"
      )?,
      DevCertificates => writeln!(
        out,
        "開発用証明書と秘密鍵を生成しました。利用端末で public-ca.pem を信頼してください。"
      )?,
      KeyPair => {
        writeln!(out, "Ed25519 鍵ペアを生成しました。")?
      }
      Compiled => {
        writeln!(out, "コンパイル成果物を配置しました。")?
      }
      Index(hash) => {
        writeln!(out, "準備物の SHA-256  {hash}")?;
      }
      Bundle(hash) => {
        writeln!(
          out,
          "システム用の準備物\nSHA-256  {hash}\n管理者は信頼できる xtask で deploy または update --dest / --from DIR --sha256 HEX を実行してください。"
        )?;
      }
      Archive { archive, index } => {
        writeln!(
          out,
          "インストーラ\nアーカイブ SHA-256  {archive}\n索引 SHA-256  {index}"
        )?;
      }
      PreviewBackup => {
        writeln!(out, "プレビュー成果物の退避が完了しました。")?
      }
      PreviewReady => writeln!(
        out,
        "プレビュー HTTPS の応答を確認しました。UI HTTP 200、未認証 API HTTP 401。"
      )?,
      PreviewStatus(role, state) => writeln!(
        out,
        "{}  {}",
        role.name(),
        match state {
          PreviewState::Active => "active",
          PreviewState::Inactive => "inactive",
          PreviewState::Failed => "failed",
          PreviewState::Transition => "状態遷移中",
          PreviewState::Missing => "未導入",
          PreviewState::Unknown => "未確認",
        }
      )?,
      PreviewUnchecked => writeln!(
        io::stderr().lock(),
        "起動直後のプロセスを確認しました。HTTPS 応答は未確認です。公開 CA、curl、固定ポートが必要です。"
      )?,
      ApiVerified => writeln!(
        out,
        "Public external API verification passed"
      )?,
      ApiReads => writeln!(
        out,
        "Search, handle, metadata, SSDF, nodes, hierarchy and exports OK"
      )?,
      ApiWrites => writeln!(
        out,
        "Page create, patch, reserve, insert and replay OK"
      )?,
    }
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn public_fingerprints_have_a_fixed_size_and_alphabet() {
    let valid = "3e".repeat(32);
    let fingerprint = Fingerprint::new(&valid).unwrap();
    assert!(fingerprint.to_string() == valid);
    for value in [
      "3".repeat(63),
      "4".repeat(65),
      "z".repeat(64),
      format!("{}\n", "e".repeat(63)),
    ] {
      assert!(Fingerprint::new(&value).is_err());
    }
  }
}
