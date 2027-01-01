//! 固定語彙。JSON の単位 variant 表現（オブジェクト）も許可しない。
use crate::Invalid;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{fmt, str::FromStr};

macro_rules! labels {
  ($name:ident { $($id:ident => $label:literal,)+ }) => {
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
    pub enum $name { $($id,)+ }

    impl $name {
      pub const ALL: &'static [Self] = &[$(Self::$id,)+];
      pub const fn as_str(self) -> &'static str {
        match self { $(Self::$id => $label,)+ }
      }
    }

    impl FromStr for $name {
      type Err = Invalid;
      fn from_str(value: &str) -> Result<Self, Invalid> {
        match value {
          $($label => Ok(Self::$id),)+
          _ => Err(Invalid::Label),
        }
      }
    }

    impl fmt::Display for $name {
      fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
      }
    }

    impl Serialize for $name {
      fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok,S::Error>{
        serializer.serialize_str(self.as_str())
      }
    }

    impl<'de> Deserialize<'de> for $name {
      fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self,D::Error>{
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
      }
    }
  };
}

labels! {
  Service {
    Authority => "authority",
    Content => "content",
  }
}

labels! {
  Level {
    Error => "ERROR",
    Warn => "WARN",
    Info => "INFO",
    Debug => "DEBUG",
    Trace => "TRACE",
  }
}

labels! {
  Category {
    Application => "application",
    Db => "db",
    ConnContent => "conn_content",
    ConnAuthority => "conn_authority",
    UserImportantOps => "user_important_ops",
    UserSecurityOps => "user_security_ops",
  }
}

labels! {
  Projection {
    Full => "full",
    Error => "error",
  }
}

labels! {
  Outcome {
    Success => "success",
    Denied => "denied",
    Failure => "failure",
    Unknown => "unknown",
  }
}

labels! {
  Stage {
    Start => "start",
    Ready => "ready",
    Stop => "stop",
    Config => "config",
    Runtime => "runtime",
    Listen => "listen",
    Open => "open",
    Close => "close",
    Acquire => "acquire",
    Release => "release",
    Attempt => "attempt",
    Commit => "commit",
    Send => "send",
    Receive => "receive",
    Headers => "headers",
    Body => "body",
    Dns => "dns",
    Tcp => "tcp",
    Tls => "tls",
    ServerCertificate => "server_certificate",
    ClientCertificate => "client_certificate",
    Peer => "peer",
    Http => "http",
    Prepare => "prepare",
    Verify => "verify",
    Persist => "persist",
    Retry => "retry",
    Recover => "recover",
    Rotate => "rotate",
    Expired => "expired",
    Unknown => "unknown",
    Matched => "matched",
    Created => "created",
    Unchanged => "unchanged",
    Updated => "updated",
    Deleted => "deleted",
    Cancelled => "cancelled",
    Accepted => "accepted",
    Pending => "pending",
    Reused => "reused",
    Released => "released",
    Incomplete => "incomplete",
    Confirmed => "confirmed",
    Read => "read",
    Decode => "decode",
    Write => "write",
    Lookup => "lookup",
    Dispatch => "dispatch",
    Sync => "sync",
    Drain => "drain",
  }
}

labels! {
  Method {
    Get => "GET",
    Head => "HEAD",
    Post => "POST",
    Put => "PUT",
    Patch => "PATCH",
    Delete => "DELETE",
    Query => "QUERY",
    Options => "OPTIONS",
    Other => "OTHER",
  }
}

labels! {
  Route {
    AuthOptions => "auth.options",
    AuthRegister => "auth.register",
    AuthLogin => "auth.login",
    AuthMe => "auth.me",
    AuthProfile => "auth.profile",
    AuthLogout => "auth.logout",
    AuthReauth => "auth.reauth",
    AuthRecoveryVerify => "auth.recovery.verify",
    AuthCredentials => "auth.credentials",
    AuthIntegrations => "auth.integrations",
    AuthPat => "auth.pat",
    AuthOauth => "auth.oauth",
    Oauth => "oauth",
    Documents => "documents",
    Images => "images",
    ExternalRest => "external.rest",
    ExternalMcp => "external.mcp",
    ExternalSession => "external.session",
    Mcp => "mcp",
    Search => "search",
    Dictionary => "dictionary",
    Static => "static",
    Api => "api",
    Unmatched => "unmatched",
    Redirect => "redirect",
    OauthDiscovery => "oauth.discovery",
    PublicRoot => "public.root",
    PublicPrefix => "public.prefix",
  }
}

