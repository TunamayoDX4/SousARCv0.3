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
      Self::Update(_) => Stage::Update,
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
  PartialCertificates,
  Http(u16),
  UnknownWrite,
  ApiRead,
  ApiWrite,
  MissingLogDirectory,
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
      Self::InvalidSignature => f.write_str("署名、ハッシュまたはビルド情報の検証に失敗しました。"),
      Self::LimitsMismatch => f.write_str("文書サイズ、関係探索、画像サイズの上限を両サーバーで一致させてください。"),
      Self::Http(status) => write!(f, "HTTP {status}"),
      Self::UnknownWrite => f.write_str("書き込みの結果 unknown。再送前に操作結果を確認してください。"),
      Self::ApiRead => f.write_str("検索・文書取得・出力形式の検証に失敗しました。"),
      Self::ApiWrite => f.write_str("作成・編集・再送の検証に失敗しました。"),
      Self::ApiTimeout => f.write_str("HTTPS の応答がタイムアウトしました。"),
      Self::ApiConnection => f.write_str("HTTPS 接続に失敗しました。"),
      Self::PartialCertificates => f.write_str("証明書の組が不完全です。不足分を復元してください。"),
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
      write!(f, "\n修正　{remedy}")?;
    }
    if self.error.is::<RollbackFailed>() {
      f.write_str("\n復元失敗。退避あり。再実行を停止し、管理者が取引記録を確認してください。")?;
    }
    Ok(())
  }
}

/// Only generated help and version data may cross the parser boundary.
/// The binary name comes from the command definition, never argv[0].
pub fn parse<T: FromArgMatches>(
  mut command: Command,
) -> Result<T, ExitCode> {
  let name = command.get_name().to_owned();
  let matches = command
    .try_get_matches_from_mut(
      std::iter::once(std::ffi::OsString::from(&name))
        .chain(std::env::args_os().skip(1)),
    )
    .and_then(|args| T::from_arg_matches(&args));
  matches.map_err(|error| {
    match error.kind() {
      ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
        if io::stdout().lock().write_all(error.to_string().as_bytes()).is_ok() {
          ExitCode::SUCCESS
        } else {
          Diagnostic::new(Stage::Tool, &anyhow::anyhow!("help output")).report()
        }
      }
      _ => {
        let _ = writeln!(io::stderr().lock(), "引数が不正です。入力値は非表示です。{name} --help で使用法を確認してください。");
        ExitCode::from(2)
      }
    }
  })
}

pub fn stage<T>(result: Result<T>, stage: Stage) -> Result<T> {
  result.map_err(|error| error.context(stage))
}

impl fmt::Display for Stage {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.hints().0)
  }
}

/// Fixed progress notices. Only the role, a boolean result or a checked
/// digest can be provided by a caller.
pub enum Progress<'a> {
  Installed(sousarc_layout::Role),
  Config(sousarc_layout::Role, bool),
  SingleService(sousarc_layout::Role),
  Verified,
  Updated,
  TlsRequired,
  InternalTls,
  PublicTls,
  DevCertificates,
  KeyPair,
  Compiled,
  Index(&'a str),
  Bundle(&'a str),
  Archive { archive: &'a str, index: &'a str },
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
  pub fn send(self) -> Result<()> {
    use Progress::*;
    let digest = |value: &str| -> Result<()> {
      anyhow::ensure!(
        value.len() == 64
          && value.bytes().all(|b| b.is_ascii_hexdigit()),
        Cause::InvalidOutput
      );
      Ok(())
    };
    let mut out = io::stdout().lock();
    match self {
      Installed(role) => writeln!(
        out,
        "{}  サーバー・ビルド情報・設定を配置しました。",
        role.name()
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
        digest(hash)?;
        writeln!(out, "準備物の SHA-256  {hash}")?;
      }
      Bundle(hash) => {
        digest(hash)?;
        writeln!(
          out,
          "システム用の準備物\nSHA-256  {hash}\n管理者は信頼できる xtask で deploy または update --dest / --from DIR --sha256 HEX を実行してください。"
        )?;
      }
      Archive { archive, index } => {
        digest(archive)?;
        digest(index)?;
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
