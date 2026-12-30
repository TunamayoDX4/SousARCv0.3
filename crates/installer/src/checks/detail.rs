//! The report stores the result of each check, never its input or a
//! rendered message. Only these types supply text to the terminal.
use crate::{diagnostic::Cause, settings};
use sousarc_layout::Role;
use sousarc_startup::{StartupError, io_cause};
use std::{fmt, io};

pub(super) enum Detail {
  Checked(Label, Option<Problem>),
  Environment(Role, Vec<EnvironmentKey>, EnvironmentStatus),
  ConfigRuntime,
  PublicUrlGuidance(Role),
  PublicRoot,
  PublicUrlMatch,
  PublicOriginMismatch,
  PublicPathMismatch,
  Artifacts,
  ToolSchema,
  SchemaMatch(Component),
  SchemaMismatch(Component),
  SchemaUnknown(Component),
  NotInstalled(Component),
  StoredSchema,
  Layout(Role),
  SkippedConfig(Role),
  StartupRuntime,
  Listener(Role),
  DynamicPort(Role),
  SkippedCertificates,
  RelayCertificate(Certificate, StartupError),
  DictionaryAbsent(Role),
  DictionaryError(StartupError),
  DictionaryRelay,
  ImageDirectory,
  ImageDirectoryAbsent,
  ImageDirectoryInvalid,
  LimitMatch(Limit),
  LimitMismatch(Limit),
  MissingPeer,
  ListenerConflict,
  SharedPort,
  NoConflict,
  DirectAddress,
  PossibleRelay,
  PublicPortMatch,
  PublicRoute,
  DynamicDestination,
  Loopback,
  DualStack,
  Localhost,
  CheckResolution,
  LoopbackMismatch,
  #[cfg(target_os = "linux")]
  Unit(super::systemd::Unit),
  #[cfg(target_os = "linux")]
  ServiceResponse,
  #[cfg(test)]
  ExampleSignature,
  #[cfg(test)]
  ExampleListener,
}