labels! {
  Driver {
    Fjall => "fjall",
    Postgresql => "postgresql",
  }
}

labels! {
  Reason {
    Initial => "initial",
    Scheduled => "scheduled",
    Manual => "manual",
    Emergency => "emergency",
  }
}

labels! {
  Relation {
    CausedBy => "caused_by",
    RetryOf => "retry_of",
    RecoveryOf => "recovery_of",
    RelatedTo => "related_to",
  }
}

labels! {
  Event {
    ServiceStart => "service.start",
    ServiceStop => "service.stop",
    ComponentReady => "component.ready",
    JobRun => "job.run",
    LogHealth => "log.health",
    HttpResponse => "http.response",
    HttpBody => "http.body",
    ClientTls => "client.tls",
    ResourceOperation => "resource.operation",
    DbOpen => "db.open",
    DbPool => "db.pool",
    DbOperation => "db.operation",
    DbClose => "db.close",
    ConnectionTls => "connection.tls",
    ConnectionClose => "connection.close",
    UpstreamRequest => "upstream.request",
    UpstreamBody => "upstream.body",
    AccountOperation => "account.operation",
    SecurityOperation => "security.operation",
    KeyRotation => "key.rotation",
    AuditLookup => "audit.lookup",
  }
}

labels! {
  Operation {
    Startup => "startup",
    Config => "config",
    Runtime => "runtime",
    Web => "web",
    Tls => "tls",
    Auth => "auth",
    Db => "db",
    Listener => "listener",
    Migration => "migration",
    Search => "search",
    Dictionary => "dictionary",
    HookDelivery => "hook.delivery",
    ImagesRecover => "images.recover",
    ImagesCleanup => "images.cleanup",
    HandlesReclaim => "handles.reclaim",
    ExternalCleanup => "external.cleanup",
    OauthPrune => "oauth.prune",
    DocumentRead => "document.read",
    DocumentWrite => "document.write",
    DocumentTransfer => "document.transfer",
    DocumentExport => "document.export",
    DocumentImport => "document.import",
    DocumentSearch => "document.search",
    McpCall => "mcp.call",
    ExternalRequest => "external.request",
    LogRotate => "log.rotate",
    LogCleanup => "log.cleanup",
    LogDrain => "log.drain",
    AuditDelivery => "audit.delivery",
    AuditExpiry => "audit.expiry",
    AuditRotate => "audit.rotate",
    AuthOptions => "auth.options",
    AuthMe => "auth.me",
    AuthCredentials => "auth.credentials",
    DocumentPreview => "document.preview",
    SearchSnapshot => "search.snapshot",
    SearchAuthorize => "search.authorize",
    ImageFetch => "image.fetch",
    ExternalJson => "external.json",
    ExternalImage => "external.image",
    OauthRequest => "oauth.request",
    PublicTls => "public.tls",
    PeerTls => "peer.tls",
    HttpResponse => "http.response",
    HttpBody => "http.body",
    Api => "api",
    Unmatched => "unmatched",
    DbOpen => "db.open",
    DbClose => "db.close",
    LibraryChange => "library.change",
    DocumentMove => "document.move",
    DocumentReplay => "document.replay",
    DocumentCreate => "document.create",
    ImageWrite => "image.write",
    ImageUpdate => "image.update",
    ImageDelete => "image.delete",
    ImageStorage => "image.storage",
    Mail => "mail",
    ExternalDiscovery => "external.discovery",
    Browse => "browse",
    BrowseOpen => "browse.open",
    BrowseList => "browse.list",
    BrowseMove => "browse.move",
    BrowseClose => "browse.close",
    BrowseExtend => "browse.extend",
    AdminSeed => "admin.seed",
    AdminReindex => "admin.reindex",
    PublicRoot => "public.root",
    PublicPrefix => "public.prefix",
    HandleIssue => "handle.issue",
    HandleUpdate => "handle.update",
    HandleLookup => "handle.lookup",
    OauthDiscovery => "oauth.discovery",
    SearchReindex => "search.reindex",
    SearchCleanup => "search.cleanup",
    McpList => "mcp.list",
    McpResource => "mcp.resource",
    AuthRecoverySummary => "auth.recovery.summary",
    Open => "open",
    Pool => "pool",
    Acquire => "acquire",
    Release => "release",
    Close => "close",
    Get => "get",
    Scan => "scan",
    ScanLimited => "scan_limited",
    ScanBefore => "scan_before",
    CommitBefore => "commit_before",
    Create => "create",
    Update => "update",
    Delete => "delete",
    AccountCreate => "account.create",
    AccountProfile => "account.profile",
    AccountIdChange => "account.id_change",
    AccountDelete => "account.delete",
    RegisterStart => "register.start",
    RegisterEmail => "register.email",
    LoginStart => "login.start",
    LoginFinish => "login.finish",
    Logout => "logout",
    ReauthStart => "reauth.start",
    ReauthFinish => "reauth.finish",
    RecoveryStart => "recovery.start",
    RecoveryEmail => "recovery.email",
    RecoveryVerify => "recovery.verify",
    CredentialStart => "credential.start",
    CredentialAdd => "credential.add",
    CredentialReplace => "credential.replace",
    CredentialRemove => "credential.remove",
    CredentialFinish => "credential.finish",
    PatIssue => "pat.issue",
    PatReissue => "pat.reissue",
    PatUpdate => "pat.update",
    PatRevoke => "pat.revoke",
    OauthAuthorize => "oauth.authorize",
    OauthConsent => "oauth.consent",
    OauthExchange => "oauth.exchange",
    OauthRefresh => "oauth.refresh",
    OauthRevoke => "oauth.revoke",
    OauthReuse => "oauth.reuse",
    OauthDeny => "oauth.deny",
    IntegrationRevoke => "integration.revoke",
    DelegationIssue => "delegation.issue",
    DelegationRevoke => "delegation.revoke",
    ExternalAuthorize => "external.authorize",
    PatList => "pat.list",
    OauthList => "oauth.list",
    IntegrationList => "integration.list",
    IntegrationDetail => "integration.detail",
    AccessCheck => "access.check",
  }
}

