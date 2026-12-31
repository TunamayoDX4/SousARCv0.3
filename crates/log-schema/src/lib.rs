//! SousARC JSONL v1. No application types, I/O or keys.
//!
//! Read records can be checked and projected but cannot be
//! passed to the server's emitter.
mod ids;
mod labels;
mod record;
mod settings;

pub use ids::*;
pub use labels::*;
pub use record::*;
pub use settings::*;

pub const SCHEMA_VERSION: u8 = 1;
pub const MAX_LINE: usize = 16_384;
pub const MAX_REFS: usize = 8;
pub const MAX_DURATION_MS: u64 = (1 << 53) - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Invalid {
  Framing,
  Size,
  Encoding,
  Version,
  Json,
  Label,
  Identifier,
  Timestamp,
  Fields,
  Reference,
  Source,
}

impl std::fmt::Display for Invalid {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.write_str(match self {
      Self::Framing => "行境界の異常",
      Self::Size => "行の上限超過",
      Self::Encoding => "文字コードの異常",
      Self::Version => "未対応の版",
      Self::Json => "形式または値の異常",
      Self::Label => "未登録の分類",
      Self::Identifier => "識別子の形式違反",
      Self::Timestamp => "日時の形式違反",
      Self::Fields => "項目の組合せ違反",
      Self::Reference => "参照の異常",
      Self::Source => "記録先の不一致",
    })
  }
}
impl std::error::Error for Invalid {}

impl Service {
  pub const fn peer(self) -> Category {
    match self {
      Self::Authority => Category::ConnContent,
      Self::Content => Category::ConnAuthority,
    }
  }

  pub const fn categories(self) -> [Category; 5] {
    use Category::*;
    [
      Application,
      Db,
      self.peer(),
      UserImportantOps,
      UserSecurityOps,
    ]
  }
}

impl Category {
  pub const fn is_audit(self) -> bool {
    matches!(
      self,
      Self::UserImportantOps | Self::UserSecurityOps
    )
  }

  pub const fn file_name(self) -> &'static str {
    match self {
      Self::Application => "application.log",
      Self::Db => "db.log",
      Self::ConnContent => "conn_content.log",
      Self::ConnAuthority => "conn_authority.log",
      Self::UserImportantOps => "user_important_ops.log",
      Self::UserSecurityOps => "user_security_ops.log",
    }
  }
}

impl Event {
  pub const fn category(self, service: Service) -> Category {
    use Category::*;
    use Event::*;
    match self {
      DbOpen | DbPool | DbOperation | DbClose => Db,
      ConnectionTls | ConnectionClose | UpstreamRequest
      | UpstreamBody => service.peer(),
      AccountOperation => UserImportantOps,
      SecurityOperation | AuditLookup | KeyRotation => {
        UserSecurityOps
      }
      ServiceStart | ServiceStop | ComponentReady | JobRun
      | LogHealth | HttpResponse | HttpBody | ClientTls
      | ResourceOperation => Application,
    }
  }
}

impl Operation {
  pub const fn is_recovery_entry(self) -> bool {
    matches!(self, Self::RecoveryStart | Self::RecoveryEmail)
  }
}