impl fmt::Display for Detail {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Checked(label, problem) => {
        write!(f, "{label}")?;
        if let Some(problem) = problem {
          write!(f, "\n{problem}")?;
        }
        Ok(())
      }
      Self::Environment(role, keys, status) => {
        write!(f, "{} ", role.name())?;
        for (index, key) in keys.iter().enumerate() {
          if index != 0 {
            f.write_str("、")?;
          }
          write!(f, "{key}")?;
        }
        f.write_str(match status {
          EnvironmentStatus::CheckName => " 環境変数名を確認してください。",
          EnvironmentStatus::Present => " 環境変数（現在のプロセスに存在）",
          EnvironmentStatus::Unset => " 環境変数（現在のプロセスに未設定。サービス起動時の環境を確認してください。）",
        })
      }
      Self::ConfigRuntime => f.write_str("サービスの稼働状態、起動時のファイル・通信・DB・実行環境"),
      Self::PublicUrlGuidance(role) => f.write_str(settings::public_url_guidance(*role)),
      Self::PublicRoot => f.write_str("両サービスの配置パスは直下（content.public_url 省略）"),
      Self::PublicUrlMatch => f.write_str("content.public_url の公開オリジンと配置パスが両サービスで一致"),
      Self::PublicOriginMismatch => write!(f, "{}", Cause::PublicOrigin),
      Self::PublicPathMismatch => write!(f, "{}", Cause::PublicPath),
      Self::Artifacts => f.write_str("配備済み成果物の署名・ハッシュ・ビルド情報・権限・鍵"),
      Self::ToolSchema => write!(f, "検証ツール SSDF スキーマ版 {}", sousarc_ssdf::SCHEMA_VERSION),
      Self::SchemaMatch(component) => write!(f, "{component} SSDF スキーマ版 {}（一致）", sousarc_ssdf::SCHEMA_VERSION),
      Self::SchemaMismatch(component) => write!(f, "{component} SSDF スキーマ版（検証ツールと不一致）"),
      Self::SchemaUnknown(component) => write!(f, "{component} SSDF スキーマ版 不明（ビルド情報 v1、比較不可）"),
      Self::NotInstalled(component) => write!(f, "{component}（このルートには未配備）"),
      Self::StoredSchema => f.write_str("既存 DB・保存済み文書のスキーマ版"),
      Self::Layout(role) => f.write_str(match role {
        Role::Authority => "authority の配置・DB ディレクトリ・データ・接続鍵・ログ・キャッシュ・画像",
        Role::Content => "content の配置・DB ディレクトリ・データ・接続鍵・ログ・キャッシュ・Web・素材",
      }),
      Self::SkippedConfig(role) => write!(f, "{} の TLS・辞書・追加保存先・必要な環境変数（設定の検査に失敗）", role.name()),
      Self::StartupRuntime => f.write_str("実際の起動ユーザーでのファイルアクセス・環境、名前解決、待受可否、外部サービスとの通信、接続先との TLS ハンドシェイク、DB の接続・初期化・データの整合性、サービスの稼働状態"),
      Self::Listener(role) => write!(f, "{}.listen の設定", role.name()),
      Self::DynamicPort(role) => write!(f, "{}.listen のポートは起動時に割り当てられます。", role.name()),
      Self::SkippedCertificates => f.write_str("内部 TLS 証明書の相互照合（TLS 構成の検査に失敗）"),
      Self::RelayCertificate(cert, error) => write!(f, "{cert}\n{error}\n実際の接続先が別ホスト・中継の場合は、そこで使用する証明書を確認してください。"),
      Self::DictionaryAbsent(role) => write!(f, "{}.search_dictionary（指定なし）", role.name()),
      Self::DictionaryError(error) => write!(f, "{error}"),
      Self::DictionaryRelay => f.write_str("content.search_dictionary の IPADIC ミラーを読み込めません。権威サーバーへ中継します。"),
      Self::ImageDirectory => f.write_str("画像追加保存先"),
      Self::ImageDirectoryAbsent => f.write_str("画像追加保存先（未作成。起動時の作成可否は未確認）"),
      Self::ImageDirectoryInvalid => f.write_str("画像追加保存先　保存先の経路と権限を確認してください。"),
      Self::LimitMatch(limit) => write!(f, "{limit} 両サービスで一致"),
      Self::LimitMismatch(limit) => write!(f, "{limit} 上限が不一致"),
      Self::MissingPeer => f.write_str("配備両サービスの上限・待受・接続先・内部 TLS 証明書の照合（双方の設定が必要）"),
      Self::ListenerConflict => f.write_str("authority.listen と content.listen が同じホスト上で競合します。"),
      Self::SharedPort => f.write_str("authority.listen と content.listen のポートが共通（IPv4/IPv6 の同時待受可否は OS の設定によります）"),
      Self::NoConflict => f.write_str("authority.listen と content.listen に静的に判定できる競合なし"),
      Self::DirectAddress => f.write_str("content.authority_url と authority.listen の IP アドレス・ポートが一致"),
      Self::PossibleRelay => f.write_str("content.authority_url と authority.listen の接続先整合（別ホスト・DNS・中継の可能性）"),
      Self::PublicPortMatch => f.write_str("auth.public_origin と content.listen のポートが一致（名前解決は未確認）"),
      Self::PublicRoute => f.write_str("auth.public_origin と content.listen の直接接続設定（公開側の DNS・中継・ポート転送の確認が必要）"),
      Self::DynamicDestination => f.write_str("content.authority_url の接続先ポート（authority.listen は起動時割り当て）"),
      Self::Loopback => f.write_str("content.authority_url と authority.listen のループバック接続設定"),
      Self::DualStack => f.write_str("content.authority_url の IPv4 ループバック接続（authority.listen の IPv6 ワイルドカードが IPv4 を受け付けるかは OS の設定によります）"),
      Self::Localhost => f.write_str("content.authority_url と authority.listen のポートが一致（名前解決は未確認）"),
      Self::CheckResolution => f.write_str("content.authority_url と authority.listen のポートは一致します。名前解決を確認してください。"),
      Self::LoopbackMismatch => f.write_str("content.authority_url のループバック接続先と authority.listen が直接接続できる設定になっていません。中継構成の場合はその設定を確認してください。"),
      #[cfg(target_os = "linux")]
      Self::Unit(unit) => write!(f, "{unit}"),
      #[cfg(target_os = "linux")]
      Self::ServiceResponse => f.write_str("サービスの応答・起動構成・実際の処理状態"),
      #[cfg(test)]
      Self::ExampleSignature => f.write_str("署名"),
      #[cfg(test)]
      Self::ExampleListener => f.write_str("authority.listen"),
    }
  }
}

pub(super) enum Label {
  Config(Role),
  ReadConfig(Role),
  TlsFile(TlsKey),
  ServerTls(Role),
  ClientTls,
  Certificate(Certificate),
  Dictionary(Role),
}