impl Operation {
  pub const fn is_db(self) -> bool {
    matches!(
      self,
      Self::Open
        | Self::Pool
        | Self::Acquire
        | Self::Release
        | Self::Close
        | Self::Get
        | Self::Scan
        | Self::ScanLimited
        | Self::ScanBefore
        | Self::CommitBefore
        | Self::Create
        | Self::Update
        | Self::Delete
    )
  }
  pub const fn is_account(self) -> bool {
    matches!(
      self,
      Self::AccountCreate
        | Self::AccountProfile
        | Self::AccountIdChange
        | Self::AccountDelete
    )
  }
  pub const fn is_security(self) -> bool {
    matches!(
      self,
      Self::RegisterStart
        | Self::RegisterEmail
        | Self::LoginStart
        | Self::LoginFinish
        | Self::Logout
        | Self::ReauthStart
        | Self::ReauthFinish
        | Self::RecoveryStart
        | Self::RecoveryEmail
        | Self::RecoveryVerify
        | Self::CredentialStart
        | Self::CredentialAdd
        | Self::CredentialReplace
        | Self::CredentialRemove
        | Self::CredentialFinish
        | Self::PatIssue
        | Self::PatReissue
        | Self::PatUpdate
        | Self::PatRevoke
        | Self::OauthAuthorize
        | Self::OauthConsent
        | Self::OauthExchange
        | Self::OauthRefresh
        | Self::OauthRevoke
        | Self::OauthReuse
        | Self::OauthDeny
        | Self::IntegrationRevoke
        | Self::DelegationIssue
        | Self::DelegationRevoke
        | Self::ExternalAuthorize
        | Self::PatList
        | Self::OauthList
        | Self::IntegrationList
        | Self::IntegrationDetail
        | Self::AccessCheck
    )
  }
  pub const fn is_resource(self) -> bool {
    matches!(
      self,
      Self::AuthOptions
        | Self::AuthMe
        | Self::OauthDiscovery
        | Self::ExternalCleanup
        | Self::DocumentRead
        | Self::DocumentWrite
        | Self::DocumentTransfer
        | Self::DocumentExport
        | Self::DocumentImport
        | Self::DocumentSearch
        | Self::McpCall
        | Self::ExternalRequest
        | Self::DocumentPreview
        | Self::SearchSnapshot
        | Self::SearchAuthorize
        | Self::ImageFetch
        | Self::ExternalJson
        | Self::ExternalImage
        | Self::LibraryChange
        | Self::DocumentMove
        | Self::DocumentReplay
        | Self::DocumentCreate
        | Self::ImageWrite
        | Self::ImageUpdate
        | Self::ImageDelete
        | Self::ImageStorage
        | Self::ExternalDiscovery
        | Self::Browse
        | Self::BrowseOpen
        | Self::BrowseList
        | Self::BrowseMove
        | Self::BrowseClose
        | Self::BrowseExtend
        | Self::HandleIssue
        | Self::HandleUpdate
        | Self::HandleLookup
        | Self::SearchReindex
        | Self::SearchCleanup
        | Self::McpList
        | Self::McpResource
    )
  }
  pub const fn allows_actor(self) -> bool {
    matches!(
      self,
      Self::AccountCreate
        | Self::AccountProfile
        | Self::AccountIdChange
        | Self::AccountDelete
        | Self::LoginFinish
        | Self::Logout
        | Self::ReauthFinish
        | Self::RecoveryVerify
        | Self::CredentialAdd
        | Self::CredentialReplace
        | Self::CredentialRemove
        | Self::PatIssue
        | Self::PatReissue
        | Self::PatUpdate
        | Self::PatRevoke
        | Self::OauthConsent
        | Self::OauthRevoke
        | Self::IntegrationRevoke
        | Self::DelegationIssue
        | Self::DelegationRevoke
    )
  }
}

macro_rules! diagnostics {
  ($($id:ident => $label:literal, $meaning:literal, $remedy:literal;)+) => {
    labels! { Code { $($id => $label,)+ } }
    impl Code {
      pub const fn meaning(self) -> &'static str {
        match self { $(Self::$id => $meaning,)+ }
      }
      pub const fn remedy(self) -> &'static str {
        match self { $(Self::$id => $remedy,)+ }
      }
    }
  };
}

diagnostics! {
  StartupConfig => "STARTUP_CONFIG",
    "起動設定を確定できない",
    "設定検査を実行し、固定の設定項目と修正案を確認";
  StartupRuntime => "STARTUP_RUNTIME",
    "実行環境の初期化に失敗",
    "スレッド上限とメモリーを確認";
  StartupTls => "STARTUP_TLS",
    "TLS 構成を読み込めない",
    "証明書・信頼設定・鍵の組と読取権限を確認";
  StartupBind => "STARTUP_BIND",
    "待受を開始できない",
    "ポートの占有、アドレス設定、実行権限を確認";
  StartupAddressInUse => "STARTUP_ADDR_IN_USE",
    "待受先が既に使用されている",
    "既存のプロセスと待受ポートの競合を確認";
  StartupStorage => "STARTUP_STORAGE",
    "保存基盤の初期化に失敗",
    "形式、排他、容量と接続の成否を確認";
  StartupInvalid => "STARTUP_INVALID",
    "配備検証または起動条件に不一致",
    "対象の役割、署名、配置の一貫性を検査";
  StopTimeout => "STOP_TIMEOUT",
    "停止猶予を超過",
    "残存要求、キュー、未配送予約を再起動時に検査";
  InternalError => "INTERNAL_ERROR",
    "内部処理の不整合",
    "同じ trace の直前の処理と配布版を確認";
  Panic => "PANIC",
    "実行単位で予期しない中断",
    "影響範囲を確認し、合成入力で再現";
  HttpDenied => "HTTP_DENIED",
    "HTTP の入口で規則により拒否",
    "許可メソッドと公開経路を確認";
  Http4xx => "HTTP_4XX",
    "入力側の条件を満たさない応答",
    "状態と操作別の入力条件を確認";
  Http5xx => "HTTP_5XX",
    "サーバー側の失敗応答",
    "同じ trace の原因と上流の状態を確認";
  BodyInterrupted => "BODY_INTERRUPTED",
    "本文の転送が途中で終了",
    "送信と受信のどの段階かを確認";
  ClientDisconnected => "CLIENT_DISCONNECTED",
    "相手の切断を観測",
    "処理が切断後も継続していないかを確認";
  DbUnavailable => "DB_UNAVAILABLE",
    "永続化層を利用できない",
    "稼働、排他、接続枠、空きを確認";
  DbSlow => "DB_SLOW",
    "DB 処理が設定時間以上",
    "取得待ちと実行時間、負荷を確認";
  DbNotApplied => "DB_NOT_APPLIED",
    "比較不一致または期限到達で一括処理が不成立",
    "業務条件を再評価し、最終試行の結果を確認";
  DbLimit => "DB_LIMIT",
    "DB の走査・取得上限に到達",
    "範囲とページ送りの設定を確認";
  DnsFailure => "DNS_FAILURE",
    "名前解決の失敗を確認",
    "接続先設定と名前解決の環境を確認";
  ConnectRefused => "CONNECT_REFUSED",
    "TCP 接続を拒否された",
    "Authority の稼働、待受、ポートを確認";
  ConnectTimeout => "CONNECT_TIMEOUT",
    "接続中に制限時間を超過",
    "到達性と接続時の負荷を確認";
  ConnectFailed => "CONNECT_FAILED",
    "接続未成立、詳細段階は不明",
    "名前解決、TCP、TLS の順で点検";
  TlsServerNameMismatch => "TLS_SERVER_NAME_MISMATCH",
    "証明書の対象名が一致しない",
    "content.authority_url のホスト名または IP と証明書の SAN を照合";
  TlsUnknownIssuer => "TLS_UNKNOWN_ISSUER",
    "発行元を信頼できない",
    "信頼する CA と中間証明書を確認";
  TlsExpired => "TLS_EXPIRED",
    "証明書の期限切れ",
    "時計、更新時刻、配備済み世代を確認";
  TlsClientCertificate => "TLS_CLIENT_CERTIFICATE",
    "クライアント証明書の提示・検証に問題",
    "Authority の検証結果と Content の組を照合";
  TlsRejected => "TLS_REJECTED",
    "TLS の拒否通知を受信",
    "相手側の観測を確認し、理由を断定しない";
  TlsError => "TLS_ERROR",
    "TLS で分類外の失敗",
    "プロトコル設定と直前の切断を確認";
  PeerInvalid => "PEER_INVALID",
    "内部接続の相手が必要条件を満たさない",
    "相互 TLS と接続先の役割を確認";
  UpstreamStatus => "UPSTREAM_STATUS",
    "上流から想定外の HTTP 状態を受信",
    "上流の応答と中継の判断を照合";
  UpstreamTransport => "UPSTREAM_TRANSPORT",
    "上流との送受信が完了しない",
    "受信前後の段階を確認し、更新の成否を照会";
  UpstreamBody => "UPSTREAM_BODY",
    "上流本文の読み取りに失敗",
    "宣言長、転送完了と途中切断の判定を確認";
  UpstreamLimit => "UPSTREAM_LIMIT",
    "上流の応答が許容範囲を超過",
    "双方の容量制限を照合";
  AuthDenied => "AUTH_DENIED",
    "本人確認を完了できず拒否",
    "利用者向けの再試行・復旧手順を案内";
  AuthUnavailable => "AUTH_UNAVAILABLE",
    "認証の処理基盤を利用できない",
    "認証、保存、監査の稼働状況を確認";
  ReplayDetected => "REPLAY_DETECTED",
    "一度限りの資格の再使用を検出",
    "拒否と失効の両方の結果を照合";
  RateLimited => "RATE_LIMITED",
    "試行上限に到達",
    "制限期間と再試行方針を確認";
  JobFailed => "JOB_FAILED",
    "定期処理に失敗",
    "次回の実行と未処理件数を確認";
  JobRetry => "JOB_RETRY",
    "定期処理が再試行待ち",
    "試行番号、間隔と上限を確認";
  LogIo => "LOG_IO",
    "ログの作成・書込・同期に失敗",
    "権限、容量、失敗した出力先を確認";
  LogQueueFull => "LOG_QUEUE_FULL",
    "ログの受付上限に到達",
    "処理速度と欠落・滞留の件数を確認";
  LogInvalid => "LOG_INVALID",
    "出力契約を満たさない記録",
    "形式の版と発行元の型を確認";
  LogRotation => "LOG_ROTATION",
    "ログ区画を切り替えられない",
    "排他、世代、改名、同期の成否を確認";
  LogCapacity => "LOG_CAPACITY",
    "ログの容量制限に接近または到達",
    "保持期限と空きの両方を確認";
  LogRecovered => "LOG_RECOVERED",
    "ログ経路が復旧",
    "影響期間の欠落と再配送を確認";
  AuditUnavailable => "AUDIT_UNAVAILABLE",
    "監査の予約または保存に支障",
    "有効な世代、未配送件数、保存先を確認";
  AuditBacklog => "AUDIT_BACKLOG",
    "未配送予約が増加",
    "配送遅延、失効用残枠、期限を確認";
  AuditKeyFailed => "AUDIT_KEY_FAILED",
    "仮名化鍵の取得または交代に失敗",
    "有効世代と鍵ストアの状態を照合";
  AuditLookupDenied => "AUDIT_LOOKUP_DENIED",
    "本人照会を拒否",
    "本人確認、担当者の権限と期間を再確認";
  LogDropped => "LOG_DROPPED",
    "記録が欠落、または期限前に運用世代を削除",
    "対象期間を明示し、記録の完全性を再評価";
  RngFailure => "RNG_FAILURE",
    "安全な乱数を取得できない",
    "OS の状態を確認し、代替 ID や鍵を作らない";
  AuditExpired => "AUDIT_EXPIRED",
    "期限を過ぎた未配送予約あり",
    "照会結果に欠落を明示し滞留を調査";
  AuditIntegrity => "AUDIT_INTEGRITY",
    "監査予約や管理情報の整合性に異常",
    "該当分を隔離して履歴と復元対象を確認";
  AuthRejected => "AUTH_REJECTED",
    "権限・経路の条件を満たさず拒否",
    "利用経路と要求した操作の許可を確認";
  ConfigInvalid => "CONFIG_INVALID",
    "設定項目の組み合わせや範囲に問題",
    "既知の設定名と制約を確認";
  DbResultUnknown => "DB_RESULT_UNKNOWN",
    "確定応答を確認できない",
    "予約・受領記録を先に確認し再実行を保留";
  TlsNotYetValid => "TLS_NOT_YET_VALID",
    "証明書の有効期間前",
    "時計と切替予定を確認";
  TlsWrongUsage => "TLS_WRONG_USAGE",
    "証明書の用途が合わない",
    "サーバー用・クライアント用の割当を確認";
  ClientTimeout => "CLIENT_TIMEOUT",
    "要求全体の制限時間を超過",
    "接続と応答のどの段階かを確認";
  RetryExhausted => "RETRY_EXHAUSTED",
    "再試行上限に到達",
    "直前の試行と競合条件を確認";
  UnknownFailure => "UNKNOWN_FAILURE",
    "詳細を分類できない失敗",
    "操作と段階から隔離試験を作成";
  SmtpFailed => "SMTP_FAILED",
    "メール送信基盤の処理に失敗",
    "集計値とメール基盤の稼働を確認";
  StorageFailed => "STORAGE_FAILED",
    "ファイル・外部保存の処理に失敗",
    "保存先の可用性、権限、容量を確認";
  AssetNotFound => "ASSET_NOT_FOUND",
    "必要な素材を取得できない",
    "公開処理と回収処理の状態を確認";
  CacheInvalid => "CACHE_INVALID",
    "キャッシュが利用条件を満たさない",
    "再取得・フォールバックの成否を確認";
  ResourceConflict => "RESOURCE_CONFLICT",
    "変更の前提が競合",
    "版を再照合し、受領済みの結果を確認";
  PartialResult => "PARTIAL_RESULT",
    "一部の結果だけが確定",
    "未処理件数と再開可否を確認";
  RpcFailed => "RPC_FAILED",
    "RPC またはツール内の処理に失敗",
    "HTTP 状態とは別に操作結果を確認";
  InvalidResponse => "INVALID_RESPONSE",
    "応答の形式が契約外",
    "通信相手との版の組み合わせを確認";
  LimitExceeded => "LIMIT_EXCEEDED",
    "要求または処理量の上限を超過",
    "要求の単位と設定上限を確認";
  DictionaryDisabled => "DICTIONARY_DISABLED",
    "ローカル辞書からの配信を停止",
    "上流への切替と辞書の再配置を確認";
  HookFailed => "HOOK_FAILED",
    "確定通知の配送に失敗",
    "配送予約と次回試行を確認";
  CimdMethodInvalid => "CIMD_METHOD_INVALID",
    "CIMD の認証方式に不正な値がある",
    "各欄の型、空の一覧、方式名の空欄や空白、制御文字を確認";
  CimdMethodConflict => "CIMD_METHOD_CONFLICT",
    "CIMD の希望方式が対応一覧に含まれない",
    "単数形と対応方式の一覧を照合";
  CimdMethodUnsupported => "CIMD_METHOD_UNSUPPORTED",
    "認可サーバーと CIMD に共通の認証方式がない",
    "両者の対応一覧と公開クライアント方式の可否を確認";
  CimdSecret => "CIMD_SECRET",
    "CIMD に禁止された共有秘密または認証方式がある",
    "公開情報から秘密情報を除き、漏えい時は失効を確認";
  CimdIdMismatch => "CIMD_ID_MISMATCH",
    "CIMD の識別子が要求と一致しない",
    "公開した文書の識別子と取得元 URL を照合";
  OauthRedirectMismatch => "OAUTH_REDIRECT_MISMATCH",
    "認可要求の戻り先が未登録",
    "登録 URI と要求の経路、配置先、ポートを照合";
}