impl fmt::Display for Label {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Config(role) => write!(f, "{} の設定ファイル（構文・型・意味）", role.name()),
      Self::ReadConfig(role) => write!(f, "{} の設定読込", role.name()),
      Self::TlsFile(key) => write!(f, "{key}"),
      Self::ServerTls(Role::Authority) => f.write_str("authority サーバー TLS（証明書・秘密鍵・クライアント CAの読込と構成）"),
      Self::ServerTls(Role::Content) => f.write_str("content サーバー TLS（証明書・秘密鍵の読込と構成）"),
      Self::ClientTls => f.write_str("content 権威サーバー向け TLS（CA・クライアント証明書・秘密鍵の読込と構成）"),
      Self::Certificate(cert) => write!(f, "{cert}"),
      Self::Dictionary(Role::Authority) => f.write_str("authority.search_dictionary（Lindera 読込）"),
      Self::Dictionary(Role::Content) => f.write_str("content.search_dictionary（IPADIC ミラー読込）"),
    }
  }
}

/// StartupError keeps only the shared catalog's stage, cause, remedy and
/// safe location. Other errors contribute at most their I/O category.
pub(super) enum Problem {
  Startup(StartupError),
  Io(io::ErrorKind),
  Unavailable,
}

impl Problem {
  pub(super) fn classify(error: anyhow::Error) -> Self {
    match error.downcast::<StartupError>() {
      Ok(diagnostic) => Self::Startup(diagnostic),
      Err(error) => match error.downcast_ref::<io::Error>() {
        Some(io) => Self::Io(io.kind()),
        None => Self::Unavailable,
      },
    }
  }
}

impl fmt::Display for Problem {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Startup(error) => write!(f, "{error}"),
      Self::Io(kind) => {
        f.write_str(&io_cause(&io::Error::from(*kind)))
      }
      Self::Unavailable => f.write_str(
        "対象の配置・設定と読取権限を確認してください。",
      ),
    }
  }
}

pub(super) enum Component {
  Service(Role),
  Web,
}

impl fmt::Display for Component {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::Service(role) => role.binary(),
      Self::Web => "web",
    })
  }
}

pub(super) enum Certificate {
  Server,
  Client,
}

impl fmt::Display for Certificate {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::Server => {
        "原典サーバー証明書（配備済みの内部 TLS）"
      }
      Self::Client => {
        "クライアント証明書（配備済みの内部 TLS）"
      }
    })
  }
}

pub(super) enum Limit {
  DocumentBytes,
  RelationHops,
  UploadBytes,
}

impl fmt::Display for Limit {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::DocumentBytes => "authority.max_document_bytes",
      Self::RelationHops => "authority.max_relation_hops",
      Self::UploadBytes => "images.max_upload_bytes",
    })
  }
}

pub(super) enum EnvironmentStatus {
  CheckName,
  Present,
  Unset,
}

#[derive(Clone, Copy)]
pub(super) enum EnvironmentKey {
  Database,
  SmtpUsername,
  SmtpPassword,
  AccessKey,
  SecretKey,
  Unknown,
}

impl EnvironmentKey {
  pub(super) fn from_name(name: &str) -> Self {
    match name {
      "storage.url_env" => Self::Database,
      "auth.smtp_username_env" => Self::SmtpUsername,
      "auth.smtp_password_env" => Self::SmtpPassword,
      "images.storages.*.access_key_env" => Self::AccessKey,
      "images.storages.*.secret_key_env" => Self::SecretKey,
      _ => Self::Unknown,
    }
  }
}

impl fmt::Display for EnvironmentKey {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::Database => "storage.url_env",
      Self::SmtpUsername => "auth.smtp_username_env",
      Self::SmtpPassword => "auth.smtp_password_env",
      Self::AccessKey => "images.storages.*.access_key_env",
      Self::SecretKey => "images.storages.*.secret_key_env",
      Self::Unknown => "設定項目（非表示）",
    })
  }
}

pub(super) enum TlsKey {
  AuthorityCert,
  AuthorityKey,
  ClientCa,
  ContentCert,
  ContentKey,
  AuthorityCa,
  ClientCert,
  ClientKey,
  Unknown,
}

impl TlsKey {
  pub(super) fn from_name(name: &str) -> Self {
    match name {
      "authority.cert" => Self::AuthorityCert,
      "authority.key" => Self::AuthorityKey,
      "authority.client_ca" => Self::ClientCa,
      "content.cert" => Self::ContentCert,
      "content.key" => Self::ContentKey,
      "content.authority_ca" => Self::AuthorityCa,
      "content.client_cert" => Self::ClientCert,
      "content.client_key" => Self::ClientKey,
      _ => Self::Unknown,
    }
  }
}

impl fmt::Display for TlsKey {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::AuthorityCert => "authority.cert",
      Self::AuthorityKey => "authority.key",
      Self::ClientCa => "authority.client_ca",
      Self::ContentCert => "content.cert",
      Self::ContentKey => "content.key",
      Self::AuthorityCa => "content.authority_ca",
      Self::ClientCert => "content.client_cert",
      Self::ClientKey => "content.client_key",
      Self::Unknown => "TLS 設定項目（非表示）",
    })
  }
}
